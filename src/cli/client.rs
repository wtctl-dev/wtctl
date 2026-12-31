use std::collections::BTreeSet;
use std::io;
use std::path::Path;
use std::time::Duration;

use tokio::io::AsyncReadExt;
use tokio::time::{sleep, timeout};
use wtctl_model::{
    EnvironmentRecord, GeneratedValue, Id, InUse, ListedResource, ListedValue, ListedVaultValue,
    ResourceName, ResourceRecord, ResourceSecret, Rotation, Scope, SettingsHash, StoredResource,
    StoredVaultValue, Suspension, VaultName, VaultScope, VaultValue, WantedResourceValue,
    WantedValue,
};
use wtctl_platform::{ConnectError, Directories, EnvironmentLock, Stream};

use super::environment_lock;
use super::error::Error;
use crate::orchestrator::{Records, SuspensionRecords, ValueRecords};
use crate::protocol::{self, Answer, Asker, Database, ErrorKind, Found, Reply, Request};

/// How often a request is sent when the server ends the connection.
const ATTEMPTS: usize = 3;

const RETRY_PAUSE: Duration = Duration::from_millis(50);

const EXIT_LIMIT: Duration = Duration::from_secs(10);

/// A server that did what it was asked.
pub(super) struct Answered {
    /// The version of the server.
    pub(super) version: String,
    /// It was already stopping when it was asked.
    pub(super) stopping: bool,
    /// What it said of its database, if that was asked.
    pub(super) database: Option<Database>,
    /// What it found or made in its registry.
    found: Found,
    /// The request was sent again, after the server had ended a connection that may
    /// have carried it. It may have been carried out then, and its answer was lost.
    is_repeat: bool,
    stream: Stream,
}

/// What came of a request to remove an environment.
pub(super) enum Removal {
    Removed(EnvironmentRecord),
    NotFound,
    /// The server had no such environment when the request was sent again. Most
    /// likely, the first request removed it, and its answer was lost.
    NotFoundOnRepeat,
}

/// Sends one request to the server that listens on `socket`, and reads its
/// reply.
pub(super) async fn send(socket: &Path, request: Request) -> Result<Answered, Error> {
    let answered = ask(socket, request).await?;
    answered.ok_or_else(|| {
        unreachable(
            socket,
            "it says that an environment has resources, and was not asked to remove one",
        )
    })
}

/// The same as `send`. There is nothing when the environment that was to be removed has a
/// resource that is not in the request.
async fn ask(socket: &Path, request: Request) -> Result<Option<Answered>, Error> {
    let mut attempts = 1;
    let mut is_repeat = false;
    let (reply, stream) = loop {
        match exchange(socket, &request).await {
            Ok(answered) => break answered,
            Err(Failure::Connect(ConnectError::NoListener)) => {
                return Err(Error::ServerNotRunning {
                    socket: socket.to_owned(),
                });
            }
            // A server that exits resets or closes the connections it has not
            // answered. Connecting again tells whether one is still there.
            Err(failure) if failure.is_disconnect() && attempts < ATTEMPTS => {
                // Before it connects, no server can have seen the request.
                is_repeat |= matches!(failure, Failure::Exchange(_));
                attempts += 1;
                sleep(RETRY_PAUSE).await;
            }
            Err(failure) => return Err(unreachable(socket, &failure.to_string())),
        }
    };

    match reply.answer {
        Answer::Ok {
            stopping,
            database,
            found,
        } => Ok(Some(Answered {
            version: reply.version,
            stopping,
            database,
            found: *found,
            is_repeat,
            stream,
        })),
        Answer::Error {
            kind: ErrorKind::VersionMismatch,
        } => Err(Error::VersionMismatch {
            server: reply.version,
        }),
        Answer::Error {
            kind: ErrorKind::DatabaseFailed,
        } => Err(Error::DatabaseFailed {
            log: Directories::from_env()?.log(),
        }),
        Answer::Error {
            kind: ErrorKind::NoFreePort,
        } => Err(Error::NoFreePort),
        Answer::Error {
            kind: ErrorKind::NoEnvironment,
        } => Err(Error::EnvironmentGone),
        Answer::Error {
            kind: ErrorKind::HasResources,
        } => Ok(None),
    }
}

/// Fails unless there is a server that answers this wtctl.
pub(super) async fn require_server() -> Result<(), Error> {
    let socket = Directories::from_env()?.socket();
    send(&socket, Request::Status).await.map(drop)
}

