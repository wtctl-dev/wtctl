/// The text of an env file. The tools that read such files disagree about quotes, so it uses only
/// what all of them read in the same way.
pub(crate) struct EnvFileContent {
    pub(crate) text: String,
    /// The variables that it does not hold, because there is no way to write their values.
    pub(crate) left_out: Vec<String>,
}

const FIRST_LINE: &str =
    "# Written by wtctl, which replaces the whole file. Change wtctl.yaml or the vault instead.\n";

impl EnvFileContent {
    /// Each variable is an entry of its own, in this order.
    pub(crate) fn of<'a>(variables: impl IntoIterator<Item = (&'a str, &'a str)>) -> Self {
        let mut content = Self {
            text: FIRST_LINE.to_owned(),
            left_out: Vec::new(),
        };
        for (name, value) in variables {
            match Quotes::for_value(value) {
                Some(quotes) => {
                    let quote = quotes.as_str();
                    content.text.extend([name, "=", quote, value, quote, "\n"]);
                }
                None => content.left_out.push(name.to_owned()),
            }
        }
        content
    }
}

/// What is around a value. Nothing in the value is escaped, because each tool has rules of its
/// own for that.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Quotes {
    None,
    Single,
    Double,
}

impl Quotes {
    /// The first form in which every tool reads the value as it is, if there is one. There is an
    /// exception that no form prevents: some replace `$NAME` or `${NAME}` also in single quotes.
    fn for_value(value: &str) -> Option<Self> {
        let is_plain = |b: u8| b.is_ascii_alphanumeric() || b"_./:@%+,-".contains(&b);
        if value.bytes().all(is_plain) {
            Some(Self::None)
        } else if value.contains('\r') {
            // Node reads it as a line feed, whatever is around it.
            None
        } else if !value.contains('\'') && !value.contains(r"\\") && !value.ends_with('\\') {
            // Python reads `\\` and `\'` as escapes here.
            Some(Self::Single)
        } else if !value.contains(['"', '\\', '$', '`']) {
            Some(Self::Double)
        } else {
            None
        }
    }

    const fn as_str(self) -> &'static str {
        match self {
            Self::None => "",
            Self::Single => "'",
            Self::Double => "\"",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_has_the_first_form_that_fits() {
        for (value, entry) in [
            ("", Some("A=")),
            (
                "postgresql://u:p@localhost:5432/n",
                Some("A=postgresql://u:p@localhost:5432/n"),
            ),
            (" a #b ", Some("A=' a #b '")),
            (r#"{"a": "b"}"#, Some(r#"A='{"a": "b"}'"#)),
            (r"a\b$c", Some(r"A='a\b$c'")),
            ("a\nb", Some("A='a\nb'")),
            ("it's\n#1", Some("A=\"it's\n#1\"")),
            (r"a\\b", None),
            (r"a b\", None),
            (r#"it's "a""#, None),
            ("it's $5", None),
            ("it's `a`", None),
            ("a\r\nb", None),
        ] {
            let EnvFileContent { text, left_out } = EnvFileContent::of([("A", value)]);
            let expected = entry.map_or_default(|entry| format!("{entry}\n"));
            assert_eq!(text.strip_prefix(FIRST_LINE), Some(expected.as_str()));
            assert_eq!(left_out.is_empty(), entry.is_some(), "{value}");
        }
    }
}
