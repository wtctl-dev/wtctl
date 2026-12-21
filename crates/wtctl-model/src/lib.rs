//! The vocabulary every part of wtctl shares: its types, its error codes, and
//! the pure rules between them.
//!
//! It does no I/O and does not use the async runtime.

mod environment;
mod error_code;
mod generator;
mod id;
mod resource;
mod value_owner;
mod variable_name;
mod vault;

pub use environment::EnvironmentRecord;
pub use error_code::ErrorCode;
pub use generator::{
    GeneratedValue, Generator, ListedValue, PortRange, Rotation, Scope, TextLength, WantedValue,
};
pub use id::Id;
pub use resource::{
    ListedResource, ResourceName, ResourceRecord, ResourceSecret, ResourceState, ResourceText,
    SettingsHash, StoredResource, StoredResourceValue, Uses, WantedResourceValue,
};
pub use value_owner::ValueOwner;
pub use variable_name::{VariableName, is_variable_name};
pub use vault::{
    ListedVaultValue, NotAVaultName, NotAVaultValue, StoredVaultValue, VaultName, VaultScope,
    VaultSource, VaultValue,
};
