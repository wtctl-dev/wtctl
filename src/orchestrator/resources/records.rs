use wtctl_model::{
    ResourceName, ResourceRecord, ResourceSecret, SettingsHash, StoredResource, Suspension,
    WantedResourceValue,
};

/// What the server keeps of the resources of one environment.
pub(crate) trait Records {
    type Error;
    /// What the server says of an environment that it has dropped.
    type Dropped;
    /// It is given back when it is dropped.
    type Lock;

    /// Waits until no other command starts, stops or removes the resources, and keeps every other
    /// one from doing so. The environment can be gone by then.
    async fn lock(&self) -> Result<Self::Lock, Self::Error>;

    async fn read(&self) -> Result<Vec<StoredResource>, Self::Error>;

    /// Records the resource as unfinished, and makes the values that are wanted. It fails
    /// when the environment is gone.
    async fn record(
        &self,
        record: ResourceRecord,
        wanted: Vec<WantedResourceValue>,
        secrets: Vec<ResourceSecret>,
    ) -> Result<StoredResource, Self::Error>;

    /// Stores the hash and the secrets that the config gives by now, and returns whether
    /// there is a record of the resource. Nothing else of it changes.
    async fn update(
        &self,
        resource: &ResourceName,
        settings: SettingsHash,
        secrets: Vec<ResourceSecret>,
    ) -> Result<bool, Self::Error>;

    /// Calls the resource ready, and returns whether there is a record of it.
    async fn finish(&self, resource: &ResourceName) -> Result<bool, Self::Error>;

    async fn forget(&self, resource: &ResourceName) -> Result<(), Self::Error>;

    /// Drops the environment with the records in `left`. When it has another one, also under
    /// the same name, nothing is changed, and nothing is returned.
    async fn drop_environment(
        &self,
        left: &[ResourceRecord],
    ) -> Result<Option<Self::Dropped>, Self::Error>;
}

/// What the server keeps of the suspension of one environment. Each fails when the environment is
/// gone.
pub(crate) trait SuspensionRecords: Records {
    async fn suspension(&self) -> Result<Option<Suspension>, Self::Error>;

    /// Records that the resources are about to be stopped, or started again. A suspension that has
    /// begun before keeps its time, and is no longer finished.
    async fn begin_suspension(&self) -> Result<(), Self::Error>;

    /// Records that everything has stopped.
    async fn finish_suspension(&self) -> Result<Suspension, Self::Error>;

    /// Records that everything runs again.
    async fn end_suspension(&self) -> Result<(), Self::Error>;
}
