//! Services of a Compose file on a real engine.
//!
//! The engine is the one that `docker` reaches. The tests use only small images, and remove
//! everything that they make there apart from those.
//!
//! What needs a database too also takes the feature `test-postgres`, `psql` and the image of
//! Postgres.

#[expect(dead_code, reason = "each test file uses only a part of it")]
mod sandbox;

use std::fmt::Write as _;
use std::fs;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::thread;
use std::time::Duration;

use serde_json::{Value, json};
use snapbox::cmd::{Command, OutputAssert, cargo_bin};
use wtctl_model::Id;

use sandbox::{Sandbox, Server, write_program};

const IMAGE: &str = "busybox:1.37";
const OLDER_IMAGE: &str = "busybox:1.36";
const LABEL: &str = "com.docker.compose.project";

/// A repository of a project of its own, and all that the project has on the engine, which
/// goes with it, also when the test fails.
struct World {
    sandbox: Sandbox,
    _server: Server,
    project: PathBuf,
    id: Id,
}

impl World {
    /// `stack` holds the settings of the resource apart from its kind and its file. In
    /// `compose`, `ID` stands for something that no other test has.
    fn new(stack: &str, variables: &str, compose: &str) -> Self {
        let sandbox = Sandbox::new();
        symlink(real_docker(), sandbox.bin().join("docker")).unwrap();
        let server = sandbox.serve(&[]);
        let mut random = [0; 8];
        getrandom::fill(&mut random).unwrap();
        let world = Self {
            project: sandbox.repository("app", "main"),
            id: Id::from_random(random),
            sandbox,
            _server: server,
        };
        world.configure(stack, variables);
        world.write("compose.yaml", compose);
        world
    }

    /// Writes the config, which is not committed, so that the file itself is in force.
    fn configure(&self, stack: &str, variables: &str) {
        let config = format!(
            "project: {}\nnamespace: api\ncopy: [.env]\n\
             resources: {{stack: {{kind: compose, file: compose.yaml{stack}}}}}\n\
             variables: {{COMPOSE_PROJECT_NAME: '${{resource.stack.PROJECT}}'{variables}}}\n",
            self.id
        );
        fs::write(self.project.join("wtctl.yaml"), config).unwrap();
    }

    fn write(&self, file: &str, text: &str) {
        self.write_in(&self.project, file, text);
    }

    fn write_in(&self, folder: &Path, file: &str, text: &str) {
        let file = folder.join(file);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text.replace("ID", &self.id.to_string())).unwrap();
    }

    /// Commits everything, and adds a worktree that has it.
    fn linked(&self) -> PathBuf {
        self.sandbox.commit(&self.project);
        let linked = self.sandbox.path.join("linked");
        let args = ["worktree", "add", "--quiet", linked.to_str().unwrap()];
        self.sandbox.git(&self.project, &args);
        linked
    }

    fn command(&self, folder: &Path, args: &[&str]) -> Command {
        let command = self.sandbox.command(cargo_bin!("wtctl"));
        // Docker looks for Compose there too, and the sandbox has another home folder.
        command
            .env("DOCKER_CONFIG", docker_config())
            .current_dir(folder)
            .args(args)
    }

    /// Starts wtctl, and does not wait for it.
    #[expect(
        clippy::disallowed_methods,
        reason = "snapbox cannot run a program in the background"
    )]
    fn spawn(&self, args: &[&str]) -> Child {
        let mut command = std::process::Command::new(cargo_bin!("wtctl"));
        command
            .envs(self.sandbox.env())
            .env("DOCKER_CONFIG", docker_config())
            .current_dir(&self.project)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        command.spawn().unwrap()
    }

    fn suspended(&self, folder: &Path) -> Value {
        let status = self.command(folder, &["status", "--json"]);
        let status = stdout(&status.assert().code(0));
        let mut status: Value = serde_json::from_str(&status).unwrap();
        status["data"]["suspended"].take()
    }

    fn wtctl(&self, args: &[&str]) -> OutputAssert {
        self.command(&self.project, args).assert()
    }

    fn output(&self, folder: &Path, name: &str) -> String {
        let print = format!("printf %s \"${name}\"");
        let args = ["exec", "/bin/sh", "-c", &print];
        stdout(&self.command(folder, &args).assert().code(0))
    }

    /// The Compose project of the environment that the worktree has.
    fn stack(&self, folder: &Path) -> String {
        self.output(folder, "COMPOSE_PROJECT_NAME")
    }

    /// All that the project has on the engine, each with its Compose project before it.
    fn on_the_engine(&self) -> Vec<(&'static str, String)> {
        let mut found = Vec::new();
        let label = format!("{{{{.Label \"{LABEL}\"}}}}");
        for (what, list, name) in [
            (
                "container",
                ["container", "ls", "--all"].as_slice(),
                "{{.ID}}",
            ),
            ("network", &["network", "ls"], "{{.Name}}"),
            ("volume", &["volume", "ls"], "{{.Name}}"),
        ] {
            let format = format!("{label} {name}");
            let listed = docker(&[list, &["--format", &format]].concat());
            found.extend(listed.lines().map(|line| (what, line.to_owned())));
        }
        let filter = format!("label={LABEL}");
        let list = [
            "image",
            "ls",
            "--all",
            "--quiet",
            "--no-trunc",
            "--filter",
            &filter,
        ];
        for image in docker(&list).lines() {
            let format = format!("{{{{index .Config.Labels \"{LABEL}\"}}}} {image}");
            // Another test can have removed it meanwhile.
            let inspect = real(&["image", "inspect", "--format", &format, image]);
            let inspected = inspect.output().unwrap();
            let line = String::from_utf8(inspected.stdout).unwrap();
            found.push(("image", line.trim().to_owned()));
        }
        found.retain(|(_, line)| line.contains(&self.id.to_string()));
        found.sort();
        found.dedup();
        found
    }

    /// Fails when wtctl has left anything.
    fn assert_nothing_is_left(&self) {
        let mut found = self.on_the_engine();
        found.retain(|(_, line)| line.starts_with("wtctl_"));
        assert_eq!(found, []);
    }
}

