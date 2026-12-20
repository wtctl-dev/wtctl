use serde::de::MapAccess;
use wtctl_model::{Generator, PortRange};

use super::report::Report;
use super::section::{Section, ignore, section, text};

/// Takes a generator that is the value of a variable. There is none when it
/// breaks a rule.
pub(super) fn generator<'de, A: MapAccess<'de>>(
    line: u64,
    values: &mut A,
    report: &mut Report,
) -> Result<Option<Generator>, A::Error> {
    let settings = section(GeneratorSettings::default(), values, report)?;
    Ok(match settings.kind {
        Kind::Missing => {
            let message = "it has no `generate`, the kind of the generator, such as `port`";
            report.broken(line, message);
            None
        }
        Kind::Unusable => None,
        Kind::Port => Some(Generator::Port {
            range: settings.range.unwrap_or(PortRange::Common),
        }),
    })
}

/// What `generate` says.
#[derive(Default)]
enum Kind {
    #[default]
    Missing,
    /// What is wrong with it is reported already.
    Unusable,
    Port,
}

#[derive(Default)]
struct GeneratorSettings {
    kind: Kind,
    range: Option<PortRange>,
}

impl Section for GeneratorSettings {
    fn set<'de, A: MapAccess<'de>>(
        &mut self,
        key: &str,
        line: u64,
        values: &mut A,
        report: &mut Report,
    ) -> Result<(), A::Error> {
        match key {
            "generate" => {
                self.kind = match text(values, report)?.as_deref() {
                    Some(Generator::PORT) => Kind::Port,
                    Some(kind) => {
                        let message = format!("there is no generator `{kind}`, only `port`");
                        report.broken(line, message);
                        Kind::Unusable
                    }
                    None => {
                        report.broken(line, "it has no value, the kind of the generator");
                        Kind::Unusable
                    }
                }
            }
            "range" => {
                let Some(name) = text(values, report)? else {
                    report.broken(line, "it has no value, the name of a range");
                    return Ok(());
                };
                let mut ranges = PortRange::NAMED.into_iter();
                self.range = ranges.find(|(n, _)| *n == name).map(|(_, range)| range);
                if self.range.is_none() {
                    let names = PortRange::NAMED.map(|(name, _)| format!("`{name}`"));
                    let message = format!(
                        "there is no range `{name}`, only {}; without one of them, the port comes \
                         from the common range",
                        names.join(" and ")
                    );
                    let problem = report.at(Some(line), message);
                    report.unknown.push(problem);
                }
            }
            // Ignoring it, as with other settings, could do harm: a later wtctl
            // may know an option that says how to protect the value.
            _ => {
                report.broken(line, "a generator has no such option");
                ignore(values)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::testing::{assert_problem, config, read_text, worktree};
    use crate::{NAME, ReadError, Template, Value, read, validate};

    const fn port(range: PortRange) -> Value {
        Value::Generated(Generator::Port { range })
    }

    #[test]
    fn a_generator_is_told_from_a_text_wherever_it_is_written() {
        let text = "
.ports: &ports
  A: 1.10
  B: &port {generate: port}
project: w8n3r6ty
namespaces:
  api: {path: api, variables: *ports}
  web: {path: web, variables: {<<: *ports, C: *port, D: 1.10, D: {generate: port}}}
";
        // That `D` is there twice is the only problem.
        assert_problem(
            &[(NAME, text)],
            Some(8),
            "namespaces.web.variables.D",
            "twice",
        );

        let text = text.replace(", D: {generate: port}", "");
        let namespaces = read_text(&text).namespaces;
        let text = || Value::Text(Template::of("1.10"));
        let expected = [("A", text()), ("B", port(PortRange::Common))];
        let expected = expected.map(|(name, value)| (name.to_owned(), value));
        assert_eq!(namespaces["api"].variables, BTreeMap::from(expected));
        let web = &namespaces["web"].variables;
        assert_eq!(web["B"], port(PortRange::Common));
        assert_eq!(web["C"], port(PortRange::Common));
        assert_eq!(web["D"], text());

        // One name is written once and used for both, also inside of settings
        // that are used again themselves.
        let text = "
.apps: &apps
  api: {path: api, variables: {&name A: 1.10}}
  web: {path: web, variables: {*name : {generate: port}}}
project: w8n3r6ty
namespaces: *apps
";
        let namespaces = read_text(text).namespaces;
        let api = &namespaces["api"].variables;
        assert_eq!(api["A"], Value::Text(Template::of("1.10")));
        assert_eq!(namespaces["web"].variables["A"], port(PortRange::Common));
    }

    #[test]
    fn only_validate_refuses_a_range_that_does_not_exist() {
        let with = |range: &str| {
            let variables = format!("{{A: {{generate: port, range: {range}}}}}");
            let app = format!("  app: {{path: ., variables: {variables}}}\n");
            worktree(&[(NAME, &config(&app))])
        };

        for (range, meant) in [
            ("web", PortRange::Web),
            ("database", PortRange::Database),
            ("wbe", PortRange::Common),
        ] {
            let config = read(with(range).path(), None).unwrap();
            assert_eq!(config.namespaces["app"].variables["A"], port(meant));
        }

        validate(with("web").path(), None, |_| false).unwrap();
        let refused = validate(with("wbe").path(), None, |_| false);
        let Err(ReadError::Invalid(problems)) = refused else {
            panic!("{refused:?}");
        };
        let [problem] = problems.as_slice() else {
            panic!("{problems:?}");
        };
        for name in ["`wbe`", "`web`", "`database`", "variables.A.range"] {
            assert!(problem.to_string().contains(name), "{problem}");
        }
    }
}
