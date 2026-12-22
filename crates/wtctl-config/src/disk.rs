//! Reading and checking a config in a worktree on disk.

use std::fs;
use std::path::Path;

use crate::file::{find, find_all};
use crate::{Config, Kinds, Parts, Problem, ReadError, Source};

/// Reads the config from the files of the worktree with this root. `file` takes
/// the place of the root config.
pub fn read(root: &Path, file: Option<&Path>, kinds: &impl Kinds) -> Result<Config, ReadError> {
    parts(root, file)?.finish(kinds)
}

/// Reads the config like `read`, and also refuses settings it does not know,
/// configs that could not be read from the base branch, and folders that are not
/// called by their real name. `is_repository` says whether a folder is the root
/// of a repository.
pub fn validate(
    root: &Path,
    file: Option<&Path>,
    is_repository: impl Fn(&Path) -> bool,
    kinds: &impl Kinds,
) -> Result<Config, ReadError> {
    let mut parts = parts(root, file)?;
    let project = &mut parts.project;
    for folder in &project.folders {
        if let Some(message) = wrong_folder(root, &folder.path) {
            project.problems.push(folder.place.problem(message));
        }
    }
    for folder in &project.include {
        // Without a config in it, the folder is a problem already.
        if find(&root.join(&folder.path)).is_some()
            && let Some(message) = wrong_folder(root, &folder.path)
                .or_else(|| other_repository(root, &folder.path, &is_repository))
        {
            project.problems.push(folder.place.problem(message));
        }
    }
    let folders = project.include.iter().map(|f| f.path.as_str());
    // A file that takes the place of the root config is never read from there.
    for folder in folders.chain(file.is_none().then_some("")) {
        if let Some(file) = find(&root.join(folder))
            && file.is_symlink()
        {
            project.problems.push(Problem {
                file: file.display().to_string(),
                line: None,
                key: None,
                message: "it is a symbolic link, and could not be read from the base branch; put \
                          the file itself here"
                    .to_owned(),
                missing_variable: None,
            });
        }
    }
    project.problems.append(&mut project.unknown);
    parts.finish(kinds)
}

/// The base branch that the root config of a worktree names, if it names one.
/// Other problems of that config do not matter. It is an error when they leave
/// open what the name is, because any guess could be another branch.
pub fn base_branch(root: &Path, kinds: &impl Kinds) -> Result<Option<String>, ReadError> {
    match Parts::new(on_disk(root)) {
        Some(parts) if !parts.project.is_base_branch_known => {
            parts.finish(kinds).map(|config| config.base_branch)
        }
        Some(parts) => Ok(parts.project.base_branch),
        None => Ok(None),
    }
}

fn parts(root: &Path, file: Option<&Path>) -> Result<Parts, ReadError> {
    let found = match file {
        Some(file) if !file.exists() => Vec::new(),
        Some(file) => vec![source(file)],
        None => on_disk(root),
    };
    let Some(mut parts) = Parts::new(found) else {
        return Err(ReadError::NotFound(file.unwrap_or(root).to_owned()));
    };
    parts.include(|folder| {
        let found = on_disk(&root.join(folder));
        if found.is_empty()
            && let Some(message) = wrong_folder(root, folder)
        {
            return Err(message);
        }
        Ok(found)
    });
    Ok(parts)
}

fn on_disk(folder: &Path) -> Vec<Source> {
    find_all(folder).map(|file| source(&file)).collect()
}

fn source(file: &Path) -> Source {
    Source {
        file: file.display().to_string(),
        text: fs::read_to_string(file).map_err(|e| format!("cannot read it: {e}")),
    }
}