impl Drop for World {
    fn drop(&mut self) {
        // Containers come first, because they use all others.
        for (what, line) in self.on_the_engine() {
            let (_, name) = line.split_once(' ').unwrap();
            let args = [what, "rm", "--force", name];
            let _ = real(&args).output();
        }
    }
}

fn real_docker() -> PathBuf {
    let path = std::env::var_os("PATH").unwrap();
    let mut found = std::env::split_paths(&path).map(|folder| folder.join("docker"));
    let found = found.find(|program| program.is_file());
    found.expect("docker is installed")
}

fn docker_config() -> PathBuf {
    let config = std::env::var_os("DOCKER_CONFIG").map(PathBuf::from);
    config.unwrap_or_else(|| Path::new(&std::env::var_os("HOME").unwrap()).join(".docker"))
}

fn real(args: &[&str]) -> Command {
    Command::new(real_docker()).args(args)
}

/// Runs `docker` as the developer does.
fn docker(args: &[&str]) -> String {
    let output = real(args).output().unwrap();
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{args:?}\n{error}");
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

/// The ID of the container of a service, whether it runs or not.
fn container(stack: &str, service: &str) -> String {
    let [project, service] = [
        format!("label={LABEL}={stack}"),
        format!("label=com.docker.compose.service={service}"),
    ];
    let list = ["container", "ls", "--all", "--quiet", "--filter"];
    docker(&[&list[..], &[&project, "--filter", &service]].concat())
}

fn inspect(container: &str, format: &str) -> String {
    docker(&["container", "inspect", "--format", format, container])
}

fn is_running(container: &str) -> bool {
    inspect(container, "{{.State.Running}}") == "true"
}

/// What a service has for the variable `VALUE`.
fn value(stack: &str, service: &str) -> String {
    let environment = inspect(&container(stack, service), "{{json .Config.Env}}");
    let environment: Vec<String> = serde_json::from_str(&environment).unwrap();
    let mut values = environment.iter().filter_map(|v| v.strip_prefix("VALUE="));
    values.next().unwrap_or_default().to_owned()
}

/// Asks the web server at a port of this machine for a file.
fn get(port: &str, file: &str) -> Option<String> {
    let mut stream = TcpStream::connect(format!("127.0.0.1:{port}")).ok()?;
    write!(stream, "GET /{file} HTTP/1.0\r\n\r\n").unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).ok()?;
    let (head, body) = answer.split_once("\r\n\r\n")?;
    head.contains("200 OK").then(|| body.trim().to_owned())
}

/// A web server in a container, which has the files of its volume. It answers as soon as it
/// is healthy.
fn web(image: &str, more: &str) -> String {
    format!(
        "{{image: '{image}', init: true, command: httpd -f -p 80 -h /data, volumes: ['data:/data'], \
         healthcheck: {{test: nc -z 127.0.0.1 80, interval: 1s}}{more}}}"
    )
}

