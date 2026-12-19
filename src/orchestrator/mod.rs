//! Carries out lifecycle operations: the order between resources, hooks,
//! variables and cleanup.
//!
//! Both `cli` and `server` call this module. It uses neither of them, and it
//! does not print.
