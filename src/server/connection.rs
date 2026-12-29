use std::sync::Arc;

use tokio::task::spawn_blocking;
use tracing::warn;
use wtctl_model::Id;
use wtctl_platform::{Directories, EnvironmentLock, Stream};
use wtctl_registry::{ChangeError, MadeValues, RecordedResource, Registry};

use crate::protocol::{self, Answer, Asker, Database, ErrorKind, Found, Incoming, Request};

/// Answers the one request a connection carries. Gives the connection back
/// when the caller may wait for the server to exit, because it asked for that
/// or because the server is already `stopping`, and closes it otherwise.
pub(super) async fn handle(
    mut stream: Stream,
    registry: Arc<Registry>,
    directories: Arc<Directories>,
    stopping: bool,
) -> Option<Stream> {
    let (answer, wait) = match protocol::read_request(&mut stream).await {
        Ok(Incoming::Request(request)) => {
            let wait = stopping || *request == Request::Stop;
            let database = (*request == Request::Status).then(|| Database {
                path: registry.path().display().to_string(),
                layout: registry.layout(),
            });
            let answer = match carry_out(*request, &registry, &directories).await {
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
                // Nor is this: another command recorded one meanwhile.
                Err(ChangeError::HasResources) => {
                    let kind = ErrorKind::HasResources;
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
#[expect(
    clippy::too_many_lines,
    reason = "it has one short arm for each request, and nothing else"
)]
async fn carry_out(
    request: Request,
    registry: &Registry,
    directories: &Arc<Directories>,
) -> Result<Found, ChangeError> {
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
            let record = match asker {
                Asker::OwnWorktree => registry.use_environment(environment).await?,
                Asker::Onlooker => registry.environment(environment).await?,
            };
            found.records = record.into_iter().collect();
        }
        Request::ListEnvironments { project } => {
            found.records = registry.environments(project).await?;
        }
        Request::RemoveEnvironment {
            environment,
            resources,
        } => {
            let removed = registry.remove_environment(environment.clone(), resources);
            found.records = removed.await?.into_iter().collect();
            delete_lock(&environment, directories).await;
        }
        Request::MakeValues {
            environment,
            wanted,
            in_use,
            path,
        } => {
            let made = registry.make_values(environment.clone(), wanted, in_use, path);
            if let Some(MadeValues { values, lost }) = made.await? {
                warn_of_lost(lost, &environment);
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
        Request::ListEnvironmentVaultNames { environment } => {
            found.vault_names = registry.environment_vault_names(environment).await?;
        }
        Request::RecordResource {
            environment,
            record,
            wanted,
            secrets,
        } => {
            let recorded = registry.record_resource(environment.clone(), record, wanted, secrets);
            let RecordedResource { resource, lost } = recorded.await?;
            warn_of_lost(lost, &environment);
            found.resources = vec![resource];
        }
        Request::UpdateResource {
            environment,
            resource,
            settings,
            secrets,
        } => {
            let updated = registry.update_resource(environment, resource, settings, secrets);
            found.resource_recorded = updated.await?;
        }
        Request::FinishResource {
            environment,
            resource,
        } => {
            found.resource_recorded = registry.finish_resource(environment, resource).await?;
        }
        Request::ForgetResource {
            environment,
            resource,
        } => {
            registry.forget_resource(environment, resource).await?;
        }
        Request::ListResources { environment } => {
            found.listed_resources = registry.resources(environment).await?;
        }
        Request::ReadResources { environment } => {
            found.resources = registry.read_resources(environment).await?;
        }
        Request::BeginSuspension { environment } => {
            registry.begin_suspension(environment).await?;
        }
        Request::FinishSuspension { environment } => {
            found.suspension = registry.finish_suspension(environment).await?;
        }
        Request::EndSuspension { environment } => {
            registry.end_suspension(environment).await?;
        }
        Request::ReadHooks { environment } => {
            found.finished_hooks = registry.finished_hooks(environment).await?;
        }
        Request::BeginHooks {
            environment,
            namespace,
        } => {
            registry.begin_hooks(environment, namespace).await?;
        }
        Request::FinishHooks {
            environment,
            namespace,
            resources,
        } => {
            let finished = registry.finish_hooks(environment, namespace, resources);
            finished.await?;
        }
    }
    Ok(found)
}

/// Deletes the file with the lock of an environment that is gone.
async fn delete_lock(environment: &str, directories: &Arc<Directories>) {
    // Anybody can ask for any text.
    let Some(id) = Id::parse(environment) else {
        return;
    };
    let directories = Arc::clone(directories);
    let deleted = spawn_blocking(move || EnvironmentLock::delete(&directories, &id));
    if let Ok(Err(error)) = deleted.await {
        warn!("could not delete the lock of environment {environment}: {error}");
    }
}

/// Says how many secrets of the environment were made again, if there were any.
fn warn_of_lost(secrets: usize, environment: &str) {
    if secrets > 0 {
        warn!(
            "replaced {secrets} of the secrets of environment {environment}, which could not be \
             decrypted"
        );
    }
}