/// It has no network, because Docker has room for few, and every test would take one.
fn sleeper(more: &str) -> String {
    format!("{{image: '{IMAGE}', init: true, network_mode: none, command: sleep 1000{more}}}")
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

#[test]
fn services_live_as_long_as_their_environment() {
    let compose = |image: &str, others: &str| {
        let fixed = ", container_name: shop-ID, ports: ['127.0.0.1::80']";
        let logs = "{image: 'busybox:1.37', init: true, environment: {VALUE: '${TOKEN:-none}'}, \
                    command: 'sh -c \"cat /init/name; exec sleep 1000\"', volumes: ['./init:/init']}";
        format!(
            "services:\n  web: {}\n  names: {logs}\n{others}\
             volumes: {{data: {{name: shop-data-ID}}}}\n",
            web(image, fixed)
        )
    };
    let stack = ", ports: {web: {service: web, port: 80}}, environment: {TOKEN: '${TOKEN}'}";
    let variables = ", WEB: '${resource.stack.ports.web}', TOKEN: {generate: text}";
    let world = World::new(stack, variables, &compose(OLDER_IMAGE, ""));
    world.write("init/name", "first\n");
    let linked = world.linked();
    fs::write(linked.join("init/name"), "second\n").unwrap();

    // The developer uses the same file, with the names in it.
    let file = world.project.join("compose.yaml");
    let own = format!("own-{}", world.id);
    let up = ["compose", "-p", &own, "-f", file.to_str().unwrap()];
    docker(&[&up[..], &["up", "--detach", "--wait"]].concat());
    let of_developer = || {
        let mut found = world.on_the_engine();
        found.retain(|(_, line)| line.starts_with("own-"));
        found
    };
    let before = of_developer();
    assert_eq!(before.len(), 4, "{before:?}");

    let folders = [&world.project, &linked];
    for folder in folders {
        world.command(folder, &["attach"]).assert().code(0);
    }
    let [one, two] = folders.map(|folder| world.stack(folder));
    let ports = folders.map(|folder| world.output(folder, "WEB"));
    let add = [
        "exec",
        &container(&one, "web"),
        "sh",
        "-c",
        "echo 7 > /data/visits",
    ];
    docker(&add);
    let visits = || ports.each_ref().map(|port| get(port, "visits"));
    assert_eq!(visits(), [Some("7".to_owned()), None]);
    for (folder, name, other) in [
        (&world.project, "first", "second"),
        (&linked, "second", "first"),
    ] {
        let logs = ["exec", "docker", "compose", "logs"];
        let logs = stdout(&world.command(folder, &logs).assert().code(0));
        assert!(logs.contains(name) && !logs.contains(other), "{logs}");
    }

    // Nothing has changed.
    let containers = || ["web", "names"].map(|service| container(&one, service));
    let first = containers();
    world.wtctl(&["attach"]).code(0);
    assert_eq!(containers(), first);

    // The machine was restarted.
    docker(&["stop", &first[0], &first[1]]);
    world.wtctl(&["attach"]).code(0);
    assert_eq!(containers(), first);
    assert_eq!(visits(), [Some("7".to_owned()), None]);

    // One service gets another image, and there is a new one.
    let extra = format!("  extra: {}\n", sleeper(""));
    world.write("compose.yaml", &compose(IMAGE, &extra));
    world.wtctl(&["attach"]).code(0);
    let [web, names] = containers();
    assert!(web != first[0] && names == first[1]);
    assert_eq!(inspect(&web, "{{.Config.Image}}"), IMAGE);
    assert_eq!(visits(), [Some("7".to_owned()), None]);
    assert_eq!(container(&two, "extra"), "");
    assert_ne!(container(&one, "extra"), "");
    world.write("compose.yaml", &compose(IMAGE, ""));
    world.wtctl(&["attach"]).code(0);
    assert_eq!(container(&one, "extra"), "");

    // The port is a generated value too.
    let token = value(&one, "names");
    assert_eq!(token, world.output(&world.project, "TOKEN"));
    world.wtctl(&["rotate"]).code(0);
    let new = value(&one, "names");
    assert!(new != token && new == world.output(&world.project, "TOKEN"));
    let port = world.output(&world.project, "WEB");
    assert_eq!(get(&port, "visits").as_deref(), Some("7"));

    for folder in folders {
        let detach = world.command(folder, &["detach", "--yes"]);
        detach.assert().code(0).stderr_eq("");
    }
    world.assert_nothing_is_left();
    assert_eq!(of_developer(), before);
}

#[test]
fn the_containers_are_gone_when_a_step_of_after_destroy_runs() {
    let compose = format!(
        "services:\n  app: {}\n",
        sleeper(", volumes: ['./data:/data']")
    );
    let world = World::new("", "", &compose);
    fs::create_dir(world.project.join("data")).unwrap();
    // The sandbox has only `git` and `docker` on its `PATH`.
    let script = format!(
        "set -e\n\
         docker container ls --all --quiet --filter 'label={LABEL}' \\\n  \
         --filter \"volume=$PWD/data\" > \"../$WTCTL_HOOK\"\n\
         [ \"$WTCTL_HOOK\" = before-destroy ] || /bin/rm -r data\n"
    );
    for hook in ["before-destroy", "after-destroy"] {
        let step = format!(".wtctl/hooks/{hook}/10-look");
        write_program(&world.project.join(step), &script);
    }

    world.wtctl(&["attach"]).code(0);
    let detached = world.wtctl(&["detach", "--yes"]).code(0);
    assert!(
        !stderr(&detached).contains("warning"),
        "{}",
        stderr(&detached)
    );
    let seen = |hook: &str| fs::read_to_string(world.sandbox.path.join(hook)).unwrap();
    assert_eq!(seen("before-destroy").lines().count(), 1);
    assert_eq!(seen("after-destroy"), "");
    assert!(!world.project.join("data").exists());
    world.assert_nothing_is_left();
}

#[test]
fn only_what_the_config_names_is_started_and_published() {
    let compose = format!(
        "include: [{{path: [base.yaml, override.yaml]}}]\n\
         services:\n  app: {}\n  tools: {}\n",
        sleeper(", ports: ['127.0.0.1:1:1']"),
        // Compose reads the file only for a service that it starts.
        sleeper(", profiles: [tools], container_name: tools-ID, env_file: missing.env"),
    );
    let stack = ", services: [web], ports: {web: {service: web, port: 80}}";
    let world = World::new(stack, ", WEB: '${resource.stack.ports.web}'", &compose);
    let base = format!(
        "services:\n  web: {}\n  cache: {}\nvolumes: {{data: {{name: shop-ID, external: true}}}}\n",
        web(IMAGE, ", ports: ['127.0.0.1:1:9229'], depends_on: [cache]"),
        sleeper(", ports: ['127.0.0.1:1:6379']"),
    );
    world.write("base.yaml", &base);
    world.write(
        "override.yaml",
        "services: {web: {environment: {VALUE: both}}}\n",
    );
    let volume = format!("shop-{}", world.id);
    let label = format!("{LABEL}=own-{}", world.id);
    docker(&["volume", "create", "--label", &label, &volume]);

    world.wtctl(&["attach"]).code(0);
    let stack = world.stack(&world.project);
    let running = ["web", "cache", "app", "tools"].map(|service| container(&stack, service));
    assert_eq!(
        running.each_ref().map(String::is_empty),
        [false, false, true, true]
    );
    assert_eq!(value(&stack, "web"), "both");
    // wtctl picked the port, and only this machine reaches it.
    let port = world.output(&world.project, "WEB");
    let published = docker(&["container", "port", &running[0]]);
    assert_eq!(published, format!("80/tcp -> 127.0.0.1:{port}"));
    assert_eq!(docker(&["container", "port", &running[1]]), "");
    docker(&["exec", &running[0], "sh", "-c", "echo 7 > /data/visits"]);
    assert_eq!(get(&port, "visits").as_deref(), Some("7"));

    world.wtctl(&["detach", "--yes"]).code(0).stderr_eq("");
    world.assert_nothing_is_left();
    let mount = format!("{volume}:/data");
    let read = [
        "run",
        "--rm",
        "--volume",
        &mount,
        IMAGE,
        "cat",
        "/data/visits",
    ];
    assert_eq!(docker(&read), "7");
}

#[test]
fn values_count_in_their_order() {
    let compose = format!(
        "services: {{a: {}}}\n",
        sleeper(", environment: {VALUE: '${ONE} ${TWO} ${THREE:?}'}")
    );
    let stack = ", environment: {ONE: '${vault.ONE}'}";
    let world = World::new(stack, "", &compose);
    fs::write(world.project.join(".gitignore"), ".env\n").unwrap();
    let linked = world.linked();
    let set = world.command(&world.project, &["vault", "set", "ONE"]);
    set.stdin("vault").assert().code(0);

    let attach = |variables: &[(&str, &str)]| {
        let attach = world.command(&linked, &["attach"]);
        attach.envs(variables.iter().copied()).assert()
    };
    let failed = attach(&[("TWO", "shell")]).code(1);
    assert_says(&failed, &["error[resource_failed]", "THREE"]);
    assert!(!linked.join(".wtctl").exists());

    // The file is copied from the main checkout before anything is created.
    world.write(".env", "ONE=file\nTWO=file\nTHREE=file\n");
    attach(&[("ONE", "shell"), ("TWO", "shell")]).code(0);
    assert_eq!(value(&world.stack(&linked), "a"), "vault shell file");

    // A corrected value gets there too, and what the shell has by now.
    let set = world.command(&world.project, &["vault", "set", "ONE"]);
    set.stdin("newer").assert().code(0);
    attach(&[]).code(0);
    assert_eq!(value(&world.stack(&linked), "a"), "newer file file");
}

#[test]
fn another_value_in_the_config_or_the_shell_keeps_the_data() {
    let compose = format!(
        "services: {{web: {}}}\nvolumes: {{data: }}\n",
        web(IMAGE, ", environment: {VALUE: '${ONE} ${TWO}'}")
    );
    let world = World::new("", "", &compose);
    let attach = |shell: &str, config: &str| {
        let stack = format!(", environment: {{ONE: '${{shell.ONE}}', TWO: {config}}}");
        world.configure(&stack, "");
        let attach = world.command(&world.project, &["attach"]);
        attach.env("ONE", shell).assert().code(0);
        // The config refers to the variable, so every command needs it.
        let print = [
            "exec",
            "/bin/sh",
            "-c",
            "printf %s \"$COMPOSE_PROJECT_NAME\"",
        ];
        let stack = world.command(&world.project, &print).env("ONE", shell);
        let stack = stdout(&stack.assert().code(0));
        assert_eq!(value(&stack, "web"), format!("{shell} {config}"));
        container(&stack, "web")
    };
    let first = attach("a", "x");
    docker(&["exec", &first, "touch", "/data/kept"]);
    for (shell, config) in [("b", "x"), ("b", "y")] {
        let web = attach(shell, config);
        assert_eq!(docker(&["exec", &web, "ls", "/data"]), "kept");
    }
}

#[test]
fn a_service_that_does_not_start_is_named_without_its_logs() {
    let failing = |seconds: u8, restart: &str| {
        format!(
            "{{image: '{IMAGE}', init: true, environment: {{VALUE: '${{TOKEN}}'}}, restart: '{restart}', \
             command: 'sh -c \"echo wrong $$VALUE >&2; sleep {seconds}; exit 3\"'}}"
        )
    };
    let sick = ", healthcheck: {test: 'false', interval: 1s, retries: 1}";
    let stack = ", environment: {TOKEN: '${vault.TOKEN}'}";
    let world = World::new(stack, "", "");
    let set = world.command(&world.project, &["vault", "set", "TOKEN"]);
    set.stdin("s3cr3t").assert().code(0);

    for (services, name) in [
        (
            format!("ends: {}, good: {}", failing(0, "no"), sleeper("")),
            "ends",
        ),
        // Compose takes these two for running.
        (
            format!("loops: {}, good: {}", failing(0, "always"), sleeper("")),
            "loops",
        ),
        (
            format!("late: {}, good: {}", failing(1, "no"), sleeper("")),
            "late",
        ),
        (
            format!(
                "sick: {}, waits: {}",
                sleeper(sick),
                sleeper(", depends_on: {sick: {condition: service_healthy}}")
            ),
            "sick",
        ),
    ] {
        world.write("compose.yaml", &format!("services: {{{services}}}\n"));
        let failed = world.wtctl(&["attach"]).code(1);
        let named = format!("not running or not healthy: `{name}`; for the logs, run `docker ");
        assert_says(&failed, &["error[resource_failed]", &named]);
        let said = stderr(&failed);
        assert!(
            !said.contains("wrong") && !said.contains("s3cr3t"),
            "{said}"
        );

        // The command that it names works from any folder.
        let command = said.split_once("run `docker ").unwrap().1;
        let command: Vec<_> = command.split_once('`').unwrap().0.split(' ').collect();
        let logs = real(&command).current_dir(&world.sandbox.path).output();
        let logs = String::from_utf8(logs.unwrap().stdout).unwrap();
        assert_eq!(logs.contains("wrong s3cr3t"), name != "sick", "{logs}");
    }

    world.write(
        "compose.yaml",
        &format!("services: {{good: {}}}\n", sleeper("")),
    );
    world.wtctl(&["attach"]).code(0);
    world.wtctl(&["detach", "--yes"]).code(0).stderr_eq("");
    world.assert_nothing_is_left();
}

#[test]
fn a_file_that_cannot_be_used_leaves_the_worktree_unattached() {
    let good = format!("services: {{a: {}}}\n", sleeper(""));
    let world = World::new("", "", &good);
    let set = world.command(&world.project, &["vault", "set", "TOKEN"]);
    set.stdin("s3\"cr3t").assert().code(0);
    let port = ", ports: {db: {service: postgres, port: 5432}}";
    let token = ", environment: {TOKEN: '${vault.TOKEN}'}";
    let engine = "unix:///nonexistent/docker.sock";
    let invalid = "services: {a: {image: a, ports: ['${TOKEN}']}}\n";
    for (stack, compose, host, words) in [
        (port, Some(good.as_str()), None, ["ports.db", "`postgres`"]),
        (", services: [b]", Some(&good), None, ["services", "`b`"]),
        ("", None, None, ["compose.yaml", "no such file"]),
        (
            token,
            Some(invalid),
            None,
            ["cannot be created", "`docker` failed"],
        ),
        ("", Some(&good), Some(engine), [engine, "does not answer"]),
    ] {
        world.configure(stack, "");
        match compose {
            Some(compose) => world.write("compose.yaml", compose),
            None => fs::remove_file(world.project.join("compose.yaml")).unwrap(),
        }
        let attach = world.command(&world.project, &["attach"]);
        let attach = attach.envs(host.map(|host| ("DOCKER_HOST", host)));
        let failed = attach.assert().code(1);
        assert_says(&failed, &["error[resource_failed]"]);
        assert_says(&failed, &words);
        assert!(!stderr(&failed).contains("cr3t"), "{}", stderr(&failed));
        assert!(!world.project.join(".wtctl").exists());
    }
    world.assert_nothing_is_left();
}

#[test]
fn services_that_are_gone_are_not_made_anew() {
    let compose = format!(
        "services: {{web: {}}}\nvolumes: {{data: }}\n",
        web(IMAGE, "")
    );
    let world = World::new("", "", &compose);
    world.wtctl(&["attach"]).code(0);
    let stack = world.stack(&world.project);
    let down = |flags: &[&str]| docker(&[&["compose", "-p", &stack, "down"], flags].concat());

    // The volume is still there, and so is its data.
    let add = ["exec", &container(&stack, "web"), "touch", "/data/kept"];
    docker(&add);
    down(&[]);
    world.wtctl(&["attach"]).code(0);
    assert_eq!(
        docker(&["exec", &container(&stack, "web"), "ls", "/data"]),
        "kept"
    );

    down(&["--volumes"]);
    let failed = world.wtctl(&["attach"]).code(1);
    let said = ["error[resource_failed]", "`wtctl detach`", "`wtctl attach`"];
    assert_says(&failed, &said);
    world.assert_nothing_is_left();
    world.wtctl(&["detach", "--yes"]).code(0).stderr_eq("");
    world.wtctl(&["attach"]).code(0);
}

#[test]
fn only_services_without_data_are_made_anew() {
    for (service, dockerfile, is_made) in [
        (sleeper(", volumes: ['./files:/data']"), "", true),
        (sleeper(", volumes: [/data]"), "", false),
        // The image asks for a volume, and the file does not say so.
        (
            "{build: ., init: true, network_mode: none, command: sleep 1000}".to_owned(),
            "VOLUME /data",
            false,
        ),
        (
            "{build: ., init: true, network_mode: none, command: sleep 1000, volumes: ['./files:/data']}".to_owned(),
            "VOLUME /data",
            true,
        ),
    ] {
        let world = World::new("", "", &format!("services: {{app: {service}}}\n"));
        fs::create_dir(world.project.join("files")).unwrap();
        let dockerfile = format!("FROM {IMAGE}\n{dockerfile}\n");
        world.write("Dockerfile", &dockerfile);
        world.wtctl(&["attach"]).code(0);
        let stack = world.stack(&world.project);
        for start in [["exec", "/bin/true"].as_slice(), &["attach"]] {
            world.wtctl(&["suspend"]).code(0);
            docker(&["container", "rm", &container(&stack, "app")]);
            let started = world.wtctl(start);
            if is_made {
                started.code(0);
                assert!(is_running(&container(&stack, "app")));
            } else {
                assert_says(&started.code(1), &["error[resource_failed]", "no volume"]);
                break;
            }
        }
        world.wtctl(&["detach", "--yes"]).code(0);
        world.assert_nothing_is_left();
    }
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "nothing tells the test that the other command has the lock"
)]
fn attach_applies_no_value_that_rotate_replaces_meanwhile() {
    let compose = format!(
        "services: {{app: {}}}\n",
        sleeper(", environment: {VALUE: '${TOKEN}'}")
    );
    let stack = ", environment: {TOKEN: '${TOKEN}'}";
    let world = World::new(stack, ", TOKEN: {generate: text}", &compose);
    world.wtctl(&["attach"]).code(0);
    let (stack, before) = (
        world.stack(&world.project),
        world.output(&world.project, "TOKEN"),
    );
    world.wtctl(&["suspend"]).code(0);

    // It starts the container first, and replaces the value after that.
    let mut rotate = world.spawn(&["rotate"]);
    let mut tries = 0;
    while world.suspended(&world.project)["finished"] == true {
        tries += 1;
        assert!(tries < 200, "nothing is resumed");
        thread::sleep(Duration::from_millis(20));
    }
    let attached = world.wtctl(&["attach"]).code(0);
    assert_says(&attached, &["waiting for another command"]);
    assert!(rotate.wait().unwrap().success());
    let token = world.output(&world.project, "TOKEN");
    assert_ne!(token, before);
    assert_eq!(value(&stack, "app"), token);
}

