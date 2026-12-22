use std::fmt;
use std::path::PathBuf;
use std::str::FromStr;

/// One line of a `.gitignore`, in the folder of the namespace that has it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pattern {
    /// It takes back what earlier patterns have selected.
    is_exception: bool,
    /// The rest of the line, without the spaces that git ignores.
    text: String,
}

/// In which of the folders that git ignores as a whole a pattern counts.
#[derive(Debug, PartialEq, Eq)]
pub enum Reach {
    All,
    /// Only in those that this pattern selects, because it looks for what is in them.
    Selected(Pattern),
    None,
}

/// Why a text is no pattern that wtctl can use.
#[derive(Debug, thiserror::Error)]
pub enum PatternError {
    #[error("it is empty; give the path or the name of what to copy")]
    Empty,
    #[error(
        "it starts with `#`, which makes it a comment; write `\\#` for a name that starts like that"
    )]
    Comment,
    #[error("`{0}` names nothing; give the path or the name of what to copy")]
    NoName(String),
    #[error(
        "`{0}` holds `..`, but a namespace can only copy what is in its own folder; a namespace \
         above has to copy it"
    )]
    Above(String),
    #[error("it holds a line break, but each pattern is an entry of its own")]
    LineBreak,
    #[error("it holds a NUL character, which no path can")]
    Nul,
}

impl FromStr for Pattern {
    type Err = PatternError;

    fn from_str(written: &str) -> Result<Self, PatternError> {
        if written.contains(['\n', '\r']) {
            return Err(PatternError::LineBreak);
        }
        if written.contains('\0') {
            return Err(PatternError::Nul);
        }
        if written.starts_with('#') {
            return Err(PatternError::Comment);
        }
        let line = without_trailing_spaces(written);
        if line.is_empty() {
            return Err(PatternError::Empty);
        }
        let (is_exception, text) = match line.strip_prefix('!') {
            Some(text) => (true, text),
            None => (false, line),
        };
        if text.bytes().all(|b| b == b'/') {
            return Err(PatternError::NoName(line.to_owned()));
        }
        if text.split('/').any(|part| part == "..") {
            return Err(PatternError::Above(line.to_owned()));
        }
        Ok(Self {
            is_exception,
            text: text.to_owned(),
        })
    }
}

impl Pattern {
    /// The patterns of a file with the syntax of `.gitignore`. A line that selects nothing is
    /// left out, such as a comment.
    pub fn all_in(text: &str) -> impl Iterator<Item = Self> {
        // Git skips this mark too, which some editors put at the start of a file.
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        text.lines().filter_map(|line| line.parse().ok())
    }

    /// Where it counts inside the folders that git ignores as a whole. A pattern that looks
    /// for a single name at every depth does not, such as `dist/` or `apps/**/dist/`: it would
    /// find the `dist` of every package in `node_modules`. `**/dist/**` counts in an ignored
    /// `dist`, but not in that of a package. An exception counts everywhere.
    #[must_use]
    pub fn reach(&self) -> Reach {
        if self.is_exception {
            return Reach::All;
        }
        let path = self.text.strip_suffix('/').unwrap_or(&self.text);
        let parts: Vec<_> = path.split('/').collect();
        let is_wildcard = |part: &&str| matches!(*part, "*" | "**");
        let Some(name) = parts.iter().rposition(|part| !is_wildcard(part)) else {
            let is_bound = parts.len() > 1 && parts[0] != "**";
            return if is_bound { Reach::All } else { Reach::None };
        };
        let mut before = parts[..name].iter().rev().take_while(|p| is_wildcard(p));
        if parts.len() > 1 && !before.any(|part| *part == "**") {
            Reach::All
        } else if name + 1 == parts.len() {
            Reach::None
        } else {
            Reach::Selected(Self {
                is_exception: false,
                text: parts[..=name].join("/") + "/",
            })
        }
    }

    /// The folders on the way to what it selects, the outermost first, as far as it spells
    /// them out. They start at the folder of the namespace.
    pub fn way(&self) -> impl Iterator<Item = PathBuf> {
        let path = self.text.strip_suffix('/').unwrap_or(&self.text);
        let folders = path.rsplit_once('/').map_or("", |(folders, _)| folders);
        let parts = folders.split('/').filter(|part| !part.is_empty());
        let spelled_out = parts.take_while(|part| !part.contains(['*', '?', '[', '\\']));
        spelled_out.scan(PathBuf::new(), |way, part| {
            way.push(part);
            Some(way.clone())
        })
    }

