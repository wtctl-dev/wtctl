//! Databases on a real Postgres server.
//!
//! The server is the one that `psql` reaches, at `127.0.0.1` and as a superuser. It has
//! to ask for passwords. `scripts/test-postgres.sh` sets all of this up.

mod postgres_server;
#[expect(dead_code, reason = "each test file uses only a part of it")]
mod sandbox;

use std::fs::{self, Permissions};
use std::io::{self, BufRead, BufReader, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::thread;

use serde_json::Value;
use snapbox::cmd::{Command, OutputAssert, cargo_bin};

use postgres_server::{OnTheServer, admin, real_psql};
use sandbox::{Sandbox, Server};

const DEV: &str = "dev: {kind: postgres}";

/// A repository of a project of its own, and all that the project has on the server.
struct World {
    sandbox: Sandbox,
    _server: Server,
    project: PathBuf,
    on_the_server: OnTheServer,
}

impl World {
    fn new(resources: &str) -> Self {
        let sandbox = Sandbox::new();
        symlink(real_psql(), sandbox.bin().join("psql")).unwrap();
        let server = sandbox.serve(&[]);
        let world = Self {
            project: sandbox.repository("app", "main"),
            on_the_server: OnTheServer::new(),
            sandbox,
            _server: server,
        };
        world.write(resources);
        world
    }

    /// Writes the config, which is not committed, so that the file itself is in force.
    fn write(&self, resources: &str) {
        // The tests of the app get the database `test`, if there is one.
        let variants = if resources.contains("test:") {
            "variants: {test: {variables: {DATABASE_URL: '${resource.test.URL}'}}}\n"
        } else {
            ""
        };
        let config = format!(
            "project: {}\nnamespace: api\nresources: {{{resources}}}\n\
             variables: {{DATABASE_URL: '${{resource.dev.URL}}'}}\n\
             {variants}",
            self.on_the_server.project
        );
        fs::write(self.project.join("wtctl.yaml"), config).unwrap();
    }

    fn command(&self, folder: &Path, args: &[&str]) -> Command {
        let command = self.sandbox.command(cargo_bin!("wtctl"));
        command.current_dir(folder).args(args)
    }

    fn wtctl(&self, args: &[&str]) -> OutputAssert {
        self.command(&self.project, args).assert()
    }

    fn attach(&self) {
        self.wtctl(&["attach"]).code(0);
    }

    fn output(&self, name: &str) -> String {
        let print = format!("printf %s \"${name}\"");
        let args = ["exec", "/bin/sh", "-c", &print];
        stdout(&self.wtctl(&args).code(0))
    }

    /// Runs a statement as the app of the worktree does.
    fn app(&self, folder: &Path, sql: &str) -> OutputAssert {
        let run = "exec psql -XqAtw \"$DATABASE_URL\" -c \"$1\"";
        let args = ["exec", "/bin/sh", "-c", run, "sh", sql];
        self.command(folder, &args).assert()
    }

    fn databases(&self) -> Vec<String> {
        self.on_the_server.databases()
    }

    fn roles(&self) -> Vec<String> {
        self.on_the_server.roles()
    }

    fn assert_nothing_is_left(&self) {
        self.on_the_server.assert_nothing_is_left();
    }

    /// The only database, which has the name of the only role.
    fn only(&self) -> String {
        let [database] = self.databases().try_into().unwrap();
        assert_eq!(self.roles(), [database.as_str()]);
        database
    }

    /// Creates another superuser, whose password is `few`.
    fn user(&self, rights: &str) -> String {
        let user = format!("test_{}", self.on_the_server.project);
        admin(&format!("CREATE ROLE {user} LOGIN {rights} PASSWORD 'few'"));
        user
    }

    /// Lets `psql` work this many times, and fail from then on.
    fn cut_psql_short_after(&self, runs: usize) {
        let [program, left] = ["psql", "left"].map(|name| self.sandbox.bin().join(name));
        fs::write(&left, format!("{runs}\n")).unwrap();
        fs::remove_file(&program).unwrap();
        // The sandbox has no programs, so all of this is built into the shell.
        let script = format!(
            "#!/bin/sh\nread -r n < '{left}'\n\
             if [ \"$n\" = 0 ]; then echo 'cut short' >&2; exit 1; fi\n\
             echo $((n - 1)) > '{left}'\nexec '{psql}' \"$@\"\n",
            left = left.display(),
            psql = real_psql().display(),
        );
        fs::write(&program, script).unwrap();
        fs::set_permissions(&program, Permissions::from_mode(0o755)).unwrap();
    }
}

fn stdout(output: &OutputAssert) -> String {
    String::from_utf8(output.get_output().stdout.clone()).unwrap()
}

fn stderr(output: &OutputAssert) -> String {
    String::from_utf8(output.get_output().stderr.clone()).unwrap()
}

/// Fails unless each of `words` is in what the command said on standard error.
fn assert_says(output: &OutputAssert, words: &[&str]) {
    let said = stderr(output);
    for word in words {
        assert!(said.contains(word), "{word}\n{said}");
    }
}

/// A port of `127.0.0.1` where nothing listens.
fn closed_port() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.local_addr().unwrap().port().to_string()
}

