use wtctl_model::{OutputName, Setting, SettingProblem};

/// The kinds of resources that there are. This crate reads what the config says of a
/// resource, and does not know what it means.
pub trait Kinds {
    fn names(&self) -> Vec<&str>;

    /// The outputs that a resource with these settings has, or what is wrong with the
    /// settings. There is nothing for a kind that is not there.
    fn check(
        &self,
        kind: &str,
        settings: &Setting,
    ) -> Option<Result<Vec<OutputName>, Vec<SettingProblem>>>;
}
