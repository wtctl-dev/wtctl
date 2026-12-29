//! The messages exchanged between the CLI and the server.
//!
//! They are private to this binary and may change in any release. Nothing
//! outside it may rely on them.
//!
//! One part stays the same in every release, because a CLI has to deal with a
//! server of another version: the fields `version` and `request` of a
//! request, the fields `version`, `ok` and `error.kind` of a reply, the
//! request `stop`, and the error kind `version_mismatch`.

mod line;

use std::ops::Not;

use serde::{Deserialize, Serialize};
use tokio::io::{AsyncRead, AsyncWrite};
use wtctl_model::{
    EnvironmentRecord, GeneratedValue, InUse, ListedResource, ListedValue, ListedVaultValue,
    ResourceName, ResourceRecord, ResourceSecret, Rotation, Scope, SettingsHash, StoredResource,
    StoredVaultValue, Suspension, VaultName, VaultScope, VaultValue, WantedResourceValue,
    WantedValue,
};

pub(crate) use line::Error;

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The most bytes that a message can have. The largest request stores one value of the
/// vault. An answer can hold all that a namespace needs, and JSON can make a value six
/// times as long. Linux starts no program with more than 6 MiB of variables, so there is
/// room for whatever a program can get.
const REQUEST_LIMIT: u64 = 1024 * 1024;
const REPLY_LIMIT: u64 = 64 * 1024 * 1024;

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "request", rename_all = "snake_case")]
pub(crate) enum Request {
    Status,
    Stop,
    /// The answer holds the ID of the new environment. A request that is sent
    /// again has the same `attempt`, and gets the same answer. `path` is the
    /// root of the worktree.
    CreateEnvironment {
        project: String,
        attempt: String,
        path: String,
    },
    /// The answer holds what the server keeps of the environment, if it knows it.
    FindEnvironment {
        environment: String,
        asker: Asker,
    },
    /// The answer holds what the server keeps of every environment of the
    /// project, or of every project without one. It does not count as a use.
    ListEnvironments {
        project: Option<String>,
    },
    /// The answer holds what the server kept of the environment, if there was
    /// one. It succeeds too when there was none. `resources` are those that the
    /// caller has removed or left behind. It fails when the environment has another.
    RemoveEnvironment {
        environment: String,
        #[serde(default)]
        resources: Vec<ResourceRecord>,
    },
    /// Makes the values that are missing or that another generator has made.
    /// The answer holds all that are wanted, and the ID if the server knows the
    /// environment. Sent again, it finds the values that were made before.
    /// `in_use` says what to do with a value that a resource uses. When it is replaced,
    /// the resource counts as unfinished.
    /// `path` is the root of the worktree, which only `attach` sends.
    MakeValues {
        environment: String,
        wanted: Vec<WantedValue>,
        in_use: InUse,
        path: Option<String>,
    },
    /// Replaces the values in the scope that are wanted or belong to a resource, and
    /// removes the others in it, but none that a resource uses. The answer says which those
    /// were and which resources need a new value, if the server knows the environment. Those
    /// resources count as unfinished. Sent again, it replaces the values again, and no longer
    /// names those that it has removed.
    RotateValues {
        environment: String,
        wanted: Vec<WantedValue>,
        scope: Scope,
    },
    /// The answer lists every value that the environment has, a secret without its
    /// text.
    ListValues {
        environment: String,
    },
    /// Stores a value that a developer supplies, in the place of the one that the
    /// scope has.
    SetVaultValue {
        scope: VaultScope,
        name: VaultName,
        value: VaultValue,
    },
    /// The answer says whether the scope had one. Sent again, it finds none.
    RemoveVaultValue {
        scope: VaultScope,
        name: VaultName,
    },
    /// The answer holds the values that apply in the scope, of these names.
    ReadVaultValues {
        scope: VaultScope,
        names: Vec<VaultName>,
    },
    /// The answer names every value that applies in the scope. In an environment that
    /// the server does not know, those are the project's.
    ListVaultValues {
        scope: VaultScope,
    },
    /// The answer names every value that is stored for the environment itself, for
    /// whichever project. It does not count as a use.
    ListEnvironmentVaultNames {
        environment: String,
    },
    /// Records a resource as unfinished, makes the values that it needs, and stores its
    /// secrets. The answer holds all of it. Sent again, it finds the values that were
    /// made before.
    RecordResource {
        environment: String,
        record: ResourceRecord,
        wanted: Vec<WantedResourceValue>,
        secrets: Vec<ResourceSecret>,
    },
    /// Stores the hash and the secrets that the config gives by now, and leaves alone all
    /// else that is stored of the resource. The answer says whether there is a record of
    /// it.
    UpdateResource {
        environment: String,
        resource: ResourceName,
        settings: SettingsHash,
        secrets: Vec<ResourceSecret>,
    },
    /// Calls a resource ready. The answer says whether there is a record of it.
    FinishResource {
        environment: String,
        resource: ResourceName,
    },
    /// Deletes the record of a resource with its values and its secrets. It succeeds too
    /// when there is none.
    ForgetResource {
        environment: String,
        resource: ResourceName,
    },
    /// The answer lists every resource that the environment has, without its values
    /// and its secrets.
    ListResources {
        environment: String,
    },
    /// The answer holds every resource that the environment has, with its values and its
    /// secrets.
    ReadResources {
        environment: String,
    },
    /// Records that the resources of the environment are about to be stopped, or started again.
    /// Sent again, it changes nothing.
    BeginSuspension {
        environment: String,
    },
    /// Records that everything in the environment has stopped. The answer holds the suspension.
    FinishSuspension {
        environment: String,
    },
    /// Records that everything in the environment runs again. Sent again, it changes nothing.
    EndSuspension {
        environment: String,
    },
    /// The answer holds the namespaces whose create hooks have succeeded in the environment.
    ReadHooks {
        environment: String,
    },
    /// Records that the create hooks of the namespace are about to run, and so are due until
    /// `FinishHooks`. Sent again, it changes nothing.
    BeginHooks {
        environment: String,
        namespace: String,
    },
    /// Records that the create hooks of the namespace have succeeded, and that they knew of
    /// these of its resources. Sent again, it changes nothing.
    FinishHooks {
        environment: String,
        namespace: String,
        resources: Vec<ResourceName>,
    },
}