/// What the server keeps of the environment, if it knows it.
pub(super) async fn find_environment(
    environment: String,
    asker: Asker,
) -> Result<Option<EnvironmentRecord>, Error> {
    let socket = Directories::from_env()?.socket();
    let request = Request::FindEnvironment { environment, asker };
    Ok(send(&socket, request).await?.found.records.pop())
}

/// The suspension of the environment, if there is one. It fails when the environment is gone.
pub(super) async fn suspension(environment: String) -> Result<Option<Suspension>, Error> {
    let found = find_environment(environment, Asker::Onlooker).await?;
    Ok(found.ok_or(Error::EnvironmentGone)?.suspension)
}

/// What the server keeps of every environment of `project`, or of every project
/// without one.
pub(super) async fn list_environments(
    project: Option<String>,
) -> Result<Vec<EnvironmentRecord>, Error> {
    let socket = Directories::from_env()?.socket();
    let request = Request::ListEnvironments { project };
    Ok(send(&socket, request).await?.found.records)
}

/// Asks to remove the environment with the records of these resources. When it was
/// there, the answer holds what the server kept of it. There is nothing when it has
/// another resource.
pub(super) async fn remove_environment(
    environment: String,
    resources: Vec<ResourceRecord>,
) -> Result<Option<Removal>, Error> {
    let socket = Directories::from_env()?.socket();
    let request = Request::RemoveEnvironment {
        environment,
        resources,
    };
    let Some(mut answered) = ask(&socket, request).await? else {
        return Ok(None);
    };
    Ok(Some(match answered.found.records.pop() {
        Some(record) => Removal::Removed(record),
        None if answered.is_repeat => Removal::NotFoundOnRepeat,
        None => Removal::NotFound,
    }))
}

/// The records of an environment, which the server keeps of its resources and values.
pub(super) struct EnvironmentRecords {
    /// The ID of the environment.
    pub(super) environment: String,
}

impl Records for EnvironmentRecords {
    type Error = Error;
    type Dropped = Removal;
    type Lock = EnvironmentLock;

    async fn lock(&self) -> Result<EnvironmentLock, Error> {
        environment_lock::take(&self.environment).await
    }

    async fn read(&self) -> Result<Vec<StoredResource>, Error> {
        let socket = Directories::from_env()?.socket();
        let environment = self.environment.clone();
        let request = Request::ReadResources { environment };
        Ok(send(&socket, request).await?.found.resources)
    }

    async fn record(
        &self,
        record: ResourceRecord,
        wanted: Vec<WantedResourceValue>,
        secrets: Vec<ResourceSecret>,
    ) -> Result<StoredResource, Error> {
        let socket = Directories::from_env()?.socket();
        let request = Request::RecordResource {
            environment: self.environment.clone(),
            record,
            wanted,
            secrets,
        };
        let recorded = send(&socket, request).await?.found.resources.pop();
        recorded.ok_or_else(|| unreachable(&socket, "its answer holds no resource"))
    }

    async fn update(
        &self,
        resource: &ResourceName,
        settings: SettingsHash,
        secrets: Vec<ResourceSecret>,
    ) -> Result<bool, Error> {
        let socket = Directories::from_env()?.socket();
        let request = Request::UpdateResource {
            environment: self.environment.clone(),
            resource: resource.clone(),
            settings,
            secrets,
        };
        Ok(send(&socket, request).await?.found.resource_recorded)
    }

    async fn finish(&self, resource: &ResourceName) -> Result<bool, Error> {
        let socket = Directories::from_env()?.socket();
        let request = Request::FinishResource {
            environment: self.environment.clone(),
            resource: resource.clone(),
        };
        Ok(send(&socket, request).await?.found.resource_recorded)
    }

    async fn forget(&self, resource: &ResourceName) -> Result<(), Error> {
        let socket = Directories::from_env()?.socket();
        let request = Request::ForgetResource {
            environment: self.environment.clone(),
            resource: resource.clone(),
        };
        send(&socket, request).await?;
        Ok(())
    }

    async fn drop_environment(&self, left: &[ResourceRecord]) -> Result<Option<Removal>, Error> {
        remove_environment(self.environment.clone(), left.to_vec()).await
    }
}

impl SuspensionRecords for EnvironmentRecords {
    async fn suspension(&self) -> Result<Option<Suspension>, Error> {
        suspension(self.environment.clone()).await
    }

    async fn begin_suspension(&self) -> Result<(), Error> {
        let socket = Directories::from_env()?.socket();
        let environment = self.environment.clone();
        send(&socket, Request::BeginSuspension { environment }).await?;
        Ok(())
    }

