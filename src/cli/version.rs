use std::fmt;

use serde::Serialize;

#[derive(Serialize)]
pub(super) struct Version {
    version: &'static str,
}

impl Version {
    pub(super) fn current() -> Self {
        Self {
            version: env!("CARGO_PKG_VERSION"),
        }
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "wtctl {}", self.version)
    }
}
