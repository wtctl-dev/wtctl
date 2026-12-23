use std::path::{Path, PathBuf};
use std::str::FromStr;

use crate::name::working_folder;

/// The folder in which worktrees are created. Its path starts at the root of the main checkout,
/// and can lead out of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorktreeFolder(String);

/// Why a text is no such folder.
#[derive(Debug, thiserror::Error)]
pub enum WorktreeFolderError {
    #[error("it is empty; give the path of a folder, such as `../worktrees`")]
    Empty,
    #[error("`{0}` is absolute; write it relative to the root of the main checkout")]
    Absolute(String),
    #[error(
        "`{0}` starts with `~`, but the folder is relative to the root of the main checkout, as \
         in `../worktrees`"
    )]
    Home(String),
    #[error("`{0}` is the main checkout itself; give another folder, such as `../worktrees`")]
    MainCheckout(String),
    #[error("`{0}` holds `..` after another part; put every `..` at the start")]
    WayBack(String),
    #[error("`{path}` is in `{folder}`, which is not for worktrees; choose another folder")]
    Kept { path: String, folder: &'static str },
    #[error("it holds a line break, which wtctl does not take in the path of a worktree")]
    LineBreak,
    #[error("it holds a NUL character, which no path can")]
    Nul,
}

impl FromStr for WorktreeFolder {
    type Err = WorktreeFolderError;

    fn from_str(written: &str) -> Result<Self, WorktreeFolderError> {
        if written.contains(['\n', '\r']) {
            return Err(WorktreeFolderError::LineBreak);
        }
        if written.contains('\0') {
            return Err(WorktreeFolderError::Nul);
        }
        if written.is_empty() {
            return Err(WorktreeFolderError::Empty);
        }
        if written.starts_with('/') {
            return Err(WorktreeFolderError::Absolute(written.to_owned()));
        }
        if written.starts_with('~') {
            return Err(WorktreeFolderError::Home(written.to_owned()));
        }
        let parts: Vec<_> = written
            .split('/')
            .filter(|part| !part.is_empty() && *part != ".")
            .collect();
        if parts.is_empty() {
            return Err(WorktreeFolderError::MainCheckout(written.to_owned()));
        }
        let mut after_the_start = parts.iter().skip_while(|part| **part == "..");
        if after_the_start.any(|part| *part == "..") {
            return Err(WorktreeFolderError::WayBack(written.to_owned()));
        }
        if let Some(folder) = working_folder(&parts) {
            return Err(WorktreeFolderError::Kept {
                path: written.to_owned(),
                folder,
            });
        }
        Ok(Self(parts.join("/")))
    }
}

impl WorktreeFolder {
    /// Its path, when `main_checkout` is that of the main checkout.
    #[must_use]
    pub fn from_main_checkout(&self, main_checkout: &Path) -> PathBuf {
        main_checkout.join(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use crate::NAME;
    use crate::testing::RefusedBy::Both;
    use crate::testing::{Case, read_text};

    #[test]
    fn every_broken_rule_for_the_folder_is_a_problem() {
        for (folder, words) in [
            ("''", "empty"),
            ("", "empty"),
            ("/srv/worktrees", "absolute"),
            ("~/worktrees", "relative to the root of the main checkout"),
            (".", "the main checkout itself"),
            (".//./", "the main checkout itself"),
            ("a/..", "`..` after another part"),
            ("../a/../b", "`..` after another part"),
            (".a/../b", "`..` after another part"),
            ("..a/./..", "`..` after another part"),
            (".wtctl/copies", "is in `.wtctl`"),
            ("../.WTCTL", "is in `.wtctl`"),
            ("a/.Git/b", "is in `.git`"),
            (r#""a\nb""#, "line break"),
            (r#""a\0b""#, "NUL"),
            ("[a]", "single text"),
        ] {
            let case = Case {
                text: format!("project: w8n3r6ty\nnamespace: app\nworktree_folder: {folder}\n"),
                line: Some(3),
                key: "worktree_folder",
                words,
                refused_by: Both,
            };
            case.check();
        }
    }

    #[test]
    fn it_belongs_to_the_root_config() {
        let case = Case {
            text: "namespace: web\nworktree_folder: ../worktrees".to_owned(),
            line: Some(2),
            key: "worktree_folder",
            words: "root config only",
            refused_by: Both,
        };
        let root = "project: w8n3r6ty\ninclude: [web]\n";
        case.check_in("web/wtctl.yaml", &[(NAME, root)]);
    }

    #[test]
    fn it_starts_at_the_main_checkout_in_both_forms() {
        let folder = |text: &str| {
            let folder = read_text(text).worktree_folder;
            folder.map(|folder| folder.from_main_checkout(Path::new("/shop")))
        };
        for form in ["namespace: app", "namespaces: {app: {path: .}}"] {
            for (written, expected) in [
                ("../worktrees", "/shop/../worktrees"),
                ("./..//../a b/", "/shop/../../a b"),
                ("..", "/shop/.."),
                ("trees/..a/.b", "/shop/trees/..a/.b"),
                ("2027", "/shop/2027"),
            ] {
                let text = format!("project: w8n3r6ty\nworktree_folder: {written}\n{form}\n");
                assert_eq!(folder(&text).as_deref(), Some(Path::new(expected)));
            }
            assert_eq!(folder(&format!("project: w8n3r6ty\n{form}\n")), None);
        }
    }
}
