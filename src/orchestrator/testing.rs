//! What the tests of several modules need.

use wtctl_config::{Config, Parts, Source};

use super::AdapterKinds;
use super::resources::testing::adapters;

/// Reads a root config that breaks no rule. It can declare resources of the kind `fake`.
pub(super) fn read(text: String) -> Config {
    let file = "wtctl.yaml".to_owned();
    let text = Ok(text);
    let parts = Parts::new(vec![Source { file, text }]).unwrap();
    parts.finish(&AdapterKinds(adapters())).unwrap()
}
