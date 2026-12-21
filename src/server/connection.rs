use std::sync::Arc;

use tracing::warn;
use wtctl_platform::Stream;
use wtctl_registry::{ChangeError, MadeValues, Registry};

use crate::protocol::{self, Answer, Asker, Database, ErrorKind, Found, Incoming, Request};

/// Answers the one request a connection carries. Gives the connection back
/// when the caller may wait for the server to exit, because it asked for that
/// or because the server is already `stopping`, and closes it otherwise.
pub(super) async fn handle(
    mut stream: Stream,
    registry: Arc<Registry>,
    stopping: bool,
) -> Option<Stream> {
    let (answer, wait) = match protocol::read_request(&mut stream).await {
        Ok(Incoming::Request(request)) => {
            let wait = stopping || request == Request::Stop;
            let database = (request == Request::Status).then(|| Database {
                path: registry.path().display().to_string(),
                layout: registry.layout(),
            });
            let answer = match carry_out(request, &registry).await {
                Ok(found) => Answer::Ok {
                    stopping,
                    database,
                    found: Box::new(found),
                },
                Err(ChangeError::NoFreePort) => {
                    warn!("there is no free port left to give");
                    let kind = ErrorKind::NoFreePort;
                    Answer::Error { kind }
                }
                // It is no failure of the server: the worktree was detached.
                Err(ChangeError::NoEnvironment) => {
                    let kind = ErrorKind::NoEnvironment;
                    Answer::Error { kind }
                }
                Err(error) => {
                    warn!("could not use the database: {error}");
                    let kind = ErrorKind::DatabaseFailed;
                    Answer::Error { kind }
                }
            };
            (answer, wait)
        }
        Ok(Incoming::OtherVersion(version)) => {
            warn!("refused a request from another version of wtctl, {version:?}");
            let kind = ErrorKind::VersionMismatch;
            (Answer::Error { kind }, false)
        }
        Err(error) => {
            warn!("closed a connection: {error}");
            return None;
        }
    };

    if let Err(error) = protocol::write_reply(&mut stream, answer).await {
        warn!("could not answer a request: {error}");
    }
    wait.then_some(stream)
}

/// Does what a request asks of the registry.
async fn carry_out(request: Request, registry: &Registry) -> Result<Found, ChangeError> {
    let mut found = Found::default();
    match request {
        Request::Status | Request::Stop => {}
        Request::CreateEnvironment {
            project,
            attempt,
            path,
        } => {
            let created = registry.create_environment(&project, &attempt, &path);
            found.environments = vec![created.await?];
        }
        Request::FindEnvironment { environment, asker } => {
            let id = environment.clone();
            let is_known = match asker {
                Asker::OwnWorktree => registry.use_environment(id).await?,
                Asker::Onlooker => registry.has_environment(id).await?,
            };
            if is_known {
                found.environments = vec![environment];
            }
        }
        Request::ListEnvironments { project } => {
            found.records = registry.environments(project).await?;
        }
        Request::RemoveEnvironment { environment } => {
            found.records = registry
                .remove_environment(environment)
                .await?
                .into_iter()
                .collect();
        }
        Request::MakeValues {
            environment,
            wanted,
            path,
        } => {
            let made = registry.make_values(environment.clone(), wanted, path);
            if let Some(MadeValues { values, lost }) = made.await? {
                if lost > 0 {
                    warn!(
                        "replaced {lost} of the secrets of environment {environment}, which could \
                         not be decrypted"
                    );
                }
                found.environments = vec![environment];
                found.values = values;
            }
        }
        Request::RotateValues {
            environment,
            wanted,
            scope,
        } => {
            found.rotation = registry.rotate_values(environment, wanted, scope).await?;
        }
        Request::ListValues { environment } => {
            found.listed = registry.values(environment).await?;
        }
        Request::SetVaultValue { scope, name, value } => {
            registry.set_vault_value(scope, name, value).await?;
        }
        Request::RemoveVaultValue { scope, name } => {
            found.vault_value_removed = registry.remove_vault_value(scope, name).await?;
        }
        Request::ReadVaultValues { scope, names } => {
            found.vault_values = registry.vault_values(scope, names).await?;
        }
        Request::ListVaultValues { scope } => {
            found.listed_vault_values = registry.list_vault_values(scope).await?;
        }
    }
    Ok(found)
}
