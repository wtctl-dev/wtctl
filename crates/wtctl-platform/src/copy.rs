use std::fs::{self, DirBuilder, Metadata, Permissions};
use std::io;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt, symlink};
use std::path::Path;

use rustix::fs::{AtFlags, CWD, Timespec, Timestamps, UTIME_OMIT, utimensat};

/// How the content of a file was copied.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CopiedFile {
    /// Both files share their data until one of them is changed.
    Cloned,
    InFull,
}

/// Copies the content and the permissions of a file. There must be nothing at `to`.
pub fn copy_file(from: &Path, to: &Path) -> io::Result<CopiedFile> {
    // Whatever keeps a file from being cloned, a full copy may still work. If it does not,
    // its error is the one that matters.
    if clone_file(from, to).is_ok() {
        Ok(CopiedFile::Cloned)
    } else {
        fs::copy(from, to).map(|_| CopiedFile::InFull)
    }
}

#[cfg(target_os = "linux")]
fn clone_file(from: &Path, to: &Path) -> io::Result<()> {
    let source = fs::File::open(from)?;
    let copy = fs::File::create_new(to)?;
    rustix::fs::ioctl_ficlone(&copy, &source)?;
    copy.set_permissions(source.metadata()?.permissions())
}

#[cfg(target_os = "macos")]
fn clone_file(from: &Path, to: &Path) -> io::Result<()> {
    let source = fs::File::open(from)?;
    rustix::fs::fclonefileat(&source, CWD, to, rustix::fs::CloneFlags::empty())?;
    fs::set_permissions(to, source.metadata()?.permissions())
}

/// Copies a symbolic link, which then leads to the same path.
pub fn copy_link(from: &Path, to: &Path) -> io::Result<()> {
    symlink(fs::read_link(from)?, to)
}

/// Gives a file or a folder the modification time that `original` has. It does not have to be
/// writable.
pub fn copy_modified(original: &Metadata, to: &Path) -> io::Result<()> {
    let times = Timestamps {
        last_access: Timespec {
            tv_sec: 0,
            tv_nsec: UTIME_OMIT,
        },
        last_modification: Timespec {
            tv_sec: original.mtime(),
            tv_nsec: original.mtime_nsec(),
        },
    };
    Ok(utimensat(CWD, to, &times, AtFlags::SYMLINK_NOFOLLOW)?)
}

/// Creates a folder that only this user can enter.
pub fn create_private_folder(path: &Path) -> io::Result<()> {
    DirBuilder::new().mode(0o700).create(path)
}

/// Creates a folder with the permissions of `original`. This user can always write to it, so
/// that something can be put into it.
pub fn create_folder_like(original: &Metadata, path: &Path) -> io::Result<()> {
    create_private_folder(path)?;
    let mode = original.permissions().mode() | 0o700;
    fs::set_permissions(path, Permissions::from_mode(mode))
}

/// Lets this user, and nobody else, change what is in a folder.
pub fn make_folder_writable(path: &Path) -> io::Result<()> {
    fs::set_permissions(path, Permissions::from_mode(0o700))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copy_has_the_content_and_the_permissions_and_no_part_of_the_original() {
        let dir = tempfile::tempdir().unwrap();
        let [from, to] = ["from", "to"].map(|name| dir.path().join(name));
        fs::write(&from, "original").unwrap();
        // Permissions that no usual umask leaves, and without the right to write.
        fs::set_permissions(&from, Permissions::from_mode(0o577)).unwrap();

        // Which one it is depends on the file system.
        copy_file(&from, &to).unwrap();
        assert_eq!(fs::read_to_string(&to).unwrap(), "original");
        assert_eq!(to.metadata().unwrap().mode() & 0o777, 0o577);

        fs::set_permissions(&to, Permissions::from_mode(0o600)).unwrap();
        fs::write(&to, "changed").unwrap();
        assert_eq!(fs::read_to_string(&from).unwrap(), "original");
    }
}
