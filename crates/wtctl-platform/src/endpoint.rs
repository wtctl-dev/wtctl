use std::fs::{self, File, Permissions};
use std::io;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};

use tokio::net::{UnixListener, UnixStream};

use crate::directories::create_private;
use crate::lock::lock_file;
use crate::{ClaimError, Directories, ServerLock};

/// The size of the field that holds a socket's path, which ends with a zero
/// byte.
const PATH_LIMIT: usize = if cfg!(target_os = "linux") { 108 } else { 104 };

pub type Stream = UnixStream;

/// Where the server listens. Dropping it removes the socket, and only then
/// frees the locks.
#[derive(Debug)]
pub struct Listener {
    inner: UnixListener,
    path: PathBuf,
    identity: Identity,
    _socket_lock: File,
    _server_lock: ServerLock,
}

/// The device and the inode of a file. While the server has its socket open, no
/// other file can have the same ones, even after the socket was removed.
#[derive(Debug, PartialEq, Eq)]
struct Identity(u64, u64);

pub enum Caller {
    Owner(Stream),
    /// Anyone else, root included. The connection is already closed.
    Other,
    /// It has closed the connection, and macOS no longer says who it was.
    Gone,
}

impl Listener {
    pub fn bind(server_lock: ServerLock, directories: &Directories) -> Result<Self, ClaimError> {
        let path = directories.socket();
        if !fits(&path) {
            return Err(ClaimError::PathTooLong {
                path,
                limit: PATH_LIMIT,
            });
        }
        create_private(&directories.runtime)?;

        let failed = |source: io::Error| ClaimError::Create {
            path: path.clone(),
            source,
        };
        // The lock that was passed in covers the state directory. A server with
        // another state directory can still share this runtime directory, so
        // the socket has a lock of its own.
        let socket_lock = lock_file(directories.runtime.join("server.sock.lock"))?;
        // No server holds that lock, so a socket still there belongs to none.
        remove_socket(&path).map_err(failed)?;

        // Until the mode is set, the directory alone keeps other users out.
        let inner = UnixListener::bind(&path).map_err(failed)?;
        let listener = Self {
            inner,
            path: path.clone(),
            identity: identity(&path).map_err(failed)?,
            _socket_lock: socket_lock,
            _server_lock: server_lock,
        };
        fs::set_permissions(&path, Permissions::from_mode(0o600)).map_err(failed)?;
        Ok(listener)
    }

    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Whether the socket was removed or replaced, so that no caller can find
    /// this server any more.
    #[must_use]
    pub fn is_lost(&self) -> bool {
        match identity(&self.path) {
            Ok(found) => found != self.identity,
            // Any other failure does not say that the socket is gone.
            Err(error) => matches!(
                error.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
            ),
        }
    }

    pub async fn accept(&self) -> io::Result<Caller> {
        let (stream, _) = self.inner.accept().await?;
        Ok(match is_same_user(&stream) {
            Ok(true) => Caller::Owner(stream),
            Err(error) if error.kind() == io::ErrorKind::NotConnected => Caller::Gone,
            // A caller whose user cannot be read is not known to be the owner.
            Ok(false) | Err(_) => Caller::Other,
        })
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        // What has taken the socket's place belongs to someone else.
        if !self.is_lost() {
            // A socket that stays behind does no harm: nothing answers on it,
            // and the next server removes it.
            let _ = remove_socket(&self.path);
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ConnectError {
    /// There is no socket, or it was left behind by a server that died.
    #[error("no server is listening")]
    NoListener,
    #[error("the socket belongs to another user")]
    NotOwned,
    #[error(transparent)]
    Other(io::Error),
}

pub async fn connect(path: &Path) -> Result<Stream, ConnectError> {
    if !fits(path) {
        return Err(ConnectError::NoListener);
    }
    let stream = UnixStream::connect(path)
        .await
        .map_err(|error| match error.kind() {
            io::ErrorKind::NotFound
            | io::ErrorKind::NotADirectory
            | io::ErrorKind::ConnectionRefused => ConnectError::NoListener,
            _ => ConnectError::Other(error),
        })?;

    // In a runtime directory that others can write to, anyone can listen.
    if is_same_user(&stream).map_err(ConnectError::Other)? {
        Ok(stream)
    } else {
        Err(ConnectError::NotOwned)
    }
}

/// No socket can exist at a path that does not fit.
fn fits(path: &Path) -> bool {
    path.as_os_str().len() < PATH_LIMIT
}

/// Whether the process at the other end runs as this user.
fn is_same_user(stream: &Stream) -> io::Result<bool> {
    Ok(stream.peer_cred()?.uid() == rustix::process::geteuid().as_raw())
}

fn identity(path: &Path) -> io::Result<Identity> {
    let found = fs::symlink_metadata(path)?;
    Ok(Identity(found.dev(), found.ino()))
}

fn remove_socket(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A server that has not bound its socket yet, or has lost it, cannot be
    /// found by connecting. It must keep the other one out all the same.
    #[tokio::test]
    async fn servers_that_share_a_runtime_directory_keep_each_other_out() {
        let dir = tempfile::tempdir().unwrap();
        let directories = |state: &str| Directories {
            state: dir.path().join(state),
            runtime: dir.path().join("run"),
        };
        let bind = |directories: &Directories| {
            Listener::bind(ServerLock::acquire(directories).unwrap(), directories)
        };

        let first = bind(&directories("first")).unwrap();
        fs::remove_file(first.path()).unwrap();
        assert!(matches!(
            bind(&directories("second")),
            Err(ClaimError::AlreadyRunning)
        ));

        drop(first);
        bind(&directories("second")).unwrap();
    }

    #[tokio::test]
    async fn a_caller_that_is_gone_is_not_another_user() {
        let dir = tempfile::tempdir().unwrap();
        let directories = Directories {
            state: dir.path().join("state"),
            runtime: dir.path().join("run"),
        };
        let lock = ServerLock::acquire(&directories).unwrap();
        let listener = Listener::bind(lock, &directories).unwrap();

        drop(UnixStream::connect(listener.path()).await.unwrap());
        assert!(!matches!(listener.accept().await.unwrap(), Caller::Other));
    }
}