/// Who asks about an environment. The server records when each environment was
/// last used, and only a command in its own worktree uses it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Asker {
    OwnWorktree,
    /// A command that only looks at it, such as `status --all`.
    Onlooker,
}

#[derive(Serialize)]
struct RequestMessage<'a> {
    version: &'static str,
    #[serde(flatten)]
    request: &'a Request,
}

/// What can be read of a request from any version.
#[derive(Deserialize)]
struct RequestHead {
    version: String,
    request: String,
}

/// A request as the server sees it.
pub(crate) enum Incoming {
    Request(Box<Request>),
    /// It comes from this other version, and must be refused.
    OtherVersion(String),
}

#[derive(Serialize, Deserialize)]
pub(crate) struct Reply {
    /// The version of the server.
    pub(crate) version: String,
    #[serde(flatten)]
    pub(crate) answer: Answer,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Answer {
    Ok {
        /// The server was already stopping when the request came. It then keeps
        /// the connection open for as long as it lives.
        #[serde(default, skip_serializing_if = "Not::not")]
        stopping: bool,
        /// Only the answer to `Request::Status` holds it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        database: Option<Database>,
        #[serde(flatten)]
        found: Box<Found>,
    },
    Error {
        kind: ErrorKind,
    },
}

/// What the answer to a request about the registry holds.
#[derive(Default, Serialize, Deserialize)]
pub(crate) struct Found {
    /// The IDs that `Request::CreateEnvironment` and `Request::MakeValues` ask for.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) environments: Vec<String>,
    /// What the server keeps of environments, which the answers to
    /// `Request::FindEnvironment`, `Request::ListEnvironments` and
    /// `Request::RemoveEnvironment` hold.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) records: Vec<EnvironmentRecord>,
    /// Only the answer to `Request::MakeValues` holds them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) values: Vec<GeneratedValue>,
    /// Only the answer to `Request::ListValues` holds them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) listed: Vec<ListedValue>,
    /// Only the answer to `Request::RotateValues` holds it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) rotation: Option<Rotation>,
    /// Only the answer to `Request::ReadVaultValues` holds them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) vault_values: Vec<StoredVaultValue>,
    /// Only the answer to `Request::ListVaultValues` holds them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) listed_vault_values: Vec<ListedVaultValue>,
    /// Only the answer to `Request::ListEnvironmentVaultNames` holds them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) vault_names: Vec<VaultName>,
    /// `Request::RemoveVaultValue` found a value to remove.
    #[serde(default, skip_serializing_if = "Not::not")]
    pub(crate) vault_value_removed: bool,
    /// The answers to `Request::RecordResource` and `Request::ReadResources` hold them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) resources: Vec<StoredResource>,
    /// Only the answer to `Request::ListResources` holds them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) listed_resources: Vec<ListedResource>,
    /// `Request::UpdateResource` or `Request::FinishResource` found the record of the
    /// resource.
    #[serde(default, skip_serializing_if = "Not::not")]
    pub(crate) resource_recorded: bool,
    /// Only the answer to `Request::FinishSuspension` holds it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) suspension: Option<Suspension>,
    /// Only the answer to `Request::ReadHooks` holds them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) finished_hooks: Vec<String>,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct Database {
    pub(crate) path: String,
    /// The version of its layout.
    pub(crate) layout: usize,
}

/// There is no text here, because the CLI owns all wording.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ErrorKind {
    VersionMismatch,
    /// The server could not use its database. The reason is in its log.
    DatabaseFailed,
    NoFreePort,
    /// The server does not know the environment whose value was to be stored, removed
    /// or read, whose resource was to be recorded, or whose hooks or suspension the request is about.
    NoEnvironment,
    /// The environment that was to be removed has a resource that is not in the request.
    HasResources,
}

