//! Installing the skill that teaches coding agents to use wtctl, and removing it.

#![expect(
    clippy::needless_raw_string_hashes,
    reason = "snapbox writes every snapshot in this form"
)]

#[expect(dead_code, reason = "each test file uses only a part of it")]
mod sandbox;
mod terminal;

use std::fs::{self, Permissions};
use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};

use rustix::process::{Pid, Signal, kill_process};
use snapbox::cmd::cargo_bin;
use snapbox::str;

use sandbox::Sandbox;
use terminal::Terminal;

/// The skill of another version of wtctl.
const OLD: &str = "---\nname: wtctl\nmetadata:\n  generated-by: wtctl\n---\nold\n";
const SOMEBODY_ELSES: &str = "---\nname: wtctl\n---\nmine\n";

const DOWN: &str = "\x1b[B";
const ESCAPE: &str = "\x1b";
const CTRL_C: &str = "\u{3}";

impl Sandbox {
    fn skill(&self, agent_folder: &str) -> PathBuf {
        let skills = self.path.join("home").join(agent_folder).join("skills");
        skills.join("wtctl/SKILL.md")
    }

    fn put_skill(&self, agent_folder: &str, text: &str) -> PathBuf {
        let file = self.skill(agent_folder);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, text).unwrap();
        file
    }

    /// The folders of the agents that the skill is installed for.
    fn installed(&self) -> Vec<&'static str> {
        let folders = [".claude", ".agents", ".cline", ".kiro"];
        let has_skill = |folder: &&str| self.skill(folder).exists();
        folders.into_iter().filter(has_skill).collect()
    }

    /// Runs `wtctl skill install` in a terminal, and returns once the list is there.
    fn list(&self) -> Terminal {
        let mut terminal = Terminal::run(self, &self.path, "skill install");
        terminal.wait_for("Kiro");
        terminal
    }
}

/// Tells a file from one that has taken its place.
fn number(file: &Path) -> u64 {
    fs::metadata(file).unwrap().ino()
}

