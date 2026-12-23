use std::collections::BTreeMap;

use serde::de::MapAccess;
use serde_saphyr::Spanned;
use wtctl_model::Id;

use super::copy::copy;
use super::env_files::{DeclaredEnvFile, env_files};
use super::folder::{Folder, folder};
use super::namespaces::{DeclaredNamespace, Namespaces, namespace_name};
use super::report::Report;
use super::resources::{DeclaredResource, Resources};
use super::section::{Section, section, text, unknown};
use super::variables::{DeclaredVariable, Variables};
use super::variants::{DeclaredVariant, Variants};
use super::worktree_folder::WorktreeFolder;
use crate::Pattern;

/// The root config. The settings that only one of its two forms has come with
/// their lines, because which form it is may show only at the end.
#[derive(Default)]
pub(super) struct Root {
    has_project: bool,
    pub(super) id: Option<Id>,
    pub(super) worktree_folder: Option<WorktreeFolder>,
    namespaces_at: Option<u64>,
    pub(super) namespaces: BTreeMap<String, DeclaredNamespace>,
    pub(super) include: Option<(u64, Include)>,
    pub(super) namespace: Option<(u64, Option<String>)>,
    pub(super) variables: Option<(u64, BTreeMap<String, DeclaredVariable>)>,
    pub(super) env_files: Option<(u64, Vec<DeclaredEnvFile>)>,
    pub(super) variants: Option<(u64, BTreeMap<String, DeclaredVariant>)>,
    pub(super) resources: Option<(u64, BTreeMap<String, DeclaredResource>)>,
    pub(super) copy: Option<(u64, Vec<Pattern>)>,
}

#[derive(Default)]
pub(super) struct Include {
    is_empty: bool,
    pub(super) folders: Vec<Folder>,
}

impl Root {
    /// Checks the rules that concern several settings.
    pub(super) fn check(&self, report: &mut Report) {
        if !self.has_project {
            report.missing("it has no `project`, the ID of the project");
        }
        let namespace = self.namespace.as_ref().map(|(line, _)| *line);
        let variables = self.variables.as_ref().map(|(line, _)| *line);
        let env_files = self.env_files.as_ref().map(|(line, _)| *line);
        let variants = self.variants.as_ref().map(|(line, _)| *line);
        let resources = self.resources.as_ref().map(|(line, _)| *line);
        let copy = self.copy.as_ref().map(|(line, _)| *line);
        let content = [
            ("variables", variables),
            ("env_files", env_files),
            ("variants", variants),
            ("resources", resources),
            ("copy", copy),
        ];

        match (self.namespaces_at, &self.include) {
            (Some(line), Some(_)) => {
                let message = "it does not go together with `include`; move each namespace into \
                    a config in its folder, or remove `include`";
                report.broken_at("namespaces", line, message);
            }
            (Some(_), None) => {
                for (key, line) in [("namespace", namespace)].into_iter().chain(content) {
                    if let Some(line) = line {
                        let message = "it does not go together with `namespaces`; describe the \
                            app in there";
                        report.broken_at(key, line, message);
                    }
                }
                return;
            }
            // An app that has only lost its name is reported below.
            (None, _) if namespace.is_some() || content.iter().any(|(_, line)| line.is_some()) => {}
            (None, Some((line, include))) => {
                if include.is_empty {
                    let message = "it holds no folder, and the config has no `namespace` either, \
                        but a project needs at least one";
                    report.broken_at("include", *line, message);
                }
            }
            (None, None) => report.missing(
                "it has no namespace, and needs one for each app; for a single app, add \
                 `namespace: root`",
            ),
        }
        if namespace.is_none() {
            for (key, line) in content {
                if let Some(line) = line {
                    let message = "they belong to no namespace; add `namespace`, the name of the \
                        app at the root, or move them into the config of an app";
                    report.broken_at(key, line, message);
                }
            }
        }
    }
}

