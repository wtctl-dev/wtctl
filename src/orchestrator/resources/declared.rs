use std::collections::BTreeMap;

use wtctl_model::{ResourceName, ResourceText, Setting, SettingPath, Uses};

/// A resource that the config asks for, with its references filled in.
pub(crate) struct Declared {
    pub(crate) name: ResourceName,
    pub(crate) kind: String,
    pub(crate) settings: Setting,
    /// One for each text of the settings that is `Named`.
    pub(crate) named: BTreeMap<SettingPath, Named>,
    pub(crate) uses: Uses,
}

/// What an adapter is not told about a setting.
pub(crate) struct Named {
    /// What the config says, such as a reference. It is stored as a part of a hash, from
    /// which a short text could be guessed. So when the setting is a secret, only the
    /// references are here, and nothing for a password that the config itself holds.
    pub(crate) written: String,
    /// The secret that it stands for.
    pub(crate) secret: ResourceText,
}
