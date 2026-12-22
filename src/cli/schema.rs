use std::fmt;

use serde::ser::{Error, SerializeStruct};
use serde::{Serialize, Serializer};
use serde_json::Value;
use wtctl_adapters::Adapters;
use wtctl_config::KindSchema;

/// The JSON Schema of the project config.
pub(super) struct Schema(String);

pub(super) fn schema() -> Schema {
    let adapters = Adapters::built_in();
    let kinds = adapters.schemas();
    let kinds: Vec<_> = kinds
        .map(|(kind, settings)| KindSchema { kind, settings })
        .collect();
    Schema(wtctl_config::schema(&kinds))
}

impl fmt::Display for Schema {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0.trim_end())
    }
}

impl Serialize for Schema {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let schema: Value = serde_json::from_str(&self.0).map_err(S::Error::custom)?;
        let mut data = serializer.serialize_struct("Schema", 1)?;
        data.serialize_field("schema", &schema)?;
        data.end()
    }
}
