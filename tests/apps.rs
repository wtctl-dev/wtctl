//! Real apps, in two worktrees at once, from `wtctl attach` to `wtctl detach`.
//!
//! An app is a folder in `apps`, with its config and hooks as a user would commit them. All of
//! them offer the same: `GET /notes` answers with the notes, one on each line, and `POST /notes`
//! adds one. A new database holds the note `seeded`. The test suite of an app fails unless its
//! database has only what it wrote itself, which is the name that `SUITE` gives it. When `MEETING`
//! names a folder, it leaves a file with that name there, and waits until there are as many as
//! `SUITES` says before it looks.
//!
//! The folder `monorepo` is no app. It has what two of them need to share a repository.
//!
//! They need `psql` and their toolchains, and either a Postgres server that `psql` reaches as a
//! superuser, or Docker with Docker Compose. `scripts/test-apps.sh` brings the server.

#[expect(dead_code, reason = "each test file uses only a part of it")]
mod docker_engine;
mod postgres_server;
#[expect(dead_code, reason = "each test file uses only a part of it")]
mod sandbox;

use std::ffi::{OsStr, OsString};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::os::unix::fs::symlink;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use snapbox::cmd::{Command, OutputAssert, cargo_bin};
use wtctl_model::Id;

use docker_engine::OnTheEngine;
use postgres_server::OnTheServer;
use sandbox::{Sandbox, Server};

/// Long enough for a slow machine, because only a test that fails waits for all of it.
const PATIENCE: Duration = Duration::from_secs(60);

#[test]
fn django() {
    works_in_two_worktrees::<OnTheServer>(&Repository {
        sources: &[Source {
            app: "django",
            target: ".",
        }],
        prepare: None,
        apps: &[DJANGO],
        belongings: 1,
    });
}

#[test]
fn phoenix() {
    works_in_two_worktrees::<OnTheServer>(&Repository {
        sources: &[Source {
            app: "phoenix",
            target: ".",
        }],
        prepare: Some(Prepare {
            script: "mix deps.get && mix compile && MIX_ENV=test mix compile",
            shows_work: Some("==> "),
        }),
        apps: &[PHOENIX],
        belongings: 2,
    });
}

#[test]
fn express() {
    works_in_two_worktrees::<OnTheEngine>(&Repository {
        sources: &[Source {
            app: "express",
            target: ".",
        }],
        prepare: Some(Prepare {
            script: "npm ci",
            // Nothing in a worktree installs what is missing, so the hooks fail without the copy.
            shows_work: None,
        }),
        apps: &[EXPRESS],
        // A container, a network and a volume.
        belongings: 3,
    });
}

#[test]
fn monorepo() {
    works_in_two_worktrees::<OnTheEngine>(&Repository {
        sources: &[
            Source {
                app: "django",
                target: "apps/api",
            },
            Source {
                app: "express",
                target: "apps/web",
            },
            Source {
                app: "monorepo",
                target: ".",
            },
        ],
        prepare: Some(Prepare {
            script: "cd apps/web && npm ci",
            shows_work: None,
        }),
        apps: &[
            App {
                namespace: Some("api"),
                folder: "apps/api",
                ..DJANGO
            },
            App {
                namespace: Some("web"),
                folder: "apps/web",
                asks_the_first: Some(
                    "exec node -e 'fetch(`${process.env.API_URL}/notes`)
                        .then((answer) => answer.text())
                        .then((notes) => process.stdout.write(notes))'",
                ),
                ..EXPRESS
            },
        ],
        // Both apps use the one server.
        belongings: 3,
    });
}

const DJANGO: App = App {
    namespace: None,
    folder: ".",
    start: "exec uv run --no-sync manage.py runserver --noreload \"$PORT\"",
    test: "exec uv run --no-sync manage.py test --noinput",
    variant: None,
    asks_the_first: None,
    unset: &["PYTHONSAFEPATH", "UV_PROJECT_ENVIRONMENT"],
};

const PHOENIX: App = App {
    namespace: None,
    folder: ".",
    start: "exec mix phx.server",
    test: "exec mix test",
    variant: Some("test"),
    asks_the_first: None,
    unset: &[
        "MIX_BUILD_PATH",
        "MIX_BUILD_ROOT",
        "MIX_DEPS_PATH",
        "MIX_ENV",
        "MIX_EXS",
        "MIX_QUIET",
        "MIX_TARGET",
    ],
};

const EXPRESS: App = App {
    namespace: None,
    folder: ".",
    // Without the variables, the app has only its env file.
    start: "exec env -u PORT -u DATABASE_URL npm start",
    test: "exec npm test",
    variant: Some("test"),
    asks_the_first: None,
    unset: &[
        "DOTENV_CONFIG_OVERRIDE",
        "DOTENV_CONFIG_PATH",
        "NODE_TEST_CONTEXT",
    ],
};

