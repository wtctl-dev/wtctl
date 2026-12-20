//! What every command shares: the output forms, error codes and exit
//! statuses.

#![expect(
    clippy::needless_raw_string_hashes,
    reason = "snapbox writes every snapshot in this form"
)]

use snapbox::assert::DEFAULT_ACTION_ENV;
use snapbox::cmd::{Command, OutputAssert, cargo_bin};
use snapbox::{Assert, Redactions, str};

/// Runs wtctl. `[VERSION]` in a snapshot stands for the package's version, so
/// that a release does not change the snapshots. After a change to the output
/// that is meant, `SNAPSHOTS=overwrite cargo test` rewrites them.
fn wtctl(args: &[&str]) -> OutputAssert {
    let mut redactions = Redactions::new();
    redactions
        .insert("[VERSION]", env!("CARGO_PKG_VERSION"))
        .unwrap();

    Command::new(cargo_bin!("wtctl"))
        .with_assert(
            Assert::new()
                .action_env(DEFAULT_ACTION_ENV)
                .redact_with(redactions),
        )
        .args(args)
        .assert()
}

#[test]
fn version_as_text() {
    wtctl(&["version"])
        .code(0)
        .stdout_eq(str![[r#"
wtctl [VERSION]

"#]])
        .stderr_eq(str![""]);
}

#[test]
fn version_as_json() {
    wtctl(&["version", "--json"]).code(0).stdout_eq(str![[r#"
{"schema_version":1,"data":{"version":"[VERSION]"}}

"#]]);
}

#[test]
fn version_flag_as_json() {
    wtctl(&["--version", "--json"]).code(0).stdout_eq(str![[r#"
{"schema_version":1,"data":{"version":"[VERSION]"}}

"#]]);
}

#[test]
fn json_flags_work_on_either_side_of_the_command() {
    wtctl(&["--json", "version", "--formatted"])
        .code(0)
        .stdout_eq(str![[r#"
{
  "schema_version": 1,
  "data": {
    "version": "[VERSION]"
  }
}

"#]]);
}

#[test]
fn unknown_command_as_text() {
    wtctl(&["atach"])
        .code(2)
        .stdout_eq(str![""])
        .stderr_eq(str![[r#"
error[usage]: unrecognized subcommand 'atach'

  tip: some similar subcommands exist: 'detach', 'attach'

Usage: wtctl [OPTIONS] [COMMAND]

For more information, try '--help'.

"#]]);
}

#[test]
fn unknown_command_as_json() {
    wtctl(&["atach", "--json"]).code(2).stdout_eq(str![[r#"
{"schema_version":1,"error":{"code":"usage","message":"unrecognized subcommand 'atach'"}}

"#]]);
}

#[test]
fn json_flag_with_a_value_fails_as_json() {
    wtctl(&["--json=true", "version"])
        .code(2)
        .stdout_eq(str![[r#"
{"schema_version":1,"error":{"code":"usage","message":"unexpected value 'true' for '--json' found; no more were expected"}}

"#]]);
}

#[test]
fn formatted_needs_json() {
    wtctl(&["version", "--formatted"])
        .code(2)
        .stdout_eq(str![""])
        .stderr_eq(str![[r#"
error[usage]: '--formatted' can only be used with '--json'

Usage: wtctl [OPTIONS] [COMMAND]

For more information, try '--help'.

"#]]);
}

#[test]
fn no_command_as_text() {
    let help = wtctl(&["--help"]).code(0).get_output().stdout.clone();
    wtctl(&[]).code(2).stdout_eq(str![""]).stderr_eq(help);
}

#[test]
fn no_command_as_json() {
    wtctl(&["--json"]).code(2).stdout_eq(str![[r#"
{"schema_version":1,"error":{"code":"usage","message":"no command was given"}}

"#]]);
}

#[test]
fn help_is_text_even_with_json() {
    let help = wtctl(&["--help"]).code(0).get_output().stdout.clone();
    wtctl(&["--help", "--json"]).code(0).stdout_eq(help.clone());
    wtctl(&["help", "--json"]).code(0).stdout_eq(help);
}
