/// The kind of a failure, as callers see it.
///
/// The text and the exit status of a code are a public contract: scripts and
/// agents act on them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorCode {
    /// wtctl cannot accept the command line.
    Usage,
    /// The command needs the server, and none is running.
    ServerNotRunning,
    ServerAlreadyRunning,
    ServerStartFailed,
    /// The server ended because its socket was removed or replaced.
    ServerSocketLost,
    /// Something holds the socket, but no answer came from it, so whether a
    /// server is running cannot be told.
    ServerUnreachable,
    /// The CLI and the running server are different versions of wtctl.
    VersionMismatch,
    /// The service manager of the system is missing or cannot be reached.
    AutoStartUnavailable,
    /// The server could not be registered with the service manager, started by
    /// it or removed from it.
    AutoStartFailed,
    /// A newer wtctl has changed the database, and this one cannot read it.
    DatabaseTooNew,
    /// The current folder is in no git worktree.
    NotInWorktree,
    /// Git is missing, or failed in a way the command does not expect.
    GitFailed,
    BaseBranchNotFound,
    /// The branch that a new one was to start from, or that a worktree was to have checked out.
    BranchNotFound,
    /// A branch that was to be created is there already.
    BranchExists,
    /// The branch is checked out in a worktree that cannot be handed out.
    BranchInUse,
    /// The pool has as many worktrees as the user's settings allow, and none can be handed out.
    PoolFull,
    /// The repository has only linked worktrees, such as a bare one.
    NoMainCheckout,
    ConfigExists,
    ConfigWriteFailed,
    ConfigNotFound,
    /// There is a config, but wtctl cannot use it.
    ConfigInvalid,
    /// The user's own settings are there, but wtctl cannot use them.
    SettingsInvalid,
    /// The config has no namespace of that name, or none for the root.
    NamespaceNotFound,
    /// The current folder belongs to another namespace than the root one, and the command does not
    /// say which of the two it is for.
    NamespaceRequired,
    /// The namespace has no variant of that name.
    VariantNotFound,
    /// The command needs an environment, and the worktree has none.
    NotAttached,
    /// The worktree is a copy of one that has an environment.
    WorktreeCopied,
    /// `wtctl detach` is at work in the worktree, and no other command may change it meanwhile.
    DetachRunning,
    /// A worktree still has the environment that the command was to remove.
    EnvironmentAttached,
    /// The server does not know one or more of the environments the command was
    /// given.
    EnvironmentNotFound,
    /// What wtctl keeps in the worktree cannot be read, written or removed.
    EnvironmentFileFailed,
    /// The server is running, but cannot use its database.
    DatabaseFailed,
    /// Every port that wtctl can give is taken or in use.
    NoFreePort,
    /// A resource cannot be created, started, stopped or removed, or what it needs is missing.
    ResourceFailed,
    /// A step of a hook cannot be started, or has failed.
    HookFailed,
    /// Something in the folder of the hooks would make a step silently not run.
    HookInvalid,
    /// The command would run hooks or take away what they need, and was run by a step of one.
    InsideHook,
    /// A resource needs a value that the shell or the vault does not have, or that cannot
    /// be decrypted.
    ValueMissing,
    /// The variable has no generated value that could be replaced.
    NotGenerated,
    /// With its references replaced, a variable is longer than a program can get.
    VariableTooLong,
    /// What was given as a value for the vault cannot be one.
    VaultValueInvalid,
    /// The command has to ask for something, and there is no terminal to ask on.
    NoTerminal,
    /// Somebody was asked whether to go on, and did not agree to what there is to do.
    NotConfirmed,
    /// The program that the command was given cannot be started.
    ExecFailed,
    /// Something that wtctl did not write is where the agent skill belongs.
    SkillExists,
    /// The agent skill cannot be read, written or removed.
    SkillFailed,
}