    async fn finish_suspension(&self) -> Result<Suspension, Error> {
        let socket = Directories::from_env()?.socket();
        let environment = self.environment.clone();
        let finished = send(&socket, Request::FinishSuspension { environment }).await?;
        let suspension = finished.found.suspension;
        suspension.ok_or_else(|| unreachable(&socket, "its answer holds no suspension"))
    }

    async fn end_suspension(&self) -> Result<(), Error> {
        let socket = Directories::from_env()?.socket();
        let environment = self.environment.clone();
        send(&socket, Request::EndSuspension { environment }).await?;
        Ok(())
    }
}

impl ValueRecords for EnvironmentRecords {
    async fn values(&self, wanted: Vec<WantedValue>) -> Result<Vec<GeneratedValue>, Error> {
        let made = make_values(self.environment.clone(), wanted, InUse::Keep, None);
        made.await?.ok_or(Error::EnvironmentGone)
    }

    async fn rotate(&self, wanted: Vec<WantedValue>, scope: &Scope) -> Result<Rotation, Error> {
        let socket = Directories::from_env()?.socket();
        let before = values(self.environment.clone()).await?;
        let request = Request::RotateValues {
            environment: self.environment.clone(),
            wanted,
            scope: scope.clone(),
        };
        let answered = send(&socket, request).await?;
        let mut rotation = answered.found.rotation.ok_or(Error::EnvironmentGone)?;
        if answered.is_repeat {
            // What the first request has removed, only its lost answer has named.
            let after = values(self.environment.clone()).await?;
            let after: BTreeSet<_> = after.into_iter().map(|value| value.variable).collect();
            let before = before.into_iter().map(|value| value.variable);
            rotation.removed = before.filter(|value| !after.contains(value)).collect();
        }
        Ok(rotation)
    }

    async fn vault_values(
        &self,
        project: &Id,
        names: Vec<VaultName>,
    ) -> Result<Vec<StoredVaultValue>, Error> {
        let scope = VaultScope::Environment {
            id: self.environment.clone(),
            project: project.to_string(),
        };
        vault_values(scope, names).await
    }
}

/// Asks for a new environment of `project`, and returns its ID. `path` is the
/// root of the worktree.
pub(super) async fn create_environment(
    project: String,
    attempt: String,
    path: String,
) -> Result<String, Error> {
    let socket = Directories::from_env()?.socket();
    let request = Request::CreateEnvironment {
        project,
        attempt,
        path,
    };
    let created = send(&socket, request).await?.found.environments.pop();
    created.ok_or_else(|| unreachable(&socket, "its answer names no environment"))
}

/// Asks for values of the environment, which are made if they are missing. `in_use` says
/// what to do when one has to be replaced that a resource uses. There is nothing when the
/// server does not know the environment. `path` is the root of the worktree, which only
/// `attach` sends.
pub(super) async fn make_values(
    environment: String,
    wanted: Vec<WantedValue>,
    in_use: InUse,
    path: Option<String>,
) -> Result<Option<Vec<GeneratedValue>>, Error> {
    let socket = Directories::from_env()?.socket();
    let request = Request::MakeValues {
        environment,
        wanted,
        in_use,
        path,
    };
    let found = send(&socket, request).await?.found;
    Ok((!found.environments.is_empty()).then_some(found.values))
}

/// Asks for every value that the environment has. A secret comes without its text.
pub(super) async fn values(environment: String) -> Result<Vec<ListedValue>, Error> {
    let socket = Directories::from_env()?.socket();
    let request = Request::ListValues { environment };
    Ok(send(&socket, request).await?.found.listed)
}

/// Asks for every resource that the environment has, without its values.
pub(super) async fn resources(environment: String) -> Result<Vec<ListedResource>, Error> {
    let socket = Directories::from_env()?.socket();
    let request = Request::ListResources { environment };
    Ok(send(&socket, request).await?.found.listed_resources)
}

/// Asks for the namespaces whose create hooks have succeeded in the environment.
pub(super) async fn finished_hooks(environment: String) -> Result<Vec<String>, Error> {
    let socket = Directories::from_env()?.socket();
    let request = Request::ReadHooks { environment };
    Ok(send(&socket, request).await?.found.finished_hooks)
}

/// Records that the create hooks of the namespace are about to run. They are due from then on.
pub(super) async fn begin_hooks(environment: String, namespace: String) -> Result<(), Error> {
    let socket = Directories::from_env()?.socket();
    let request = Request::BeginHooks {
        environment,
        namespace,
    };
    send(&socket, request).await?;
    Ok(())
}