struct Repository {
    /// A file takes the place of one that an earlier source has brought.
    sources: &'static [Source],
    prepare: Option<Prepare>,
    apps: &'static [App],
    /// How many things each worktree gets from wtctl where the services are.
    belongings: usize,
}

struct Source {
    /// A folder in `apps`.
    app: &'static str,
    /// The folder in the repository that it is copied to.
    target: &'static str,
}

struct App {
    /// Without one, it is the root namespace.
    namespace: Option<&'static str>,
    folder: &'static str,
    /// Both are run by a shell in that folder, with the variables of the app.
    start: &'static str,
    test: &'static str,
    /// The variant that the tests run with.
    variant: Option<&'static str>,
    /// Prints the notes that the first app of the repository gives to this one.
    asks_the_first: Option<&'static str>,
    /// Variables of the person who runs the test that would lead the toolchain out of the
    /// worktree, keep it from finding the app, or hide what the scenario looks for.
    unset: &'static [&'static str],
}

/// What brings the dependencies into the main checkout, from where the setting `copy` takes them.
struct Prepare {
    script: &'static str,
    /// The toolchain prints this for each dependency that it compiles, which it would also do in
    /// a worktree without telling anybody.
    shows_work: Option<&'static str>,
}

/// Where wtctl creates the services of an app. All that a project has there goes with the value,
/// also when the test fails.
trait Services {
    /// Makes a project that no other test has.
    fn new() -> Self;
    fn project(&self) -> &Id;
    fn belongings(&self) -> Vec<String>;
    fn assert_nothing_is_left(&self);
}

impl Services for OnTheServer {
    fn new() -> Self {
        Self::new()
    }

    fn project(&self) -> &Id {
        &self.project
    }

    fn belongings(&self) -> Vec<String> {
        self.databases()
    }

    fn assert_nothing_is_left(&self) {
        self.assert_nothing_is_left();
    }
}

impl Services for OnTheEngine {
    fn new() -> Self {
        Self::new()
    }

    fn project(&self) -> &Id {
        &self.project
    }

    fn belongings(&self) -> Vec<String> {
        self.all().into_iter().map(|(_, line)| line).collect()
    }

    fn assert_nothing_is_left(&self) {
        self.assert_nothing_is_left();
    }
}

fn works_in_two_worktrees<S: Services>(repository: &Repository) {
    let project = Project::<S>::new(repository);
    let worktrees = ["one", "two"].map(|name| project.worktree(name));
    let [in_one, in_two] = worktrees.each_ref().map(|worktree| {
        let apps = repository.apps.iter();
        apps.map(|app| Place { worktree, app }).collect::<Vec<_>>()
    });
    let places: Vec<_> = in_one.iter().chain(&in_two).collect();

    let attached = at_once(&worktrees, |worktree| worktree.wtctl(&["attach"]).code(0));
    let belongings = project.services.belongings();
    let expected = 2 * repository.belongings;
    assert_eq!(belongings.len(), expected, "{belongings:?}");
    let mut running = at_once(&places, |place| place.start());
    for app in &running {
        assert_eq!(app.notes(), "seeded\n", "{}", app.name);
    }
    for app in &running {
        app.add(&app.name);
    }
    running.iter().for_each(Running::assert_own_notes);
    for places in [&in_one, &in_two] {
        for place in places {
            if let Some(script) = place.app.asks_the_first {
                let answer = place.exec(None, script).assert().code(0);
                answer.stdout_eq(own_notes(&places[0].name()));
            }
        }
    }

    let meeting = project.sandbox.path.join("meeting");
    fs::create_dir(&meeting).unwrap();
    let tested = at_once(&places, |place| {
        let command = place.exec(place.app.variant, place.app.test);
        let command = command
            .env("MEETING", &meeting)
            .env("SUITE", place.name())
            .env("SUITES", places.len().to_string());
        command.assert().code(0)
    });
    if let Some(shows_work) = repository.prepare.as_ref().and_then(|p| p.shows_work) {
        for output in attached.iter().chain(&tested).map(printed) {
            assert!(!output.contains(shows_work), "{output}");
        }
    }
    for place in &places {
        let name = place.name();
        let came = meeting.join(&name).exists();
        assert!(came, "the suite of {name} did not come to the meeting");
    }
    running.iter().for_each(Running::assert_own_notes);
    assert_eq!(project.services.belongings(), belongings);

    let [one, two] = &worktrees;
    let running_in_two = running.split_off(in_one.len());
    drop(running);
    one.wtctl(&["detach", "--yes"]).code(0).stderr_eq("");
    running_in_two.iter().for_each(Running::assert_own_notes);
    drop(running_in_two);
    two.wtctl(&["detach", "--yes"]).code(0).stderr_eq("");
    project.services.assert_nothing_is_left();
}

