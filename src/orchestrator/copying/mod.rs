//! Copies files and folders from the main checkout into a worktree.
//!
//! What to copy is decided elsewhere. Something that the worktree has is never changed, and
//! a copy is in its place only once it is complete.

mod tree;
mod workshop;

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use tokio::task::{JoinError, spawn_blocking};
use wtctl_model::WORKTREE_FOLDER;
use wtctl_platform::{
    CopiedFile, copy_file, copy_link, copy_modified, create_folder_like, make_folder_writable,
    remove_all,
};

use tree::{Tree, belongs_elsewhere};
pub(crate) use workshop::Workshop;

/// An item that was dealt with. Its path starts at the root of the worktree.
#[derive(Debug)]
pub(crate) struct Finished {
    pub(crate) item: PathBuf,
    pub(crate) result: Result<Copied, NotCopied>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Copied {
    /// The worktree has it already.
    Kept,
    /// It shares its data with the original.
    Cloned,
    /// At least a part of it does not.
    InFull,
}

/// Why something was not copied, and which file or folder is the reason.
#[derive(Debug, thiserror::Error)]
#[error("{}: {source}", path.display())]
pub(crate) struct NotCopied {
    path: PathBuf,
    source: io::Error,
}

impl NotCopied {
    fn at(path: &Path) -> impl Fn(io::Error) -> Self {
        move |source| Self {
            path: path.to_owned(),
            source,
        }
    }
}

/// Copies the items one after the other, and goes on when one fails. Before it copies a
/// folder, it tells `on_folder`. An item that is not there or is never copied is not in the
/// result.
///
/// The items are sorted, so what is in a folder comes right after it. It is an item of its own
/// only if the worktree has the folder already, and is not in the result otherwise.
pub(crate) async fn copy(
    workshop: Workshop,
    main_checkout: PathBuf,
    items: Vec<PathBuf>,
    on_folder: impl Fn(&Path) + Send + 'static,
) -> Result<Vec<Finished>, JoinError> {
    let copying = spawn_blocking(move || {
        let mut finished: Vec<Finished> = Vec::new();
        for (number, item) in items.into_iter().enumerate() {
            // After a folder that could not be copied, this would make one that is not complete,
            // and the next run would keep it.
            if let Some(last) = finished.last()
                && !matches!(last.result, Ok(Copied::Kept))
                && item.starts_with(&last.item)
            {
                continue;
            }
            let draft = workshop.place(&number.to_string());
            let result = copy_item(
                &main_checkout,
                &draft,
                &workshop.worktree,
                &item,
                &on_folder,
            );
            if result.is_err() {
                // The next item may need the space.
                let _ = remove_all(&draft);
            }
            if let Some(result) = result.transpose() {
                finished.push(Finished { item, result });
            }
        }
        finished
    });
    copying.await
}

fn copy_item(
    main_checkout: &Path,
    draft: &Path,
    worktree: &Path,
    item: &Path,
    on_folder: impl Fn(&Path),
) -> Result<Option<Copied>, NotCopied> {
    if item.starts_with(WORKTREE_FOLDER) {
        return Ok(None);
    }
    let from = &main_checkout.join(item);
    let failed = NotCopied::at(from);
    let Some(original) = unless_gone(from.symlink_metadata()).map_err(&failed)? else {
        return Ok(None);
    };
    if original.is_dir() && belongs_elsewhere(from, from) {
        return Ok(None);
    }
    // Git looks into another worktree when the repository of that one is gone.
    let mut way = item.ancestors().skip(1).filter(|f| *f != Path::new(""));
    if way.any(|folder| belongs_elsewhere(&main_checkout.join(folder), from)) {
        return Ok(None);
    }
    check_way(worktree, item)?;
    let to = worktree.join(item);
    if unless_gone(to.symlink_metadata())
        .map_err(NotCopied::at(&to))?
        .is_some()
    {
        return Ok(Some(Copied::Kept));
    }

    let content = if original.is_dir() {
        on_folder(item);
        let Some(tree) = Tree::create(from, draft)? else {
            return Ok(None);
        };
        let content = tree.copy_files()?;
        tree.finish()?;
        content
    } else {
        let content = copy_file_or_link(from, draft).map_err(&failed)?;
        let is_there = unless_gone(draft.symlink_metadata()).map_err(&failed)?;
        if is_there.is_none() {
            return Ok(None);
        }
        content
    };
    create_way(main_checkout, worktree, item)?;
    put(draft, &to).map_err(NotCopied::at(&to))?;
    Ok(Some(match content {
        Some(CopiedFile::Cloned) => Copied::Cloned,
        Some(CopiedFile::InFull) | None => Copied::InFull,
    }))
}

/// Refuses an item when the way to it leads out of the worktree, or cannot be a way.
fn check_way(worktree: &Path, item: &Path) -> Result<(), NotCopied> {
    let mut way = worktree.to_owned();
    for part in item.parent().into_iter().flat_map(Path::components) {
        way.push(part);
        let failed = NotCopied::at(&way);
        match unless_gone(way.symlink_metadata()).map_err(&failed)? {
            None => break,
            Some(found) if found.is_dir() => {}
            Some(found) if found.is_symlink() => {
                return Err(failed(io::Error::other("it is a symbolic link")));
            }
            Some(_) => return Err(failed(io::Error::other("it is not a folder"))),
        }
    }
    Ok(())
}

/// Creates the folders that are missing on the way to an item, as open to other users as those
/// of the main checkout.
fn create_way(main_checkout: &Path, worktree: &Path, item: &Path) -> Result<(), NotCopied> {
    let mut original = main_checkout.to_owned();
    let mut way = worktree.to_owned();
    for part in item.parent().into_iter().flat_map(Path::components) {
        original.push(part);
        way.push(part);
        if !is_there(&way) {
            let metadata = original.metadata().map_err(NotCopied::at(&original))?;
            create_folder_like(&metadata, &way).map_err(NotCopied::at(&way))?;
        }
    }
    Ok(())
}

/// Puts a complete copy in its place.
fn put(draft: &Path, to: &Path) -> io::Result<()> {
    let copy = draft.symlink_metadata()?;
    match fs::rename(draft, to) {
        // A folder has to be writable to be moved into another one.
        Err(error) if error.kind() == io::ErrorKind::PermissionDenied && copy.is_dir() => {
            make_folder_writable(draft)?;
            fs::rename(draft, to)?;
            fs::set_permissions(to, copy.permissions())
        }
        renamed => renamed,
    }
}

/// Copies a file with its time and permissions, or a link. Nothing is copied when it is gone
/// by now or is something else. It returns how the content was copied, if there is any.
fn copy_file_or_link(from: &Path, to: &Path) -> io::Result<Option<CopiedFile>> {
    let copy = || -> io::Result<_> {
        let original = from.symlink_metadata()?;
        if original.is_symlink() {
            copy_link(from, to)?;
        } else if original.is_file() {
            let copied = copy_file(from, to)?;
            copy_modified(&original, to)?;
            return Ok((original.len() > 0).then_some(copied));
        }
        Ok(None)
    };
    match copy() {
        Err(error) if error.kind() == io::ErrorKind::NotFound && !is_there(from) => {
            remove_all(to)?;
            Ok(None)
        }
        copied => copied,
    }
}

fn is_there(path: &Path) -> bool {
    path.symlink_metadata().is_ok()
}

/// A build can run in the main checkout, and delete something while it is copied.
fn unless_gone<T>(result: io::Result<T>) -> io::Result<Option<T>> {
    match result {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        result => result.map(Some),
    }
}

#[cfg(test)]
mod tests {
    use std::fs::Permissions;
    use std::os::unix::fs::{PermissionsExt, symlink};
    use std::os::unix::net::UnixListener;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, SystemTime};

