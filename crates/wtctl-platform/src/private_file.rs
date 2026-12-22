use std::fs::{self, File, OpenOptions, Permissions};
use std::io::{self, Read, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::Path;

const MODE: u32 = 0o600;

/// Makes sure that there is a file at `path` that only this user can open. What
/// a file that was there already holds is kept.
pub fn create_private_file(path: &Path) -> io::Result<()> {
    OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .mode(MODE)
        .open(path)?
        // The file may have been there already, with another mode.
        .set_permissions(Permissions::from_mode(MODE))
}

/// Reads a file, and makes sure that only this user can open it from now on.
pub fn read_private_file(path: &Path) -> io::Result<Vec<u8>> {
    let mut file = File::open(path)?;
    let mut content = Vec::new();
    // This comes first, because it fails for a folder, which is then left alone.
    file.read_to_end(&mut content)?;
    // A file system that is read-only refuses this even when it would change nothing.
    let is_open_to_others = file.metadata()?.permissions().mode() & 0o077 != 0;
    if is_open_to_others {
        file.set_permissions(Permissions::from_mode(MODE))?;
    }
    Ok(content)
}

/// Writes a file that only this user can open. When this returns, it is safely on
/// disk. If it is cut short, there is nothing at `path`, or what was there before.
///
/// No other process may write the same file at the same time.
pub fn write_private_file(path: &Path, content: &[u8]) -> io::Result<()> {
    let mut draft = path.as_os_str().to_owned();
    draft.push(".new");
    put_private_file(Path::new(&draft), path, content)
}

/// The same, with the unfinished file at `draft`, which has to be on the same file system. A
/// link at `path` is replaced, and what it leads to stays as it is.
pub fn put_private_file(draft: &Path, path: &Path, content: &[u8]) -> io::Result<()> {
    let mut file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(MODE)
        .open(draft)?;
    // An attempt that was cut short can have left it there.
    file.set_permissions(Permissions::from_mode(MODE))?;
    file.write_all(content)?;
    file.sync_all()?;
    fs::rename(draft, path)?;
    // The new name is on disk only once its folder is.
    match path.parent() {
        Some(folder) => File::open(folder)?.sync_all(),
        None => Ok(()),
    }
}