/// What an app answers when nobody else has written into its database.
fn own_notes(name: &str) -> String {
    format!("seeded\n{name}\n")
}

fn printed(output: &OutputAssert) -> String {
    let output = output.get_output();
    [&output.stdout, &output.stderr]
        .map(|stream| String::from_utf8_lossy(stream))
        .concat()
}

/// Does the same with each of them at the same time.
fn at_once<I: Sync, T: Send>(items: &[I], run: impl Fn(&I) -> T + Sync) -> Vec<T> {
    let run = &run;
    thread::scope(|scope| {
        let threads: Vec<_> = items
            .iter()
            .map(|item| scope.spawn(move || run(item)))
            .collect();
        let results = threads.into_iter().map(|thread| thread.join().unwrap());
        results.collect()
    })
}

/// A repository with apps, with a server of wtctl that knows only this one.
struct Project<S> {
    services: S,
    _server: Server,
    sandbox: Sandbox,
    checkout: PathBuf,
    apps: &'static [App],
}

impl<S: Services> Project<S> {
    fn new(repository: &Repository) -> Self {
        let services = S::new();
        let sandbox = Sandbox::new();
        // The steps of hooks call it.
        symlink(cargo_bin!("wtctl"), sandbox.bin().join("wtctl")).unwrap();
        let checkout = sandbox.repository("main", "main");
        let apps = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/apps");
        for Source { app, target } in repository.sources {
            copy_app(&sandbox, &apps.join(app), &checkout.join(target));
        }

        let file = checkout.join("wtctl.yaml");
        let config = fs::read_to_string(&file).unwrap();
        let (project, rest) = config.split_once('\n').unwrap();
        assert!(project.starts_with("project: "), "{project}");
        let config = format!("project: {}\n{rest}", services.project());
        fs::write(&file, config).unwrap();
        sandbox.commit(&checkout);

        let project = Self {
            services,
            _server: sandbox.serve(&[]),
            sandbox,
            checkout,
            apps: repository.apps,
        };
        if let Some(prepare) = &repository.prepare {
            let main = project.folder(project.checkout.clone());
            let prepared = main.program("/bin/sh").args(["-c", prepare.script]);
            let output = printed(&prepared.assert().success());
            let shows_work = prepare.shows_work.unwrap_or_default();
            assert!(output.contains(shows_work), "{output}");
        }
        project
    }

    fn worktree(&self, name: &str) -> Worktree<'_> {
        let folder = self.sandbox.path.join(name);
        let args = ["worktree", "add", "--quiet", folder.to_str().unwrap()];
        self.sandbox.git(&self.checkout, &args);
        self.folder(folder)
    }

    fn folder(&self, folder: PathBuf) -> Worktree<'_> {
        Worktree {
            sandbox: &self.sandbox,
            folder,
            apps: self.apps,
        }
    }
}

/// Copies the files of an app, without what somebody has built there, because the test would find
/// it done already.
fn copy_app(sandbox: &Sandbox, source: &Path, target: &Path) {
    let args = ["ls-files", "--cached", "--others", "--exclude-standard"];
    for file in sandbox.git(source, &args).lines() {
        let [from, to] = [source, target].map(|folder| folder.join(file));
        // Git also lists a file that is deleted, until the deletion is staged.
        if from.exists() {
            fs::create_dir_all(to.parent().unwrap()).unwrap();
            fs::copy(from, to).unwrap();
        }
    }
}

struct Worktree<'a> {
    sandbox: &'a Sandbox,
    folder: PathBuf,
    apps: &'static [App],
}

impl Worktree<'_> {
    fn command(&self, args: &[&str]) -> Command {
        self.program(cargo_bin!("wtctl")).args(args)
    }

    fn program(&self, program: impl AsRef<OsStr>) -> Command {
        let command = self
            .sandbox
            .command(program)
            .envs(self.toolchain())
            .current_dir(&self.folder);
        self.unset().fold(command, Command::env_remove)
    }

    fn wtctl(&self, args: &[&str]) -> OutputAssert {
        self.command(args).assert()
    }

    fn unset(&self) -> impl Iterator<Item = &'static str> {
        self.apps.iter().flat_map(|app| app.unset).copied()
    }

    /// Version managers find the programs of a toolchain through the home folder, and package
    /// managers keep their caches there. The files of wtctl stay in the sandbox, because
    /// the other variables name their places. One of these also hides the config of mise. What a
    /// toolchain writes into the folder for temporary files goes with the sandbox.
    fn toolchain(&self) -> [(&'static str, OsString); 4] {
        let [path, home] = ["PATH", "HOME"].map(|name| std::env::var_os(name).unwrap());
        let mise = std::env::var_os("MISE_CONFIG_DIR").unwrap_or_else(|| {
            let config = std::env::var_os("XDG_CONFIG_HOME")
                .map_or_else(|| Path::new(&home).join(".config"), PathBuf::from);
            config.join("mise").into()
        });
        let folders = std::iter::once(self.sandbox.bin()).chain(std::env::split_paths(&path));
        [
            ("PATH", std::env::join_paths(folders).unwrap()),
            ("HOME", home),
            ("MISE_CONFIG_DIR", mise),
            ("TMPDIR", self.sandbox.path.clone().into()),
        ]
    }
}

