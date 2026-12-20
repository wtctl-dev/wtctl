use serde::de::MapAccess;
use wtctl_model::{Generator, PortRange};

use super::{Report, Section, ignore, section, text};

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
