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
    /// There is none while the environment is in use.
    pub suspension: Option<Suspension>,
}

/// Some or all of what an environment runs has been stopped, and keeps its data.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Suspension {
    /// When it began, in seconds since 1970.
    pub since: i64,
    /// Everything has stopped. Otherwise, any part can still run or run again.
    pub finished: bool,
}

/// The folder at the root of a worktree that is there for wtctl. Apart from `LOCAL_FOLDER`,
/// what is in it belongs to the project.
pub const WORKTREE_FOLDER: &str = ".wtctl";

/// What wtctl itself keeps in a worktree is in this folder, and nowhere else.
pub const LOCAL_FOLDER: &str = ".wtctl/local";
