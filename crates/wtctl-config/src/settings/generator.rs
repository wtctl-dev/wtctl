use serde::de::MapAccess;
use wtctl_model::{Generator, PortRange, TextLength};

use super::report::{Place, Report};
use super::section::{Section, ignore, section, text};

/// Takes a generator that is the value of a variable. There is none when it
/// breaks a rule.
pub(super) fn generator<'de, A: MapAccess<'de>>(
    line: u64,
    values: &mut A,
    report: &mut Report,
) -> Result<Option<Generator>, A::Error> {
    let GeneratorSettings {
        kind,
        range,
        length,
        secret,
    } = section(GeneratorSettings::default(), values, report)?;
    Ok(match kind {
        Kind::Missing => {
            let message = "it has no `generate`, the kind of the generator, such as `port`";
            report.broken(line, message);
            None
        }
        Kind::Unusable => None,
        Kind::Port => {
            refuse(length, Generator::PORT, report);
            refuse(secret, Generator::PORT, report);
            let range = range.map_or(PortRange::Common, |range| range.value);
            Some(Generator::Port { range })
        }
        Kind::Text => {
            refuse(range, Generator::TEXT, report);
            let length = length.map_or_default(|length| length.value);
            let secret = secret.is_some_and(|secret| secret.value);
            Some(Generator::Text { length, secret })
        }
    })
}

/// Reports an option that `kind` does not have, if it is there.
fn refuse<T>(option: Option<Choice<T>>, kind: &str, report: &mut Report) {
    if let Some(Choice { place, .. }) = option {
        let message = format!("the generator `{kind}` has no such option");
        report.problems.push(place.problem(message));
    }
}

/// What `generate` says.
#[derive(Default)]
enum Kind {
    #[default]
    Missing,
    /// What is wrong with it is reported already.
    Unusable,
    Port,
    Text,
}

/// An option that was chosen. Whether the kind has it is known only at the end,
/// because `generate` can come last.
struct Choice<T> {
    place: Place,
    value: T,
}

