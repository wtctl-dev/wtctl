use wtctl_adapters::Adapters;
use wtctl_config::Kinds;
use wtctl_model::{OutputName, Setting, SettingProblem};

/// The kinds of resources that the adapters look after, for whoever reads a config.
pub(crate) struct AdapterKinds(pub(crate) Adapters);

impl Kinds for AdapterKinds {
    fn names(&self) -> Vec<&str> {
        self.0.kinds().collect()
    }

    fn check(
        &self,
        kind: &str,
        settings: &Setting,
    ) -> Option<Result<Vec<OutputName>, Vec<SettingProblem>>> {
        self.0.output_names(kind, settings)
    }
}