impl Section for Root {
    fn set<'de, A: MapAccess<'de>>(
        &mut self,
        key: &str,
        line: u64,
        values: &mut A,
        report: &mut Report,
    ) -> Result<(), A::Error> {
        match key {
            "project" => {
                if let Some(project) = text(values, report)? {
                    self.has_project = true;
                    self.id = Id::parse(&project);
                    if self.id.is_none() {
                        report.broken(
                            line,
                            format!(
                                "{project:?} is not a project ID, which is eight lower-case \
                                 letters and digits, and starts with a letter"
                            ),
                        );
                    }
                }
            }
            "base_branch" => {
                report.base_branch = text(values, report)?.filter(|name| !name.is_empty());
                if report.base_branch.is_none() {
                    report.broken(line, "it has no value, the name of a branch");
                }
            }
            "worktree_folder" => {
                let folder = text(values, report)?.unwrap_or_default();
                match folder.parse() {
                    Ok(folder) => self.worktree_folder = Some(folder),
                    Err(error) => report.broken(line, error.to_string()),
                }
            }
            "namespaces" => {
                self.namespaces_at = Some(line);
                self.namespaces = section(Namespaces::default(), values, report)?.by_name;
                if self.namespaces.is_empty() {
                    let message = "it holds no namespace, and needs one for each app, such as \
                        `root: {path: .}`";
                    report.broken(line, message);
                }
            }
            "include" => self.include = Some((line, include(values, report)?)),
            "namespace" => self.namespace = Some((line, namespace_name(line, values, report)?)),
            "variables" => {
                let variables = section(Variables::default(), values, report)?;
                self.variables = Some((line, variables.by_name));
            }
            "resources" => {
                let resources = section(Resources::default(), values, report)?;
                self.resources = Some((line, resources.by_name));
            }
            "env_files" => self.env_files = Some((line, env_files(values, report)?)),
            "variants" => {
                let variants = section(Variants::default(), values, report)?;
                self.variants = Some((line, variants.by_name));
            }
            "copy" => self.copy = Some((line, copy(values, report)?)),
            _ => unknown(line, values, report)?,
        }
        Ok(())
    }
}

fn include<'de, A: MapAccess<'de>>(
    values: &mut A,
    report: &mut Report,
) -> Result<Include, A::Error> {
    report.wrong_kind = "it must be a list of folders";
    let written: Option<Vec<Spanned<Option<String>>>> = values.next_value()?;
    let written = written.unwrap_or_default();
    let mut folders: Vec<Folder> = Vec::new();
    for entry in &written {
        let line = entry.referenced.line();
        match folder(entry.value.as_deref().unwrap_or_default()) {
            Ok(path) if path == "." => report.broken(
                line,
                "the config of the root is this one; describe an app at the root with `namespace`",
            ),
            Ok(path) => {
                if let Some(other) = folders.iter().find(|f| f.path == path) {
                    let message = format!(
                        "`{path}` is there twice, first on line {}",
                        other.place.line
                    );
                    report.broken(line, message);
                } else {
                    folders.push(report.folder(path, line));
                }
            }
            Err(reason) => report.broken(line, reason),
        }
    }
    Ok(Include {
        is_empty: written.is_empty(),
        folders,
    })
}

#[cfg(test)]
mod tests {
    use crate::testing::RefusedBy::{Both, OnlyUs};
    use crate::testing::{Case, Fake, config, worktree};
    use crate::{NAME, ReadError, base_branch, read, validate};

    /// What there is beside a root config that includes `web`.
    const OTHERS: [(&str, &str); 2] = [("web/wtctl.yml", "namespace: web"), ("docs/a", "")];

    #[test]
    fn every_broken_rule_for_a_project_is_a_problem() {
        let project = |line: &str| format!("{line}\nnamespaces: {{app: {{path: .}}}}\n");

        for case in [
            Case {
                text: project("project: \"w"),
                line: Some(1),
                key: "",
                words: "not valid YAML",
                refused_by: OnlyUs,
            },
            Case {
                text: project("- 1"),
                line: Some(2),
                key: "",
                words: "not valid YAML",
                refused_by: OnlyUs,
            },
            Case {
                text: "[]".to_owned(),
                line: Some(1),
                key: "",
                words: "must hold settings",
                refused_by: Both,
            },
            Case {
                text: project("[a]: 1"),
                line: Some(1),
                key: "",
                words: "must be a text",
                refused_by: OnlyUs,
            },
            Case {
                text: project("# nothing"),
                line: None,
                key: "",
                words: "no `project`",
                refused_by: Both,
            },
            Case {
                text: project("project:"),
                line: None,
                key: "",
                words: "no `project`",
                refused_by: Both,
            },
            Case {
                text: project("project: My App"),
                line: Some(1),
                key: "project",
                words: "My App",
                refused_by: Both,
            },
            Case {
                text: project("project: 12345678"),
                line: Some(1),
                key: "project",
                words: "not a",
                refused_by: Both,
            },
            Case {
                text: project("project: [a]"),
                line: Some(1),
                key: "project",
                words: "single text",
                refused_by: Both,
            },
            Case {
                text: project("project: w8n3r6ty\nbase_branch: [a]"),
                line: Some(2),
                key: "base_branch",
                words: "single text",
                refused_by: Both,
            },
            Case {
                text: project("project: w8n3r6ty\nbase_branch:"),
                line: Some(2),
                key: "base_branch",
                words: "no value",
                refused_by: Both,
            },
        ] {
            case.check();
        }
    }