    #[must_use]
    pub fn is_exception(&self) -> bool {
        self.is_exception
    }

    /// The pattern that means the same in the root of the worktree. `folder` is the folder
    /// of the namespace.
    #[must_use]
    pub fn from_root(&self, folder: &str) -> String {
        let Self { is_exception, text } = self;
        let sign = if *is_exception { "!" } else { "" };
        if folder == "." {
            return format!("{sign}{text}");
        }
        // Only a `/` before the end binds a pattern to its folder.
        let is_bound = text.strip_suffix('/').unwrap_or(text).contains('/');
        let depth = if is_bound { "" } else { "**/" };
        let text = text.strip_prefix('/').unwrap_or(text);
        format!("{sign}/{}/{depth}{text}", literal(folder))
    }
}

impl fmt::Display for Pattern {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sign = if self.is_exception { "!" } else { "" };
        write!(f, "{sign}{}", self.text)
    }
}

/// Git ignores spaces at the end of a line, except after a `\`.
fn without_trailing_spaces(line: &str) -> &str {
    let text = line.trim_end_matches(' ');
    let backslashes = text.bytes().rev().take_while(|b| *b == b'\\').count();
    let is_escaped = backslashes % 2 == 1 && text.len() < line.len();
    &line[..text.len() + usize::from(is_escaped)]
}

/// A pattern that matches only this folder.
fn literal(folder: &str) -> String {
    let mut pattern = String::with_capacity(folder.len());
    for c in folder.chars() {
        match c {
            '*' | '?' | '[' | '\\' => pattern.extend(['\\', c]),
            // No pattern can hold one, but `?` stands for any character.
            '\n' | '\r' => pattern.push('?'),
            _ => pattern.push(c),
        }
    }
    pattern
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_single_name_at_every_depth_stays_out_of_ignored_folders() {
        let selected = |folder: &str| Reach::Selected(folder.parse().unwrap());
        for (written, expected) in [
            ("dist", Reach::None),
            ("dist/", Reach::None),
            ("**/dist/", Reach::None),
            ("apps/**/dist/", Reach::None),
            ("**/*/dist", Reach::None),
            ("**", Reach::None),
            ("**/*", Reach::None),
            ("**/dist/**", selected("**/dist/")),
            ("apps/**/dist/*", selected("apps/**/dist/")),
            ("!dist", Reach::All),
            ("/dist", Reach::All),
            ("/*", Reach::All),
            ("target/debug/", Reach::All),
            ("node_modules/**", Reach::All),
            ("apps/*/dist/", Reach::All),
            ("**/node_modules/.cache/", Reach::All),
        ] {
            let pattern: Pattern = written.parse().unwrap();
            assert_eq!(pattern.reach(), expected, "{written}");
        }
    }

    #[test]
    fn a_pattern_means_the_same_from_the_root() {
        for (folder, written, from_root) in [
            (".", "dist/", "dist/"),
            (".", "!/dist", "!/dist"),
            ("apps/web", "dist", "/apps/web/**/dist"),
            ("apps/web", "dist/", "/apps/web/**/dist/"),
            ("apps/web", "/dist", "/apps/web/dist"),
            ("apps/web", "lib/dist", "/apps/web/lib/dist"),
            ("apps/web", "**/dist/", "/apps/web/**/dist/"),
            ("apps/web", "!dist", "!/apps/web/**/dist"),
            ("apps/web", "!/dist/", "!/apps/web/dist/"),
            // The `/` is at the end only once git has dropped the spaces.
            ("apps/web", "dist/  ", "/apps/web/**/dist/"),
            ("apps/web", "dist\\  ", "/apps/web/**/dist\\ "),
            ("apps/[a]*?\\", "dist", "/apps/\\[a]\\*\\?\\\\/**/dist"),
            ("a\nb", "dist", "/a?b/**/dist"),
        ] {
            let pattern: Pattern = written.parse().unwrap();
            assert_eq!(pattern.from_root(folder), from_root, "{written}");
        }
    }
}
