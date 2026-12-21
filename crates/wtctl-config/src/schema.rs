/// The JSON Schema of every config that a project can have. It is written by
/// hand, and the tests of this crate check that it agrees with the code.
pub const SCHEMA: &str = include_str!("schema.json");

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};
    use wtctl_model::PortRange;

    use super::*;
    use crate::name::KEPT;
    use crate::testing::{config, is_accepted_by_schema, read_text, worktree};
    use crate::{NAME, ReadError, validate};

    fn schema() -> Value {
        serde_json::from_str(SCHEMA).unwrap()
    }

    #[test]
    fn it_keeps_to_the_standard() {
        assert!(jsonschema::draft7::meta::is_valid(&schema()));
    }

    #[test]
    fn every_setting_has_a_description_and_examples_that_are_right() {
        let schema = schema();
        let definitions = schema["definitions"].as_object().unwrap();
        let settings = definitions.values().chain([&schema]);
        let settings = settings
            .filter_map(|part| part["properties"].as_object())
            .flatten()
            // An option that is described elsewhere is only allowed here.
            .filter(|(_, setting)| **setting != Value::Bool(true));
        for (name, setting) in settings {
            assert!(setting["description"].is_string(), "{name}");
            let examples = setting["examples"].as_array().unwrap();
            assert!(!examples.is_empty(), "{name}");

            let alone = json!({"allOf": [setting], "definitions": definitions});
            let validator = jsonschema::draft7::new(&alone).unwrap();
            for example in examples {
                assert!(validator.is_valid(example), "{name}: {example}");
            }
        }
    }

    #[test]
    fn its_whole_configs_are_valid() {
        let schema = schema();
        let examples: Vec<_> = schema["examples"].as_array().unwrap().iter().collect();
        let [one_app, two_apps, root, included] = examples[..] else {
            panic!("{examples:?}");
        };
        // JSON is YAML too.
        let web = "apps/web/wtctl.yaml";
        for files in [
            vec![(NAME, one_app)],
            // Any file makes the folder.
            vec![(NAME, two_apps), ("apps/web/a", included)],
            vec![(NAME, root), (web, included)],
        ] {
            let files: Vec<_> = files.iter().map(|(n, t)| (*n, t.to_string())).collect();
            let files: Vec<_> = files.iter().map(|(n, t)| (*n, t.as_str())).collect();
            validate(worktree(&files).path(), None, |_| false).unwrap();
        }
        for example in examples {
            assert_eq!(is_accepted_by_schema(&example.to_string()), Some(true));
        }
    }

    /// Our own checks take a number or `true` as the text that is written there. The
    /// schema sees a value of another type, and has to allow it.
    #[test]
    fn it_accepts_values_that_are_no_text() {
        let app = |settings: &str| config(&format!("  app: {{path: ., {settings}}}\n"));
        for text in [
            app("variables: "),
            app("variables: {A: 1.10, B: true, C: ''}"),
            app("variables: {A: {generate: text, length: '8'}}"),
            app("variables: {A: {generate: text, length: 08}}"),
            config("  true: {path: 1}\n"),
            config("  root: {path: ././}\n"),
            "project: w8n3r6ty\nbase_branch: 2.0\ninclude:\nnamespace: app\nvariables:".to_owned(),
        ] {
            read_text(&text);
            assert_eq!(is_accepted_by_schema(&text), Some(true), "{text}");
        }
    }

    /// What the tables of the other modules do not have: settings that only
    /// `validate` refuses, and rules that another one hides there.
    #[test]
    fn it_refuses_what_validate_refuses() {
        let app = |settings: &str| config(&format!("  app: {{{settings}}}\n"));
        let split = |settings: &str| format!("project: w8n3r6ty\n{settings}");
        let with_web = split("include: [web]");
        let web = "namespace: web";

        let roots = [
            app("path: ., varaibles: {}"),
            config("  root: {path: ., varaibles: {}}\n"),
            split("include: [web]\nvaraibles: {}"),
            app("path: ., variables: {A: {generate: port, range: wbe}}"),
            app("path: ., variables: {A: {}}"),
            app("path: ., variables: [A]"),
            app("variables: {}"),
            config("  root: {path: 1}\n"),
            split("base_branch: ''\nnamespaces: {app: {path: .}}"),
            split("include: []"),
            split("include: web\nnamespace: app"),
        ];
        let included = [
            "namespace: web\nvaraibles: {}",
            "namespace: web\nnamespaces: {app: {path: .}}",
            "variables: {}",
        ];
        let roots = roots.iter().map(|root| (root.as_str(), root.as_str(), web));
        let included = included.map(|web| (web, with_web.as_str(), web));
        for (text, root, web) in roots.chain(included) {
            let files = worktree(&[(NAME, root), ("web/wtctl.yaml", web)]);
            let refused = validate(files.path(), None, |_| false);
            assert!(matches!(refused, Err(ReadError::Invalid(_))), "{text}");
            assert_eq!(is_accepted_by_schema(text), Some(false), "{text}");
        }
    }

    #[test]
    fn it_lists_the_names_that_the_code_does() {
        let schema = schema();
        let kept = &schema["definitions"]["namespaceName"]["not"]["enum"];
        assert_eq!(*kept, json!(KEPT));
        let ranges = &schema["definitions"]["port"]["properties"]["range"]["enum"];
        assert_eq!(*ranges, json!(PortRange::NAMED.map(|(name, _)| name)));
    }
}
