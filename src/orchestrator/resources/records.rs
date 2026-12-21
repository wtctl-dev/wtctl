use wtctl_model::{
    ResourceName, ResourceRecord, ResourceSecret, SettingsHash, StoredResource, WantedResourceValue,
};

/// What the server keeps of the resources of one environment.
pub(crate) trait Records {
    type Error;
    /// What the server says of an environment that it has dropped.
    type Dropped;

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
