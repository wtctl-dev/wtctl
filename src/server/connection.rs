use std::sync::Arc;

use tracing::warn;
use wtctl_model::{GeneratedValue, Rotation};
use wtctl_platform::Stream;
use wtctl_registry::{ChangeError, Registry};

use crate::protocol::{self, Answer, Database, ErrorKind, Incoming, Request};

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
                Ok(Found {
                    environments,
                    values,
                    rotation,
                }) => Answer::Ok {
                    stopping,
                    database,
                    environments,
                    values,
                    rotation,
                },
                Err(ChangeError::NoFreePort) => {
                    warn!("there is no free port left to give");
                    let kind = ErrorKind::NoFreePort;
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

/// What the answer to a request holds.
#[derive(Default)]
struct Found {
    environments: Vec<String>,
    values: Vec<GeneratedValue>,
    rotation: Option<Rotation>,
}

/// Does what a request asks of the registry.
async fn carry_out(request: Request, registry: &Registry) -> Result<Found, ChangeError> {
    let mut found = Found::default();
    match request {
        Request::Status | Request::Stop => {}
        Request::CreateEnvironment { project, attempt } => {
            let created = registry.create_environment(&project, &attempt).await?;
            found.environments = vec![created];
        }
        Request::FindEnvironment { environment } => {
            if registry.has_environment(environment.clone()).await? {
                found.environments = vec![environment];
            }
        }
        Request::ListEnvironments { project } => {
            found.environments = registry.environments(project).await?;
        }
        Request::RemoveEnvironment { environment } => {
            registry.remove_environment(environment).await?;
        }
        Request::MakeValues {
            environment,
            wanted,
        } => {
            if let Some(values) = registry.make_values(environment.clone(), wanted).await? {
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
            found.values = registry.values(environment).await?;
        }
    }
    Ok(found)
}
