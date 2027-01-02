//! Reading YAML by its settings, so that one that breaks a rule does not hide
//! what is wrong with the others.

use std::collections::HashMap;
use std::fmt;

use serde::de::{DeserializeSeed, Deserializer, IgnoredAny, MapAccess, Visitor};
use serde_saphyr::{
    DuplicateKeyPolicy, MessageFormatter, NonFiniteFloatPolicy, Spanned, UserMessageFormatter,
};

use super::report::Report;
use super::shape::Shape;

/// A part of the config that holds settings by name.
pub(super) trait Section {
    /// Takes the value of the setting `key` out of `values`.
    fn set<'de, A: MapAccess<'de>>(
        &mut self,
        key: &str,
        line: u64,
        values: &mut A,
        report: &mut Report,
    ) -> Result<(), A::Error>;
}

/// Reads one file. Nothing is returned when the reading could not go on to the
/// end.
pub(super) fn parse<S: Section + Default>(file: &str, text: &str) -> (Option<S>, Report) {
    let mut report = Report::new(file);
    let options = serde_saphyr::options! {
        // Names that are there twice are found here, and not by the parser,
        // which would stop at the first one.
        duplicate_keys: DuplicateKeyPolicy::PassThrough,
        // The parser takes the hash `1234e567` for a number that is too large,
        // also where the number is not asked for.
        non_finite_float_policy: NonFiniteFloatPolicy::PassThrough,
    };

    // Without this, nothing would tell text that is not YAML from a setting of
    // the wrong kind. It also finds out which settings hold settings. The parser
    // has to be asked for a text or for settings, and when it is asked for
    // whatever is there, `1.10` becomes a number.
    let checked = serde_saphyr::from_str_with_options::<Shape>(text, options.clone())
        .map(|shape| report.shape = shape);
    let read = serde_saphyr::with_deserializer_from_str_with_options(text, options, |yaml| {
        let section = S::default();
        let report = &mut report;
        Reading { section, report }.deserialize(yaml)
    });
    // One of two is still a guess.
    if report.has_problem_with_base_branch() {
        report.base_branch = None;
    }
    let section = match (checked, read) {
        (Err(error), _) => {
            let message = UserMessageFormatter.format_message(error.without_snippet());
            report.keys.clear();
            let message = format!("this is not valid YAML: {message}");
            let problem = report.at(line_of(&error), message);
            report.unknown.clear();
            report.problems = vec![problem];
            None
        }
        (Ok(()), Ok(section)) => Some(section),
        (Ok(()), Err(error)) => {
            let problem = report.at(line_of(&error), report.wrong_kind);
            report.problems.push(problem);
            None
        }
    };
    (section, report)
}

fn line_of(error: &serde_saphyr::Error) -> Option<u64> {
    error.location().map(|location| location.line())
}

/// Takes a single text out of `values`, as it is written.
pub(super) fn text<'de, A: MapAccess<'de>>(
    values: &mut A,
    report: &mut Report,
) -> Result<Option<String>, A::Error> {
    report.wrong_kind = "it must be a single text, number or boolean";
    values.next_value()
}

/// Takes `true` or `false` out of `values`. Anything else is a mistake, because somebody who
/// writes `yes` must not get the opposite of it.
pub(super) fn boolean<'de, A: MapAccess<'de>>(
    line: u64,
    values: &mut A,
    report: &mut Report,
) -> Result<Option<bool>, A::Error> {
    // The ways in which YAML writes them.
    Ok(match text(values, report)?.as_deref() {
        Some("true" | "True" | "TRUE") => Some(true),
        Some("false" | "False" | "FALSE") => Some(false),
        _ => {
            report.broken(line, "it must be `true` or `false`");
            None
        }
    })
}

pub(super) fn section<'de, S: Section, A: MapAccess<'de>>(
    section: S,
    values: &mut A,
    report: &mut Report,
) -> Result<S, A::Error> {
    values.next_value_seed(Reading { section, report })
}

/// The same for a value that is about to be read.
pub(super) fn section_of<'de, S: Section, D: Deserializer<'de>>(
    section: S,
    deserializer: D,
    report: &mut Report,
) -> Result<S, D::Error> {
    Reading { section, report }.deserialize(deserializer)
}

pub(super) fn ignore<'de, A: MapAccess<'de>>(values: &mut A) -> Result<(), A::Error> {
    values.next_value::<IgnoredAny>().map(drop)
}

pub(super) fn unknown<'de, A: MapAccess<'de>>(
    line: u64,
    values: &mut A,
    report: &mut Report,
) -> Result<(), A::Error> {
    let problem = report.at(Some(line), "there is no such setting");
    report.unknown.push(problem);
    ignore(values)
}

/// Reads a section to its end, also when it breaks a rule. A setting of the
/// wrong kind ends the reading, and `keys` of the report then still names it.
struct Reading<'r, S> {
    section: S,
    report: &'r mut Report,
}

impl<'de, S: Section> DeserializeSeed<'de> for Reading<'_, S> {
    type Value = S;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<S, D::Error> {
        self.report.wrong_kind = "it must hold settings, each with a name";
        deserializer.deserialize_option(self)
    }
}

impl<'de, S: Section> Visitor<'de> for Reading<'_, S> {
    type Value = S;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("settings by name")
    }

    fn visit_none<E>(self) -> Result<S, E> {
        Ok(self.section)
    }

    fn visit_unit<E>(self) -> Result<S, E> {
        Ok(self.section)
    }

    fn visit_some<D: Deserializer<'de>>(self, deserializer: D) -> Result<S, D::Error> {
        deserializer.deserialize_map(self)
    }

    fn visit_map<A: MapAccess<'de>>(self, mut values: A) -> Result<S, A::Error> {
        let Self {
            mut section,
            report,
        } = self;
        let mut lines = HashMap::new();
        let shapes = match std::mem::take(&mut report.shape) {
            Shape::Settings(shapes) => shapes,
            Shape::Single | Shape::List(_) => Vec::new(),
        };
        let mut shapes = shapes.into_iter();
        loop {
            report.wrong_kind = "the name of a setting must be a text";
            let Some(key) = values.next_key::<Spanned<String>>()? else {
                return Ok(section);
            };
            let line = key.referenced.line();
            report.shape = shapes.next().unwrap_or_default();
            let key = key.value;
            report.keys.push(key.clone());
            if let Some(first) = lines.get(&key) {
                report.broken(line, format!("it is there twice, first on line {first}"));
                ignore(&mut values)?;
            } else {
                section.set(&key, line, &mut values, report)?;
                lines.insert(key, line);
            }
            report.keys.pop();
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::{config, read_text};

    #[test]
    fn an_unknown_setting_is_ignored() {
        for value in ["1e999", ".nan", "{a: 1, a: [2]}", "!new {a: 1}", ""] {
            let text = config(&format!("  app:\n    path: .\n    later: {value}\n"));
            assert_eq!(read_text(&text).namespaces["app"].path, ".");
        }
    }
}