#[test]
fn a_database_lives_as_long_as_its_environment() {
    let world = World::new(DEV);
    world.sandbox.commit(&world.project);
    let linked = world.sandbox.path.join("linked");
    let args = ["worktree", "add", "--quiet", linked.to_str().unwrap()];
    world.sandbox.git(&world.project, &args);
    world.attach();
    world.command(&linked, &["attach"]).assert().code(0);
    assert_eq!(world.databases().len(), 2);
    assert_eq!(world.databases(), world.roles());

    let app = |sql: &str| world.app(&world.project, sql);
    app("CREATE TABLE visits AS SELECT 7 AS count").code(0);
    let elsewhere = world.app(&linked, "SELECT count FROM visits").code(1);
    assert_says(&elsewhere, &["visits"]);

    let old = world.output("DATABASE_URL");
    world.wtctl(&["rotate"]).code(0);
    assert_eq!(stdout(&app("SELECT count FROM visits").code(0)), "7\n");
    let refused = Command::new(real_psql()).args(["-Xw", "-d", &old, "-c", "SELECT 1"]);
    let refused = refused.env_remove("PGPASSWORD").assert().code(2);
    assert_says(&refused, &["password authentication failed"]);

    // The server stays the same, and the database is made anew.
    let port = std::env::var("PGPORT").unwrap_or_else(|_| "5432".to_owned());
    world.write(&format!(
        "dev: {{kind: postgres, server: {{port: {port}}}}}"
    ));
    world.sandbox.commit(&world.project);
    world.attach();
    assert_says(&app("SELECT count FROM visits").code(1), &["visits"]);

    world.wtctl(&["detach", "--yes"]).code(0).stderr_eq("");
    assert_eq!(world.databases().len(), 1);
    let detach = world.command(&linked, &["detach", "--yes"]);
    detach.assert().code(0).stderr_eq("");
    world.assert_nothing_is_left();
}

/// A script that is not safe to run twice would fail the second `attach`.
#[test]
fn a_hook_fills_the_database_of_each_worktree() {
    let world = World::new(DEV);
    let hook = world.project.join(".wtctl/hooks/after-create");
    fs::create_dir_all(&hook).unwrap();
    for (name, sql) in [
        ("10-migrate.sh", "CREATE TABLE visits (branch text)"),
        ("20-seed.sh", "INSERT INTO visits VALUES ('$WTCTL_BRANCH')"),
    ] {
        let psql = world.sandbox.bin().join("psql");
        let run = format!(
            "exec {} -Xqw \"$DATABASE_URL\" -c \"{sql}\"",
            psql.display()
        );
        fs::write(hook.join(name), format!("#!/bin/sh\n{run}\n")).unwrap();
        fs::set_permissions(hook.join(name), Permissions::from_mode(0o755)).unwrap();
    }
    world.sandbox.commit(&world.project);
    let linked = world.sandbox.path.join("linked");
    let args = ["worktree", "add", "--quiet", linked.to_str().unwrap()];
    world.sandbox.git(&world.project, &args);

    for (worktree, branch) in [(&world.project, "main\n"), (&linked, "linked\n")] {
        for _ in 0..2 {
            world.command(worktree, &["attach"]).assert().code(0);
        }
        let rows = world.app(worktree, "SELECT branch FROM visits").code(0);
        assert_eq!(stdout(&rows), branch);
    }
}

