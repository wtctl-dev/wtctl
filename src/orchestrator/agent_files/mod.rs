//! Tells coding agents to use wtctl, in the files of a project that they read in every session.
//!
//! These files belong to the project. All that happens to one is that a block is added to its end,
//! once.

mod block;

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::new_file::create_file;
use super::way;

/// What came of the files of a worktree.
#[derive(Debug, Default)]
pub(crate) struct AgentFiles {
    /// Each that has got the block now.
    pub(crate) changed: Vec<PathBuf>,
    pub(crate) failed: Vec<NotInstructed>,
}

/// A file that should have the block and is as it was.
#[derive(Debug)]
pub(crate) struct NotInstructed {
    pub(crate) path: PathBuf,
    pub(crate) source: io::Error,
}

/// Adds the block where an agent would otherwise not see it. Git ignores the files in `ignored`.
pub(crate) fn instruct_agents(worktree: &Path, ignored: &[AgentFile]) -> AgentFiles {
    let mut files = AgentFiles::default();
    let wanted = AgentFile::ALL.into_iter();
    for file in wanted.filter(|file| !(file.is_personal_when_ignored() && ignored.contains(file))) {
        let path = worktree.join(file.path());
        match file.instruct(worktree, &path) {
            Ok(Instructed::Now) => files.changed.push(path),
            Ok(Instructed::NotNeeded) => {}
            Err(source) => files.failed.push(NotInstructed { path, source }),
        }
    }
    files
}

enum Instructed {
    Now,
    NotNeeded,
}

/// Claude Code reads `AGENTS.md` only when there is none of its own files, or when one of them
/// imports it: <https://code.claude.com/docs/en/memory>.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AgentFile {
    Agents,
    Claude,
    ClaudeInFolder,
}

impl AgentFile {
    /// `AGENTS.md` comes first, because another one can be a link to it.
    pub(crate) const ALL: [Self; 3] = [Self::Agents, Self::Claude, Self::ClaudeInFolder];

    /// It starts at the root of the worktree.
    pub(crate) fn path(self) -> &'static Path {
        Path::new(match self {
            Self::Agents => "AGENTS.md",
            Self::Claude => "CLAUDE.md",
            Self::ClaudeInFolder => ".claude/CLAUDE.md",
        })
    }

    /// Whether the file belongs to one person when git ignores it. No other worktree has it then,
    /// so Claude Code reads `AGENTS.md` there.
    fn is_personal_when_ignored(self) -> bool {
        match self {
            Self::Agents => false,
            Self::Claude | Self::ClaudeInFolder => true,
        }
    }

    /// How the file can import `AGENTS.md`.
    fn imports(self) -> &'static [&'static str] {
        match self {
            Self::Agents => &[],
            Self::Claude => &["@AGENTS.md", "@./AGENTS.md"],
            Self::ClaudeInFolder => &["@../AGENTS.md"],
        }
    }

    fn instruct(self, worktree: &Path, path: &Path) -> io::Result<Instructed> {
        let found = match path.symlink_metadata() {
            Ok(found) => found,
            Err(error) if is_missing(&error) => return self.create(path),
            Err(error) => return Err(error),
        };
        if found.is_symlink() || way::check(worktree, self.path()).is_err() {
            return self.look_behind_link(worktree, path);
        }
        if !found.is_file() {
            return Err(io::Error::other("it is not a file"));
        }

        let text = block::read(path)?;
        if block::is_in(&text) || self.imports_agents(&text) {
            return Ok(Instructed::NotNeeded);
        }
        block::append(path, &text)?;
        Ok(Instructed::Now)
    }

    fn create(self, path: &Path) -> io::Result<Instructed> {
        match self {
            Self::Agents => {
                create_file(path, block::BLOCK)?;
                Ok(Instructed::Now)
            }
            // With one of these, Claude Code would no longer read `AGENTS.md` by itself.
            Self::Claude | Self::ClaudeInFolder => Ok(Instructed::NotNeeded),
        }
    }

    /// Nothing is written through a link. That is no problem when the block is there already, or
    /// when the link leads to another of these files, which is looked at on its own.
    fn look_behind_link(self, worktree: &Path, path: &Path) -> io::Result<Instructed> {
        let target = fs::canonicalize(path).map_err(|error| {
            io::Error::other(format!("it is a symbolic link that leads nowhere: {error}"))
        })?;
        let has_block =
            || target.is_file() && block::read(&target).is_ok_and(|text| block::is_in(&text));
        if self.is_another(worktree, &target) || has_block() {
            return Ok(Instructed::NotNeeded);
        }
        let target = target.display();
        Err(io::Error::other(format!(
            "it is a symbolic link to {target}, and wtctl writes through none"
        )))
    }

    /// Whether the `target` of a link is another of these files.
    fn is_another(self, worktree: &Path, target: &Path) -> bool {
        let mut others = Self::ALL.into_iter().filter(|other| *other != self);
        others.any(|other| {
            let path = worktree.join(other.path());
            let is_file = path.symlink_metadata().is_ok_and(|found| found.is_file());
            is_file
                && way::check(worktree, other.path()).is_ok()
                && fs::canonicalize(path).is_ok_and(|path| path == target)
        })
    }

    /// An import is a word of its own. In backticks, it is only an example.
    fn imports_agents(self, text: &str) -> bool {
        let mut words = text.lines().flat_map(|line| {
            let last = line.matches('`').count();
            let parts = line.split('`').enumerate();
            // The last part follows a backtick that nothing closes, or none at all.
            let outside = parts.filter(move |(number, _)| number % 2 == 0 || *number == last);
            outside.flat_map(|(_, part)| part.split_whitespace())
        });
        words.any(|word| self.imports().contains(&word))
    }
}