pub(crate) async fn write_request(
    stream: &mut (impl AsyncWrite + Unpin),
    request: &Request,
) -> Result<(), Error> {
    let message = RequestMessage {
        version: VERSION,
        request,
    };
    line::write(stream, &message).await
}

pub(crate) async fn read_request(stream: &mut (impl AsyncRead + Unpin)) -> Result<Incoming, Error> {
    let line = line::read(stream, REQUEST_LIMIT).await?;

    // The version is checked before the request is understood: a newer CLI may
    // send one this server has never heard of, and the right answer to that is
    // "wrong version".
    let head: RequestHead = serde_json::from_slice(&line)?;
    if head.request == "stop" {
        Ok(Incoming::Request(Box::new(Request::Stop)))
    } else if head.version == VERSION {
        Ok(Incoming::Request(serde_json::from_slice(&line)?))
    } else {
        Ok(Incoming::OtherVersion(head.version))
    }
}

pub(crate) async fn write_reply(
    stream: &mut (impl AsyncWrite + Unpin),
    answer: Answer,
) -> Result<(), Error> {
    let message = Reply {
        version: VERSION.to_owned(),
        answer,
    };
    line::write(stream, &message).await
}

pub(crate) async fn read_reply(stream: &mut (impl AsyncRead + Unpin)) -> Result<Reply, Error> {
    Ok(serde_json::from_slice(
        &line::read(stream, REPLY_LIMIT).await?,
    )?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_shows_nothing_of_a_value_of_the_vault() {
        let request = Request::SetVaultValue {
            scope: VaultScope::Project("w8n3r6ty".to_owned()),
            name: "STRIPE_KEY".parse().unwrap(),
            value: b"sk_test_1".to_vec().try_into().unwrap(),
        };
        let shown = format!("{request:?}");
        assert!(shown.contains("STRIPE_KEY") && !shown.contains("sk_test"));
    }

    /// If this fails, the change breaks `stop` or `status` between a CLI and a
    /// server of different versions. Change the code, not the test.
    #[tokio::test]
    async fn what_every_release_must_understand_never_changes() {
        let mut request = Vec::new();
        write_request(&mut request, &Request::Stop).await.unwrap();
        assert_eq!(
            String::from_utf8(request).unwrap(),
            format!("{{\"version\":\"{VERSION}\",\"request\":\"stop\"}}\n")
        );

        let mut refusal = Vec::new();
        let answer = Answer::Error {
            kind: ErrorKind::VersionMismatch,
        };
        write_reply(&mut refusal, answer).await.unwrap();
        assert_eq!(
            String::from_utf8(refusal).unwrap(),
            format!("{{\"version\":\"{VERSION}\",\"error\":{{\"kind\":\"version_mismatch\"}}}}\n")
        );
    }
}
