use std::fs::File;
use std::io;
use std::os::unix::fs::MetadataExt;

/// The number the file system gave to this file. It stays the same when the
/// file, or a folder above it, is renamed or moved on that file system. A copy
/// of the file has another one.
pub fn file_number(file: &File) -> io::Result<u64> {
    Ok(file.metadata()?.ino())
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use super::*;

    fn number(path: &Path) -> u64 {
        file_number(&File::open(path).unwrap()).unwrap()
    }

    #[test]
    fn a_file_keeps_its_number_and_a_copy_gets_another() {
        let dir = tempfile::tempdir().unwrap();
        let [folder, moved] = ["folder", "moved"].map(|name| dir.path().join(name));
        fs::create_dir(&folder).unwrap();
        fs::write(folder.join("file"), "").unwrap();
        let original = number(&folder.join("file"));

        fs::rename(&folder, &moved).unwrap();
        fs::rename(moved.join("file"), moved.join("renamed")).unwrap();
        assert_eq!(number(&moved.join("renamed")), original);

        fs::copy(moved.join("renamed"), moved.join("copy")).unwrap();
        assert_ne!(number(&moved.join("copy")), original);
    }
}