    #[test]
    fn every_broken_rule_for_the_name_of_a_namespace_is_a_problem() {
        for case in [
            Case {
                text: "project: w8n3r6ty".to_owned(),
                line: None,
                key: "",
                words: "no namespace",
                refused_by: Both,
            },
            Case {
                text: config(""),
                line: Some(3),
                key: "namespaces",
                words: "no namespace",
                refused_by: Both,
            },
            Case {
                text: config("  {}"),
                line: Some(3),
                key: "namespaces",
                words: "no namespace",
                refused_by: Both,
            },
            Case {
                text: config("  - app"),
                line: Some(4),
                key: "namespaces",
                words: "must hold",
                refused_by: Both,
            },
            Case {
                text: config("  app:"),
                line: Some(4),
                key: "namespaces.app",
                words: "no `path`",
                refused_by: Both,
            },
            Case {
                text: config("  Web: {path: .}"),
                line: Some(4),
                key: "namespaces.Web",
                words: "lower-case",
                refused_by: Both,
            },
            Case {
                text: config("  1st: {path: .}"),
                line: Some(4),
                key: "namespaces.1st",
                words: "a letter",
                refused_by: Both,
            },
            Case {
                text: config(&format!("  {}: {{path: .}}", "a".repeat(33))),
                line: Some(4),
                key: &format!("namespaces.{}", "a".repeat(33)),
                words: "32",
                refused_by: Both,
            },
            Case {
                text: config("  shell: {path: apps/shell}"),
                line: Some(4),
                key: "namespaces.shell",
                words: "`shell` is kept",
                refused_by: Both,
            },
            Case {
                text: config("  root: {path: apps/web}"),
                line: Some(4),
                key: "namespaces.root.path",
                words: "folder is `.`",
                refused_by: Both,
            },
        ] {
            case.check();
        }
    }