    use tempfile::TempDir;

    use super::*;

    /// A main checkout and an attached worktree.
    struct Checkouts {
        _dir: TempDir,
        main: PathBuf,
        worktree: PathBuf,
    }

    impl Checkouts {
        fn new() -> Self {
            let dir = tempfile::tempdir().unwrap();
            let [main, worktree] = ["main", "worktree"].map(|name| dir.path().join(name));
            fs::create_dir(&main).unwrap();
            fs::create_dir_all(worktree.join(WORKTREE_FOLDER)).unwrap();
            Self {
                _dir: dir,
                main,
                worktree,
            }
        }

        /// Copies the items, and returns each result with the folders that were named before
        /// they were copied.
        async fn copy(
            &self,
            items: &[&str],
        ) -> (Vec<(String, Result<Copied, String>)>, Vec<PathBuf>) {
            let workshop = Workshop::open(&self.worktree).unwrap();
            let named = Arc::new(Mutex::new(Vec::new()));
            let name = {
                let named = Arc::clone(&named);
                move |folder: &Path| named.lock().unwrap().push(folder.to_owned())
            };
            let items = items.iter().map(PathBuf::from).collect();
            let finished = copy(workshop, self.main.clone(), items, name)
                .await
                .unwrap();
            // Whatever has happened, nothing is left there.
            assert!(!is_there(
                &self.worktree.join(WORKTREE_FOLDER).join("copies")
            ));
            let finished = finished.into_iter().map(|Finished { item, result }| {
                let item = item.to_str().unwrap().to_owned();
                (item, result.map_err(|error| error.to_string()))
            });
            let named = named.lock().unwrap().clone();
            (finished.collect(), named)
        }
    }

