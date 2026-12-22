use std::fmt::Write;

use sha2::{Digest, Sha256};
use wtctl_model::{Setting, SettingContent, SettingText, SettingsHash};

use super::Declared;

/// The form of the text below. It is raised when the same settings give another text, and
/// no resource is rebuilt because of that.
const FORM: u32 = 1;

impl Declared {
    /// Changes when the resource has to be created again. The value of a secret is left
    /// out, and only the references in its place count.
    pub(in crate::orchestrator) fn settings_hash(&self) -> SettingsHash {
        let mut text = Hashed(Sha256::new());
        text.add("kind", &self.kind);
        text.add_setting(&self.settings);
        for (path, named) in &self.named {
            text.add("path", path.as_str());
            text.add("written", &named.written);
        }
        let hash = text
            .0
            .finalize()
            .iter()
            .fold(String::new(), |mut hash, byte| {
                // Writing to a text cannot fail.
                let _ = write!(hash, "{byte:02x}");
                hash
            });
        SettingsHash { form: FORM, hash }
    }
}

/// Each part goes in with its type and its length in front, so that two different
/// resources never give the same text.
struct Hashed(Sha256);

impl Hashed {
    fn add(&mut self, part: &str, text: &str) {
        self.start(part, text.len());
        self.0.update(text);
    }

    fn start(&mut self, part: &str, length: usize) {
        self.0.update(format!("{part} {length}:"));
    }

    fn add_setting(&mut self, setting: &Setting) {
        match &setting.content {
            SettingContent::Text(SettingText::Plain(text)) => self.add("text", text),
            SettingContent::Text(SettingText::Named) => self.start("named", 0),
            SettingContent::Text(SettingText::Open) => self.start("open", 0),
            SettingContent::List(items) => {
                self.start("list", items.len());
                for item in items {
                    self.add_setting(item);
                }
            }
            SettingContent::Map(settings) => {
                self.start("map", settings.len());
                for (key, setting) in settings {
                    self.add("key", key);
                    self.add_setting(setting);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::super::Fragment;
    use super::super::testing::declared;

    #[test]
    fn only_what_makes_another_resource_changes_the_hash() {
        let dev = || {
            let settings = json!({"size": "1", "password": "${vault.PW}", "ports": ["1", "2"]});
            declared("api.dev", settings, &[])
        };
        let with = |settings| declared("api.dev", settings, &[]);

        let mut other_secret = dev();
        for named in other_secret.named.values_mut() {
            named.secret = vec![Fragment::Text("another".to_owned())];
        }
        let mut other_lines = dev();
        other_lines.settings.line += 7;
        let mut other_kind = dev();
        other_kind.kind = "other".to_owned();

        for (changed, is_same, what) in [
            (
                with(json!({"ports": ["1", "2"], "password": "${vault.PW}", "size": "1"})),
                true,
                "the order of the settings",
            ),
            (other_lines, true, "comments and spaces"),
            (other_secret, true, "the value of a secret"),
            (
                with(json!({"size": "1", "password": "${vault.PW}", "ports": ["2", "1"]})),
                false,
                "the order of a list",
            ),
            (
                with(json!({"size": "2", "password": "${vault.PW}", "ports": ["1", "2"]})),
                false,
                "a text",
            ),
            (
                with(json!({"size": "1", "password": "${vault.PW2}", "ports": ["1", "2"]})),
                false,
                "a reference",
            ),
            (
                with(json!({"size": "1", "password": "${vault.PW}", "ports": ["12"]})),
                false,
                "where a text ends",
            ),
            (
                with(json!({"size": "1", "password": "written", "ports": ["1", "2"]})),
                false,
                "a password in place of a reference",
            ),
            (other_kind, false, "the kind"),
        ] {
            let is_equal = changed.settings_hash() == dev().settings_hash();
            assert_eq!(is_equal, is_same, "{what}");
        }

        let [one, two] = ["one", "two"].map(|password| {
            let settings = json!({"server": {"password": password}});
            declared("api.dev", settings, &[]).settings_hash()
        });
        assert_eq!(one, two, "a password that the config holds");
    }
}