#[test]
fn a_database_that_is_gone_is_named_although_an_env_file_fails() {
    let world = World::new(DEV);
    world.attach();
    let config = format!(
        "project: {}\nnamespace: api\nenv_files: [.env]\n",
        world.on_the_server.project
    );
    fs::write(world.project.join("wtctl.yaml"), config).unwrap();
    fs::create_dir(world.project.join(".env")).unwrap();
    let failed = world.wtctl(&["attach"]).code(1);
    let gone = "warning: the resource api.dev was removed";
    assert_says(&failed, &["error[environment_file_failed]", gone]);
    world.assert_nothing_is_left();
}

#[test]
fn an_environment_can_have_two_databases_and_an_app_can_make_more() {
    let world = World::new("dev: {kind: postgres}, test: {kind: postgres}");
    world.attach();
    assert_eq!(world.databases().len(), 2);
    assert_eq!(world.databases(), world.roles());
    let name = |flags: &[&str]| {
        let run = "exec psql -XqAtw \"$DATABASE_URL\" -c 'SELECT current_database()'";
        let args = [&["exec"], flags, &["/bin/sh", "-c", run]].concat();
        stdout(&world.wtctl(&args).code(0)).trim().to_owned()
    };
    let [dev, test] = [name(&[]), name(&["--variant", "test"])];
    assert_eq!(world.databases(), [dev, test]);

    let extra = format!("test_{}", world.on_the_server.project);
    let app = |sql: &str| world.app(&world.project, sql).code(0);
    app(&format!("CREATE DATABASE {extra}"));
    app("CREATE EXTENSION hstore");

    // The role stays because of it. The rebuilt database gets the same role.
    let port = std::env::var("PGPORT").unwrap_or_else(|_| "5432".to_owned());
    world.write(&format!(
        "dev: {{kind: postgres, server: {{port: {port}}}}}"
    ));
    let attached = world.wtctl(&["attach"]).code(0);
    let role = world.roles().try_into();
    let [role]: [String; 1] = role.unwrap();
    assert_says(&attached, &["warning: ", &role, &extra]);
    app("SELECT 1");

    let detached = world.wtctl(&["detach", "--yes"]).code(0);
    assert_says(&detached, &["warning: ", &role, &extra]);
    assert_eq!(world.databases(), [extra]);
    assert_eq!(world.roles(), [role]);
}

#[test]
fn a_database_that_was_begun_is_finished() {
    let world = World::new(DEV);
    // It is checked, planned, and gets its role and then its database. At last, it is
    // tried out.
    for runs in 2..5 {
        world.cut_psql_short_after(runs);
        let failed = world.wtctl(&["attach"]).code(1);
        assert_says(&failed, &["error[resource_failed]", "cut short"]);
        assert_eq!(world.roles().len(), usize::from(runs > 2), "{runs}");
        assert_eq!(world.databases().len(), usize::from(runs > 3), "{runs}");

        world.cut_psql_short_after(100);
        world.attach();
        world.app(&world.project, "SELECT 1").code(0);
        world.only();
        world.wtctl(&["detach", "--yes"]).code(0).stderr_eq("");
        world.assert_nothing_is_left();
    }
}

#[test]
fn a_database_is_removed_although_an_app_uses_it() {
    let world = World::new(DEV);
    world.attach();
    let mut app = Connected::to(&world.output("DATABASE_URL"));
    world.wtctl(&["detach", "--yes"]).code(0).stderr_eq("");
    world.assert_nothing_is_left();
    assert!(!app.answers());
}