impl ErrorCode {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Usage => "usage",
            Self::ServerNotRunning => "server_not_running",
            Self::ServerAlreadyRunning => "server_already_running",
            Self::ServerStartFailed => "server_start_failed",
            Self::ServerSocketLost => "server_socket_lost",
            Self::ServerUnreachable => "server_unreachable",
            Self::VersionMismatch => "version_mismatch",
            Self::AutoStartUnavailable => "auto_start_unavailable",
            Self::AutoStartFailed => "auto_start_failed",
            Self::DatabaseTooNew => "database_too_new",
            Self::NotInWorktree => "not_in_worktree",
            Self::GitFailed => "git_failed",
            Self::BaseBranchNotFound => "base_branch_not_found",
            Self::BranchNotFound => "branch_not_found",
            Self::BranchExists => "branch_exists",
            Self::BranchInUse => "branch_in_use",
            Self::PoolFull => "pool_full",
            Self::NoMainCheckout => "no_main_checkout",
            Self::ConfigExists => "config_exists",
            Self::ConfigWriteFailed => "config_write_failed",
            Self::ConfigNotFound => "config_not_found",
            Self::ConfigInvalid => "config_invalid",
            Self::SettingsInvalid => "settings_invalid",
            Self::NamespaceNotFound => "namespace_not_found",
            Self::NamespaceRequired => "namespace_required",
            Self::VariantNotFound => "variant_not_found",
            Self::NotAttached => "not_attached",
            Self::WorktreeCopied => "worktree_copied",
            Self::DetachRunning => "detach_running",
            Self::EnvironmentAttached => "environment_attached",
            Self::EnvironmentNotFound => "environment_not_found",
            Self::EnvironmentFileFailed => "environment_file_failed",
            Self::DatabaseFailed => "database_failed",
            Self::NoFreePort => "no_free_port",
            Self::ResourceFailed => "resource_failed",
            Self::HookFailed => "hook_failed",
            Self::HookInvalid => "hook_invalid",
            Self::InsideHook => "inside_hook",
            Self::ValueMissing => "value_missing",
            Self::NotGenerated => "not_generated",
            Self::VariableTooLong => "variable_too_long",
            Self::VaultValueInvalid => "vault_value_invalid",
            Self::NoTerminal => "no_terminal",
            Self::NotConfirmed => "not_confirmed",
            Self::ExecFailed => "exec_failed",
            Self::SkillExists => "skill_exists",
            Self::SkillFailed => "skill_failed",
        }
    }

    /// 2 is only for a command line wtctl cannot accept. Every other failure
    /// is 1, and its code tells the caller which one it is.
    #[must_use]
    pub const fn exit_status(self) -> u8 {
        match self {
            Self::Usage => 2,
            Self::ServerNotRunning
            | Self::ServerAlreadyRunning
            | Self::ServerStartFailed
            | Self::ServerSocketLost
            | Self::ServerUnreachable
            | Self::VersionMismatch
            | Self::AutoStartUnavailable
            | Self::AutoStartFailed
            | Self::DatabaseTooNew
            | Self::NotInWorktree
            | Self::GitFailed
            | Self::BaseBranchNotFound
            | Self::BranchNotFound
            | Self::BranchExists
            | Self::BranchInUse
            | Self::PoolFull
            | Self::NoMainCheckout
            | Self::ConfigExists
            | Self::ConfigWriteFailed
            | Self::ConfigNotFound
            | Self::ConfigInvalid
            | Self::SettingsInvalid
            | Self::NamespaceNotFound
            | Self::NamespaceRequired
            | Self::VariantNotFound
            | Self::NotAttached
            | Self::WorktreeCopied
            | Self::DetachRunning
            | Self::EnvironmentAttached
            | Self::EnvironmentNotFound
            | Self::EnvironmentFileFailed
            | Self::DatabaseFailed
            | Self::NoFreePort
            | Self::ResourceFailed
            | Self::HookFailed
            | Self::HookInvalid
            | Self::InsideHook
            | Self::ValueMissing
            | Self::NotGenerated
            | Self::VariableTooLong
            | Self::VaultValueInvalid
            | Self::NoTerminal
            | Self::NotConfirmed
            | Self::ExecFailed
            | Self::SkillExists
            | Self::SkillFailed => 1,
        }
    }
}
