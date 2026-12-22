//! The rules for the names that a config gives.

use wtctl_model::WORKTREE_FOLDER;

/// Everybody would take a namespace of this name for the one of the root.
const ROOT: &str = "root";

/// What a reference can say in the place of a namespace, now or in a later
/// wtctl. Nobody would write `env` for anything else.
pub(crate) const KEPT: [&str; 10] = [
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

/// The folders whose files keep the worktree working.
const WORKING_FOLDERS: [&str; 2] = [".git", WORKTREE_FOLDER];

// Namespaces become part of the names of databases and containers. Some of
// those ignore case, and Postgres cuts a name at 63 bytes.
pub(crate) fn is_namespace_name(name: &str) -> bool {
    name.len() <= 32
        && name.starts_with(|c: char| c.is_ascii_lowercase())
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// Resources become part of the same names.
pub(crate) fn is_resource_name(name: &str) -> bool {
    is_namespace_name(name)
}

/// A reference names a variant like a namespace.
pub(crate) fn is_variant_name(name: &str) -> bool {
    is_namespace_name(name)
}

/// Whether no namespace and no variant can have this name, although it has the right form.
pub(crate) fn is_kept(name: &str) -> bool {
    KEPT.contains(&name)
}

/// The folder among `parts` of a path in which a config can name nothing.
pub(crate) fn working_folder(parts: &[&str]) -> Option<&'static str> {
    // The file system of a Mac takes `.GIT` for the same folder.
    let is_there = |folder: &&str| parts.iter().any(|part| part.eq_ignore_ascii_case(folder));
    WORKING_FOLDERS.into_iter().find(is_there)
}

/// Whether the name is kept for the namespace of the root, and `folder` is
/// another one.
pub(crate) fn misuses_root(name: &str, folder: &str) -> bool {
    name == ROOT && folder != "."
}