#[test]
fn a_database_that_is_gone_is_no_problem() {
    let world = World::new(DEV);
    world.attach();
    admin(&format!("DROP DATABASE \"{}\"", world.only()));
    world.wtctl(&["detach", "--yes"]).code(0).stderr_eq("");
    world.assert_nothing_is_left();
}

#[test]
fn cleanup_finds_the_server_from_another_shell() {
    let world = World::new(DEV);
    world.sandbox.commit(&world.project);
    let linked = world.sandbox.path.join("linked");
    let args = ["worktree", "add", "--quiet", linked.to_str().unwrap()];
    world.sandbox.git(&world.project, &args);
    let attached = world.command(&linked, &["attach", "--json"]).assert();
    let attached: Value = serde_json::from_str(&stdout(&attached.code(0))).unwrap();
    let id = attached["data"]["environment"].as_str().unwrap();
    fs::remove_dir_all(&linked).unwrap();

    // An address counts more than a host, for `psql`.
    let services = world.sandbox.path.join("services");
    fs::write(&services, "[other]\nhostaddr=127.0.0.9\n").unwrap();
    let cleanup = world.command(&world.project, &["cleanup", "--yes", id]);
    let cleanup = cleanup.env("PGSERVICE", "other");
    let cleanup = cleanup.env("PGSERVICEFILE", services);
    let cleanup = cleanup.env("PGPORT", closed_port()).env("PGUSER", "nobody");
    let cleanup = cleanup.env_remove("PGHOST").assert().code(0);
    cleanup.stderr_eq("");
    world.assert_nothing_is_left();
}

/// `psql` goes to the address, and only calls the server by the name.
#[test]
fn the_address_of_the_shell_counts_more_than_its_host() {
    let world = World::new(DEV);
    let attach = world.command(&world.project, &["attach"]);
    let attach = attach.env("PGHOST", "db.invalid");
    attach.env("PGHOSTADDR", "127.0.0.1").assert().code(0);
    world.app(&world.project, "SELECT 1").code(0);
}

#[test]
fn a_new_database_has_nothing_of_the_template_of_the_server() {
    let world = World::new(DEV);
    let template = |sql: &str| {
        let psql = Command::new(real_psql()).args(["-Xqw", "-d", "template1", "-c", sql]);
        psql.assert().code(0);
    };
    template(&format!(
        "CREATE TABLE stray_{} ()",
        world.on_the_server.project
    ));
    let attached = world.wtctl(&["attach"]);
    let tables = "SELECT count(*) FROM pg_tables WHERE schemaname = 'public'";
    let tables = world.app(&world.project, tables);
    // All tests share it, so the table goes before anything can fail.
    template(&format!("DROP TABLE stray_{}", world.on_the_server.project));
    attached.code(0);
    assert_eq!(stdout(&tables.code(0)), "0\n");
}

#[test]
fn a_server_that_cannot_be_used_leaves_the_worktree_unattached() {
    let world = World::new(DEV);
    let port = closed_port();
    let user = world.user("NOSUPERUSER");
    for (variables, words) in [
        (
            [("PGPORT", port.as_str()), ("PGPASSWORD", "few")],
            [port.as_str(), "connection"],
        ),
        (
            [("PGUSER", &user), ("PGPASSWORD", "few")],
            [&user, "not a superuser"],
        ),
        (
            [("PGUSER", &user), ("PGPASSWORD", "")],
            ["no password supplied", "psql"],
        ),
    ] {
        let attach = world.command(&world.project, &["attach"]).envs(variables);
        let failed = attach.assert().code(1);
        assert_says(&failed, &["error[resource_failed]"]);
        assert_says(&failed, &words);
        assert!(!world.project.join(".wtctl").exists());
    }
    assert_eq!(world.databases(), [""; 0]);
}

#[test]
fn a_server_that_is_gone_is_named_on_removal() {
    let world = World::new(DEV);
    world.attach();
    let name = world.only();
    world.cut_psql_short_after(0);
    let detached = world.wtctl(&["detach", "--yes"]).code(0);
    let [host, port] = ["PGHOST", "PGPORT"].map(|name| std::env::var(name).unwrap_or_default());
    assert_says(&detached, &["warning: ", &name, &host, &port, "cut short"]);
    assert!(!world.project.join(".wtctl").exists());
}

