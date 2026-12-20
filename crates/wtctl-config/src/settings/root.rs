use std::collections::BTreeMap;

use serde::de::MapAccess;
use serde_saphyr::Spanned;
use wtctl_model::Id;

use super::folder::{Folder, folder};
use super::namespaces::{DeclaredNamespace, Namespaces, namespace_name};
use super::report::Report;
use super::section::{Section, section, text, unknown};
use super::variables::{DeclaredVariable, Variables};

const NO_NAMESPACE: &str = "it has no namespace, and needs one for each app; \
    for a single app, add `namespaces: {root: {path: .}}`";

/// The root config. The settings that only one of its two forms has come with
/// their lines, because which form it is may show only at the end.
#[derive(Default)]
pub(super) struct Root {
    has_project: bool,
    pub(super) id: Option<Id>,
    namespaces_at: Option<u64>,
    pub(super) namespaces: BTreeMap<String, DeclaredNamespace>,
    pub(super) include: Option<(u64, Include)>,
    pub(super) namespace: Option<(u64, Option<String>)>,
    pub(super) variables: Option<(u64, BTreeMap<String, DeclaredVariable>)>,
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

        let Some((line, include)) = &self.include else {
            if self.namespaces_at.is_none() {
                report.missing(NO_NAMESPACE);
            }
            for (key, line) in [("namespace", namespace), ("variables", variables)] {
                if let Some(line) = line {
                    let message = "it does not belong at the top level of a config without \
                        `include`; put it into `namespaces`";
                    report.broken_at(key, line, message);
                }
            }
            return;
        };
        if let Some(line) = self.namespaces_at {
            let message = "it does not go together with `include`; move each namespace into a \
                config in its folder, or remove `include`";
            report.broken_at("namespaces", line, message);
        } else if include.is_empty && namespace.is_none() {
            let message = "it holds no folder, and the config has no `namespace` either, but a \
                project needs at least one";
            report.broken_at("include", *line, message);
        }
        if let (Some(line), None) = (variables, namespace) {
            let message = "they belong to no namespace; add `namespace`, the name of the app at \
                the root, or move them into the config of an app";
            report.broken_at("variables", line, message);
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
            "namespaces" => {
                self.namespaces_at = Some(line);
                self.namespaces = section(Namespaces::default(), values, report)?.by_name;
                if self.namespaces.is_empty() {
                    report.broken(line, NO_NAMESPACE);
                }
            }
            "include" => self.include = Some((line, include(values, report)?)),
            "namespace" => self.namespace = Some((line, namespace_name(line, values, report)?)),
            "variables" => {
                let variables = section(Variables::default(), values, report)?;
                self.variables = Some((line, variables.by_name));
            }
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
    use crate::testing::{assert_problem, assert_problems, config, worktree};
    use crate::{NAME, ReadError, base_branch, read, validate};

    #[test]
    fn every_broken_rule_for_a_project_or_a_namespace_is_a_problem() {
        let path = |path: &str| config(&format!("  app:\n    path: {path}\n"));
        let project = |line: &str| format!("{line}\nnamespaces: {{app: {{path: .}}}}\n");

        assert_problems(&[
            (project("project: \"w"), Some(1), "", "not valid YAML"),
            (project("- 1"), Some(2), "", "not valid YAML"),
            ("[]".to_owned(), Some(1), "", "must hold settings"),
            (project("[a]: 1"), Some(1), "", "must be a text"),
            (project("# nothing"), None, "", "no `project`"),
            (project("project:"), None, "", "no `project`"),
            (project("project: My App"), Some(1), "project", "My App"),
            (project("project: 12345678"), Some(1), "project", "not a"),
            (project("project: [a]"), Some(1), "project", "single text"),
            (
                project("project: w8n3r6ty\nbase_branch: [a]"),
                Some(2),
                "base_branch",
                "single text",
            ),
            (
                project("project: w8n3r6ty\nbase_branch:"),
                Some(2),
                "base_branch",
                "no value",
            ),
            ("project: w8n3r6ty".to_owned(), None, "", "no namespace"),
            (config(""), Some(3), "namespaces", "no namespace"),
            (config("  {}"), Some(3), "namespaces", "no namespace"),
            (config("  - app"), Some(4), "namespaces", "must hold"),
            (config("  app:"), Some(4), "namespaces.app", "no `path`"),
            (
                config("  Web: {path: .}"),
                Some(4),
                "namespaces.Web",
                "lower-case",
            ),
            (
                config("  1st: {path: .}"),
                Some(4),
                "namespaces.1st",
                "a letter",
            ),
            (
                config(&format!("  {}: {{path: .}}", "a".repeat(33))),
                Some(4),
                &format!("namespaces.{}", "a".repeat(33)),
                "32",
            ),
            (
                config("  shell: {path: apps/shell}"),
                Some(4),
                "namespaces.shell",
                "`shell` is kept",
            ),
            (
                config("  root: {path: apps/web}"),
                Some(4),
                "namespaces.root.path",
                "folder is `.`",
            ),
            (path(""), Some(4), "namespaces.app", "no `path`"),
            (path("''"), Some(5), "namespaces.app.path", "empty"),
            (path("/srv"), Some(5), "namespaces.app.path", "absolute"),
            (
                path(r#""/a\nb""#),
                Some(5),
                "namespaces.app.path",
                "absolute",
            ),
            (path("a/../.."), Some(5), "namespaces.app.path", "`..`"),
            (
                config("  a: {path: apps/web}\n  b:\n    path: ./apps/web/\n"),
                Some(6),
                "namespaces.b.path",
                "folder of `a`",
            ),
            (
                path(".\n    path: apps"),
                Some(6),
                "namespaces.app.path",
                "first on line 5",
            ),
        ]);
    }

    #[test]
    fn every_broken_rule_for_the_form_with_include_is_a_problem() {
        let root = |rest: &str| format!("project: w8n3r6ty\n{rest}");
        let cases = [
            (
                "namespace: app\nnamespaces: {a: {path: .}}",
                2,
                "namespace",
                "`include`",
            ),
            (
                "variables: {}\nnamespaces: {a: {path: .}}",
                2,
                "variables",
                "`include`",
            ),
            (
                "include: [web]\nnamespaces: {a: {path: .}}",
                3,
                "namespaces",
                "`include`",
            ),
            (
                "include: [web]\nvariables: {A: a}",
                3,
                "variables",
                "`namespace`",
            ),
            (
                "include: [web]\nnamespace: App",
                3,
                "namespace",
                "lower-case",
            ),
            ("include: [web]\nnamespace:", 3, "namespace", "no value"),
            ("include:", 2, "include", "no folder"),
            ("include: web", 2, "include", "a list"),
            ("include:\n- web\n- ..", 4, "include", "`..`"),
            ("include:\n- web\n- ./", 4, "include", "the root"),
            ("include:\n- web\n-", 4, "include", "empty"),
            ("include:\n- web\n- web/", 4, "include", "first on line 3"),
            ("include:\n- web\n- api", 4, "include", "no folder `api`"),
            (
                "include:\n- web\n- docs",
                4,
                "include",
                "no config in `docs`",
            ),
        ];
        for (text, line, key, words) in cases {
            let web = ("web/wtctl.yml", "namespace: web");
            let files = [(NAME, &*root(text)), web, ("docs/a", "")];
            assert_problem(&files, Some(line), key, words);
        }
    }

    #[test]
    fn a_project_does_not_need_an_app_at_the_root() {
        let root = "project: w8n3r6ty\ninclude: [web]";
        let files = worktree(&[(NAME, root), ("web/wtctl.yaml", "namespace: web")]);
        let config = read(files.path(), None).unwrap();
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
        assert_problem(&[(NAME, root), api], Some(3), "variables", "`namespace`");

        let root = "\
project: w8n3r6ty
include: [api]
namespaces:
  api: {path: api, variables: {PORT: 1}}
  web: {path: web, variables: {U: '${api.PORT}'}}
";
        let files = [(NAME, root), ("api/wtctl.yaml", "namespace: api")];
        assert_problem(&files, Some(3), "namespaces", "`include`");

        // Looking for the base branch reads only the root config.
        let root = "\
project: w8n3r6ty
base_branch:
include: [api]
namespace: app
variables: {U: '${api.PORT}'}
";
        let Err(ReadError::Invalid(found)) = base_branch(worktree(&[(NAME, root)]).path()) else {
            panic!("the name has no value");
        };
        assert_eq!(found.len(), 1, "{found:?}");

        let root = "\
project: w8n3r6ty
namespaces:
  api: {path: ., variables: {U: '${api.PORT}'}, varaibles: {PORT: 1}}
";
        let refused = validate(worktree(&[(NAME, root)]).path(), None, |_| false);
        let Err(ReadError::Invalid(found)) = refused else {
            panic!("{refused:?}");
        };
        assert_eq!(found.len(), 1, "{found:?}");
    }
}
