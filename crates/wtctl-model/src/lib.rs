//! The vocabulary every part of wtctl shares: its types, its error codes, and
//! the pure rules between them.
//!
//! It does no I/O and does not use the async runtime.

mod environment;
mod error_code;
mod generator;
mod id;
mod output;
mod release;
mod resource;
mod setting;
mod value_owner;
mod variable_name;
mod vault;

pub use environment::{EnvironmentRecord, LOCAL_FOLDER, Suspension, WORKTREE_FOLDER};
pub use error_code::ErrorCode;
pub use generator::{
    GeneratedValue, Generator, InUse, ListedValue, PortRange, Rotation, Scope, TextLength,
    WantedValue,
};
pub use id::Id;
pub use output::{Output, OutputName, Outputs};
pub use release::{NotARelease, Release};
pub use resource::{
    ListedResource, ResourceName, ResourceRecord, ResourceSecret, ResourceState, ResourceText,
    SettingsHash, StoredResource, StoredResourceValue, Uses, WantedResourceValue, affected_by,
    is_resource_name,
};
pub use setting::{Setting, SettingContent, SettingPath, SettingProblem, SettingText, TextSetting};
pub use value_owner::ValueOwner;
pub use variable_name::{SetName, VariableName, is_variable_name};
pub use vault::{
    ListedVaultValue, NotAVaultName, NotAVaultValue, StoredVaultValue, VaultName, VaultScope,
    VaultSource, VaultValue,
};