#[test]
fn a_password_that_the_server_refuses_is_not_shown() {
    let world = World::new(DEV);
    let user = world.user("SUPERUSER");
    let server = format!("server: {{user: {user}, password: '${{shell.ADMIN}}'}}");
    world.write(&format!("dev: {{kind: postgres, {server}}}"));
    let run = |args: &[&str]| {
        let command = world.command(&world.project, args).env("ADMIN", "few");
        command.assert()
    };
    run(&["attach"]).code(0);

    // It can connect, and change nothing.
    admin(&format!(
        "ALTER ROLE {user} SET default_transaction_read_only = on"
    ));
    let failed = run(&["rotate"]).code(1);
    assert_says(&failed, &["error[resource_failed]", "read-only"]);
    let url = world.output("DATABASE_URL");
    let (_, password) = url.split_once("://").unwrap().1.split_once(':').unwrap();
    let (password, _) = password.split_once('@').unwrap();
    assert!(!stderr(&failed).contains(password));

    admin(&format!(
        "ALTER ROLE {user} RESET default_transaction_read_only"
    ));
    run(&["attach"]).code(0);
    world.app(&world.project, "SELECT 1").code(0);
}

/// Lets `psql` reach the server through a socket in `folder`, for port 1. Docker on macOS cannot
/// share the one that the server has in its container.
fn open_socket(folder: &Path) {
    let port = std::env::var("PGPORT").unwrap_or_else(|_| "5432".to_owned());
    let server = format!("127.0.0.1:{port}");
    let listener = UnixListener::bind(folder.join(".s.PGSQL.1")).unwrap();
    thread::spawn(move || {
        for psql in listener.incoming() {
            let psql = psql.unwrap();
            let server = TcpStream::connect(&server).unwrap();
            let (questions, to_server) = (psql.try_clone().unwrap(), server.try_clone().unwrap());
            // Either way ends when the other side hangs up.
            thread::spawn(move || {
                let _ = io::copy(&mut &questions, &mut &to_server);
                let _ = to_server.shutdown(Shutdown::Write);
            });
            thread::spawn(move || {
                let _ = io::copy(&mut &server, &mut &psql);
                let _ = psql.shutdown(Shutdown::Both);
            });
        }
    });
}

/// `psql` gets in through the socket. An app cannot, and finds no server at `localhost`.
#[test]
fn a_server_that_an_app_cannot_reach_is_an_error_of_attach() {
    let folder = tempfile::tempdir().unwrap();
    open_socket(folder.path());
    let world = World::new(DEV);
    let attach = world.command(&world.project, &["attach"]);
    let attach = attach.env("PGHOST", folder.path()).env("PGPORT", "1");
    let failed = attach.assert();
    let said = [
        "error[resource_failed]",
        "an app cannot connect",
        "localhost:1",
    ];
    assert_says(&failed.code(1), &said);
}

/// An app that keeps its connection open.
struct Connected {
    psql: Child,
    answers: BufReader<std::process::ChildStdout>,
}

impl Connected {
    #[expect(
        clippy::disallowed_methods,
        reason = "snapbox cannot run a program in the background"
    )]
    fn to(url: &str) -> Self {
        let mut psql = std::process::Command::new(real_psql())
            .args(["-XqAtw", "-d", url])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let answers = BufReader::new(psql.stdout.take().unwrap());
        let mut connected = Self { psql, answers };
        assert!(connected.answers());
        connected
    }

    fn answers(&mut self) -> bool {
        let stdin = self.psql.stdin.as_mut().unwrap();
        let mut answer = String::new();
        // When `psql` has ended already, there is nobody to write to.
        let _ = stdin.write_all(b"SELECT 'here';\n");
        self.answers.read_line(&mut answer).unwrap();
        answer == "here\n"
    }
}

impl Drop for Connected {
    fn drop(&mut self) {
        let _ = self.psql.kill();
        let _ = self.psql.wait();
    }
}