#[test]
fn an_image_that_is_built_belongs_to_the_environment() {
    let mut compose = "services:\n".to_owned();
    for (name, more) in [
        (
            "Web",
            "build: {context: ., tags: ['shop-ID:dev']}, image: shop-ID",
        ),
        ("worker", "image: shop-ID"),
        ("other", "build: ."),
    ] {
        let line = format!("  {name}: {{{more}, init: true, command: sleep 1000}}");
        writeln!(compose, "{line}").unwrap();
    }
    let world = World::new("", "", &compose);
    let dockerfile = |text: &str| {
        let text = format!("FROM {IMAGE}\nRUN echo {text} ID > /version\n");
        world.write("Dockerfile", &text);
    };
    let version = |service: &str| {
        let id = container(&world.stack(&world.project), service);
        docker(&["exec", &id, "cat", "/version"])
    };
    for text in ["one", "two"] {
        dockerfile(text);
        world.wtctl(&["attach"]).code(0);
        let expected = format!("{text} {}", world.id);
        assert_eq!(
            ["Web", "worker", "other"].map(version),
            [(); 3].map(|()| expected.clone())
        );
    }
    let own = format!("reference=shop-{}*", world.id);
    assert_eq!(docker(&["image", "ls", "--quiet", "--filter", &own]), "");

    world.wtctl(&["detach", "--yes"]).code(0).stderr_eq("");
    world.assert_nothing_is_left();
}

