use std::ffi::OsString;
use std::io;
use std::path::PathBuf;
use std::process::ExitStatus;

use serde::{Serialize, Serializer};
use wtctl_config::Problem;
use wtctl_model::{ErrorCode, VaultName};
use wtctl_platform::NoDirectories;

use super::hooks::FailedStep;
use super::output::Warning;
use super::pool::PoolFull;
use crate::orchestrator::Missing;

/// Any failure a command can report.
#[derive(Debug, thiserror::Error)]
pub(super) enum Error {
    #[error("{message}")]
    Usage { message: String, advice: Advice },

    #[error("no server is running at {}; run `wtctl server start` to start one", socket.display())]
    ServerNotRunning { socket: PathBuf },

    #[error("cannot reach the server at {}: {reason}", socket.display())]
    ServerUnreachable { socket: PathBuf, reason: String },

    /// Without directories there is no telling where a server would listen.
    #[error(transparent)]
    NoDirectories(#[from] NoDirectories),

    #[error(
        "this is wtctl {}, but the running server is version {server}; \
         run `wtctl server restart` to replace it",
        env!("CARGO_PKG_VERSION")
    )]
    VersionMismatch { server: String },

    /// A server was started apart from this process, and did not come up.
    #[error("the server did not start: {0}")]
    ServerStartFailed(String),

    #[error("the service manager cannot be reached: {0}")]
    AutoStartUnavailable(String),

    #[error("{0}")]
    AutoStartFailed(String),

    #[error("this folder is not in a git worktree; run the command inside your project")]
    NotInWorktree,

    #[error("{0}")]
    GitFailed(String),

    #[error(
        "there is no branch `{name}`, neither here nor on `origin`; \
         set the base branch with `--base-branch <name>`"
    )]
    BaseBranchNotFound { name: String },

    #[error(
        "there is no branch `{0}`, neither here nor on a remote; `git fetch` gets those that a \
         remote has by now"
    )]
    BranchNotFound(String),

    #[error(
        "no worktree of this repository has the branch `{0}` checked out; `wtctl status --all` \
         shows the branch of each"
    )]
    BranchNotCheckedOut(String),

    #[error(
        "there is a branch `{0}` already, and `--from` is only for a new one; leave `--from` out \
         to go on with the branch as it is"
    )]
    BranchExists(String),

    #[error(
        "`{name}` is a branch of a remote; to work on it, run {}",
        lease_of_remote(name)
    )]
    BranchOfRemote { name: String },

    #[error("the branch `{branch}` is checked out in {}{}", worktree.display(), in_use_advice(*is_gone))]
    BranchInUse {
        branch: String,
        worktree: PathBuf,
        /// The folder of the worktree was deleted.
        is_gone: bool,
    },

    #[error("{0}")]
    PoolFull(PoolFull),

    #[error(
        "the repository has no main checkout to create worktrees in; create one with `git \
         worktree add`, and run `wtctl attach` in it"
    )]
    NoMainCheckout,

    #[error("{0}")]
    ConfigExists(String),

    #[error("cannot create {}: {source}", path.display())]
    ConfigWriteFailed { path: PathBuf, source: io::Error },

    #[error("{0}")]
    ConfigNotFound(String),

    /// There is at least one problem.
    #[error("{}", summary(.0))]
    ConfigInvalid(Vec<Problem>),

    /// There is at least one problem, and all of them are in one file.
    #[error("{}", settings_summary(.0))]
    SettingsInvalid(Vec<Problem>),

    #[error("{0}")]
    NamespaceNotFound(String),

    #[error(
        "this folder belongs to the namespace `{of_folder}`, and not to the root namespace \
         `{root}`; choose one with `--namespace {of_folder}` or `--namespace {root}`"
    )]
    NamespaceRequired { of_folder: String, root: String },

    #[error("{0}")]
    VariantNotFound(String),

    #[error(
        "{} is not attached; run `wtctl attach` to give it an environment",
        worktree.display()
    )]
    NotAttached { worktree: PathBuf },

    /// Another command removed it while this one was running.
    #[error(
        "the environment of this worktree was just removed; run `wtctl attach` to give it a new \
         one"
    )]
    EnvironmentGone,

    #[error(
        "{} counts as a copy: its `.wtctl/local` folder was copied from another worktree, or \
         was recreated, as by `git stash --all`; run `wtctl attach --override` to give it an \
         environment of its own",
        worktree.display()
    )]
    WorktreeCopied { worktree: PathBuf },

    #[error(
        "`wtctl detach` is at work in {}, and its hooks may still change files there; run this \
         command again when it has ended",
        worktree.display()
    )]
    DetachRunning { worktree: PathBuf },

    #[error(
        "{} is attached to environment {environment}; run `wtctl detach` there to remove it",
        worktree.display()
    )]
    EnvironmentAttached {
        environment: String,
        worktree: PathBuf,
    },

    /// At least one was not found. The others were removed.
    #[error("{}", not_found_message(not_found, removed))]
    EnvironmentNotFound {
        not_found: Vec<String>,
        removed: Vec<String>,
    },

    #[error("cannot {action} {}: {source}", path.display())]
    EnvironmentFileFailed {
        /// What could not be done, such as "read".
        action: &'static str,
        path: PathBuf,
        source: io::Error,
    },

    /// `wtctl rotate` has replaced the values, and there is no way back.
    #[error(
        "the values were replaced, but the env files do not have them yet: {0}; run `wtctl attach` \
         to write them"
    )]
    RotatedOnly(Box<Error>),

    /// `wtctl lease` has failed, and the worktree has an environment.
    #[error(
        "{source}; {} is leased and on the branch `{branch}`, and `wtctl attach` there goes on",
        worktree.display()
    )]
    LeasedOnly {
        worktree: PathBuf,
        branch: String,
        source: Box<Error>,
    },

    /// A server in the foreground writes its log on standard error instead.
    #[error(
        "the server could not use its database; the reason is in its log, {}, \
         or in the terminal where `wtctl server` runs",
        log.display()
    )]
    DatabaseFailed { log: PathBuf },

    #[error(
        "there is no port left to give, because all are taken or in use; run `wtctl detach` in \
         the worktrees you no longer need"
    )]
    NoFreePort,

    #[error("{0}")]
    ResourceFailed(String),

    /// At least one environment is not suspended, or not all of it. The others were seen to.
    #[error("{}", suspend_message(failures, suspended))]
    SuspendIncomplete {
        failures: Vec<NotSuspended>,
        /// The worktrees whose environments were suspended.
        suspended: Vec<String>,
    },

    #[error("{0}")]
    HookFailed(FailedStep),

    /// There is at least one problem.
    #[error("{}", hooks_message(.0))]
    HookInvalid(Vec<Problem>),

    /// `wtctl detach` has failed over the hooks alone, and has removed nothing.
    #[error("{0}; `wtctl detach --no-hooks` removes the environment without running a step")]
    OrWithoutHooks(Box<Error>),

    #[error(
        "this command cannot run in a step of a hook, and the variable {variable} says that this \
         is one; if it is not, unset the variable"
    )]
    InsideHook { variable: &'static str },

    /// There is at least one.
    #[error("{}", missing_message(.0))]
    ValueMissing(Vec<Missing>),

    #[error("{0}")]
    NotGenerated(String),

    #[error("{0}")]
    VariableTooLong(String),

    #[error("the value for {name} was not stored: {reason}")]
    VaultValueInvalid { name: VaultName, reason: String },

    #[error("{0}")]
    NoTerminal(String),

    /// Nothing was changed.
    #[error("{0}")]
    NotConfirmed(&'static str),

    #[error("cannot run `{}`: {source}", program.display())]
    ExecFailed {
        program: OsString,
        source: io::Error,
    },

    #[error(transparent)]
    Skill(#[from] wtctl_skill::Error),

    /// At least one place failed. The others were seen to.
    #[error("{}", skill_message(failures, done))]
    SkillIncomplete {
        failures: Vec<wtctl_skill::Error>,
        done: Vec<String>,
    },

    #[error("cannot tell where agents look for skills: set HOME to an absolute path")]
    NoHome,

    /// The server that this process ran has failed.
    #[error("{message}")]
    Server { code: ErrorCode, message: String },

    /// A command that removes several things failed after it had removed
    /// these. It reports the failure as its own.
    #[error("{source}; before that, {}", removed_message(removed))]
    CutShort {
        removed: Vec<String>,
        source: Box<Error>,
    },

    /// A command failed after it had something to warn about. It reports the failure as
    /// its own.
    #[error("{source}")]
    AfterWarnings {
        warnings: Vec<Warning>,
        source: Box<Error>,
    },
}

/// Why the environment of a worktree is not suspended.
#[derive(Debug)]
pub(super) struct NotSuspended {
    pub(super) worktree: PathBuf,
    pub(super) error: Error,
}

/// What a person is shown about a command line wtctl cannot accept. It is
/// never part of the JSON output.
#[derive(Debug)]
pub(super) enum Advice {
    /// Follows the error.
    Hint(String),
    /// Takes the place of the error.
    Help(String),
}

impl Error {
    /// The same failure, with what a person has to know of what came before it.
    pub(super) fn after(self, mut warnings: Vec<Warning>) -> Self {
        if warnings.is_empty() {
            return self;
        }
        let source = if let Self::AfterWarnings {
            warnings: later,
            source,
        } = self
        {
            warnings.extend(later);
            source
        } else {
            Box::new(self)
        };
        Self::AfterWarnings { warnings, source }
    }

    /// The same failure of `wtctl detach`, with how to go on without the hooks.
    pub(super) fn or_without_hooks(self) -> Self {
        Self::OrWithoutHooks(Box::new(self))
    }

    pub(super) fn warnings(&self) -> &[Warning] {
        match self {
            Self::AfterWarnings { warnings, .. } => warnings,
            Self::LeasedOnly { source, .. } => source.warnings(),
            _ => &[],
        }
    }

    /// The message, and every problem on a line of its own.
    pub(super) fn in_full(&self) -> String {
        let mut lines = vec![self.to_string()];
        let failure = match self {
            Self::OrWithoutHooks(source) => source,
            _ => self,
        };
        // A single one is in the message.
        if let Self::ConfigInvalid(problems) | Self::SettingsInvalid(problems) = failure
            && problems.len() > 1
        {
            lines.extend(problems.iter().map(ToString::to_string));
        }
        lines.join("\n")
    }

    pub(super) fn code(&self) -> ErrorCode {
        match self {
            Self::Usage { .. } => ErrorCode::Usage,
            Self::ServerNotRunning { .. } => ErrorCode::ServerNotRunning,
            Self::ServerUnreachable { .. } | Self::NoDirectories(_) => ErrorCode::ServerUnreachable,
            Self::ServerStartFailed(_) => ErrorCode::ServerStartFailed,
            Self::VersionMismatch { .. } => ErrorCode::VersionMismatch,
            Self::AutoStartUnavailable(_) => ErrorCode::AutoStartUnavailable,
            Self::AutoStartFailed(_) => ErrorCode::AutoStartFailed,
            Self::NotInWorktree => ErrorCode::NotInWorktree,
            Self::GitFailed(_) => ErrorCode::GitFailed,
            Self::BaseBranchNotFound { .. } => ErrorCode::BaseBranchNotFound,
            Self::BranchNotFound(_) | Self::BranchNotCheckedOut(_) => ErrorCode::BranchNotFound,
            Self::BranchExists(_) | Self::BranchOfRemote { .. } => ErrorCode::BranchExists,
            Self::BranchInUse { .. } => ErrorCode::BranchInUse,
            Self::PoolFull(_) => ErrorCode::PoolFull,
            Self::NoMainCheckout => ErrorCode::NoMainCheckout,
            Self::ConfigExists(_) => ErrorCode::ConfigExists,
            Self::ConfigWriteFailed { .. } => ErrorCode::ConfigWriteFailed,
            Self::ConfigNotFound(_) => ErrorCode::ConfigNotFound,
            Self::ConfigInvalid(_) => ErrorCode::ConfigInvalid,
            Self::SettingsInvalid(_) => ErrorCode::SettingsInvalid,
            Self::NamespaceNotFound(_) => ErrorCode::NamespaceNotFound,
            Self::NamespaceRequired { .. } => ErrorCode::NamespaceRequired,
            Self::VariantNotFound(_) => ErrorCode::VariantNotFound,
            Self::NotAttached { .. } | Self::EnvironmentGone => ErrorCode::NotAttached,
            Self::WorktreeCopied { .. } => ErrorCode::WorktreeCopied,
            Self::DetachRunning { .. } => ErrorCode::DetachRunning,
            Self::EnvironmentAttached { .. } => ErrorCode::EnvironmentAttached,
            Self::EnvironmentNotFound { .. } => ErrorCode::EnvironmentNotFound,
            Self::EnvironmentFileFailed { .. } => ErrorCode::EnvironmentFileFailed,
            Self::DatabaseFailed { .. } => ErrorCode::DatabaseFailed,
            Self::NoFreePort => ErrorCode::NoFreePort,
            Self::ResourceFailed(_) => ErrorCode::ResourceFailed,
            Self::SuspendIncomplete { failures, .. } => failures
                .first()
                .map_or(ErrorCode::ResourceFailed, |failed| failed.error.code()),
            Self::HookFailed(_) => ErrorCode::HookFailed,
            Self::HookInvalid(_) => ErrorCode::HookInvalid,
            Self::InsideHook { .. } => ErrorCode::InsideHook,
            Self::ValueMissing(_) => ErrorCode::ValueMissing,
            Self::NotGenerated(_) => ErrorCode::NotGenerated,
            Self::VariableTooLong(_) => ErrorCode::VariableTooLong,
            Self::VaultValueInvalid { .. } => ErrorCode::VaultValueInvalid,
            Self::NoTerminal(_) => ErrorCode::NoTerminal,
            Self::NotConfirmed(_) => ErrorCode::NotConfirmed,
            Self::ExecFailed { .. } => ErrorCode::ExecFailed,
            Self::Skill(wtctl_skill::Error::NotOurs { .. }) => ErrorCode::SkillExists,
            Self::Skill(wtctl_skill::Error::Failed { .. })
            | Self::SkillIncomplete { .. }
            | Self::NoHome => ErrorCode::SkillFailed,
            Self::Server { code, .. } => *code,
            Self::RotatedOnly(source)
            | Self::OrWithoutHooks(source)
            | Self::LeasedOnly { source, .. }
            | Self::CutShort { source, .. }
            | Self::AfterWarnings { source, .. } => source.code(),
        }
    }
}

impl Serialize for Error {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        #[derive(Serialize)]
        struct Fields<'a> {
            code: &'static str,
            message: String,
            #[serde(skip_serializing_if = "Option::is_none")]
            problems: Option<&'a [Problem]>,
            #[serde(skip_serializing_if = "Option::is_none")]
            removed: Option<&'a [String]>,
            #[serde(skip_serializing_if = "Option::is_none")]
            not_found: Option<&'a [String]>,
        }

        if let Self::AfterWarnings { source, .. } = self {
            return source.serialize(serializer);
        }

        let mut fields = Fields {
            code: self.code().as_str(),
            message: self.to_string(),
            problems: None,
            removed: None,
            not_found: None,
        };
        let failure = match self {
            Self::CutShort { removed, source } => {
                fields.removed = Some(removed);
                source
            }
            Self::OrWithoutHooks(source) => source,
            _ => self,
        };
        match failure {
            Self::ConfigInvalid(problems)
            | Self::SettingsInvalid(problems)
            | Self::HookInvalid(problems) => {
                fields.problems = Some(problems);
            }
            Self::EnvironmentNotFound { not_found, removed } => {
                fields.removed = Some(removed);
                fields.not_found = Some(not_found);
            }
            _ => {}
        }
        fields.serialize(serializer)
    }
}

