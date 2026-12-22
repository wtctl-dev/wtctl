use std::collections::BTreeMap;

use serde::de::MapAccess;

use super::env_files::{DeclaredEnvFile, env_files};
use super::report::Report;
use super::section::{Section, ignore, section, unknown};
use super::variables::{DeclaredVariable, Variables};
use crate::name::{is_kept, is_variant_name};

/// Other values for the variables of a namespace, as a config declares them.
#[derive(Default)]
pub(crate) struct DeclaredVariant {
    /// At first only those that differ. `DeclaredNamespace::complete_variants` adds the others.
    pub(crate) variables: BTreeMap<String, DeclaredVariable>,
    pub(crate) env_files: Vec<DeclaredEnvFile>,
}

#[derive(Default)]
pub(super) struct Variants {
    pub(super) by_name: BTreeMap<String, DeclaredVariant>,
}

impl Section for Variants {
    fn set<'de, A: MapAccess<'de>>(
        &mut self,
        key: &str,
        line: u64,
        values: &mut A,
        report: &mut Report,
    ) -> Result<(), A::Error> {
        if !is_variant_name(key) {
            report.broken(
                line,
                "the name of a variant holds only lower-case letters, digits and hyphens, starts \
                 with a letter, and is at most 32 characters long",
            );
        } else if is_kept(key) {
            let message = format!(
                "`{key}` is kept for references such as `${{environment.id}}`; give the variant \
                 another name"
            );
            report.broken(line, message);
        }
        let variant = section(DeclaredVariant::default(), values, report)?;
        self.by_name.insert(key.to_owned(), variant);
        Ok(())
    }
}

impl Section for DeclaredVariant {
    fn set<'de, A: MapAccess<'de>>(
        &mut self,
        key: &str,
        line: u64,
        values: &mut A,
        report: &mut Report,
    ) -> Result<(), A::Error> {
        match key {
            "variables" => {
                self.variables = section(Variables::default(), values, report)?.by_name;
            }
            "env_files" => self.env_files = env_files(values, report)?,
            "resources" => {
                let message = "a resource belongs to the namespace; declare it there, and refer to \
                    it in the variables of the variant";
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
    use std::collections::BTreeMap;

    use crate::testing::RefusedBy::{Both, OnlyUs};
    use crate::testing::{Case, config, read_text};
    use crate::{NAME, Value};

    #[test]
    fn every_broken_rule_for_a_variant_is_a_problem() {
        let variant = |lines: &str| {
            config(&format!(
                "  web:\n    path: web\n    env_files: [.env]\n    variants:\n      {lines}\n"
            ))
        };
        for (lines, line, key, words, refused_by) in [
            ("Test: {}", 8, "Test", "lower-case", Both),
            ("resource: {}", 8, "resource", "`resource` is kept", Both),
            ("test: [a]", 8, "test", "must hold settings", Both),
            (
                "test:\n        resources: {dev: {kind: fake}}",
                9,
                "test.resources",
                "belongs to the namespace",
                Both,
            ),
            (
                "test:\n        variables: {1ST: a}",
                9,
                "test.variables.1ST",
                "a digit",
                Both,
            ),
            (
                "test:\n        env_files: [./.env]",
                9,
                "test.env_files",
                "`web.test` cannot write `web/.env`, because `web` writes it already",
                OnlyUs,
            ),
        ] {
            let case = Case {
                text: variant(lines),
                line: Some(line),
                key: &format!("namespaces.web.variants.{key}"),
                words,
                refused_by,
            };
            case.check();
        }

        let included = Case {
            text: "namespace: web\nvariants: {env: {}}".to_owned(),
            line: Some(2),
            key: "variants.env",
            words: "`env` is kept",
            refused_by: Both,
        };
        let root = "project: w8n3r6ty\ninclude: [web]\n";
        included.check_in("web/wtctl.yaml", &[(NAME, root)]);
    }

    #[test]
    fn variants_at_the_top_need_a_namespace_there() {
        for (rest, line, words) in [
            (
                "variants: {test: {}}\nnamespaces: {a: {path: .}}",
                2,
                "`namespaces`",
            ),
            ("include: [web]\nvariants: {test: {}}", 3, "add `namespace`"),
        ] {
            let case = Case {
                text: format!("project: w8n3r6ty\n{rest}"),
                line: Some(line),
                key: "variants",
                words,
                refused_by: Both,
            };
            case.check_in(NAME, &[("web/wtctl.yaml", "namespace: web")]);
        }
    }

    #[test]
    fn a_variant_has_the_variables_that_it_does_not_list() {
        let config = read_text(&config(
            "  web:
    path: .
    variables:
      LOG_LEVEL: debug
      URL: http://${HOST}
      HOST: a
      KEY: {generate: text}
      PORT: {generate: port}
    variants:
      test:
        variables: {LOG_LEVEL: warn, PORT: {generate: port}, CI: 1}
      empty:
",
        ));
        let web = &config.namespaces["web"];
        let text = |written: &str| Value::Text(written.parse().unwrap());
        let of_test = [
            ("CI", text("1")),
            ("HOST", text("a")),
            // It is the default value, and not a second one.
            ("KEY", text("${web.KEY}")),
            ("LOG_LEVEL", text("warn")),
            ("PORT", web.variables["PORT"].clone()),
            ("URL", text("http://${HOST}")),
        ];
        let of_test = of_test.map(|(name, value)| (name.to_owned(), value));
        assert_eq!(web.variants["test"].variables, BTreeMap::from(of_test));
        assert_eq!(web.variants["empty"].variables.len(), 5);
        assert!(!web.variables.contains_key("CI"));
    }
}