#[test]
fn cleanup_finds_the_engine_from_another_shell() {
    let compose = format!(
        "services: {{web: {}}}\nvolumes: {{data: }}\n",
        web(IMAGE, "")
    );
    let world = World::new("", "", &compose);
    let linked = world.linked();
    let engine = docker(&[
        "context",
        "inspect",
        "--format",
        "{{.Endpoints.docker.Host}}",
    ]);
    let attach = world.command(&linked, &["attach", "--json"]);
    let attached = attach.env("DOCKER_HOST", engine).assert().code(0);
    let attached: Value = serde_json::from_str(&stdout(&attached)).unwrap();
    let id = attached["data"]["environment"].as_str().unwrap();
    fs::remove_dir_all(&linked).unwrap();

    // Here, the file gives its volume the name of one that the developer has.
    let named =
        "services: {web: {image: a, volumes: ['data:/data']}}\nvolumes: {data: {name: shop-ID}}\n";
    world.write("compose.yaml", named);
    let volume = format!("shop-{}", world.id);
    let label = format!("{LABEL}=own-{}", world.id);
    docker(&["volume", "create", "--label", &label, &volume]);
    let cleanup = world.command(&world.project, &["cleanup", "--yes", id]);
    let cleanup = cleanup.env("DOCKER_HOST", "unix:///nonexistent/docker.sock");
    let cleanup = cleanup.env("COMPOSE_FILE", "compose.yaml").assert();
    cleanup.code(0).stderr_eq("");
    world.assert_nothing_is_left();
    assert_eq!(
        docker(&["volume", "inspect", "--format", "{{.Name}}", &volume]),
        volume
    );
}