/// Records that the create hooks of the namespace have succeeded. `resources` are those of its
/// resources that they were told are new.
pub(super) async fn finish_hooks(
    environment: String,
    namespace: String,
    resources: Vec<ResourceName>,
) -> Result<(), Error> {
    let socket = Directories::from_env()?.socket();
    let request = Request::FinishHooks {
        environment,
        namespace,
        resources,
    };
    send(&socket, request).await?;
    Ok(())
}

/// Stores a value in the vault, in the place of the one that the scope has.
pub(super) async fn set_vault_value(
    scope: VaultScope,
    name: VaultName,
    value: VaultValue,
) -> Result<(), Error> {
    let socket = Directories::from_env()?.socket();
    let request = Request::SetVaultValue { scope, name, value };
    send(&socket, request).await?;
    Ok(())
}

/// Removes a value of the scope from the vault, and returns whether there was one. When
/// the request was sent again and there is none, the first one has most likely removed
/// it, and its answer was lost.
pub(super) async fn remove_vault_value(scope: VaultScope, name: VaultName) -> Result<bool, Error> {
    let socket = Directories::from_env()?.socket();
    let request = Request::RemoveVaultValue { scope, name };
    let answered = send(&socket, request).await?;
    Ok(answered.found.vault_value_removed || answered.is_repeat)
}

/// The values that apply in the scope, of these names.
pub(super) async fn vault_values(
    scope: VaultScope,
    names: Vec<VaultName>,
) -> Result<Vec<StoredVaultValue>, Error> {
    let socket = Directories::from_env()?.socket();
    let request = Request::ReadVaultValues { scope, names };
    Ok(send(&socket, request).await?.found.vault_values)
}

/// The names of all values that apply in the scope.
pub(super) async fn list_vault_values(scope: VaultScope) -> Result<Vec<ListedVaultValue>, Error> {
    let socket = Directories::from_env()?.socket();
    let request = Request::ListVaultValues { scope };
    Ok(send(&socket, request).await?.found.listed_vault_values)
}

/// The names of the values that the vault has only for this environment.
pub(super) async fn environment_vault_names(environment: String) -> Result<Vec<VaultName>, Error> {
    let socket = Directories::from_env()?.socket();
    let request = Request::ListEnvironmentVaultNames { environment };
    Ok(send(&socket, request).await?.found.vault_names)
}

/// The server has answered something that cannot be true.
pub(super) fn wrong_answer(reason: &str) -> Error {
    match Directories::from_env() {
        Ok(directories) => unreachable(&directories.socket(), reason),
        Err(error) => error.into(),
    }
}

impl Answered {
    /// Waits for the server to exit. A server that is stopping, or was asked to
    /// stop, keeps the connection open for as long as it lives.
    pub(super) async fn exited(mut self, socket: &Path) -> Result<(), Error> {
        // However the connection ends, the server is gone.
        match timeout(EXIT_LIMIT, self.stream.read_to_end(&mut Vec::new())).await {
            Ok(_) => Ok(()),
            Err(_) => Err(unreachable(
                socket,
                &format!(
                    "it is stopping, but has not exited after {} seconds",
                    EXIT_LIMIT.as_secs()
                ),
            )),
        }
    }
}

/// Why a request got no reply.
#[derive(Debug, thiserror::Error)]
enum Failure {
    #[error(transparent)]
    Connect(#[from] ConnectError),
    #[error(transparent)]
    Exchange(#[from] protocol::Error),
}

impl Failure {
    /// Whether the server has ended the connection. It can show as early as while
    /// connecting.
    fn is_disconnect(&self) -> bool {
        match self {
            Self::Connect(ConnectError::Other(error))
            | Self::Exchange(protocol::Error::Io(error)) => matches!(
                error.kind(),
                io::ErrorKind::ConnectionReset
                    | io::ErrorKind::BrokenPipe
                    // On macOS, the user at the other end is not known any more.
                    | io::ErrorKind::NotConnected
            ),
            Self::Exchange(protocol::Error::Closed) => true,
            Self::Connect(ConnectError::NoListener | ConnectError::NotOwned)
            | Self::Exchange(
                protocol::Error::TimedOut
                | protocol::Error::TooLarge(_)
                | protocol::Error::Unreadable(_),
            ) => false,
        }
    }
}

async fn exchange(socket: &Path, request: &Request) -> Result<(Reply, Stream), Failure> {
    let mut stream = wtctl_platform::connect(socket).await?;
    protocol::write_request(&mut stream, request).await?;
    let reply = protocol::read_reply(&mut stream).await?;
    Ok((reply, stream))
}

fn unreachable(socket: &Path, reason: &str) -> Error {
    Error::ServerUnreachable {
        socket: socket.to_owned(),
        reason: reason.to_owned(),
    }
}
