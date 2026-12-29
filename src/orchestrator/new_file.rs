use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;

/// Creates the file with all of its text, or not at all. When there is something at `path`, such
/// as a link, the error is of the kind `AlreadyExists`.
pub(super) fn create_file(path: &Path, text: &str) -> io::Result<()> {
    let mut file = File::create_new(path)?;
    let written = file
        .write_all(text.as_bytes())
        // Some file systems report a full disk only now.
        .and_then(|()| file.sync_all());
    if written.is_err() {
        // The next attempt would keep a part of the file.
        let _ = fs::remove_file(path);
    }
    written
}
