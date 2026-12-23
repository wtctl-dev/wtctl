use std::collections::BTreeMap;

use serde::de::MapAccess;

use super::copy::copy;
use super::env_files::{DeclaredEnvFile, env_files};
use super::namespaces::namespace_name;
use super::report::Report;
use super::resources::{DeclaredResource, Resources};
use super::section::{Section, ignore, section, unknown};
use super::variables::{DeclaredVariable, Variables};
use super::variants::{DeclaredVariant, Variants};
use crate::Pattern;

/// The config of an app, in the folder of the app.
#[derive(Default)]
pub(super) struct Included {
    pub(super) namespace: Option<(u64, Option<String>)>,
    pub(super) variables: BTreeMap<String, DeclaredVariable>,
    pub(super) env_files: Vec<DeclaredEnvFile>,
    pub(super) variants: BTreeMap<String, DeclaredVariant>,
    pub(super) resources: BTreeMap<String, DeclaredResource>,
    pub(super) copy: Vec<Pattern>,
}

impl Section for Included {
    fn set<'de, A: MapAccess<'de>>(
        &mut self,
        key: &str,
        line: u64,
        values: &mut A,
        report: &mut Report,
    ) -> Result<(), A::Error> {
        match key {
            "namespace" => self.namespace = Some((line, namespace_name(line, values, report)?)),
            "variables" => {
                self.variables = section(Variables::default(), values, report)?.by_name;
            }
            "resources" => {
                self.resources = section(Resources::default(), values, report)?.by_name;
            }
            "env_files" => self.env_files = env_files(values, report)?,
            "variants" => {
                self.variants = section(Variants::default(), values, report)?.by_name;
            }
            "copy" => self.copy = copy(values, report)?,
            "project" | "base_branch" | "worktree_folder" | "include" => {
                report.broken(line, "it belongs in the root config only");
                ignore(values)?;
            }
            "namespaces" => {
                let message = "a config that is included describes one namespace; \
                    give its name as `namespace`";
                report.broken(line, message);
                ignore(values)?;
            }
            "path" => {
                let message = "the folder of the namespace is the one this file is in; remove it";
                report.broken(line, message);
                ignore(values)?;
            }
            _ => unknown(line, values, report)?,
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::NAME;
    use crate::testing::Case;
    use crate::testing::RefusedBy::{Both, OnlyUs};

    #[test]
    fn every_broken_rule_for_an_included_config_is_a_problem() {
        let root = "project: w8n3r6ty\ninclude: [web]\nnamespace: app\n";
        let cases = [
            Case {
                text: String::new(),
                line: None,
                key: "",
                words: "no `namespace`",
                refused_by: Both,
            },
            Case {
                text: "namespace: [web]".to_owned(),
                line: Some(1),
                key: "namespace",
                words: "single text",
                refused_by: Both,
            },
            Case {
                text: "namespace: app".to_owned(),
                line: Some(1),
                key: "namespace",
                words: "wtctl.yaml already",
                refused_by: OnlyUs,
            },
            Case {
                text: "namespace: root".to_owned(),
                line: Some(1),
                key: "namespace",
                words: "folder is `.`",
                refused_by: Both,
            },
            Case {
                text: "namespace: vault".to_owned(),
                line: Some(1),
                key: "namespace",
                words: "folder can stay",
                refused_by: Both,
            },
            Case {
                text: "namespace: web\nproject: w8n3r6ty".to_owned(),
                line: Some(2),
                key: "project",
                words: "root",
                // On its own, it looks like the root config of a single app.
                refused_by: OnlyUs,
            },
            Case {
                text: "namespace: web\nbase_branch: a".to_owned(),
                line: Some(2),
                key: "base_branch",
                words: "root",
                refused_by: Both,
            },
            Case {
                text: "namespace: web\ninclude: [a]".to_owned(),
                line: Some(2),
                key: "include",
                words: "root",
                refused_by: Both,
            },
            Case {
                text: "namespace: web\nnamespaces: {}".to_owned(),
                line: Some(2),
                key: "namespaces",
                words: "one",
                refused_by: Both,
            },
            Case {
                text: "namespace: web\npath: .".to_owned(),
                line: Some(2),
                key: "path",
                words: "remove",
                refused_by: Both,
            },
            Case {
                text: "namespace: web\nvariables: {A: }".to_owned(),
                line: Some(2),
                key: "variables.A",
                words: "no value",
                refused_by: Both,
            },
        ];
        for case in cases {
            case.check_in("web/wtctl.yaml", &[(NAME, root)]);
        }
    }
}
