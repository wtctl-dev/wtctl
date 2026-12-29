use std::fmt;

use serde::Serialize;
use wtctl_model::Suspension;

use super::time::Time;

/// The suspension of an environment, as commands show it.
#[derive(Clone, Copy, Serialize)]
pub(super) struct ShownSuspension {
    since: Time,
    finished: bool,
}

/// The commands that start a suspended environment again.
pub(super) const RESUMING: &str = "`wtctl attach`, `exec`, `shell` and `rotate`";

impl ShownSuspension {
    /// A cell of a table, such as `2 hours ago`.
    pub(super) fn in_table(self, now: Time) -> String {
        let ago = self.since.ago(now);
        if self.finished {
            ago.to_string()
        } else {
            format!("{ago}, unfinished")
        }
    }

    /// What it means for the environment, in a sentence.
    pub(super) fn told(self, now: Time) -> impl fmt::Display {
        let ago = self.since.ago(now);
        if self.finished {
            format!("it was suspended {ago}, and keeps its data; {RESUMING} start it again")
        } else {
            format!(
                "it was suspended {ago}, but any part of it can still run; {RESUMING} start all of \
                 it again, and `wtctl suspend` stops the rest"
            )
        }
    }
}

impl From<Suspension> for ShownSuspension {
    fn from(Suspension { since, finished }: Suspension) -> Self {
        Self {
            since: Time::from_seconds(since),
            finished,
        }
    }
}