/// Says what is wrong when `path` is not the real name of a folder below `root`.
/// A folder is also found through a symbolic link, or in another case where the
/// file system ignores that. But folders are compared by their names, and under a
/// second one, nobody would notice that two namespaces have the same folder, or
/// that it is the root.
fn wrong_folder(root: &Path, path: &str) -> Option<String> {
    let mut folder = root.to_owned();
    let mut names = Vec::new();
    for part in path.split('/').filter(|part| *part != ".") {
        let name = name_on_disk(&folder, part).unwrap_or_else(|| part.to_owned());
        folder.push(&name);
        names.push(name);
    }
    if !folder.is_dir() {
        return Some(format!("there is no folder `{path}`"));
    }
    let name = names.join("/");
    if let (Ok(root), Ok(real)) = (root.canonicalize(), folder.canonicalize())
        && real != root.join(&name)
    {
        return Some(match real.strip_prefix(&root) {
            Ok(real) if real.as_os_str().is_empty() => {
                format!("`{path}` is a symbolic link to the root; write `.`")
            }
            Ok(real) => {
                let real = real.display();
                format!("`{path}` leads through a symbolic link; write `{real}`")
            }
            Err(_) => format!("`{path}` leads out of the worktree, through a symbolic link"),
        });
    }
    (path != "." && name != path)
        .then(|| format!("there is no folder `{path}`, but there is `{name}`"))
}

/// Says so when the folder belongs to another repository than `root`. A command
/// that is run in it would take its config for a root config.
fn other_repository(
    root: &Path,
    path: &str,
    is_repository: impl Fn(&Path) -> bool,
) -> Option<String> {
    let repository = Path::new(path)
        .ancestors()
        .find(|f| !f.as_os_str().is_empty() && is_repository(&root.join(f)))?;
    Some(format!(
        "`{}` is a repository of its own, in which this project is not found; a project with an \
         app in it has to use `namespaces` in place of `include`",
        repository.display()
    ))
}

/// The name of an entry of `folder` that is `name`, or differs from it only in
/// case.
fn name_on_disk(folder: &Path, name: &str) -> Option<String> {
    let entries = fs::read_dir(folder).ok()?;
    let names: Vec<_> = entries
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .collect();
    let same = names.iter().find(|n| *n == name);
    let lower = name.to_lowercase();
    same.or_else(|| names.iter().find(|n| n.to_lowercase() == lower))
        .cloned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::NAME;
    use crate::testing::Fake;
    use crate::testing::worktree;

    #[test]
    fn the_base_branch_is_never_guessed() {
        let known = [
            ("project: 1", None),
            ("", None),
            ("base_branch: a\nproject: [b]", Some("a")),
            ("base_branch: a\nnamespaces: {app", Some("a")),
        ];
        for (text, name) in known {
            let files = worktree(&[(NAME, text)]);
            assert_eq!(
                base_branch(files.path(), &Fake).unwrap().as_deref(),
                name,
                "{text}"
            );
        }
        for text in [
            "- a",
            "project: [a]\nbase_branch: a",
            "namespaces: {app\nbase_branch: a",
            "base_branch: \"a",
            "base_branch:",
            "base_branch: a\nbase_branch: b",
            "base_branch: a\nbase_branch: b\nnamespaces: {app",
        ] {
            assert!(
                base_branch(worktree(&[(NAME, text)]).path(), &Fake).is_err(),
                "{text}"
            );
        }
        let two = worktree(&[(NAME, "base_branch: a"), ("wtctl.yml", "base_branch: a")]);
        assert!(base_branch(two.path(), &Fake).is_err());
    }

    #[test]
    fn a_folder_has_to_be_there_in_the_same_case() {
        let root = tempfile::tempdir().unwrap();
        fs::create_dir_all(root.path().join("Apps/web")).unwrap();
        fs::write(root.path().join("file"), "").unwrap();

        for (path, message) in [
            (".", None),
            ("Apps/web", None),
            (
                "apps/WEB",
                Some("there is no folder `apps/WEB`, but there is `Apps/web`"),
            ),
            ("Apps/api", Some("there is no folder `Apps/api`")),
            ("file", Some("there is no folder `file`")),
        ] {
            assert_eq!(wrong_folder(root.path(), path).as_deref(), message);
        }
    }
}
