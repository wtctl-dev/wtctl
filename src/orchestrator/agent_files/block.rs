//! The block that tells coding agents to use wtctl, and how it gets into a file that somebody else
//! has written.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::Path;

/// A file with this line has the block, whatever the project has made of the text after it.
const START: &str = "<!-- wtctl:start -->";

pub(super) const BLOCK: &str = "\
<!-- wtctl:start -->
This project uses wtctl. In every worktree, run `wtctl attach` before you run, test or
migrate the app, and run those commands through `wtctl exec`. Use the wtctl skill if you have it.
<!-- wtctl:end -->
";

pub(super) fn is_in(text: &str) -> bool {
    text.lines().any(|line| line.trim() == START)
}

/// Adds the block to the end of the file, which has this `text`. When that fails, the file is as it
/// was.
pub(super) fn append(path: &Path, text: &str) -> io::Result<()> {
    // Without `create`, because the file could be gone by now.
    let mut file = OpenOptions::new().append(true).open(path)?;
    let length = file.metadata()?.len();
    let written = file
        .write_all(addition(text).as_bytes())
        // Some file systems report a full disk only now.
        .and_then(|()| file.sync_all());
    if written.is_err() {
        // The next attempt would take a part of the block for the whole.
        let _ = file.set_len(length);
    }
    written
}

/// What has to follow the text, so that there is an empty line before the block.
fn addition(text: &str) -> String {
    let first = text.split_inclusive('\n').next();
    let has_windows_endings = first.is_some_and(|line| line.ends_with("\r\n"));
    let gap = if text.is_empty() || text.ends_with("\n\n") || text.ends_with("\n\r\n") {
        ""
    } else if text.ends_with('\n') {
        "\n"
    } else {
        "\n\n"
    };
    let addition = format!("{gap}{BLOCK}");
    if has_windows_endings {
        addition.replace('\n', "\r\n")
    } else {
        addition
    }
}

/// The text of the file. A character in an old encoding is of no interest here, and stays in the
/// file. But the block would be unreadable among text in UTF-16, which is full of NUL bytes.
pub(super) fn read(path: &Path) -> io::Result<String> {
    let content = fs::read(path)?;
    if content.contains(&0) {
        return Err(io::Error::other("it is not in UTF-8"));
    }
    Ok(String::from_utf8_lossy(&content).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_block_follows_an_empty_line() {
        assert!(is_in(BLOCK));
        let windows = BLOCK.replace('\n', "\r\n");
        for (before, after) in [
            ("", BLOCK.to_owned()),
            ("# App", format!("# App\n\n{BLOCK}")),
            ("# App\n", format!("# App\n\n{BLOCK}")),
            ("# App\n\n", format!("# App\n\n{BLOCK}")),
            ("# App\r\nTest", format!("# App\r\nTest\r\n\r\n{windows}")),
            ("# App\r\n", format!("# App\r\n\r\n{windows}")),
            ("# App\r\n\r\n", format!("# App\r\n\r\n{windows}")),
        ] {
            assert_eq!(format!("{before}{}", addition(before)), after, "{before:?}");
        }
    }

    #[test]
    fn what_is_not_text_stays() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("AGENTS.md");
        fs::write(&path, b"caf\xe9\n").unwrap();
        append(&path, &read(&path).unwrap()).unwrap();
        let expected = [b"caf\xe9\n\n", BLOCK.as_bytes()].concat();
        assert_eq!(fs::read(&path).unwrap(), expected);
    }
}
