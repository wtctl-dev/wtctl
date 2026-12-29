use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use super::error::Error;
use super::git::{self, MainCheckout};

/// What wtctl tells a program about the worktree that it runs in, apart from the variables of
/// the config. The config can have none of these names.
pub(super) struct AboutWorktree {
    environment: String,
    root: PathBuf,
    main_checkout: Option<PathBuf>,
    branch: Option<String>,
}

impl AboutWorktree {
    pub(super) async fn of(root: &Path, environment: &str) -> Result<Self, Error> {
        let (branch, main_checkout) =
            tokio::try_join!(git::branch(root), git::main_checkout(root))?;
        Ok(Self {
            environment: environment.to_owned(),
            root: root.to_owned(),
            main_checkout: match main_checkout {
                MainCheckout::Here => Some(root.to_owned()),
                MainCheckout::Elsewhere(folder) => Some(folder),
                MainCheckout::Missing => None,
            },
            branch,
        })
    }

    /// A program must not get one without a value, whoever has set it.
    pub(super) fn variables(&self) -> [(&'static str, Option<&OsStr>); 4] {
        let main_checkout = self.main_checkout.as_deref().map(Path::as_os_str);
        [
            ("WTCTL_ENVIRONMENT", Some(self.environment.as_ref())),
            ("WTCTL_WORKTREE", Some(self.root.as_os_str())),
            ("WTCTL_MAIN_CHECKOUT", main_checkout),
            ("WTCTL_BRANCH", self.branch.as_deref().map(OsStr::new)),
        ]
    }
}
