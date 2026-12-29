//! What a project has on the engine that `docker` reaches.

use std::path::{Path, PathBuf};

use snapbox::cmd::Command;
use wtctl_model::Id;

pub(crate) const LABEL: &str = "com.docker.compose.project";

/// The containers, networks, volumes and images of a project that is made for one test. They go
/// with it, also when the test fails.
pub(crate) struct OnTheEngine {
    pub(crate) project: Id,
}

impl OnTheEngine {
    /// No other test has the same project, so all that has its ID belongs to this one.
    pub(crate) fn new() -> Self {
        let mut random = [0; 8];
        getrandom::fill(&mut random).unwrap();
        Self {
            project: Id::from_random(random),
        }
    }

    /// All that the project has on the engine, each with its Compose project before it.
    pub(crate) fn all(&self) -> Vec<(&'static str, String)> {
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
        found.retain(|(_, line)| line.contains(&self.project.to_string()));
        found.sort();
        found.dedup();
        found
    }

    /// Fails when wtctl has left anything.
    pub(crate) fn assert_nothing_is_left(&self) {
        let mut found = self.all();
        found.retain(|(_, line)| line.starts_with("wtctl_"));
        assert_eq!(found, []);
    }
}

impl Drop for OnTheEngine {
    fn drop(&mut self) {
        // Containers come first, because they use all others.
        for (what, line) in self.all() {
            let (_, name) = line.split_once(' ').unwrap();
            // The volumes without a name have no label, so they go with their container.
            let volumes: &[&str] = if what == "container" {
                &["--volumes"]
            } else {
                &[]
            };
            let _ = real(&[&[what, "rm", "--force"], volumes, &[name]].concat()).output();
        }
    }
}

pub(crate) fn real_docker() -> PathBuf {
    let path = std::env::var_os("PATH").unwrap();
    let mut found = std::env::split_paths(&path).map(|folder| folder.join("docker"));
    let found = found.find(|program| program.is_file());
    found.expect("docker is installed")
}

pub(crate) fn docker_config() -> PathBuf {
    let config = std::env::var_os("DOCKER_CONFIG").map(PathBuf::from);
    config.unwrap_or_else(|| Path::new(&std::env::var_os("HOME").unwrap()).join(".docker"))
}

pub(crate) fn real(args: &[&str]) -> Command {
    Command::new(real_docker()).args(args)
}

/// Runs `docker` as the developer does.
pub(crate) fn docker(args: &[&str]) -> String {
    let output = real(args).output().unwrap();
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{args:?}\n{error}");
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}