    fn write(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn set_mode(path: &Path, mode: u32) {
        fs::set_permissions(path, Permissions::from_mode(mode)).unwrap();
    }

    /// What a build tool compares.
    fn time_and_mode(path: &Path) -> (SystemTime, u32) {
        let metadata = path.metadata().unwrap();
        let mode = metadata.permissions().mode() & 0o777;
        (metadata.modified().unwrap(), mode)
    }

    fn is_new(result: &Result<Copied, String>) -> bool {
        // Which one it is depends on the file system.
        matches!(result, Ok(Copied::Cloned | Copied::InFull))
    }

    #[tokio::test]
    async fn a_folder_is_copied_as_it_is() {
        let checkouts = Checkouts::new();
        let [from, to] = [&checkouts.main, &checkouts.worktree].map(|root| root.join("cache"));
        write(&from.join("bin/tool"), "tool");
        write(&from.join("closed/inner/file"), "file");
        fs::create_dir(from.join("empty")).unwrap();
        symlink("../closed/inner/file", from.join("bin/link")).unwrap();
        symlink("/nowhere", from.join("bin/broken")).unwrap();
        let _socket = UnixListener::bind(from.join("bin/socket")).unwrap();
        // The first is another worktree, and the second a repository of its own.
        write(&from.join("worktree/.git"), "gitdir: elsewhere");
        write(&from.join("worktree/file"), "");
        write(&from.join("clone/.git/HEAD"), "ref: refs/heads/main");
        // The clone has the repository of its submodule.
        write(&from.join("clone/.git/modules/lib/HEAD"), "");
        write(
            &from.join("clone/lib/.git"),
            "gitdir: ../.git/modules/lib\n",
        );
        write(&from.join("clone/lib/file"), "");

        let old = SystemTime::now() - Duration::from_secs(1_000_000);
        let same = [
            "bin/tool",
            "closed/inner/file",
            "closed/inner",
            "closed",
            "empty",
            "bin",
            "",
        ];
        for (path, mode) in same
            .iter()
            .zip([0o755, 0o400, 0o755, 0o555, 0o700, 0o750, 0o555])
        {
            let path = from.join(path);
            fs::File::open(&path).unwrap().set_modified(old).unwrap();
            set_mode(&path, mode);
        }

        let (finished, named) = checkouts.copy(&["cache"]).await;
        assert!(is_new(&finished[0].1), "{finished:?}");
        assert_eq!(named, [Path::new("cache")]);
        for path in same {
            let [from, to] = [&from, &to].map(|root| time_and_mode(&root.join(path)));
            assert_eq!(from, to, "{path}");
        }
        assert_eq!(fs::read_to_string(to.join("bin/tool")).unwrap(), "tool");
        for (link, target) in [
            ("bin/link", "../closed/inner/file"),
            ("bin/broken", "/nowhere"),
        ] {
            assert_eq!(fs::read_link(to.join(link)).unwrap(), Path::new(target));
        }
        assert!(!is_there(&to.join("bin/socket")));
        assert!(!is_there(&to.join("worktree")));
        assert!(is_there(&to.join("clone/.git/HEAD")));
        assert!(is_there(&to.join("clone/lib/file")));

        // Otherwise, the temporary folder could not be deleted.
        for root in [&from, &to] {
            set_mode(root, 0o755);
            set_mode(&root.join("closed"), 0o755);
        }
    }

    #[tokio::test]
    async fn every_one_of_many_files_is_copied() {
        let checkouts = Checkouts::new();
        let files: Vec<_> = (0..500)
            .map(|n| format!("target/{}/{}/{n}", n % 7, n % 11))
            .collect();
        for file in &files {
            write(&checkouts.main.join(file), file);
        }
        let (finished, _) = checkouts.copy(&["target"]).await;
        assert!(is_new(&finished[0].1), "{finished:?}");
        for file in &files {
            let copy = fs::read_to_string(checkouts.worktree.join(file)).unwrap();
            assert_eq!(copy, *file);
        }
    }

    #[tokio::test]
    async fn what_the_worktree_has_is_kept() {
        let checkouts = Checkouts::new();
        let Checkouts { main, worktree, .. } = &checkouts;
        for file in [".env", "cache/a", "cache/b"] {
            write(&main.join(file), "main");
        }
        write(&worktree.join(".env"), "mine");
        write(&worktree.join("cache/a"), "mine");

        let (finished, named) = checkouts.copy(&[".env", "cache"]).await;
        let kept = |item: &str| (item.to_owned(), Ok(Copied::Kept));
        assert_eq!(finished, [kept(".env"), kept("cache")]);
        assert_eq!(named, Vec::<PathBuf>::new());
        assert_eq!(fs::read_to_string(worktree.join(".env")).unwrap(), "mine");
        assert_eq!(fs::read_dir(worktree.join("cache")).unwrap().count(), 1);
    }

    #[tokio::test]
    async fn some_things_are_never_copied() {
        let checkouts = Checkouts::new();
        let main = &checkouts.main;
        write(&main.join(WORKTREE_FOLDER).join("environment.json"), "{}");
        write(&main.join("other/.git"), "gitdir: elsewhere");
        write(&main.join("other/config/.env"), "");
        // The last one was deleted after it was found.
        let items = [
            ".wtctl",
            ".wtctl/environment.json",
            "other",
            "other/config/.env",
            "gone",
        ];
        let (finished, named) = checkouts.copy(&items).await;
        assert_eq!(finished, []);
        assert_eq!(named, Vec::<PathBuf>::new());
        assert!(!is_there(&checkouts.worktree.join("other")));
    }

    #[tokio::test]
    async fn nothing_is_written_through_a_link() {
        let checkouts = Checkouts::new();
        let Checkouts { main, worktree, .. } = &checkouts;
        let outside = tempfile::tempdir().unwrap();
        for file in ["config/secret", "file/secret", "new/deep/secret"] {
            write(&main.join(file), "secret");
        }
        symlink(outside.path(), worktree.join("config")).unwrap();
        write(&worktree.join("file"), "");

        let items = ["config/secret", "file/secret", "new/deep/secret"];
        let (finished, _) = checkouts.copy(&items).await;
        let reason = |number: usize| finished[number].1.as_ref().unwrap_err();
        assert!(
            reason(0).ends_with("config: it is a symbolic link"),
            "{finished:?}"
        );
        assert!(
            reason(1).ends_with("file: it is not a folder"),
            "{finished:?}"
        );
        assert!(is_new(&finished[2].1), "{finished:?}");
        assert_eq!(fs::read_dir(outside.path()).unwrap().count(), 0);
    }

    #[tokio::test]
    async fn a_new_folder_on_the_way_is_as_private_as_the_original() {
        let checkouts = Checkouts::new();
        let Checkouts { main, worktree, .. } = &checkouts;
        write(&main.join("private/closed/key"), "secret");
        write(&main.join("private/closed/other"), "secret");
        set_mode(&main.join("private/closed"), 0o500);
        set_mode(&main.join("private"), 0o700);

        let items = ["private/closed/key", "private/closed/other"];
        let (finished, _) = checkouts.copy(&items).await;
        assert!(finished.iter().all(|(_, r)| is_new(r)), "{finished:?}");
        for folder in ["private", "private/closed"] {
            assert_eq!(time_and_mode(&worktree.join(folder)).1, 0o700, "{folder}");
        }
        set_mode(&main.join("private/closed"), 0o700);
    }

    #[tokio::test]
    async fn a_file_that_cannot_be_read_ends_only_its_own_item() {
        let checkouts = Checkouts::new();
        let Checkouts { main, worktree, .. } = &checkouts;
        for file in ["cache/a", "cache/closed", "later"] {
            write(&main.join(file), "text");
        }
        set_mode(&main.join("cache/closed"), 0o000);

        let (finished, _) = checkouts.copy(&["cache", "cache/a", "later"]).await;
        let reason = finished[0].1.as_ref().unwrap_err();
        assert!(
            reason.contains("cache/closed: Permission denied"),
            "{reason}"
        );
        assert!(!is_there(&worktree.join("cache")));
        assert!(is_new(&finished[1].1), "{finished:?}");
    }

    #[test]
    fn a_file_that_is_deleted_meanwhile_is_left_out() {
        let checkouts = Checkouts::new();
        let from = checkouts.main.join("cache");
        write(&from.join("stays"), "text");
        write(&from.join("goes"), "text");

        let to = checkouts.worktree.join("cache");
        let tree = Tree::create(&from, &to).unwrap().unwrap();
        fs::remove_file(from.join("goes")).unwrap();
        assert!(tree.copy_files().unwrap().is_some());
        tree.finish().unwrap();
        assert!(is_there(&to.join("stays")));
        assert!(!is_there(&to.join("goes")));
    }

    #[test]
    fn what_an_earlier_run_has_left_is_removed() {
        let checkouts = Checkouts::new();
        let left = checkouts.worktree.join(WORKTREE_FOLDER).join("copies/0");
        write(&left.join("closed/file"), "");
        set_mode(&left.join("closed"), 0o555);
        set_mode(&left, 0o000);

        let workshop = Workshop::open(&checkouts.worktree).unwrap();
        assert!(!is_there(&workshop.place("0")));
    }
}
