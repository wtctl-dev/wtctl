//! Carries out lifecycle operations: the order between resources, hooks,
//! variables and cleanup.
//!
//! Both `cli` and `server` call this module. It uses neither of them, and it
//! does not print.

mod resources;
mod variables;
mod vault;

pub(crate) use resources::{
    Declared, Leftover, NotSetUp, Reason, Records, Removed, Report, Resources, Unremovable,
};
pub(crate) use variables::{Resolved, Sources, VariablesError, variables, wanted_values};
pub(crate) use vault::{NoVaultValue, Standing, State, needed_from_vault, standings};