    #[test]
    fn every_broken_rule_for_the_folder_of_a_namespace_is_a_problem() {
        let path = |path: &str| config(&format!("  app:\n    path: {path}\n"));

        for case in [
            Case {
                text: path(""),
                line: Some(4),
                key: "namespaces.app",
                words: "no `path`",
                refused_by: Both,
            },
            Case {
                text: path("''"),
                line: Some(5),
                key: "namespaces.app.path",
                words: "empty",
                refused_by: Both,
            },
            Case {
                text: path("/srv"),
                line: Some(5),
                key: "namespaces.app.path",
                words: "absolute",
                refused_by: Both,
            },
            Case {
                text: path(r#""/a\nb""#),
                line: Some(5),
                key: "namespaces.app.path",
                words: "absolute",
                refused_by: Both,
            },
            Case {
                text: path("a/../.."),
                line: Some(5),
                key: "namespaces.app.path",
                words: "`..`",
                refused_by: Both,
            },
            Case {
                text: path(".git"),
                line: Some(5),
                key: "namespaces.app.path",
                words: "is in `.git`",
                refused_by: Both,
            },
            Case {
                text: path("a/.Wtctl/b"),
                line: Some(5),
                key: "namespaces.app.path",
                words: "is in `.wtctl`",
                refused_by: Both,
            },
            Case {
                text: config("  a: {path: apps/web}\n  b:\n    path: ./apps/web/\n"),
                line: Some(6),
                key: "namespaces.b.path",
                words: "folder of `a`",
                refused_by: OnlyUs,
            },
            Case {
                text: path(".\n    path: apps"),
                line: Some(6),
                key: "namespaces.app.path",
                words: "first on line 5",
                refused_by: OnlyUs,
            },
        ] {
            case.check();
        }
    }

    #[test]
    fn every_setting_that_is_not_of_its_form_is_a_problem() {
        let root = |rest: &str| format!("project: w8n3r6ty\n{rest}");
        for case in [
            Case {
                text: root("namespace: app\nnamespaces: {a: {path: .}}"),
                line: Some(2),
                key: "namespace",
                words: "`namespaces`",
                refused_by: Both,
            },
            Case {
                text: root("variables: {}\nnamespaces: {a: {path: .}}"),
                line: Some(2),
                key: "variables",
                words: "`namespaces`",
                refused_by: Both,
            },
            Case {
                text: root("copy: [.env]\nnamespaces: {a: {path: .}}"),
                line: Some(2),
                key: "copy",
                words: "`namespaces`",
                refused_by: Both,
            },
            Case {
                text: root("env_files: [.env]\nnamespaces: {a: {path: .}}"),
                line: Some(2),
                key: "env_files",
                words: "`namespaces`",
                refused_by: Both,
            },
            Case {
                text: root("include: [web]\nenv_files: [.env]"),
                line: Some(3),
                key: "env_files",
                words: "add `namespace`",
                refused_by: Both,
            },
            Case {
                text: root("include: [web]\ncopy: [.env]"),
                line: Some(3),
                key: "copy",
                words: "add `namespace`",
                refused_by: Both,
            },
            Case {
                text: root("variables: {A: a}"),
                line: Some(2),
                key: "variables",
                words: "add `namespace`",
                refused_by: Both,
            },
            Case {
                text: root("include: []\nvariables: {A: a}"),
                line: Some(3),
                key: "variables",
                words: "add `namespace`",
                refused_by: Both,
            },
            Case {
                text: root("include: [web]\nnamespaces: {a: {path: .}}"),
                line: Some(3),
                key: "namespaces",
                words: "`include`",
                refused_by: Both,
            },
            Case {
                text: root("include: [web]\nvariables: {A: a}"),
                line: Some(3),
                key: "variables",
                words: "`namespace`",
                refused_by: Both,
            },
            Case {
                text: root("include: [web]\nnamespace: App"),
                line: Some(3),
                key: "namespace",
                words: "lower-case",
                refused_by: Both,
            },
            Case {
                text: root("include: [web]\nnamespace:"),
                line: Some(3),
                key: "namespace",
                words: "no value",
                refused_by: Both,
            },
        ] {
            case.check_in(NAME, &OTHERS);
        }
    }

    #[test]
    fn every_broken_rule_for_the_list_of_folders_is_a_problem() {
        let root = |rest: &str| format!("project: w8n3r6ty\n{rest}");
        for case in [
            Case {
                text: root("include:"),
                line: Some(2),
                key: "include",
                words: "no folder",
                refused_by: Both,
            },
            Case {
                text: root("include: web"),
                line: Some(2),
                key: "include",
                words: "a list",
                refused_by: Both,
            },
            Case {
                text: root("include:\n- web\n- .."),
                line: Some(4),
                key: "include",
                words: "`..`",
                refused_by: Both,
            },
            Case {
                text: root("include:\n- web\n- ./"),
                line: Some(4),
                key: "include",
                words: "the root",
                refused_by: Both,
            },
            Case {
                text: root("include:\n- web\n-"),
                line: Some(4),
                key: "include",
                words: "empty",
                refused_by: Both,
            },
            Case {
                text: root("include:\n- web\n- web/"),
                line: Some(4),
                key: "include",
                words: "first on line 3",
                refused_by: OnlyUs,
            },
            Case {
                text: root("include:\n- web\n- api"),
                line: Some(4),
                key: "include",
                words: "no folder `api`",
                refused_by: OnlyUs,
            },
            Case {
                text: root("include:\n- web\n- docs"),
                line: Some(4),
                key: "include",
                words: "no config in `docs`",
                refused_by: OnlyUs,
            },
        ] {
            case.check_in(NAME, &OTHERS);
        }
    }

    #[test]
    fn a_project_does_not_need_an_app_at_the_root() {
        let root = "project: w8n3r6ty\ninclude: [web]";
        let files = worktree(&[(NAME, root), ("web/wtctl.yaml", "namespace: web")]);
        let config = read(files.path(), None, &Fake).unwrap();
        assert_eq!(config.namespaces.keys().collect::<Vec<_>>(), ["web"]);
    }

    /// Each of these mistakes keeps a variable out of the project that is written
    /// in one of its files.
    #[test]
    fn another_mistake_does_not_make_correct_references_wrong() {
        let api = (
            "api/wtctl.yaml",
            "namespace: api\nvariables: {U: '${app.HOST}'}",
        );
        let root = "project: w8n3r6ty\ninclude: [api]\nvariables: {HOST: x}";
        let case = Case {
            text: root.to_owned(),
            line: Some(3),
            key: "variables",
            words: "`namespace`",
            refused_by: Both,
        };
        case.check_in(NAME, &[api]);

        let root = "\
project: w8n3r6ty
include: [api]
namespaces:
  api: {path: api, variables: {PORT: 1}}
  web: {path: web, variables: {U: '${api.PORT}'}}
";
        let case = Case {
            text: root.to_owned(),
            line: Some(3),
            key: "namespaces",
            words: "`include`",
            refused_by: Both,
        };
        case.check_in(NAME, &[("api/wtctl.yaml", "namespace: api")]);

        // Looking for the base branch reads only the root config.
        let root = "\
project: w8n3r6ty
base_branch:
include: [api]
namespace: app
variables: {U: '${api.PORT}'}
";
        let Err(ReadError::Invalid(found)) = base_branch(worktree(&[(NAME, root)]).path(), &Fake)
        else {
            panic!("the name has no value");
        };
        assert_eq!(found.len(), 1, "{found:?}");

        let root = "\
project: w8n3r6ty
namespaces:
  api: {path: ., variables: {U: '${api.PORT}'}, varaibles: {PORT: 1}}
";
        let refused = validate(worktree(&[(NAME, root)]).path(), None, |_| false, &Fake);
        let Err(ReadError::Invalid(found)) = refused else {
            panic!("{refused:?}");
        };
        assert_eq!(found.len(), 1, "{found:?}");
    }
}
