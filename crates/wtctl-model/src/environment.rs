use serde::{Deserialize, Serialize};

/// What the registry keeps of an environment, apart from its values.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EnvironmentRecord {
    pub id: String,
    pub project: String,
    /// The root of the worktree when it was last attached. It is only for people
    /// to see: the worktree may have been moved or deleted since.
    pub last_known_path: Option<String>,
    /// When a command in the worktree last used the environment, in seconds
    /// since 1970.
    pub last_used: Option<i64>,
}

/// What wtctl keeps in a worktree is in this folder at its root.
pub const WORKTREE_FOLDER: &str = ".wtctl";
