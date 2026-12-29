use std::path::Path;

use serde::Serialize;
use serde::de::DeserializeOwned;
use wtctl_model::{OutputName, Outputs, Setting, SettingPath, SettingProblem, WantedResourceValue};

use crate::Values;

/// Looks after the resources of one kind.
///
/// Each operation can be repeated, from any point at which it was cut short, and touches
/// nothing that wtctl did not create.
///
/// `folder` is that of the namespace in the worktree, as an absolute path. A record does not
/// hold it, because a worktree can be moved. What has to work without a worktree does not get
/// it.
pub trait Adapter: Send + Sync + 'static {
    /// How the config names the kind.
    const KIND: &'static str;
    /// The JSON Schema of its settings. It allows `kind`, whose value is checked elsewhere.
    const SCHEMA: &'static str;
    /// Whether wtctl runs the resources, and so can stop them. A kind that has it brings `stop`
    /// and `resume`.
    const CAN_STOP: bool = false;
    /// What the config says of a resource, once it is understood.
    type Settings: Send + Sync;
    /// Enough to create the resource, and to find and remove it without the config. It
    /// names a secret by the path of its setting or by the name that `plan` gave it, and
    /// never holds one.
    type Record: Serialize + DeserializeOwned + Send + Sync;

    /// Whether the setting always holds a secret, however it is written.
    fn is_secret(&self, setting: &SettingPath) -> bool;

    /// Whether the setting says where the resource is, such as the address of a server. When
    /// another resource of wtctl gives it, this one is inside of that one, and goes with it.
    fn is_place(&self, _setting: &SettingPath) -> bool {
        false
    }

    /// Contacts nothing, and accepts a text that is not filled in.
    fn parse(&self, written: &Setting) -> Result<Self::Settings, Vec<SettingProblem>>;

    /// Contacts nothing.
    fn output_names(&self, settings: &Self::Settings) -> Vec<OutputName>;

    /// Contacts nothing. It fails when a value that an output needs is not there.
    fn outputs(&self, record: &Self::Record, values: &Values) -> Result<Outputs, Failure>;

    /// What the resource is and where, for a person who has to remove it by hand. It
    /// contacts nothing.
    fn describe(&self, record: &Self::Record) -> String;

    /// Whether the resource can be created, as far as that shows without changing
    /// anything. The program that it needs has to be there. When a value of the settings
    /// is not known yet, as `Values::later` says, that is all that can be checked.
    /// Files that are copied into the worktree can still be missing. They are there for
    /// `plan` and `create`.
    fn check(
        &self,
        settings: &Self::Settings,
        values: &Values,
        folder: &Path,
    ) -> impl Future<Output = Result<(), Failure>> + Send;

    /// Decides what is created and where, and changes nothing. `name` differs from that
    /// of any other resource.
    fn plan(
        &self,
        settings: &Self::Settings,
        values: &Values,
        name: &str,
        folder: &Path,
    ) -> impl Future<Output = Result<Plan<Self::Record>, Failure>> + Send;

    /// Creates what is missing of the resource.
    fn create(
        &self,
        record: &Self::Record,
        values: &Values,
        folder: &Path,
    ) -> impl Future<Output = Result<(), Failure>> + Send;

    /// Makes sure that a resource that was created runs, and keeps its data. It fails when the
    /// data is gone, and never makes an empty resource in its place, which nobody would
    /// notice. A kind that wtctl cannot start has nothing to do here.
    fn start(
        &self,
        _record: &Self::Record,
        _values: &Values,
        _folder: &Path,
    ) -> impl Future<Output = Result<Effect, Failure>> + Send {
        std::future::ready(Ok(Effect::Nothing))
    }

    /// Stops all that runs of the resource, and keeps the rest, above all its data. It succeeds
    /// when nothing runs or nothing is there.
    fn stop(&self, _record: &Self::Record) -> impl Future<Output = Result<(), Failure>> + Send {
        std::future::ready(Ok(()))
    }

    /// Starts the resource again as it was when it was stopped, whatever the files in the
    /// worktree say by now. Like `start`, it fails when the data is gone.
    fn resume(
        &self,
        _record: &Self::Record,
        _values: &Values,
        _folder: &Path,
    ) -> impl Future<Output = Result<(), Failure>> + Send {
        std::future::ready(Ok(()))
    }

    /// Puts the values in place of those that the resource has, and keeps its data. Nobody
    /// may still have the old ones, and it may have some of the new ones already.
    fn renew(
        &self,
        record: &Self::Record,
        values: &Values,
        folder: &Path,
    ) -> impl Future<Output = Result<(), Failure>> + Send;

    /// Removes what is there of the resource, and succeeds when that is nothing. It
    /// returns the parts that have to stay.
    fn remove(
        &self,
        record: &Self::Record,
        values: &Values,
    ) -> impl Future<Output = Result<Vec<LeftBehind>, Failure>> + Send;
}

/// What is to be created.
#[derive(Debug)]
pub struct Plan<R> {
    pub record: R,
    /// The values that have to be made for it, such as a password.
    pub wanted: Vec<WantedResourceValue>,
}

/// What an operation did to a resource that was there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    Nothing,
    /// Any part of it can be new.
    Changed,
}

/// Why an adapter could not do something, in words for a person. It holds no secret.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct Failure(String);

impl Failure {
    pub fn new(reason: impl Into<String>) -> Self {
        Self(reason.into())
    }
}

/// A part of a resource that has to stay, because of something that the application
/// created. Both are named so that a person can find them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeftBehind {
    pub part: String,
    pub because_of: String,
}