#[test]
fn the_skill_is_installed_for_one_agent_after_another() {
    let sandbox = Sandbox::new();
    let claude = sandbox.skill(".claude");

    // There is no server, and the folder is in no repository.
    sandbox
        .wtctl_in(&sandbox.path, &["skill", "install", "--agents", "claude"])
        .code(0)
        .stdout_eq(str![[r#"
installed the skill for Claude Code: [DIR]/home/.claude/skills/wtctl/SKILL.md

"#]])
        .stderr_eq(str![""]);
    assert_eq!(sandbox.installed(), [".claude"]);
    let first = number(&claude);

    sandbox
        .wtctl(&["skill", "install", "--agents", "claude", "--json"])
        .code(0)
        .stdout_eq(str![[r#"
{"schema_version":1,"data":{"skills":[{"path":"[DIR]/home/.claude/skills/wtctl/SKILL.md","agents":["claude"],"action":"unchanged"}]}}

"#]]);
    assert_eq!(number(&claude), first);

    // An old copy is brought up to date, whichever agent is named.
    let text = fs::read_to_string(&claude).unwrap();
    fs::write(&claude, OLD).unwrap();
    sandbox
        .wtctl(&["skill", "install", "--agents", "kiro,zed"])
        .code(0)
        .stdout_eq(str![[r#"
installed the skill for Amp, Antigravity, Codex, Devin CLI, Gemini CLI, GitHub Copilot, Goose, OpenCode, Warp, Zed and any other agent that reads this folder: [DIR]/home/.agents/skills/wtctl/SKILL.md
updated the skill for Claude Code: [DIR]/home/.claude/skills/wtctl/SKILL.md
installed the skill for Kiro: [DIR]/home/.kiro/skills/wtctl/SKILL.md

"#]]);
    assert_eq!(sandbox.installed(), [".claude", ".agents", ".kiro"]);
    assert_eq!(fs::read_to_string(&claude).unwrap(), text);
}

#[test]
fn an_unknown_agent_is_an_error_that_lists_those_there_are() {
    let sandbox = Sandbox::new();
    sandbox
        .wtctl(&["skill", "install", "--agents", "claude,nope", "--json"])
        .code(2)
        .stdout_eq(str![[r#"
{"schema_version":1,"error":{"code":"usage","message":"invalid value 'nope' for '--agents <NAMES>' [possible values: claude, amp, antigravity, codex, devin, gemini, copilot, goose, opencode, warp, zed, other, cline, kiro]"}}

"#]]);
    assert_eq!(sandbox.installed(), [""; 0]);
}

#[test]
fn without_a_home_folder_there_is_nowhere_to_install_the_skill() {
    let sandbox = Sandbox::new();
    sandbox
        .command(cargo_bin!("wtctl"))
        .env_remove("HOME")
        .args(["skill", "install", "--agents", "claude"])
        .assert()
        .code(1)
        .stderr_eq(str![[r#"
error[skill_failed]: cannot tell where agents look for skills: set HOME to an absolute path

"#]]);
}

#[test]
fn a_skill_of_somebody_else_is_left_alone() {
    let sandbox = Sandbox::new();
    let kiro = sandbox.put_skill(".kiro", SOMEBODY_ELSES);

    sandbox
        .wtctl(&["skill", "install", "--agents", "claude,kiro"])
        .code(1)
        .stdout_eq(str![""])
        .stderr_eq(str![[r#"
error[skill_exists]: wtctl did not write what is at [DIR]/home/.kiro/skills/wtctl, and leaves it alone; move it away, or leave out the agents that read it; nothing was changed

"#]]);
    assert_eq!(sandbox.installed(), [".kiro"]);

    // It is in nobody's way when it is not asked for.
    sandbox
        .wtctl(&["skill", "install", "--agents", "claude"])
        .code(0);
    sandbox
        .wtctl(&["skill", "remove", "--agents", "claude,kiro", "--json"])
        .code(1)
        .stdout_eq(str![[r#"
{"schema_version":1,"error":{"code":"skill_exists","message":"wtctl did not write what is at [DIR]/home/.kiro/skills/wtctl, and leaves it alone; move it away, or leave out the agents that read it; nothing was changed"}}

"#]]);
    assert_eq!(sandbox.installed(), [".claude", ".kiro"]);
    sandbox
        .wtctl(&["skill", "remove", "--all"])
        .code(0)
        .stdout_eq(str![[r#"
the skill was not installed for Amp, Antigravity, Codex, Devin CLI, Gemini CLI, GitHub Copilot, Goose, OpenCode, Warp, Zed and any other agent that reads this folder: [DIR]/home/.agents/skills/wtctl/SKILL.md
removed the skill for Claude Code: [DIR]/home/.claude/skills/wtctl/SKILL.md
the skill was not installed for Cline: [DIR]/home/.cline/skills/wtctl/SKILL.md

"#]]);
    assert_eq!(sandbox.installed(), [".kiro"]);
    assert_eq!(fs::read_to_string(&kiro).unwrap(), SOMEBODY_ELSES);
}

#[test]
fn a_folder_that_cannot_be_written_to_is_named() {
    let sandbox = Sandbox::new();
    let skills = sandbox.path.join("home/.kiro/skills");
    fs::create_dir_all(&skills).unwrap();
    fs::set_permissions(&skills, Permissions::from_mode(0o500)).unwrap();

    let install = ["skill", "install", "--agents", "kiro"];
    sandbox.wtctl(&install).code(1).stderr_eq(str![[r#"
error[skill_failed]: cannot create [DIR]/home/.kiro/skills/wtctl: Permission denied (os error 13)

"#]]);
    fs::set_permissions(&skills, Permissions::from_mode(0o700)).unwrap();
    sandbox.wtctl(&install).code(0);
    assert_eq!(sandbox.installed(), [".kiro"]);
}

#[test]
fn a_copy_that_cannot_be_replaced_does_not_hold_up_the_others() {
    let sandbox = Sandbox::new();
    let agents = sandbox.put_skill(".agents", OLD);
    let folder = agents.parent().unwrap();
    fs::set_permissions(folder, Permissions::from_mode(0o500)).unwrap();

    sandbox
        .wtctl(&["skill", "install", "--agents", "claude"])
        .code(1)
        .stdout_eq(str![""])
        .stderr_eq(str![[r#"
error[skill_failed]: cannot write [DIR]/home/.agents/skills/wtctl/SKILL.md: Permission denied (os error 13); apart from that, installed the skill for Claude Code: [DIR]/home/.claude/skills/wtctl/SKILL.md

"#]]);
    fs::set_permissions(folder, Permissions::from_mode(0o700)).unwrap();
    assert_eq!(sandbox.installed(), [".claude", ".agents"]);
}

#[test]
fn folders_that_are_linked_are_one_place() {
    let sandbox = Sandbox::new();
    let home = sandbox.path.join("home");
    fs::create_dir_all(home.join(".agents/skills")).unwrap();
    fs::create_dir(home.join(".claude")).unwrap();
    symlink("../.agents/skills", home.join(".claude/skills")).unwrap();

    sandbox
        .wtctl(&["skill", "install", "--agents", "codex"])
        .code(0);
    assert_eq!(sandbox.installed(), [".claude", ".agents"]);
    sandbox
        .wtctl(&["skill", "remove", "--all"])
        .code(0)
        .stdout_eq(str![[r#"
removed the skill for Claude Code, Amp, Antigravity, Codex, Devin CLI, Gemini CLI, GitHub Copilot, Goose, OpenCode, Warp, Zed and any other agent that reads this folder: [DIR]/home/.claude/skills/wtctl/SKILL.md
the skill was not installed for Cline: [DIR]/home/.cline/skills/wtctl/SKILL.md
the skill was not installed for Kiro: [DIR]/home/.kiro/skills/wtctl/SKILL.md

"#]]);
    assert_eq!(sandbox.installed(), [""; 0]);
}

#[test]
fn removing_the_skill_names_every_agent_that_loses_it() {
    let sandbox = Sandbox::new();
    sandbox
        .wtctl(&["skill", "install", "--agents", "claude,codex"])
        .code(0);

    sandbox
        .wtctl(&["skill", "remove", "--agents", "codex,kiro"])
        .code(0)
        .stdout_eq(str![[r#"
removed the skill for Amp, Antigravity, Codex, Devin CLI, Gemini CLI, GitHub Copilot, Goose, OpenCode, Warp, Zed and any other agent that reads this folder: [DIR]/home/.agents/skills/wtctl/SKILL.md
the skill was not installed for Kiro: [DIR]/home/.kiro/skills/wtctl/SKILL.md

"#]])
        .stderr_eq(str![""]);
    assert_eq!(sandbox.installed(), [".claude"]);
    assert!(!sandbox.path.join("home/.agents/skills/wtctl").exists());
}

#[test]
fn removing_the_skill_takes_one_of_two_flags() {
    let sandbox = Sandbox::new();
    sandbox.put_skill(".claude", OLD);

    sandbox
        .wtctl(&["skill", "remove"])
        .code(2)
        .stderr_eq(str![[r#"
error[usage]: the following required arguments were not provided: <--agents <NAMES>|--all>

Usage: wtctl skill remove <--agents <NAMES>|--all>

For more information, try '--help'.

"#]]);
    sandbox
        .wtctl(&["skill", "remove", "--all", "--agents", "claude"])
        .code(2);
    assert_eq!(sandbox.installed(), [".claude"]);
}

#[test]
fn the_list_starts_with_the_agents_that_are_found() {
    let sandbox = Sandbox::new();
    for folder in [".claude", ".codex", ".config/zed"] {
        fs::create_dir_all(sandbox.path.join("home").join(folder)).unwrap();
    }

    // The list is not on standard output.
    let stdout = sandbox.path.join("stdout");
    let arguments = "skill install --json";
    let output = (terminal::STDOUT, stdout.as_path());
    let mut terminal = Terminal::run_into(output, &sandbox, &sandbox.path, arguments);
    terminal.wait_for("Kiro");
    terminal.press("\r");
    let (status, screen) = terminal.ended();
    assert!(status.success(), "{screen}");
    for entry in [
        "> [x] ~/.claude/skills   Claude Code (found)\r\n",
        // It is cut to the width of the terminal.
        "  [x] ~/.agents/skills   Codex, Zed (found), Amp, Antigravity, Devin CLI, Ge...\r\n",
        "  [ ] ~/.kiro/skills     Kiro\r\n",
    ] {
        assert!(screen.contains(entry), "{screen}");
    }
    assert_eq!(sandbox.installed(), [".claude", ".agents"]);
    let printed = fs::read_to_string(stdout).unwrap();
    assert!(printed.starts_with(r#"{"schema_version":1,"data":{"skills":[{"#));
}

#[test]
fn ticking_installs_and_unticking_removes() {
    let sandbox = Sandbox::new();
    sandbox.put_skill(".claude", OLD);
    // Kiro came after the skill was installed, so it is found and not ticked.
    fs::create_dir_all(sandbox.path.join("home/.kiro")).unwrap();

    let mut terminal = Terminal::run(&sandbox, &sandbox.path, "skill install");
    terminal.wait_for("  [ ] ~/.kiro/skills     Kiro (found)\r\n");
    terminal.press(&format!("{} \r", DOWN.repeat(3)));
    let (status, screen) = terminal.ended();
    assert!(status.success(), "{screen}");
    assert!(
        screen.contains("updated the skill for Claude Code: "),
        "{screen}"
    );
    assert_eq!(sandbox.installed(), [".claude", ".kiro"]);

    let mut terminal = sandbox.list();
    terminal.press(&format!("{} \r", DOWN.repeat(3)));
    let (status, screen) = terminal.ended();
    assert!(status.success(), "{screen}");
    let kiro = sandbox.skill(".kiro");
    let removed = format!("removed the skill for Kiro: {}", kiro.display());
    assert!(screen.contains(&removed), "{screen}");
    assert_eq!(sandbox.installed(), [".claude"]);
}

#[test]
fn ticking_nothing_changes_nothing() {
    let sandbox = Sandbox::new();
    let mut terminal = sandbox.list();
    terminal.press("\r");
    let (status, screen) = terminal.ended();
    assert!(status.success(), "{screen}");
    assert!(
        screen.contains("the skill is installed for no agent"),
        "{screen}"
    );
    assert_eq!(sandbox.installed(), [""; 0]);
}

#[test]
fn leaving_the_list_changes_nothing() {
    let sandbox = Sandbox::new();
    let claude = sandbox.put_skill(".claude", OLD);

    let mut terminal = sandbox.list();
    terminal.press(" ");
    terminal.wait_for("> [ ] ~/.claude/skills");
    terminal.press(ESCAPE);
    let (status, screen) = terminal.ended();
    assert_eq!(status.code(), Some(1));
    assert!(screen.contains("error[not_confirmed]: "), "{screen}");

    // Ctrl-C is a key while the list waits for one. Another program sends a real signal.
    for (is_key, signal) in [(true, 2), (false, 15)] {
        let mut terminal = sandbox.list();
        if is_key {
            terminal.press(CTRL_C);
        } else {
            kill_process(Pid::from_child(&terminal.child), Signal::TERM).unwrap();
        }
        // It also checks that the terminal shows again what is typed.
        let (status, screen) = terminal.ended();
        assert_eq!(status.signal(), Some(signal), "{screen}");
        let cursor = screen.rsplit("\x1b[?25").next().unwrap();
        assert!(cursor.starts_with('h'), "the cursor is hidden: {screen:?}");
    }
    assert_eq!(fs::read_to_string(claude).unwrap(), OLD);
}

#[test]
fn a_script_has_to_name_the_agents() {
    let sandbox = Sandbox::new();
    sandbox
        .wtctl(&["skill", "install"])
        .code(1)
        .stdout_eq(str![""])
        .stderr_eq(str![[r#"
error[no_terminal]: there is no terminal to show the list of agents on; name them with `--agents`, separated by commas: claude, amp, antigravity, codex, devin, gemini, copilot, goose, opencode, warp, zed, other, cline, kiro

"#]]);
}

#[test]
fn a_new_server_brings_the_skill_up_to_date() {
    let sandbox = Sandbox::new();
    sandbox
        .wtctl(&["skill", "install", "--agents", "claude"])
        .code(0);
    let claude = sandbox.skill(".claude");
    let text = fs::read_to_string(&claude).unwrap();
    let first = number(&claude);
    let kiro = sandbox.put_skill(".kiro", OLD);
    let cline = sandbox.put_skill(".cline", SOMEBODY_ELSES);

    sandbox.wtctl(&["server", "start"]).code(0);
    assert_eq!(fs::read_to_string(&kiro).unwrap(), text);
    // This one was up to date, that one is not ours, and nobody wants the last one.
    assert_eq!(number(&claude), first);
    assert_eq!(fs::read_to_string(&cline).unwrap(), SOMEBODY_ELSES);
    assert_eq!(sandbox.installed(), [".claude", ".cline", ".kiro"]);
    let log = fs::read_to_string(sandbox.log()).unwrap();
    assert!(
        log.contains(&format!("updated the skill {}", kiro.display())),
        "{log}"
    );
    assert!(!log.contains(claude.to_str().unwrap()), "{log}");

    // What was removed does not come back. An old copy that cannot be replaced is logged.
    fs::remove_dir_all(claude.parent().unwrap()).unwrap();
    fs::write(&kiro, OLD).unwrap();
    let agents = sandbox.put_skill(".agents", OLD);
    let folder = agents.parent().unwrap();
    fs::set_permissions(folder, Permissions::from_mode(0o500)).unwrap();
    sandbox.wtctl(&["server", "restart"]).code(0);
    fs::set_permissions(folder, Permissions::from_mode(0o700)).unwrap();
    assert_eq!(fs::read_to_string(&agents).unwrap(), OLD);
    assert_eq!(fs::read_to_string(&kiro).unwrap(), text);
    assert_eq!(sandbox.installed(), [".agents", ".cline", ".kiro"]);
    let log = fs::read_to_string(sandbox.log()).unwrap();
    let warning = format!(
        "the skill was not updated: cannot write {}",
        agents.display()
    );
    assert!(log.contains(&warning), "{log}");
}

#[test]
fn a_server_in_the_foreground_brings_the_skill_up_to_date_too() {
    let sandbox = Sandbox::new();
    let kiro = sandbox.put_skill(".kiro", OLD);
    let _server = sandbox.serve(&[]);
    assert_ne!(fs::read_to_string(&kiro).unwrap(), OLD);
}

#[test]
fn a_server_creates_nothing_for_agents_without_the_skill() {
    let sandbox = Sandbox::new();
    let _server = sandbox.serve(&[]);
    assert!(!sandbox.path.join("home").exists());
}
