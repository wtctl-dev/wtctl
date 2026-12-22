use std::collections::{BTreeMap, HashMap};

use serde::de::MapAccess;
use serde_saphyr::Spanned;

use super::namespaces::{DeclaredNamespace, DeclaredSet};
use super::report::{Place, Report};
use crate::{EnvFile, Problem};

/// An env file, and where a config names it.
pub(crate) struct DeclaredEnvFile {
    pub(crate) file: EnvFile,
    place: Place,
}

/// Reads the list of the files that a namespace or a variant writes.
pub(super) fn env_files<'de, A: MapAccess<'de>>(
    values: &mut A,
    report: &mut Report,
) -> Result<Vec<DeclaredEnvFile>, A::Error> {
    report.wrong_kind = "it must be a list of files, such as `[.env]`";
    let written: Option<Vec<Spanned<Option<String>>>> = values.next_value()?;
    let mut files = Vec::new();
    for entry in written.unwrap_or_default() {
        let line = entry.referenced.line();
        match entry
            .value
            .as_deref()
            .unwrap_or_default()
            .parse::<EnvFile>()
        {
            Ok(file) => files.push(DeclaredEnvFile {
                file,
                place: report.place(line),
            }),
            Err(error) => report.broken(line, error.to_string()),
        }
    }
    Ok(files)
}

/// A problem for each file that is named a second time. One of the two would replace what the
/// other has written. Files whose names differ only in case count as one, because they are one on
/// the file system of a Mac.
pub(crate) fn named_twice(namespaces: &BTreeMap<String, DeclaredNamespace>) -> Vec<Problem> {
    let mut first = HashMap::new();
    let mut problems = Vec::new();
    let sets = namespaces
        .iter()
        .flat_map(|(name, namespace)| namespace.sets(name).map(move |set| (namespace, set)));
    for (
        namespace,
        DeclaredSet {
            name, env_files, ..
        },
    ) in sets
    {
        for DeclaredEnvFile { file, place } in env_files {
            let path = file.from_root(&namespace.path);
            let path = path.display().to_string();
            let Some((other, same)) = first.get(&path.to_lowercase()) else {
                first.insert(path.to_lowercase(), (name, path));
                continue;
            };
            let hint = if *same == path {
                String::new()
            } else {
                format!("; on macOS, `{same}` is the same file")
            };
            problems.push(place.problem(if *other == name {
                format!("`{path}` is there twice{hint}")
            } else {
                format!("`{name}` cannot write `{path}`, because `{other}` writes it already{hint}")
            }));
        }
    }
    problems
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use crate::NAME;
    use crate::testing::RefusedBy::{Both, OnlyUs};
    use crate::testing::{Case, config, read_text};

    #[test]
    fn every_broken_rule_for_an_env_file_is_a_problem() {
        for (entry, words) in [
            ("''", "empty"),
            ("", "empty"),
            ("/srv/.env", "absolute"),
            (".", "the folder of the namespace"),
            ("././", "the folder of the namespace"),
            ("../../.env", "`..`"),
            ("config/..", "`..`"),
            (".git/config", "is in `.git`"),
            (".GIT/config", "is in `.git`"),
            ("a/.wtctl/.env", "is in `.wtctl`"),
            (r#""a\nb""#, "line break"),
            (r#""a\0b""#, "NUL"),
        ] {
            let case = Case {
                text: config(&format!(
                    "  web:\n    path: apps/web\n    env_files:\n    - .env\n    - {entry}\n"
                )),
                line: Some(8),
                key: "namespaces.web.env_files",
                words,
                refused_by: Both,
            };
            case.check();
        }

        let single = Case {
            text: config("  web:\n    path: apps/web\n    env_files: .env\n"),
            line: Some(6),
            key: "namespaces.web.env_files",
            words: "a list",
            refused_by: Both,
        };
        single.check();
    }

    #[test]
    fn a_file_belongs_to_one_namespace() {
        let two = "  root: {path: ., env_files: [apps/web/.env]}\n  \
            web:\n    path: apps/web\n    env_files: [.env.local, ./.env]\n";
        let case = Case {
            text: config(two),
            line: Some(7),
            key: "namespaces.web.env_files",
            words: "`web` cannot write `apps/web/.env`, because `root` writes it already",
            refused_by: OnlyUs,
        };
        case.check();

        let case = Case {
            text: config("  root:\n    path: .\n    env_files: [.env, ./.env]\n"),
            line: Some(6),
            key: "namespaces.root.env_files",
            words: "`.env` is there twice",
            refused_by: OnlyUs,
        };
        case.check();

        let case = Case {
            text: config("  root:\n    path: .\n    env_files: [.env, .ENV]\n"),
            line: Some(6),
            key: "namespaces.root.env_files",
            words: "`.ENV` is there twice; on macOS, `.env` is the same file",
            refused_by: OnlyUs,
        };
        case.check();

        let root = "project: w8n3r6ty\ninclude: [web]\nnamespace: root\nenv_files: [web/.env]\n";
        let case = Case {
            text: "namespace: web\nenv_files: [.env]".to_owned(),
            line: Some(2),
            key: "env_files",
            words: "`root` writes it already",
            refused_by: OnlyUs,
        };
        case.check_in("web/wtctl.yaml", &[(NAME, root)]);
    }

    #[test]
    fn a_path_starts_at_the_folder_of_the_namespace() {
        let config = read_text(&config(
            "  root: {path: ., env_files: [.env, config//./app.env, 1.10]}\n  \
             web: {path: apps/web, env_files: [./.env.local]}\n  api: {path: api, env_files: }\n",
        ));
        let paths = |name: &str| {
            let namespace = &config.namespaces[name];
            let files = namespace.env_files.iter();
            let paths = files.map(|file| file.from_root(&namespace.path));
            paths.collect::<Vec<_>>()
        };
        let root = [".env", "config/app.env", "1.10"].map(Path::new);
        assert_eq!(paths("root"), root);
        assert_eq!(paths("web"), [Path::new("apps/web/.env.local")]);
        assert_eq!(paths("api"), [] as [&Path; 0]);
    }
}