#[test]
fn what_a_container_of_the_developer_uses_stays() {
    let compose = format!(
        "services: {{web: {}}}\nvolumes: {{data: }}\n",
        web(IMAGE, "")
    );
    let world = World::new("", "", &compose);
    world.wtctl(&["attach"]).code(0);
    let stack = world.stack(&world.project);
    let [name, label] = ["user", "own"].map(|start| format!("{start}-{}", world.id));
    let label = format!("{LABEL}={label}");
    let [volume, network] = [format!("{stack}_data"), format!("{stack}_default")];
    let mount = format!("{volume}:/data");
    let run = [
        "run", "--detach", "--init", "--name", &name, "--label", &label,
    ];
    let with = [
        "--volume",
        &mount,
        "--network",
        &network,
        IMAGE,
        "sleep",
        "1000",
    ];
    docker(&[&run[..], &with].concat());

    let detached = world.wtctl(&["detach", "--yes"]).code(0);
    assert_says(&detached, &["warning: ", &volume, &network, &name]);
    let left = world.on_the_engine().into_iter();
    let left: Vec<_> = left.filter(|(_, line)| line.starts_with(&stack)).collect();
    let expected = [("network", &network), ("volume", &volume)];
    assert_eq!(
        left,
        expected.map(|(what, name)| (what, format!("{stack} {name}")))
    );
}

