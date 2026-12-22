//! Other values for the variables of a namespace, such as those for its tests.

#![expect(
    clippy::needless_raw_string_hashes,
    reason = "snapbox writes every snapshot in this form"
)]

#[expect(dead_code, reason = "each test file uses only a part of it")]
mod sandbox;

use std::fs;
use std::net::TcpListener;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use snapbox::str;

use sandbox::Sandbox;

/// The variant of `root` differs in the first three variables, and has one more. That of
/// `web` lists nothing.
const CONFIG: &str = "\
project: w8n3r6ty
namespaces:
  root:
    path: .
    env_files: [.env]
    variables:
      PORT: {generate: port}
      HOST: localhost
      NAME: shop
      URL: http://${HOST}:${PORT}
      KEY: {generate: text}
    variants:
      test:
        env_files: [.env.test]
        variables:
          PORT: {generate: port}
          HOST: 127.0.0.1
          NAME: ${root.NAME}-test
          CI: 1
  web:
    path: web
    env_files: [.env]
    variables: {API_URL: '${root.URL}', TEST_URL: '${root.test.URL}'}
    variants: {test: }
";

impl Sandbox {
    /// Creates a repository with this config, and attaches it. Nothing is committed, so the
    /// file itself is in force.
    fn attached(&self, config: &str) -> PathBuf {
        let project = self.repository("app", "main");
        fs::create_dir(project.join("web")).unwrap();
        fs::write(project.join("web/index.html"), "").unwrap();
        fs::write(project.join(".gitignore"), ".env*\n").unwrap();
        write(&project, config);
        self.wtctl_in(&project, &["attach"]).code(0);
        project
    }

    fn data(&self, folder: &Path, args: &[&str]) -> Value {
        let output = self.wtctl_in(folder, &[args, &["--json"]].concat()).code(0);
        let mut answer: Value = serde_json::from_slice(&output.get_output().stdout).unwrap();
        answer["data"].take()
    }

    /// What `script` prints when `wtctl exec` runs it with these flags.
    fn in_exec(&self, folder: &Path, flags: &[&str], script: &str) -> String {
        let args = [&["exec"], flags, &["/bin/sh", "-c", script]].concat();
        let output = self.wtctl_in(folder, &args).code(0);
        String::from_utf8(output.get_output().stdout.clone()).unwrap()
    }

    /// The ports that `web` has without a variant and with `test`.
    fn ports_of_web(&self, folder: &Path) -> [u16; 2] {
        let default = ["--namespace", "web"].as_slice();
        let test = &["--namespace", "web", "--variant", "test"];
        [default, test].map(|flags| {
            let port = self.in_exec(folder, flags, "printf %s $PORT");
            port.parse().unwrap()
        })
    }
}

fn write(project: &Path, config: &str) {
    fs::write(project.join("wtctl.yaml"), config).unwrap();
}

/// Uses a port, as another program would, so that it is not given again.
fn listen(port: u16) -> TcpListener {
    TcpListener::bind(("127.0.0.1", port)).unwrap()
}

#[test]
fn a_program_gets_what_differs_and_all_else() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.attached(CONFIG);

    let print = "echo $HOST $NAME ${CI-none}; echo $PORT; echo $URL; echo $KEY";
    let web = project.join("web");
    let [default, test] = [[].as_slice(), &["--variant", "test"]].map(|flags| {
        let printed = sandbox.in_exec(&web, flags, print);
        let lines: Vec<_> = printed.lines().map(str::to_owned).collect();
        <[String; 4]>::try_from(lines).unwrap()
    });
    let [values, port, url, key] = &default;
    assert_eq!(values, "localhost shop none");
    assert_eq!(*url, format!("http://localhost:{port}"));
    let [values, port_of_test, url_of_test, key_of_test] = &test;
    assert_eq!(values, "127.0.0.1 shop-test 1");
    assert_eq!(*url_of_test, format!("http://127.0.0.1:{port_of_test}"));
    assert_ne!(port_of_test, port);
    assert_eq!(key_of_test, key);

    // The variant that is used does not switch another app.
    let print = "echo $API_URL $TEST_URL";
    let flags = ["--namespace", "web", "--variant", "test"];
    let urls = sandbox.in_exec(&project, &flags, print);
    assert_eq!(urls, format!("{url} {url_of_test}\n"));
}