/// Many readers look at the first line only, so a single problem is in it.
fn summary(problems: &[Problem]) -> String {
    if let [problem] = problems {
        return problem.to_string();
    }
    let mut files: Vec<_> = problems.iter().map(|p| p.file.as_str()).collect();
    files.dedup();
    let (configs, have) = if files.len() == 1 {
        ("config", "has")
    } else {
        ("configs", "have")
    };
    let files = files.join(" and ");
    format!("the {configs} {files} {have} {} problems", problems.len())
}

fn settings_summary(problems: &[Problem]) -> String {
    match problems {
        [first, _, ..] => format!(
            "your settings in {} have {} problems",
            first.file,
            problems.len()
        ),
        problems => problems.iter().map(ToString::to_string).collect(),
    }
}

/// It lists all of them, because a script can read the message alone.
fn hooks_message(problems: &[Problem]) -> String {
    let problems: Vec<_> = problems.iter().map(ToString::to_string).collect();
    format!("the hooks cannot run: {}", problems.join("; "))
}

/// The command that leases the branch `name` of a remote under its own name.
fn lease_of_remote(name: &str) -> String {
    match name.split_once('/') {
        Some(("origin", branch)) => format!("`wtctl lease {branch}`"),
        Some((_, branch)) => format!("`wtctl lease {branch} --from {name}`"),
        None => format!("`wtctl lease` with another name and `--from {name}`"),
    }
}