#[test]
fn a_suspended_environment_keeps_its_data_its_ports_and_its_containers() {
    let compose = |image: &str, others: &str| {
        format!(
            "services:\n  web: {}\n{others}volumes: {{data: }}\n",
            web(image, "")
        )
    };
    let old = format!("  old: {}\n", sleeper(""));
    let stack = ", ports: {web: {service: web, port: 80}}";
    let world = World::new(
        stack,
        ", WEB: '${resource.stack.ports.web}'",
        &compose(OLDER_IMAGE, &old),
    );
    let file = world.project.join("compose.yaml");
    let own = format!("own-{}", world.id);
    let up = ["compose", "-p", &own, "-f", file.to_str().unwrap()];
    docker(&[&up[..], &["up", "--detach", "--wait"]].concat());

    world.wtctl(&["attach"]).code(0);
    let stack = world.stack(&world.project);
    let port = world.output(&world.project, "WEB");
    let first = ["web", "old"].map(|service| container(&stack, service));
    docker(&["exec", &first[0], "sh", "-c", "echo 7 > /data/visits"]);
    let visits = || get(&port, "visits");
    assert_eq!(visits().as_deref(), Some("7"));

    // Suspending does not wait for a program that runs in the environment.
    let mut program = world.spawn(&["exec", "/bin/sleep", "1000"]);
    let suspend = || {
        let suspended = stdout(&world.wtctl(&["suspend", "--json"]).code(0));
        let mut suspended: Value = serde_json::from_str(&suspended).unwrap();
        suspended["data"]["environments"][0].take()
    };
    let suspended = suspend();
    assert!(program.try_wait().unwrap().is_none());
    program.kill().unwrap();
    program.wait().unwrap();
    let resources = json!([{"namespace": "api", "name": "stack", "kind": "compose"}]);
    assert_eq!(suspended["resources"], resources);
    assert_eq!(suspended["suspended"]["finished"], true);
    assert_eq!(first.each_ref().map(|id| is_running(id)), [false, false]);
    assert!(is_running(&container(&own, "web")));

    // Nothing but the record is needed.
    fs::remove_file(&file).unwrap();
    assert_eq!(suspend(), suspended);

    // The branch has changed meanwhile, and only `attach` applies that.
    world.write("compose.yaml", &compose(IMAGE, ""));
    let health = [
        "container",
        "inspect",
        "--format",
        "{{.State.Health.Status}}",
    ];
    let health = [&["exec", "docker"], &health[..], &[&first[0]]].concat();
    thread::scope(|scope| {
        let run = || stdout(&world.wtctl(&health).code(0));
        let programs = [(); 5].map(|()| scope.spawn(run));
        for program in programs {
            assert_eq!(program.join().unwrap(), "healthy\n");
        }
    });
    assert_eq!(world.suspended(&world.project), Value::Null);
    assert_eq!(first.each_ref().map(|id| is_running(id)), [true, false]);
    assert_eq!(visits().as_deref(), Some("7"));
    world.wtctl(&["attach"]).code(0);
    let web = container(&stack, "web");
    assert_ne!(web, first[0]);
    assert_eq!(container(&stack, "old"), "");
    assert_eq!(visits().as_deref(), Some("7"));

    // Docker deletes stopped containers when somebody tidies up.
    for resume in [["exec", "/bin/true"].as_slice(), &["attach"]] {
        world.wtctl(&["suspend"]).code(0);
        docker(&["container", "rm", &container(&stack, "web")]);
        world.wtctl(resume).code(0);
        assert_eq!(visits().as_deref(), Some("7"));
    }

    // Without a step that needs the services, nothing is started. It would say so.
    world.wtctl(&["suspend"]).code(0);
    world.wtctl(&["detach", "--yes"]).code(0).stderr_eq("");
    world.assert_nothing_is_left();
}

#[test]
fn the_steps_of_hooks_find_the_services_running() {
    let compose = format!("services: {{app: {}}}\n", sleeper(""));
    let world = World::new("", "", &compose);
    // A step can call `wtctl exec`, which must not wait for the command that runs the step.
    let script = format!(
        "'{}' exec docker container ls --quiet \\\n  \
         --filter \"label={LABEL}=$COMPOSE_PROJECT_NAME\" > \"../$WTCTL_HOOK\"",
        cargo_bin!("wtctl").display()
    );
    for hook in ["after-create", "before-destroy"] {
        let step = format!(".wtctl/hooks/{hook}/10-look");
        write_program(&world.project.join(step), &script);
    }
    let seen = |hook: &str| fs::read_to_string(world.sandbox.path.join(hook)).unwrap();

    world.wtctl(&["attach"]).code(0);
    assert_eq!(seen("after-create").lines().count(), 1);
    world.wtctl(&["suspend"]).code(0);
    let detached = world.wtctl(&["detach", "--yes"]).code(0);
    assert_says(&detached, &["is suspended; starting it again"]);
    assert_eq!(seen("before-destroy"), seen("after-create"));
    world.assert_nothing_is_left();
}

