use std::collections::BTreeMap;

use serde::de::MapAccess;

use super::namespaces::namespace_name;
use super::report::Report;
use super::section::{Section, ignore, section, unknown};
use super::variables::{DeclaredVariable, Variables};

/// The config of an app, in the folder of the app.
#[derive(Default)]
pub(super) struct Included {
    pub(super) namespace: Option<(u64, Option<String>)>,
    pub(super) variables: BTreeMap<String, DeclaredVariable>,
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
            "project" | "base_branch" | "include" => {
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
    use crate::testing::assert_problem;

    #[test]
    fn every_broken_rule_for_an_included_config_is_a_problem() {
        let root = "project: w8n3r6ty\ninclude: [web]\nnamespace: app\n";
        let cases = [
            ("", None, "", "no `namespace`"),
            ("namespace: [web]", Some(1), "namespace", "single text"),
            ("namespace: app", Some(1), "namespace", "wtctl.yaml already"),
            ("namespace: root", Some(1), "namespace", "folder is `.`"),
            ("namespace: vault", Some(1), "namespace", "folder can stay"),
            (
                "namespace: web\nproject: w8n3r6ty",
                Some(2),
                "project",
                "root",
            ),
            (
                "namespace: web\nbase_branch: a",
                Some(2),
                "base_branch",
                "root",
            ),
            ("namespace: web\ninclude: [a]", Some(2), "include", "root"),
            (
                "namespace: web\nnamespaces: {}",
                Some(2),
                "namespaces",
                "one",
            ),
            ("namespace: web\npath: .", Some(2), "path", "remove"),
            (
                "namespace: web\nvariables: {A: }",
                Some(2),
                "variables.A",
                "no value",
            ),
        ];
        for (text, line, key, words) in cases {
            assert_problem(&[(NAME, root), ("web/wtctl.yaml", text)], line, key, words);
        }
    }
}