fn in_use_advice(is_gone: bool) -> &'static str {
    if is_gone {
        ", whose folder is gone; run `git worktree prune` to make git forget it"
    } else {
        "; go on there, or choose another branch"
    }
}

fn missing_message(missing: &[Missing]) -> String {
    let missing: Vec<_> = missing.iter().map(ToString::to_string).collect();
    let missing = missing.join("; ");
    format!("the resources need values that are missing: {missing}")
}

fn not_found_message(not_found: &[String], removed: &[String]) -> String {
    format!(
        "the server knows no {}; {}",
        environments(not_found),
        removed_message(removed)
    )
}

fn skill_message(failures: &[wtctl_skill::Error], done: &[String]) -> String {
    let failures: Vec<_> = failures.iter().map(ToString::to_string).collect();
    let failures = failures.join("; ");
    if done.is_empty() {
        failures
    } else {
        format!("{failures}; apart from that, {}", done.join("; "))
    }
}

fn suspend_message(failures: &[NotSuspended], suspended: &[String]) -> String {
    let failures = failures.iter().map(|NotSuspended { worktree, error }| {
        format!("cannot suspend {}: {error}", worktree.display())
    });
    let failures = failures.collect::<Vec<_>>().join("; ");
    if suspended.is_empty() {
        failures
    } else {
        format!(
            "{failures}; apart from that, suspended {}",
            suspended.join(", ")
        )
    }
}