#[test]
fn others_are_suspended_and_one_that_fails_is_named() {
    let compose = format!("services: {{app: {}}}\n", sleeper(""));
    let world = World::new("", "", &compose);
    let linked = world.linked();
    let current = world.sandbox.path.join("current");
    let args = ["worktree", "add", "--quiet", current.to_str().unwrap()];
    world.sandbox.git(&world.project, &args);
    let folders = [&world.project, &linked, &current];
    let containers = folders.map(|folder| {
        world.command(folder, &["attach"]).assert().code(0);
        container(&world.stack(folder), "app")
    });
    let running = || containers.each_ref().map(|id| is_running(id));

    let link = world.sandbox.bin().join("docker");
    let script = format!(
        "case \"$*\" in *'-p {} stop'*) echo 'it is stuck' >&2; exit 1;; esac\nexec '{}' \"$@\"",
        world.stack(&world.project),
        real_docker().display()
    );
    fs::remove_file(&link).unwrap();
    write_program(&link, &script);
    let others = world.command(&current, &["suspend", "--others"]);
    let failed = others.assert().code(1);
    let [stuck, stopped] = [&world.project, &linked].map(|folder| folder.display().to_string());
    let words = ["error[resource_failed]", "it is stuck", &stuck, &stopped];
    assert_says(&failed, &words);
    assert_eq!(running(), [true, false, true]);
    assert_eq!(world.suspended(&world.project)["finished"], false);
    assert_eq!(world.suspended(&linked)["finished"], true);
    assert_eq!(world.suspended(&current), Value::Null);

    fs::remove_file(&link).unwrap();
    symlink(real_docker(), &link).unwrap();
    let main = world.command(&current, &["suspend", "main"]);
    main.assert().code(0).stderr_eq("");
    assert_eq!(running(), [false, false, true]);
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "nothing tells the test that the containers are being stopped"
)]
fn a_command_waits_for_a_suspend_that_was_killed() {
    // Nothing in the container ends it before its time is up.
    let slow = format!(
        "{{image: '{IMAGE}', command: \"sh -c 'trap : TERM; while :; do sleep 1; done'\", \
         stop_grace_period: 4s}}"
    );
    let compose = format!("services: {{slow: {slow}, quick: {}}}\n", sleeper(""));
    let world = World::new("", "", &compose);
    world.wtctl(&["attach"]).code(0);
    let stack = world.stack(&world.project);
    let [slow, quick] = ["slow", "quick"].map(|service| container(&stack, service));

    let mut suspend = world.spawn(&["suspend"]);
    let mut tries = 0;
    while is_running(&quick) {
        tries += 1;
        assert!(tries < 200, "the container still runs");
        thread::sleep(Duration::from_millis(50));
    }
    suspend.kill().unwrap();
    suspend.wait().unwrap();
    assert!(is_running(&slow));
    assert_eq!(world.suspended(&world.project)["finished"], false);

    let waited = world.wtctl(&["exec", "/bin/true"]).code(0);
    assert_says(&waited, &["waiting for another command"]);
    assert!(is_running(&slow) && is_running(&quick));
    assert_eq!(world.suspended(&world.project), Value::Null);
}

/// A database goes with the container that its server is in, also when its own settings are the
/// same.
#[cfg(feature = "test-postgres")]
#[test]
fn a_database_is_rebuilt_with_its_server() {
    use std::fs::Permissions;
    use std::os::unix::fs::{MetadataExt, PermissionsExt};

    // A folder outlives the server, unlike a volume of the file.
    let compose = "\
services:
  db:
    image: postgres:17-alpine
    user: 'OWNER'
    environment: {POSTGRES_PASSWORD: pw, PGDATA: /data/pg}
    ports: ['5432']
    healthcheck:
      test: [CMD, pg_isready, --username, postgres, --host, 127.0.0.1]
      interval: 1s
      retries: 60
    volumes: ['./data:/data']
";
    let world = World::new("", "", compose);
    let data = world.project.join("data");
    fs::create_dir(&data).unwrap();
    let owner = fs::metadata(&data).unwrap().uid().to_string();
    world.write("compose.yaml", &compose.replace("OWNER", &owner));
    let psql = std::env::split_paths(&std::env::var_os("PATH").unwrap())
        .map(|folder| folder.join("psql"))
        .find(|program| program.is_file())
        .expect("psql is installed");
    symlink(&psql, world.sandbox.bin().join("psql")).unwrap();
    let configure = |more: &str| {
        let config = format!(
            "project: {}\nnamespace: api\nresources:\n\
             \x20 stack: {{kind: compose, file: compose.yaml, ports: {{db: {{service: db, port: 5432}}{more}}}}}\n\
             \x20 dev:\n\
             \x20   kind: postgres\n\
             \x20   server: {{host: 127.0.0.1, port: '${{resource.stack.ports.db}}', user: postgres, password: pw}}\n\
             variables: {{DATABASE_URL: '${{resource.dev.URL}}'}}\n",
            world.id
        );
        fs::write(world.project.join("wtctl.yaml"), config).unwrap();
    };
    let step = ".wtctl/hooks/after-create/10-migrate.sh";
    let migrate = "#!/bin/sh\nexec psql -Xqw \"$DATABASE_URL\" -c 'CREATE TABLE visits (n int)'\n";
    world.write(step, migrate);
    fs::set_permissions(world.project.join(step), Permissions::from_mode(0o755)).unwrap();
    let app = |sql: &str| {
        let run = "exec psql -XqAtw \"$DATABASE_URL\" -c \"$1\"";
        stdout(
            &world
                .wtctl(&["exec", "/bin/sh", "-c", run, "sh", sql])
                .code(0),
        )
    };

    configure("");
    world.wtctl(&["attach"]).code(0);
    app("INSERT INTO visits VALUES (7)");

    // The server is stopped the second time, so the database cannot be dropped before it.
    for more in [", more: {service: db, port: 5433}", ""] {
        configure(more);
        let attached = world.wtctl(&["attach"]).code(0);
        let attached = attached.stderr_eq(format!("running {step}\n"));
        let said = stdout(&attached);
        assert!(
            said.contains("created the resource api.dev from scratch")
                && said.contains("the resource api.stack that it was in"),
            "{said}"
        );
        assert_eq!(app("SELECT count(*) FROM visits"), "0\n");
        app("INSERT INTO visits VALUES (7)");
        world.wtctl(&["suspend"]).code(0);
    }

    world.wtctl(&["detach", "--yes"]).code(0);
    world.assert_nothing_is_left();
}