#[derive(Default)]
struct GeneratorSettings {
    kind: Kind,
    range: Option<Choice<PortRange>>,
    length: Option<Choice<TextLength>>,
    secret: Option<Choice<bool>>,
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
                    Some(Generator::TEXT) => Kind::Text,
                    Some(kind) => {
                        let message =
                            format!("there is no generator `{kind}`, only `port` and `text`");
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
                let range = ranges.find(|(n, _)| *n == name).map(|(_, range)| range);
                self.range = Some(Choice {
                    place: report.place(line),
                    value: range.unwrap_or(PortRange::Common),
                });
                if range.is_none() {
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
            "length" => {
                let length = text(values, report)?;
                let length = length.as_deref().and_then(TextLength::parse);
                if length.is_none() {
                    let message = format!(
                        "it must be a whole number from 1 to {}, the number of characters",
                        TextLength::LONGEST.characters()
                    );
                    report.broken(line, message);
                }
                let place = report.place(line);
                self.length = length.map(|value| Choice { place, value });
            }
            "secret" => {
                // The ways in which YAML writes them.
                let secret = match text(values, report)?.as_deref() {
                    Some("true" | "True" | "TRUE") => Some(true),
                    Some("false" | "False" | "FALSE") => Some(false),
                    // Somebody who writes `yes` must not get a value that is not
                    // protected.
                    _ => {
                        report.broken(line, "it must be `true` or `false`");
                        None
                    }
                };
                let place = report.place(line);
                self.secret = secret.map(|value| Choice { place, value });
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
    use crate::testing::RefusedBy::{Both, OnlyUs};
    use crate::testing::{Case, Fake, config, read_text, worktree};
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
        let case = Case {
            text: text.to_owned(),
            line: Some(8),
            key: "namespaces.web.variables.D",
            words: "twice",
            refused_by: OnlyUs,
        };
        case.check();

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

    /// A config whose only variable is on the seventh line.
    fn variable(line: &str) -> String {
        config(&format!(
            "  app:\n    path: .\n    variables:\n      {line}\n"
        ))
    }

    #[test]
    fn every_broken_rule_for_a_generator_is_a_problem() {
        for case in [
            Case {
                text: variable("A: {range: web}"),
                line: Some(7),
                key: "namespaces.app.variables.A",
                words: "no `generate`",
                refused_by: Both,
            },
            Case {
                text: variable("A:\n        generate: prot"),
                line: Some(8),
                key: "namespaces.app.variables.A.generate",
                words: "`prot`",
                refused_by: Both,
            },
            Case {
                text: variable("A: {generate: }"),
                line: Some(7),
                key: "namespaces.app.variables.A.generate",
                words: "no value",
                refused_by: Both,
            },
            Case {
                text: variable("A: {generate: port, secret: true}"),
                line: Some(7),
                key: "namespaces.app.variables.A.secret",
                words: "no such option",
                refused_by: Both,
            },
            Case {
                text: variable("A: {generate: port, range: }"),
                line: Some(7),
                key: "namespaces.app.variables.A.range",
                words: "no value",
                refused_by: Both,
            },
            Case {
                text: variable("A: {generate: text, length: 0}"),
                line: Some(7),
                key: "namespaces.app.variables.A.length",
                words: "from 1 to 1024",
                refused_by: Both,
            },
            Case {
                text: variable("A: {generate: text, length: 1025}"),
                line: Some(7),
                key: "namespaces.app.variables.A.length",
                words: "from 1 to 1024",
                refused_by: Both,
            },
            Case {
                text: variable("A: {generate: text, length: long}"),
                line: Some(7),
                key: "namespaces.app.variables.A.length",
                words: "from 1 to 1024",
                refused_by: Both,
            },
            Case {
                text: variable("A: {generate: text, length: +8}"),
                line: Some(7),
                key: "namespaces.app.variables.A.length",
                words: "from 1 to 1024",
                refused_by: OnlyUs,
            },
            Case {
                text: variable("A: {generate: text, length: }"),
                line: Some(7),
                key: "namespaces.app.variables.A.length",
                words: "from 1 to 1024",
                refused_by: Both,
            },
            Case {
                text: variable("A: {range: wbe, generate: text}"),
                line: Some(7),
                key: "namespaces.app.variables.A.range",
                words: "`text` has no such option",
                refused_by: Both,
            },
            Case {
                text: variable("A: {generate: port, length: 8}"),
                line: Some(7),
                key: "namespaces.app.variables.A.length",
                words: "`port` has no such option",
                refused_by: Both,
            },
        ] {
            case.check();
        }
    }

    #[test]
    fn secret_is_only_true_or_false() {
        for (value, refused_by) in [
            ("'yes'", Both),
            ("", Both),
            // The older YAML takes it for `true`, and so do some editors.
            ("yes", OnlyUs),
        ] {
            let case = Case {
                text: variable(&format!("A: {{generate: text, secret: {value}}}")),
                line: Some(7),
                key: "namespaces.app.variables.A.secret",
                words: "`true` or `false`",
                refused_by,
            };
            case.check();
        }
    }

    #[test]
    fn a_text_has_the_options_that_are_meant() {
        let generator = |settings: &str| {
            let variables = format!("{{A: {{{settings}}}}}");
            let text = config(&format!("  app: {{path: ., variables: {variables}}}\n"));
            let mut config = read_text(&text);
            let mut app = config.namespaces.remove("app").unwrap();
            app.variables.remove("A").unwrap()
        };

        let without = generator("generate: text");
        assert_eq!(generator("generate: text, length: 32"), without);
        assert_eq!(generator("generate: text, secret: false"), without);
        for (settings, characters, is_secret) in [
            ("generate: text", 32, false),
            ("generate: text, length: 1", 1, false),
            ("length: 1024, generate: text", 1024, false),
            ("secret: true, generate: text", 32, true),
            ("generate: text, length: 8, secret: TRUE", 8, true),
        ] {
            let Value::Generated(Generator::Text { length, secret }) = generator(settings) else {
                panic!("{settings}");
            };
            let meant = (length.characters(), secret);
            assert_eq!(meant, (characters, is_secret), "{settings}");
        }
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
            let config = read(with(range).path(), None, &Fake).unwrap();
            assert_eq!(config.namespaces["app"].variables["A"], port(meant));
        }

        validate(with("web").path(), None, |_| false, &Fake).unwrap();
        let refused = validate(with("wbe").path(), None, |_| false, &Fake);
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
