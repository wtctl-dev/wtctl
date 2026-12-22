use std::collections::BTreeMap;
use std::fmt;

use serde::Deserialize;
use serde::de::{DeserializeSeed, Deserializer, MapAccess, SeqAccess, Visitor};
use serde_saphyr::Spanned;
use wtctl_model::{Setting, SettingContent, SettingProblem, TextSetting};

use super::report::{Place, Report};
use super::section::{Section, section, section_of, text};
use super::shape::Shape;
use crate::name::is_resource_name;
use crate::{Problem, Resource, Template};

/// A resource as a config declares it.
pub(crate) struct DeclaredResource {
    pub(crate) place: Place,
    kind_at: Place,
    pub(crate) resource: Resource,
}

impl DeclaredResource {
    /// The texts of its settings, each with its place.
    pub(crate) fn templates(&self) -> Vec<(Place, &Template)> {
        let texts = self.resource.settings.texts().into_iter();
        let texts = texts.map(|TextSetting { path, line, text }| {
            let place = self.place.inside(&path, line);
            (place, text)
        });
        texts.collect()
    }

    /// A problem of one of its settings.
    pub(crate) fn problem(&self, problem: SettingProblem) -> Problem {
        let SettingProblem {
            path,
            line,
            message,
        } = problem;
        self.place.inside(&path, line).problem(message)
    }

    /// A problem of its kind.
    pub(crate) fn problem_of_kind(&self, message: String) -> Problem {
        self.kind_at.problem(message)
    }
}

#[derive(Default)]
pub(super) struct Resources {
    pub(super) by_name: BTreeMap<String, DeclaredResource>,
}

impl Section for Resources {
    fn set<'de, A: MapAccess<'de>>(
        &mut self,
        key: &str,
        line: u64,
        values: &mut A,
        report: &mut Report,
    ) -> Result<(), A::Error> {
        if !is_resource_name(key) {
            report.broken(
                line,
                "the name of a resource holds only lower-case letters, digits and hyphens, \
                 starts with a letter, and is at most 32 characters long",
            );
        }
        let place = report.place(line);
        let known = report.problems.len();
        let OneResource { kind, settings } = section(OneResource::default(), values, report)?;
        match kind {
            // Its kind would call a setting missing that is only broken.
            _ if report.problems.len() > known => {}
            None => report.broken(line, "it has no `kind`, which says what it is"),
            Some((kind_at, kind)) => {
                let content = SettingContent::Map(settings);
                let settings = Setting { line, content };
                let declared = DeclaredResource {
                    place,
                    kind_at,
                    resource: Resource { kind, settings },
                };
                self.by_name.insert(key.to_owned(), declared);
            }
        }
        Ok(())
    }
}

#[derive(Default)]
struct OneResource {
    kind: Option<(Place, String)>,
    settings: BTreeMap<String, Setting<Template>>,
}

impl Section for OneResource {
    fn set<'de, A: MapAccess<'de>>(
        &mut self,
        key: &str,
        line: u64,
        values: &mut A,
        report: &mut Report,
    ) -> Result<(), A::Error> {
        if key == "kind" {
            let kind = text(values, report)?.filter(|kind| !kind.is_empty());
            self.kind = kind.map(|kind| (report.place(line), kind));
            Ok(())
        } else {
            add(&mut self.settings, key, line, values, report)
        }
    }
}

/// A setting that holds others.
#[derive(Default)]
struct Settings(BTreeMap<String, Setting<Template>>);

impl Section for Settings {
    fn set<'de, A: MapAccess<'de>>(
        &mut self,
        key: &str,
        line: u64,
        values: &mut A,
        report: &mut Report,
    ) -> Result<(), A::Error> {
        add(&mut self.0, key, line, values, report)
    }
}

fn add<'de, A: MapAccess<'de>>(
    settings: &mut BTreeMap<String, Setting<Template>>,
    key: &str,
    line: u64,
    values: &mut A,
    report: &mut Report,
) -> Result<(), A::Error> {
    if let Some(setting) = values.next_value_seed(ReadingSetting { line, report })? {
        settings.insert(key.to_owned(), setting);
    }
    Ok(())
}