fn removed_message(removed: &[String]) -> String {
    if removed.is_empty() {
        "nothing was removed".to_owned()
    } else {
        format!("removed {}", environments(removed))
    }
}

fn environments(ids: &[String]) -> String {
    let noun = if ids.len() == 1 {
        "environment"
    } else {
        "environments"
    };
    format!("{noun} {}", ids.join(", "))
}

/// Tells the failure of another program in that program's own words, which are
/// what it wrote on standard error.
pub(super) fn program_failure(program: &str, status: ExitStatus, words: &str) -> String {
    let words: Vec<_> = words.split_whitespace().collect();
    if words.is_empty() {
        format!("`{program}` failed with {status}")
    } else {
        format!("`{program}` said: {}", words.join(" "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::orchestrator::NoVaultValue;

    #[test]
    fn every_missing_value_is_named_with_its_command() {
        let error = Error::ValueMissing(vec![
            Missing::NotSet("DB_HOST".to_owned()),
            Missing::Vault(NoVaultValue::Missing("PG_ADMIN".parse().unwrap())),
        ]);
        assert_eq!(error.code(), ErrorCode::ValueMissing);
        assert_eq!(
            error.to_string(),
            "the resources need values that are missing: the shell has no variable DB_HOST; \
             the vault has no value PG_ADMIN; store it with \
             `wtctl vault set PG_ADMIN`"
        );
    }

    #[test]
    fn a_failure_keeps_the_warnings_of_each_step() {
        let warning = |name: &str| Warning {
            name: name.to_owned(),
            message: String::new(),
        };
        let error = Error::NoFreePort.after(vec![warning("second")]);
        let error = error.after(vec![warning("first")]);
        let names: Vec<_> = error.warnings().iter().map(|w| w.name.as_str()).collect();
        assert_eq!(names, ["first", "second"]);
    }

    /// A script must learn what was removed, whatever ended the command.
    #[test]
    fn a_command_cut_short_names_what_it_had_removed() {
        let error = Error::CutShort {
            removed: vec!["k3j9x2ab".to_owned()],
            source: Box::new(Error::NoFreePort),
        };

        assert_eq!(error.code(), ErrorCode::NoFreePort);
        let json = serde_json::to_value(&error).unwrap();
        assert_eq!(json["code"], "no_free_port");
        assert_eq!(json["removed"], serde_json::json!(["k3j9x2ab"]));
        let message = json["message"].as_str().unwrap();
        assert!(message.ends_with("; before that, removed environment k3j9x2ab"));
    }
}
