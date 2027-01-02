//! Carries out lifecycle operations: the order between resources, hooks,
//! variables, copies and cleanup.
//!
//! Both `cli` and `server` call this module. It uses neither of them, and it
//! does not print.

mod agent_files;
mod copying;
mod env_files;
mod hooks;
mod kinds;
mod new_file;
mod newest_release;
mod resources;
mod rotate;
mod settings;
#[cfg(test)]
mod testing;
mod variables;
mod vault;
mod way;
mod workshop;

pub(crate) use agent_files::{AgentFile, AgentFiles, NotInstructed, instruct_agents};
pub(crate) use copying::{Copied, Finished, copy, remove_copies};
pub(crate) use env_files::{EnvFileContent, EnvFileWritten, NotWritten, write_env_files};
pub(crate) use hooks::{
    FoundHooks, Hook, Mistake, NamespaceHooks, NotCreated, Step, create_hook_folders,
    has_destroy_hooks, hook_files, steps_of,
};
pub(crate) use kinds::AdapterKinds;
pub(crate) use newest_release::{NewestRelease, is_version_check_on};
#[cfg(test)]
pub(crate) use resources::Cause;
pub(crate) use resources::{
    Action, Folders, Leftover, NotSetUp, NotStopped, NotSuspended, Outcome, Prepared, Reason,
    Records, Removed, Report, Resources, Resumed, StoppedResource, Suspended, SuspensionRecords,
    Unremovable,
};
pub(crate) use rotate::{NotRotated, RotationReport, ValueRecords};
pub(crate) use settings::{SettingsError, declared, missing_for_resources};
pub(crate) use variables::{Missing, Resolved, Sources, VariablesError, variables, wanted_values};
pub(crate) use vault::{
    NoVaultValue, Standing, State, needed_from_vault, needed_from_vault_by_resources, standings,
};
pub(crate) use workshop::Workshop;