/// Reads a setting whose meaning nobody here knows. There is none when it breaks a rule.
struct ReadingSetting<'r> {
    line: u64,
    report: &'r mut Report,
}

impl<'de> DeserializeSeed<'de> for ReadingSetting<'_> {
    type Value = Option<Setting<Template>>;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Self::Value, D::Error> {
        let Self { line, report } = self;
        match std::mem::take(&mut report.shape) {
            Shape::Single => {
                report.wrong_kind = "it must be a text, a list or settings by name";
                // In a list, the item is on a line of its own.
                let written = Spanned::<Option<String>>::deserialize(deserializer)?;
                let line = line.max(written.referenced.line());
                Ok(template(written.value, line, report))
            }
            Shape::List(shapes) => {
                report.wrong_kind = "it must be a list";
                deserializer.deserialize_seq(ReadingList {
                    line,
                    shapes,
                    report,
                })
            }
            shape @ Shape::Settings(_) => {
                report.shape = shape;
                let Settings(settings) = section_of(Settings::default(), deserializer, report)?;
                let content = SettingContent::Map(settings);
                Ok(Some(Setting { line, content }))
            }
        }
    }
}

fn template(written: Option<String>, line: u64, report: &mut Report) -> Option<Setting<Template>> {
    let Some(written) = written else {
        report.broken(line, "it has no value; write `\"\"` for an empty one");
        return None;
    };
    match written.parse() {
        Ok(template) => {
            let content = SettingContent::Text(template);
            Some(Setting { line, content })
        }
        Err(error) => {
            report.broken(line, error.to_string());
            None
        }
    }
}

struct ReadingList<'r> {
    line: u64,
    shapes: Vec<Shape>,
    report: &'r mut Report,
}

impl<'de> Visitor<'de> for ReadingList<'_> {
    type Value = Option<Setting<Template>>;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a list")
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut items: A) -> Result<Self::Value, A::Error> {
        let Self {
            line,
            shapes,
            report,
        } = self;
        let mut read = Vec::new();
        for (index, shape) in shapes.into_iter().enumerate() {
            report.shape = shape;
            report.keys.push(index.to_string());
            let item = items.next_element_seed(ReadingSetting { line, report })?;
            read.extend(item.flatten());
            report.keys.pop();
        }
        // The parser wants to be asked until there is nothing left.
        while items.next_element::<serde::de::IgnoredAny>()?.is_some() {}
        let content = SettingContent::List(read);
        Ok(Some(Setting { line, content }))
    }
}

#[cfg(test)]
mod tests {
    use wtctl_model::{Setting, SettingContent, TextSetting};

    use crate::testing::RefusedBy::{Both, OnlyUs};
    use crate::testing::{Case, config, problems, read_text};
    use crate::{NAME, Template};

    fn with(resources: &str) -> String {
        config(&format!(
            "  app:\n    path: .\n    resources:\n{resources}\n"
        ))
    }

    fn case<'a>(resource: &str, line: u64, key: &'a str, words: &'a str) -> Case<'a> {
        Case {
            text: with(resource),
            line: Some(line),
            key,
            words,
            refused_by: Both,
        }
    }

