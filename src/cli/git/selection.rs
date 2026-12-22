//! Finding the files that git ignores and that patterns select.

use std::collections::BTreeSet;
use std::ffi::OsString;
use std::ops::Bound;
use std::path::{Path, PathBuf};

use super::{Error, failure, git_in};

/// Patterns, and where they are looked for. Each list is a file with one pattern on each line,
/// which starts at the root of the checkout.
pub(in crate::cli) struct Selection<'a> {
    pub(in crate::cli) checkout: &'a Path,
    /// The patterns select nothing outside this folder of the checkout.
    pub(in crate::cli) folder: &'a str,
    pub(in crate::cli) patterns: &'a Path,
    /// Those that also count inside every folder that git ignores as a whole.
    pub(in crate::cli) patterns_inside: Option<&'a Path>,
    /// They select the folders inside which all patterns count, if git ignores them as a whole.
    pub(in crate::cli) folders: Option<&'a Path>,
}

/// What git lists: the path of a file, or of a folder with a `/` at its end.
type Entry = Vec<u8>;

impl Selection<'_> {
    /// The paths that the patterns select, as far as git ignores them. They start at the root
    /// of the checkout. A folder stands for everything in it.
    pub(in crate::cli) async fn paths(&self) -> Result<Vec<PathBuf>, Error> {
        let ignored = self.ignored().await?;
        let selected = self.selected(self.patterns).await?;
        let mut found: BTreeSet<_> = selected
            .iter()
            .flat_map(|entry| all_in(&ignored, entry))
            .cloned()
            .collect();
        if let Some(patterns) = self.patterns_inside {
            let inside = self.selected(patterns).await?.into_iter();
            found.extend(inside.filter(|entry| is_inside_one(&ignored, entry)));
        }
        if let Some(folders) = self.folders {
            let folders = self.selected(folders).await?.into_iter();
            let folders = folders.filter(|folder| ignored.contains(folder)).collect();
            let inside = selected.into_iter();
            found.extend(inside.filter(|entry| is_inside_one(&folders, entry)));
        }

        let paths = found.iter().map(|entry| {
            wtctl_platform::path_from_bytes(entry.strip_suffix(b"/").unwrap_or(entry))
        });
        Ok(paths.collect())
    }

    /// What git ignores. None of the entries is inside another one.
    async fn ignored(&self) -> Result<BTreeSet<Entry>, Error> {
        let rules = "--exclude-standard";
        let mut listed = self.excluded(rules.into()).await?;
        let others = self.untracked(&[rules.into()]).await?;

        // A cache often holds a `.gitignore` with `*`. Git ignores such a folder as a whole,
        // and still lists what is in it.
        let names: BTreeSet<_> = listed.iter().cloned().collect();
        let ignores_itself = |folder: &&Entry| {
            folder.ends_with(b"/")
                && names.contains(&[folder, &b".gitignore"[..]].concat())
                && !others.iter().any(|other| is_in(other, folder))
        };
        let whole = names.iter().filter(ignores_itself).cloned().collect();
        listed.retain(|entry| !is_inside_one(&whole, entry));
        Ok(without_ways(listed).into_iter().collect())
    }

    /// What the patterns select, whether or not git ignores it.
    async fn selected(&self, patterns: &Path) -> Result<Vec<Entry>, Error> {
        let mut rules = OsString::from("--exclude-from=");
        rules.push(patterns);
        Ok(without_ways(self.excluded(rules).await?))
    }

    /// The untracked files that `rules` exclude. A folder is listed in place of its files when
    /// it is excluded as a whole.
    async fn excluded(&self, rules: OsString) -> Result<Vec<Entry>, Error> {
        let options = ["--ignored".into(), "--directory".into(), rules];
        self.untracked(&options).await
    }

    /// The files that git does not track, as far as the options do not say otherwise.
    async fn untracked(&self, options: &[OsString]) -> Result<Vec<Entry>, Error> {
        let command = ["--literal-pathspecs", "ls-files", "-z", "--others"];
        let mut args: Vec<_> = command.iter().map(OsString::from).collect();
        args.extend_from_slice(options);
        args.extend(["--".into(), self.folder.into()]);
        let output = git_in(self.checkout, &args).await?;
        if output.status.success() {
            Ok(entries(&output.stdout))
        } else {
            Err(failure(&output))
        }
    }
}

fn entries(output: &[u8]) -> Vec<Entry> {
    let entries = output.split(|byte| *byte == 0);
    let entries = entries.filter(|entry| !entry.is_empty());
    entries.map(<[u8]>::to_vec).collect()
}

/// Leaves out the folders that git lists only because something in them is excluded.
fn without_ways(mut listed: Vec<Entry>) -> Vec<Entry> {
    // What is in a folder comes right before the folder.
    listed.sort_unstable_by(|a, b| b.cmp(a));
    listed.dedup_by(|entry, before| is_in(before, entry));
    listed
}

/// The entry itself, and those in it if it is a folder.
fn all_in<'a>(entries: &'a BTreeSet<Entry>, entry: &'a Entry) -> impl Iterator<Item = &'a Entry> {
    let from_here = (Bound::Included(entry), Bound::Unbounded);
    let after = entries.range::<Entry, _>(from_here);
    after.take_while(move |other| *other == entry || is_in(other, entry))
}

fn is_in(entry: &Entry, folder: &Entry) -> bool {
    folder.ends_with(b"/") && entry.starts_with(folder)
}

/// Whether one of the entries is a folder that `entry` is in.
fn is_inside_one(entries: &BTreeSet<Entry>, entry: &Entry) -> bool {
    (1..entry.len()).any(|end| entry[end - 1] == b'/' && entries.contains(&entry[..end]))
}