#[test]
fn a_variant_that_is_not_there_runs_nothing() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.attached(
        "project: w8n3r6ty
namespaces:
  root: {path: .}
  web: {path: web, variants: {test: {}, e2e: {}}}
",
    );
    let run = ["/bin/sh", "-c", "echo started > ran"];
    let exec = ["exec", "--namespace", "web", "--variant", "tset"];
    sandbox
        .wtctl_in(&project, &[&exec[..], &run].concat())
        .code(1)
        .stdout_eq(str![""])
        .stderr_eq(str![[r#"
error[variant_not_found]: the namespace `web` has no variant `tset`; in [DIR]/app/wtctl.yaml, its variants are: e2e, test

"#]]);
    assert!(!project.join("ran").exists());

    // Another app has it.
    sandbox
        .wtctl_in(&project, &["env", "--variant", "test", "--json"])
        .code(1)
        .stdout_eq(str![[r#"
{"schema_version":1,"error":{"code":"variant_not_found","message":"the namespace `root` has no variant `test`; in [DIR]/app/wtctl.yaml, its variants are: none"}}

"#]]);
}

#[test]
fn a_value_that_a_variant_does_not_get_is_named_with_it() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.attached(
        "project: w8n3r6ty
namespace: root
variables: {STRIPE_KEY: a}
variants: {test: {variables: {STRIPE_KEY: '${vault.STRIPE_TEST_KEY}'}}}
",
    );
    sandbox
        .wtctl_in(&project, &["env", "--variant", "test", "--json"])
        .code(0)
        .stdout_eq(str![[r#"
{"schema_version":1,"data":{"environment":"[..]","namespace":"root","variant":"test","variables":[],"warnings":[{"name":"STRIPE_KEY","message":"root.test.STRIPE_KEY is not set, because the vault has no value STRIPE_TEST_KEY; store it with `wtctl vault set STRIPE_TEST_KEY`"}]}}

"#]]);
}

#[test]
fn a_variant_has_env_files_of_its_own() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let project = sandbox.attached(CONFIG);
    let assert_files = || {
        for (flags, file) in [
            (["--namespace", "root"].as_slice(), ".env"),
            (&["--variant", "test"], ".env.test"),
            (&["--namespace", "web"], "web/.env"),
        ] {
            let print = "for name in PORT HOST NAME URL KEY CI API_URL; do
                eval \"echo $name=\\${$name-none}\"; done";
            let read = format!(". ./{file}; {print}");
            let read = sandbox.command("/bin/sh").args(["-c", &read]);
            let read = read.current_dir(&project).assert().code(0);
            let read = String::from_utf8(read.get_output().stdout.clone()).unwrap();
            assert_eq!(read, sandbox.in_exec(&project, flags, print), "{file}");
        }
    };
    assert_files();

    fs::remove_file(project.join(".env.test")).unwrap();
    let attached = sandbox.data(&project, &["attach"]);
    let file = |path: &str, namespace: &str, variant: Option<&str>, action: &str| json!({"path": path, "namespace": namespace, "variant": variant, "action": action});
    let expected = json!([
        file(".env", "root", None, "kept"),
        file(".env.test", "root", Some("test"), "written"),
        file("web/.env", "web", None, "kept"),
    ]);
    assert_eq!(attached["env_files"], expected);

    sandbox
        .wtctl_in(&project, &["rotate", "PORT"])
        .code(0)
        .stdout_eq(str![[r#"
rotated in environment [..]: root.PORT, root.test.PORT
wrote the variables of root to .env
wrote the variables of root.test to .env.test
wrote the variables of web to web/.env
running programs keep the old values until they are started again

"#]]);
    assert_files();
}

#[test]
fn rotate_and_status_know_the_variants() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    let web = |port: &str, variants: &str| {
        format!(
            "project: w8n3r6ty\nnamespaces: {{web: {{path: web, \
             variables: {{PORT: {port}, KEY: {{generate: text}}}}, variants: {{{variants}}}}}}}\n"
        )
    };
    let generated = "{generate: port}";
    let of_test = "test: {variables: {PORT: {generate: port}}}";
    let project = sandbox.attached(&web(generated, of_test));
    let first = sandbox.ports_of_web(&project);
    let _used = first.map(listen);
    let key = || sandbox.in_exec(&project, &["--namespace", "web"], "echo $KEY");
    let first_key = key();

    let rotate = ["rotate", "PORT", "--namespace", "web"];
    let rotated = sandbox.data(&project, &rotate);
    let default = json!({"namespace": "web", "variant": null, "name": "PORT"});
    let test = json!({"namespace": "web", "variant": "test", "name": "PORT"});
    assert_eq!(rotated["rotated"], json!([default, test]));
    let second = sandbox.ports_of_web(&project);
    assert!(second[0] != first[0] && second[1] != first[1]);
    assert_eq!(key(), first_key);
    assert_eq!(
        sandbox.data(&project, &["status"])["ports"],
        json!([
            {"namespace": "web", "variant": null, "name": "PORT", "port": second[0]},
            {"namespace": "web", "variant": "test", "name": "PORT", "port": second[1]},
        ])
    );

    // The variant now shares the port, and its own one is left behind.
    write(&project, &web(generated, "test: {}"));
    assert_eq!(sandbox.ports_of_web(&project), [second[0]; 2]);
    let leftovers = &sandbox.data(&project, &["status"])["leftovers"];
    assert_eq!(*leftovers, json!([test]));
    sandbox
        .wtctl_in(&project, &["status"])
        .code(0)
        .stdout_eq(str![[r#"
[DIR]/app (main) is attached to environment [..]
web.PORT has the port [..]
web.test.PORT has the port [..]
the config no longer asks for web.test.PORT; run `wtctl rotate PORT --namespace web` to remove its value, which also replaces web.PORT

"#]]);
    // It is still there when the variant asks for it again.
    write(&project, &web(generated, of_test));
    assert_eq!(sandbox.ports_of_web(&project), second);

    // Only the variant has a generator, so the default value is the one that is left behind.
    write(&project, &web("3000", of_test));
    let rotated = sandbox.data(&project, &rotate);
    assert_eq!(rotated["rotated"], json!([test]));
    assert_eq!(rotated["removed"], json!([default]));

    sandbox
        .wtctl_in(&project, &["rotate", "HOST", "--namespace", "web"])
        .code(1)
        .stderr_eq(str![[r#"
error[not_generated]: there is no variable web.HOST in the config; in this namespace, these can be rotated: KEY, PORT

"#]]);
    let refused = sandbox.wtctl_in(&project, &["rotate", "--variant", "test", "--json"]);
    let refused = refused.code(2).get_output().stdout.clone();
    let refused: Value = serde_json::from_slice(&refused).unwrap();
    assert_eq!(refused["error"]["code"], "usage");
}
