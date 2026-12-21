//! Printing the JSON Schema of the project config.

#[expect(dead_code, reason = "each test file uses only a part of it")]
mod sandbox;

use serde_json::Value;

use sandbox::Sandbox;

#[test]
fn both_forms_hold_the_same_schema_in_any_folder() {
    let sandbox = Sandbox::new();
    let printed = |args: &[&str]| -> Value {
        // This folder is in no repository.
        let output = sandbox.wtctl_in(&sandbox.path, args);
        let output = output.code(0).stderr_eq("");
        serde_json::from_slice(&output.get_output().stdout).unwrap()
    };

    let schema = printed(&["schema"]);
    assert_eq!(schema["$schema"], "http://json-schema.org/draft-07/schema#");
    assert_eq!(printed(&["schema", "--json"])["data"]["schema"], schema);
    assert!(!sandbox.socket().exists());
}