/// Whether the error says that there is no such file. A file can be where its folder would be.
fn is_missing(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
    )
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;

    use tempfile::TempDir;

    use super::*;

    /// A worktree with these files.
    fn worktree(files: &[(&str, &str)]) -> TempDir {
        let worktree = tempfile::tempdir().unwrap();
        fs::create_dir(worktree.path().join(".claude")).unwrap();
        for (file, text) in files {
            fs::write(worktree.path().join(file), text).unwrap();
        }
        worktree
    }

    /// The names of the files that were changed, and of those that should have been.
    fn instruct(worktree: &TempDir) -> (Vec<String>, Vec<String>) {
        let AgentFiles { changed, failed } = instruct_agents(worktree.path(), &[]);
        let name = |path: &PathBuf| {
            let path = path.strip_prefix(worktree.path()).unwrap();
            path.display().to_string()
        };
        let failed = failed.iter().map(|failed| name(&failed.path));
        (changed.iter().map(name).collect(), failed.collect())
    }

    fn names<const N: usize>(names: [&str; N]) -> Vec<String> {
        names.map(ToOwned::to_owned).to_vec()
    }

    #[test]
    fn a_file_of_claude_code_gets_the_block_unless_it_imports_the_other() {
        for (file, text, is_changed) in [
            ("CLAUDE.md", "# App\n", true),
            ("CLAUDE.md", "@AGENTS.md\n", false),
            ("CLAUDE.md", "Don`t skip @./AGENTS.md here\n", false),
            ("CLAUDE.md", "`a` and @AGENTS.md\n", false),
            ("CLAUDE.md", "`@AGENTS.md` and `see @AGENTS.md too`\n", true),
            ("CLAUDE.md", "me@AGENTS.md and @docs/AGENTS.md\n", true),
            (".claude/CLAUDE.md", "@../AGENTS.md\n", false),
            // This one would be in `.claude`.
            (".claude/CLAUDE.md", "@AGENTS.md\n", true),
        ] {
            let worktree = worktree(&[(file, text)]);
            let (changed, failed) = instruct(&worktree);
            let expected = if is_changed {
                names(["AGENTS.md", file])
            } else {
                names(["AGENTS.md"])
            };
            assert_eq!((changed, failed), (expected, names([])), "{text}");
        }
    }

    #[test]
    fn a_link_to_another_of_the_files_needs_nothing() {
        for (link, target, file) in [
            ("CLAUDE.md", "AGENTS.md", "AGENTS.md"),
            ("AGENTS.md", "CLAUDE.md", "CLAUDE.md"),
            (".claude/CLAUDE.md", "../AGENTS.md", "AGENTS.md"),
        ] {
            let worktree = worktree(&[(file, "mine\n")]);
            let link = worktree.path().join(link);
            symlink(target, &link).unwrap();

            assert_eq!(instruct(&worktree), (names([file]), names([])));
            assert!(link.is_symlink());
            assert_eq!(instruct(&worktree), (names([]), names([])));
        }
    }

    #[test]
    fn nothing_is_written_through_any_other_link() {
        let outside = worktree(&[("CLAUDE.md", "mine\n")]);
        let target = outside.path().join("CLAUDE.md");

        // Both lead to the same file, and neither of them is that file.
        let both = worktree(&[]);
        for link in ["AGENTS.md", "CLAUDE.md"] {
            symlink(&target, both.path().join(link)).unwrap();
        }
        let expected = names(["AGENTS.md", "CLAUDE.md"]);
        assert_eq!(instruct(&both), (names([]), expected));

        let folder = worktree(&[]);
        fs::remove_dir(folder.path().join(".claude")).unwrap();
        symlink(outside.path(), folder.path().join(".claude")).unwrap();
        let expected = (names(["AGENTS.md"]), names([".claude/CLAUDE.md"]));
        assert_eq!(instruct(&folder), expected);

        // Nothing is there, and nobody would create it.
        let broken = worktree(&[]);
        symlink("CLAUDE.md", broken.path().join("AGENTS.md")).unwrap();
        assert_eq!(instruct(&broken), (names([]), names(["AGENTS.md"])));

        assert_eq!(fs::read_to_string(&target).unwrap(), "mine\n");

        // Somebody has added the block by hand.
        fs::write(&target, block::BLOCK).unwrap();
        assert_eq!(instruct(&both), (names([]), names([])));
        assert_eq!(instruct(&folder), (names([]), names([])));
    }

    #[test]
    fn a_file_in_utf_16_is_left_alone() {
        let worktree = worktree(&[]);
        let path = worktree.path().join("AGENTS.md");
        let text: Vec<_> = "# App\n"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        fs::write(&path, &text).unwrap();
        assert_eq!(instruct(&worktree), (names([]), names(["AGENTS.md"])));
        assert_eq!(fs::read(&path).unwrap(), text);
    }
}
