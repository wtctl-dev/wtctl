use std::path::Path;

use super::{Content, ContentError, Harmless, Invocation, Registration, Service};

const LABEL: &str = "dev.wtctl.server";

/// What `launchctl bootout` exits with when the service is not loaded.
const NOT_LOADED: Harmless = Harmless::Status(3);

/// The seconds that launchd lets pass from one start of the server to the next. It would be ten,
/// and a second restart in a row would take that long.
const THROTTLE: u32 = 1;

pub(super) fn registration(home: &Path, user: u32) -> Registration {
    let file = home
        .join("Library/LaunchAgents")
        .join(format!("{LABEL}.plist"));
    let session = format!("gui/{user}");
    let service = format!("{session}/{LABEL}");

    let bootstrap = || {
        let mut invocation = Invocation::new("launchctl", ["bootstrap", &session]);
        invocation.args.push(file.clone().into());
        invocation
    };
    let bootout = || Invocation::new("launchctl", ["bootout", &service]).unless(NOT_LOADED);

    Registration {
        // A user who is logged in only over SSH has no such session.
        check: Invocation::new("launchctl", ["print", &session]),
        enable: vec![bootstrap()],
        start: vec![
            // It fails when the service is loaded, as it is unless it was
            // stopped with `bootout`.
            bootstrap().unless(Harmless::All),
            Invocation::new("launchctl", ["kickstart", &service]),
        ],
        // Nothing less keeps launchd from starting a server that has failed.
        stop: vec![bootout()],
        disable: vec![bootout()],
        forget: vec![],
        describe: property_list,
        variable: variable_in,
        file,
    }
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "a unit file, which is made in the same way, can fail"
)]
fn property_list(service: &Service) -> Result<Content, ContentError> {
    let program = format!(
        "\t<key>ProgramArguments</key>\n\t<array>\n\t\t<string>{}</string>\n",
        escaped(&service.program)
    );
    let state = variable("XDG_STATE_HOME", &service.state_home);
    let runtime = variable("XDG_RUNTIME_DIR", &service.runtime_dir);
    // It is no part that has to fit: a server without it can still be found.
    let config = service.config_home.as_deref();
    let config = config.map_or_else(String::new, |value| variable("XDG_CONFIG_HOME", value));
    let log = escaped(&service.log);
    Ok(Content {
        text: format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>Label</key>
	<string>{LABEL}</string>
{program}		<string>server</string>
	</array>
	<key>RunAtLoad</key>
	<true/>
	<key>KeepAlive</key>
	<dict>
		<key>SuccessfulExit</key>
		<false/>
	</dict>
	<key>ThrottleInterval</key>
	<integer>{THROTTLE}</integer>
	<key>StandardErrorPath</key>
	<string>{log}</string>
	<key>EnvironmentVariables</key>
	<dict>
{state}{runtime}{config}	</dict>
</dict>
</plist>
"#
        ),
        essentials: vec![program, state, runtime],
    })
}

fn variable(name: &str, value: &str) -> String {
    let value = escaped(value);
    format!("\t\t<key>{name}</key>\n\t\t<string>{value}</string>\n")
}

fn variable_in(property_list: &str, name: &str) -> Option<String> {
    let (_, rest) = property_list.split_once(&format!("<key>{name}</key>"))?;
    let (value, _) = rest
        .trim_start()
        .strip_prefix("<string>")?
        .split_once("</string>")?;
    Some(
        value
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&amp;", "&"),
    )
}

fn escaped(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A mistake in this file would show only at the next login.
    #[test]
    fn a_property_list_escapes_what_xml_would_interpret() {
        let service = Service {
            program: "/opt/a & b/<wtctl>".to_owned(),
            log: "/data/a & b/wtctl/server.log".to_owned(),
            state_home: "/data/a & b".to_owned(),
            runtime_dir: "/tmp/run".to_owned(),
            config_home: Some("/data/config".to_owned()),
        };
        assert_eq!(
            property_list(&service).unwrap().text,
            r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>Label</key>
	<string>dev.wtctl.server</string>
	<key>ProgramArguments</key>
	<array>
		<string>/opt/a &amp; b/&lt;wtctl&gt;</string>
		<string>server</string>
	</array>
	<key>RunAtLoad</key>
	<true/>
	<key>KeepAlive</key>
	<dict>
		<key>SuccessfulExit</key>
		<false/>
	</dict>
	<key>ThrottleInterval</key>
	<integer>1</integer>
	<key>StandardErrorPath</key>
	<string>/data/a &amp; b/wtctl/server.log</string>
	<key>EnvironmentVariables</key>
	<dict>
		<key>XDG_STATE_HOME</key>
		<string>/data/a &amp; b</string>
		<key>XDG_RUNTIME_DIR</key>
		<string>/tmp/run</string>
		<key>XDG_CONFIG_HOME</key>
		<string>/data/config</string>
	</dict>
</dict>
</plist>
"#
        );

        let content = property_list(&service).unwrap();
        let without = Service {
            config_home: None,
            ..service
        };
        let without_settings = property_list(&without).unwrap();
        assert!(content.fits(&without_settings.text) && without_settings.fits(&content.text));

        let service = without;
        let text = content.text;
        let read = |name| variable_in(&text, name);
        assert_eq!(read("XDG_STATE_HOME"), Some(service.state_home));
        assert_eq!(read("XDG_RUNTIME_DIR"), Some(service.runtime_dir));
    }
}
