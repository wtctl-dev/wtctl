use std::path::Path;

use super::{Content, ContentError, Harmless, Invocation, Registration, Service};

const UNIT: &str = "wtctl.service";

/// What `systemctl` exits with when the unit to stop is not loaded.
const NOT_LOADED: Harmless = Harmless::Status(5);

pub(super) fn registration(home: &Path) -> Registration {
    let file = home.join(".config/systemd/user").join(UNIT);

    // Without `--quiet`, an error is buried under general advice about units.
    let mut enable = systemctl(["enable", "--quiet"]);
    // With its path, systemd finds the file even when it was told to look for
    // units elsewhere. It then makes a link to it, which `disable` removes.
    enable.args.push(file.clone().into());

    Registration {
        file,
        check: systemctl(["show-environment"]),
        enable: vec![systemctl(["daemon-reload"]), enable],
        start: vec![
            // systemd refuses to start a unit that was started five times in ten
            // seconds. That is meant for a server that keeps failing, not for
            // someone who asks for it.
            systemctl(["reset-failed", UNIT]).unless(Harmless::All),
            systemctl(["start", UNIT]),
        ],
        stop: vec![systemctl(["stop", UNIT]).unless(NOT_LOADED)],
        disable: vec![systemctl(["disable", "--quiet", "--now", UNIT]).unless(NOT_LOADED)],
        forget: vec![
            systemctl(["daemon-reload"]),
            // A server that has failed would stay listed without its unit. One
            // that has not makes this fail.
            systemctl(["reset-failed", UNIT]).unless(Harmless::All),
        ],
        describe: unit,
        variable: variable_in,
    }
}

fn systemctl<const N: usize>(args: [&str; N]) -> Invocation {
    let mut invocation = Invocation::new("systemctl", ["--user"]);
    invocation.args.extend(args.map(Into::into));
    invocation
}

fn unit(service: &Service) -> Result<Content, ContentError> {
    // systemd refuses such a program, however it is written.
    if service.program.contains(['"', '\'', '\\']) {
        return Err(ContentError::Unrunnable {
            program: service.program.clone(),
        });
    }

    let program = format!("ExecStart={} server\n", quoted(&service.program));
    let state = variable("XDG_STATE_HOME", &service.state_home);
    let runtime = variable("XDG_RUNTIME_DIR", &service.runtime_dir);
    // It is no part that has to fit: a server without it can still be found.
    let config = service.config_home.as_deref();
    let config = config.map_or_else(String::new, |value| variable("XDG_CONFIG_HOME", value));
    // This value is taken as it is, up to the end of the line.
    let log = service.log.replace('%', "%%");
    Ok(Content {
        text: format!(
            "[Unit]\n\
             Description=wtctl server\n\
             \n\
             [Service]\n\
             Type=exec\n\
             {program}\
             Restart=on-failure\n\
             StandardError=append:{log}\n\
             {state}\
             {runtime}\
             {config}\
             \n\
             [Install]\n\
             WantedBy=default.target\n"
        ),
        essentials: vec![program, state, runtime],
    })
}

fn variable(name: &str, value: &str) -> String {
    format!("Environment={}\n", quoted(&format!("{name}={value}")))
}

fn variable_in(unit: &str, name: &str) -> Option<String> {
    let (_, rest) = unit.split_once(&format!("Environment=\"{name}="))?;
    let quoted = rest.lines().next()?.strip_suffix('"')?;

    let mut value = String::new();
    let mut characters = quoted.chars();
    while let Some(character) = characters.next() {
        value.push(match character {
            '\\' | '%' => characters.next()?,
            other => other,
        });
    }
    Some(value)
}

/// Inside quotes, only these three characters have a meaning of their own.
fn quoted(value: &str) -> String {
    let value = value
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('%', "%%");
    format!("\"{value}\"")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A mistake in this file would show only at the next login.
    #[test]
    fn a_unit_escapes_what_systemd_would_interpret() {
        let service = Service {
            program: "/opt/my tools/100%/wtctl".to_owned(),
            log: "/data/my state/100%/wtctl/server.log".to_owned(),
            state_home: "/data/my state/100%".to_owned(),
            runtime_dir: r#"/run/a "b" \c"#.to_owned(),
            config_home: Some("/data/my config".to_owned()),
        };
        assert_eq!(
            unit(&service).unwrap().text,
            r#"[Unit]
Description=wtctl server

[Service]
Type=exec
ExecStart="/opt/my tools/100%%/wtctl" server
Restart=on-failure
StandardError=append:/data/my state/100%%/wtctl/server.log
Environment="XDG_STATE_HOME=/data/my state/100%%"
Environment="XDG_RUNTIME_DIR=/run/a \"b\" \\c"
Environment="XDG_CONFIG_HOME=/data/my config"

[Install]
WantedBy=default.target
"#
        );

        let text = unit(&service).unwrap().text;
        let read = |name| variable_in(&text, name);
        assert_eq!(read("XDG_STATE_HOME"), Some(service.state_home));
        assert_eq!(read("XDG_RUNTIME_DIR"), Some(service.runtime_dir));
    }

    #[test]
    fn a_unit_fits_only_its_own_program_and_directories() {
        let content = |program: &str, runtime_dir: &str, config_home: Option<&str>| {
            unit(&Service {
                program: program.to_owned(),
                log: "/state/wtctl/server.log".to_owned(),
                state_home: "/state".to_owned(),
                runtime_dir: runtime_dir.to_owned(),
                config_home: config_home.map(str::to_owned),
            })
            .unwrap()
        };
        let own = content("/bin/wtctl", "/run", None);
        let edited = own.text.replace("on-failure", "always") + "# a note\n";

        assert!(own.fits(&edited));
        let with_settings = content("/bin/wtctl", "/run", Some("/config"));
        assert!(own.fits(&with_settings.text) && with_settings.fits(&own.text));
        assert!(!content("/old/wtctl", "/run", None).fits(&own.text));
        assert!(!content("/bin/wtctl", "/run/other", None).fits(&own.text));
    }
}
