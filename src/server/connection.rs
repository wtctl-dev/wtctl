use std::sync::Arc;

use tracing::warn;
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
            let answer = match environments(request, &registry).await {
                Ok(environments) => Answer::Ok {
                    stopping,
                    database,
                    environments,
                },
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

/// Does what a request about environments asks for, and returns the IDs that
/// its answer holds.
async fn environments(request: Request, registry: &Registry) -> Result<Vec<String>, ChangeError> {
    Ok(match request {
        Request::Status | Request::Stop => Vec::new(),
        Request::CreateEnvironment { project, attempt } => {
            vec![registry.create_environment(&project, &attempt).await?]
        }
        Request::FindEnvironment { environment } => {
            let is_known = registry.has_environment(environment.clone()).await?;
            is_known.then_some(environment).into_iter().collect()
        }
        Request::ListEnvironments { project } => registry.environments(project).await?,
        Request::RemoveEnvironment { environment } => {
            registry.remove_environment(environment).await?;
            Vec::new()
        }
    })
}
