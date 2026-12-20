//! Carries out lifecycle operations: the order between resources, hooks,
//! variables and cleanup.
//!
//! Both `cli` and `server` call this module. It uses neither of them, and it
//! does not print.

mod variables;

pub(crate) use variables::{Resolved, VariablesError, variables, wanted_values};
