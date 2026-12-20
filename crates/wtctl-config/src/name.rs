//! The rules for the names that a config gives.

/// What a reference can say in the place of a namespace, now or in a later
/// wtctl. Nobody would write `env` for anything else.
const KEPT: [&str; 10] = [
    "environment",
    "env",
    "shell",
    "project",
    "worktree",
    "namespace",
    "resource",
    "vault",
    "secret",
    "wtctl",
];

// Namespaces become part of the names of databases and containers. Some of
// those ignore case, and Postgres cuts a name at 63 bytes.
pub(crate) fn is_namespace_name(name: &str) -> bool {
    name.len() <= 32
        && name.starts_with(|c: char| c.is_ascii_lowercase())
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// Whether no namespace can have this name, although it has the right form.
pub(crate) fn is_kept(name: &str) -> bool {
    KEPT.contains(&name)
}

pub(crate) fn is_variable_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with(|c: char| c.is_ascii_digit())
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}
