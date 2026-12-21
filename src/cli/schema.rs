use std::fmt;

use serde::ser::{Error, SerializeStruct};
use serde::{Serialize, Serializer};
use serde_json::Value;
use wtctl_config::SCHEMA;

/// The JSON Schema of the project config.
pub(super) struct Schema;

impl fmt::Display for Schema {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(SCHEMA.trim_end())
    }
}

impl Serialize for Schema {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let schema: Value = serde_json::from_str(SCHEMA).map_err(S::Error::custom)?;
        let mut data = serializer.serialize_struct("Schema", 1)?;
        data.serialize_field("schema", &schema)?;
        data.end()
    }
}
