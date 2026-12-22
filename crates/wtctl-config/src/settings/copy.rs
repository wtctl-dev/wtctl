use serde::de::MapAccess;
use serde_saphyr::Spanned;

use super::report::Report;
use crate::Pattern;

/// Reads the list of what a namespace copies.
pub(super) fn copy<'de, A: MapAccess<'de>>(
    values: &mut A,
    report: &mut Report,
) -> Result<Vec<Pattern>, A::Error> {
    report.wrong_kind = "it must be a list of patterns, as in `.gitignore`";
    let written: Option<Vec<Spanned<Option<String>>>> = values.next_value()?;
    let mut patterns = Vec::new();
    for entry in written.unwrap_or_default() {
        match entry
            .value
            .as_deref()
            .unwrap_or_default()
            .parse::<Pattern>()
        {
            Ok(pattern) => patterns.push(pattern),
            Err(error) => report.broken(entry.referenced.line(), error.to_string()),
        }
    }
    Ok(patterns)
}

#[cfg(test)]
mod tests {
    use crate::NAME;
    use crate::testing::RefusedBy::Both;
    use crate::testing::{Case, config, read_text};

    #[test]
    fn every_broken_rule_for_a_pattern_is_a_problem() {
        let pattern = |entry: &str| {
            config(&format!(
                "  web:\n    path: apps/web\n    copy:\n    - .env\n    - {entry}\n"
            ))
        };
        for (entry, words) in [
            ("''", "empty"),
            ("'  '", "empty"),
            ("", "empty"),
            ("'# caches'", "comment"),
            ("'!'", "`!` names nothing"),
            ("/", "`/` names nothing"),
            ("'!/'", "`!/` names nothing"),
            ("../../.env", "a namespace above has to copy it"),
            ("'!..'", "a namespace above"),
            ("'a/.. '", "a namespace above"),
            (r#""a\nb""#, "line break"),
            (r#""a\0b""#, "NUL"),
        ] {
            let case = Case {
                text: pattern(entry),
                line: Some(8),
                key: "namespaces.web.copy",
                words,
                refused_by: Both,
            };
            case.check();
        }
    }

    #[test]
    fn a_single_text_is_no_list() {
        let case = |text: String, line, key| Case {
            text,
            line: Some(line),
            key,
            words: "a list",
            refused_by: Both,
        };
        let namespaces = config("  web:\n    path: apps/web\n    copy: .env\n");
        case(namespaces, 6, "namespaces.web.copy").check();

        let root = "project: w8n3r6ty\ninclude: [web]\n";
        let included = "namespace: web\ncopy: .env".to_owned();
        case(included, 2, "copy").check_in("web/wtctl.yaml", &[(NAME, root)]);
    }

    #[test]
    fn a_pattern_is_taken_as_it_is_written() {
        let text = config(
            "  app: {path: ., copy: [1.10, true, '${A}', '\\#a', a..b, '!b', '**/node_modules/']}\n\
             \x20 web: {path: web, copy: }\n",
        );
        let config = read_text(&text);
        let patterns = &config.namespaces["app"].copy;
        let patterns: Vec<_> = patterns.iter().map(|p| p.from_root(".")).collect();
        let expected = [
            "1.10",
            "true",
            "${A}",
            "\\#a",
            "a..b",
            "!b",
            "**/node_modules/",
        ];
        assert_eq!(patterns, expected);
        assert_eq!(config.namespaces["web"].copy, Vec::new());
    }
}