/// An app in one of the worktrees.
struct Place<'a> {
    worktree: &'a Worktree<'a>,
    app: &'static App,
}

impl Place<'_> {
    /// No other app of the test has this name.
    fn name(&self) -> String {
        let worktree = self.worktree.folder.file_name().unwrap().to_str().unwrap();
        match self.app.namespace {
            Some(namespace) => format!("{worktree}-{namespace}"),
            None => worktree.to_owned(),
        }
    }

    fn folder(&self) -> PathBuf {
        self.worktree.folder.join(self.app.folder)
    }

    fn args(&self, variant: Option<&'static str>) -> Vec<&'static str> {
        let namespace = self.app.namespace.map(|name| ["--namespace", name]);
        let variant = variant.map(|name| ["--variant", name]);
        let flags = [namespace, variant].into_iter().flatten().flatten();
        ["exec"].into_iter().chain(flags).collect()
    }

    fn exec(&self, variant: Option<&'static str>, script: &str) -> Command {
        self.worktree
            .command(&self.args(variant))
            .args(["/bin/sh", "-c", script])
            .current_dir(self.folder())
    }

    /// Starts the app, and returns once it takes connections.
    ///
    /// It ends when its input does, so that it does not outlive a test that was interrupted. A
    /// toolchain can start it as a child of its own, so the whole group is ended.
    #[expect(
        clippy::disallowed_methods,
        reason = "snapbox cannot run a program in the background, and an app does not say when it is ready"
    )]
    fn start(&self) -> Running {
        let port = self.exec(None, "printf %s \"$PORT\"").assert().code(0);
        let port = String::from_utf8(port.get_output().stdout.clone()).unwrap();

        let Worktree { sandbox, .. } = self.worktree;
        let log = sandbox.path.join(self.name()).with_extension("log");
        let output = File::create(&log).unwrap();
        let script = format!(
            "exec 3<&0 </dev/null\n(read -r _ <&3; kill -s KILL 0) &\nexec 3<&-\n{}",
            self.app.start
        );
        let mut command = std::process::Command::new(cargo_bin!("wtctl"));
        command
            .args(self.args(None))
            .args(["/bin/sh", "-c", &script])
            .envs(sandbox.env())
            .envs(self.worktree.toolchain())
            .current_dir(self.folder())
            .stdin(Stdio::piped())
            .stdout(output.try_clone().unwrap())
            .stderr(output)
            .process_group(0);
        for name in self.worktree.unset() {
            command.env_remove(name);
        }
        let process = command.spawn().unwrap();
        let mut running = Running {
            name: self.name(),
            process,
            port: port.parse().unwrap(),
        };
        let started = Instant::now();
        while running.connect().is_err() {
            let waits = running.process.try_wait().unwrap().is_none();
            assert!(
                waits && started.elapsed() < PATIENCE,
                "{} does not listen:\n{}",
                running.name,
                fs::read_to_string(&log).unwrap()
            );
            thread::sleep(Duration::from_millis(50));
        }
        running
    }
}

/// An app that runs, and does not outlive its test.
struct Running {
    name: String,
    process: Child,
    port: u16,
}

impl Running {
    fn connect(&self) -> std::io::Result<TcpStream> {
        TcpStream::connect(("127.0.0.1", self.port))
    }

    fn notes(&self) -> String {
        self.request("GET", "")
    }

    fn assert_own_notes(&self) {
        assert_eq!(self.notes(), own_notes(&self.name), "{}", self.name);
    }

    fn add(&self, note: &str) {
        self.request("POST", note);
    }

    /// Returns the body of the answer.
    fn request(&self, method: &str, body: &str) -> String {
        let mut stream = self.connect().unwrap();
        stream.set_read_timeout(Some(PATIENCE)).unwrap();
        let request = format!(
            "{method} /notes HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\
             Content-Type: text/plain\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        );
        stream.write_all(request.as_bytes()).unwrap();
        let mut answer = String::new();
        stream.read_to_string(&mut answer).unwrap();
        let (head, body) = answer.split_once("\r\n\r\n").unwrap();
        assert!(head.starts_with("HTTP/1.1 200 "), "{answer}");
        body.to_owned()
    }
}

impl Drop for Running {
    /// This closes the input of the app first.
    fn drop(&mut self) {
        let _ = self.process.wait();
    }
}
