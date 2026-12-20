use std::collections::BTreeMap;

use serde::de::MapAccess;
use wtctl_model::VariableName;

use super::generator::generator;
use super::report::{Place, Report};
use super::section::Section;
use crate::Value;
use crate::name::is_variable_name;

/// A variable as a config declares it.
pub(crate) struct DeclaredVariable {
    pub(crate) place: Place,
    pub(crate) value: Value,
}

impl DeclaredVariable {
    /// The variables that it refers to when it is one of `namespace`.
    pub(crate) fn refers_to(&self, namespace: &str) -> impl Iterator<Item = VariableName> {
        let template = match &self.value {
            Value::Text(template) => Some(template),
            Value::Generated(_) => None,
        };
        template
            .into_iter()
            .flat_map(|template| template.variables(namespace))
    }
}

#[derive(Default)]
pub(super) struct Variables {
    pub(super) by_name: BTreeMap<String, DeclaredVariable>,
}

impl Section for Variables {
    fn set<'de, A: MapAccess<'de>>(
        &mut self,
        key: &str,
        line: u64,
        values: &mut A,
        report: &mut Report,
    ) -> Result<(), A::Error> {
        if !is_variable_name(key) {
            report.broken(
                line,
                "the name of a variable holds only letters, digits and underscores, and does \
                 not start with a digit",
            );
        } else if key.starts_with("WTCTL_") {
            report.broken(line, "names that start with `WTCTL_` are kept for wtctl");
        }
        let place = report.place(line);
        let value = if report.shape.0.is_some() {
            generator(line, values, report)?.map(Value::Generated)
        } else {
            text(line, values, report)?
        };
        if let Some(value) = value {
            let variable = DeclaredVariable { place, value };
            self.by_name.insert(key.to_owned(), variable);
        }
        Ok(())
    }
}

fn text<'de, A: MapAccess<'de>>(
    line: u64,
    values: &mut A,
    report: &mut Report,
) -> Result<Option<Value>, A::Error> {
    report.wrong_kind = "it must be a single text, number or boolean, or a generator, such as \
        `{generate: port}`";
    let Some(written) = values.next_value::<Option<String>>()? else {
        report.broken(line, "it has no value; write `\"\"` for an empty one");
        return Ok(None);
    };
    if written.contains('\0') {
        report.broken(
            line,
            "it holds a NUL character, which no environment variable can",
        );
    }
    Ok(match written.parse() {
        Ok(template) => Some(Value::Text(template)),
        Err(error) => {
            report.broken(line, error.to_string());
            None
        }
    })
}

#[cfg(test)]
mod tests {
    use crate::testing::{assert_problems, config, read_text};
    use crate::{Template, Value};

    #[test]
    fn every_broken_rule_for_a_variable_is_a_problem() {
        let variable = |line: &str| {
            config(&format!(
                "  app:\n    path: .\n    variables:\n      {line}\n"
            ))
        };

        assert_problems(&[
            (
                variable("1ST: a"),
                Some(7),
                "namespaces.app.variables.1ST",
                "a digit",
            ),
            (
                variable("A-B: a"),
                Some(7),
                "namespaces.app.variables.A-B",
                "underscores",
            ),
            (
                variable("WTCTL_A: a"),
                Some(7),
                "namespaces.app.variables.WTCTL_A",
                "kept",
            ),
            (
                variable("A:"),
                Some(7),
                "namespaces.app.variables.A",
                "no value",
            ),
            (
                variable("A: \"a\\0b\""),
                Some(7),
                "namespaces.app.variables.A",
                "NUL",
            ),
            (
                variable("A: [a]"),
                Some(7),
                "namespaces.app.variables.A",
                "single text",
            ),
            (
                variable("A: a\n      A: b"),
                Some(8),
                "namespaces.app.variables.A",
                "first on line 7",
            ),
            (
                variable("A: ${PORT:-3000}"),
                Some(7),
                "namespaces.app.variables.A",
                "`${PORT:-3000}`, but a reference is",
            ),
            (
                variable("A: http://${HOST"),
                Some(7),
                "namespaces.app.variables.A",
                "write `$${`",
            ),
            (
                variable("A: {range: web}"),
                Some(7),
                "namespaces.app.variables.A",
                "no `generate`",
            ),
            (
                variable("A:\n        generate: prot"),
                Some(8),
                "namespaces.app.variables.A.generate",
                "`prot`",
            ),
            (
                variable("A: {generate: }"),
                Some(7),
                "namespaces.app.variables.A.generate",
                "no value",
            ),
            (
                variable("A: {generate: port, secret: true}"),
                Some(7),
                "namespaces.app.variables.A.secret",
                "no such option",
            ),
            (
                variable("A: {generate: port, range: }"),
                Some(7),
                "namespaces.app.variables.A.range",
                "no value",
            ),
        ]);
    }

    #[test]
    fn a_value_is_taken_as_it_is_written() {
        let values = [
            ("1.10", "1.10"),
            ("0x1F", "0x1F"),
            ("1234e567", "1234e567"),
            (".inf", ".inf"),
            ("on", "on"),
            ("\"\"", ""),
            ("'null'", "null"),
            ("$${A} # a", "${A}"),
        ];
        for (written, value) in values {
            let text = format!(
                "  app:\n    path: .\n    variables:\n      A: {written}\n      B: {{generate: port}}\n"
            );
            let config = read_text(&config(&text));
            let variables = &config.namespaces["app"].variables;
            assert_eq!(variables["A"], Value::Text(Template::of(value)));
        }
    }
}