    #[test]
    fn every_broken_rule_for_a_resource_is_a_problem() {
        let dev = "namespaces.app.resources.dev";
        let size = "namespaces.app.resources.dev.size";
        let server = "namespaces.app.resources.dev.server";
        let long = format!("      {}: {{kind: fake}}", "a".repeat(33));
        let long_key = format!("namespaces.app.resources.{}", "a".repeat(33));
        for case in [
            case(
                "      Dev: {kind: fake}",
                7,
                "namespaces.app.resources.Dev",
                "lower-case",
            ),
            case(&long, 7, &long_key, "at most 32"),
            case("      dev: {size: 1}", 7, dev, "no `kind`"),
            case("      dev:", 7, dev, "no `kind`"),
            case("      dev: fake", 7, dev, "must hold settings"),
            case(
                "      dev:\n        size: 1\n        kind: fakes",
                9,
                "namespaces.app.resources.dev.kind",
                "no kind `fakes`; the kinds are: `fake`",
            ),
            case(
                "      dev:\n        kind: fake\n        sise: 1",
                9,
                "namespaces.app.resources.dev.sise",
                "no such setting",
            ),
            case(
                "      dev:\n        kind: fake\n        server:\n          hots: a",
                10,
                "namespaces.app.resources.dev.server.hots",
                "no such setting",
            ),
            case(
                "      dev: {kind: fake, server: a}",
                7,
                server,
                "wrong kind",
            ),
            case("      dev: {kind: fake, size: [1]}", 7, size, "wrong kind"),
            case("      dev: {kind: fake, size: }", 7, size, "no value"),
            // The reference is wrong, and its kind is not asked.
            Case {
                refused_by: OnlyUs,
                ..case(
                    "      dev:\n        kind: fake\n        tags:\n          - a\n          - ${A",
                    11,
                    "namespaces.app.resources.dev.tags.1",
                    "without a `}`",
                )
            },
            Case {
                refused_by: OnlyUs,
                ..case(
                    "      dev: {kind: fake}\n      dev: {kind: fake}",
                    8,
                    dev,
                    "twice, first on line 7",
                )
            },
            Case {
                refused_by: OnlyUs,
                ..case(
                    "      dev:\n        kind: fake\n        server: {host: a, host: b}",
                    9,
                    "namespaces.app.resources.dev.server.host",
                    "twice",
                )
            },
        ] {
            case.check();
        }
    }

    #[test]
    fn resources_belong_to_a_namespace() {
        let beside = |text: &str| format!("project: w8n3r6ty\n{text}");
        for (text, words) in [
            (
                beside("resources: {dev: {kind: fake}}\nnamespaces: {app: {path: .}}"),
                "`namespaces`",
            ),
            (beside("resources: {}"), "no namespace"),
        ] {
            let case = Case {
                text,
                line: Some(2),
                key: "resources",
                words,
                refused_by: Both,
            };
            case.check();
        }
    }

    #[test]
    fn settings_are_read_as_they_are_written() {
        let text = with(
            "      dev:\n        kind: fake\n        size: 010\n        tags:\n          - 1.10\n          \
             - ${shell.A}b\n        server:\n          host: true",
        );
        let config = read_text(&text);
        let resource = &config.namespaces["app"].resources["dev"];
        assert_eq!(resource.kind, "fake");
        let texts = resource.settings.texts().into_iter();
        let texts: Vec<_> = texts
            .map(|TextSetting { path, line, text }| (path.to_string(), line, text.clone()))
            .collect();
        let template = |text: &str| text.parse::<Template>().unwrap();
        assert_eq!(
            texts,
            [
                ("server.host".to_owned(), 14, template("true")),
                ("size".to_owned(), 9, template("010")),
                ("tags.0".to_owned(), 11, template("1.10")),
                ("tags.1".to_owned(), 12, template("${shell.A}b")),
            ]
        );
        assert!(matches!(
            &resource.settings,
            Setting { line: 7, content: SettingContent::Map(settings) } if settings.len() == 3
        ));
    }

    #[test]
    fn where_a_resource_is_written_makes_no_difference() {
        let one = read_text(&with("      dev: {kind: fake, tags: [a, b]}"));
        let same = "      # A comment.\n\n      dev:\n        tags:\n          - a\n          - b\n        \
             kind: fake";
        assert!(one.says_the_same(&read_text(&with(same))));
        let other = read_text(&with("      dev: {kind: fake, tags: [b, a]}"));
        assert!(!one.says_the_same(&other));
    }

    #[test]
    fn what_is_wrong_in_two_files_is_reported_together() {
        let root = "project: w8n3r6ty\ninclude: [web]\nnamespace: app\nvariables: {1A: a}\n\
            resources:\n  dev: {kind: fake, size: a}\n";
        let web = "namespace: web\nresources:\n  dev:\n    kind: fake\n    sise: 1\n";
        let found = problems(&[(NAME, root), ("web/wtctl.yaml", web)]);
        let found: Vec<_> = found
            .iter()
            .map(|p| (p.line, p.key.as_deref().unwrap_or_default()))
            .collect();
        assert_eq!(
            found,
            [
                (Some(4), "variables.1A"),
                (Some(6), "resources.dev.size"),
                (Some(5), "resources.dev.sise"),
            ]
        );
    }
}
