use std::fmt;

use serde::Serialize;

use super::error::Error;
use super::git;

#[derive(Serialize)]
pub(super) struct Valid {
    config: String,
    namespaces: Vec<Namespace>,
}

#[derive(Serialize)]
struct Namespace {
    name: String,
    path: String,
}

pub(super) async fn validate() -> Result<Valid, Error> {
    let config = wtctl_config::validate(&git::root().await?, git::is_repository)?;
    Ok(Valid {
        config: config.file.display().to_string(),
        namespaces: config
            .namespaces
            .into_iter()
            .map(|(name, namespace)| Namespace {
                name,
                path: namespace.path,
            })
            .collect(),
    })
}

impl fmt::Display for Valid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} is valid", self.config)?;
        for Namespace { name, path } in &self.namespaces {
            write!(f, "\nnamespace {name} has the folder {path}")?;
        }
        Ok(())
    }
}
