use std::collections::BTreeMap;

use wtctl_adapters::{Adapters, Failure};
use wtctl_model::{OutputName, Outputs, ResourceName, StoredResource};

use super::details::Details;

/// The resources that others can take outputs from.
pub(super) struct Given<'a> {
    adapters: &'a Adapters,
    resources: BTreeMap<ResourceName, StoredResource>,
}

impl<'a> Given<'a> {
    pub(super) const fn new(adapters: &'a Adapters) -> Self {
        Self {
            adapters,
            resources: BTreeMap::new(),
        }
    }

    pub(super) fn add(&mut self, stored: StoredResource) {
        self.resources.insert(stored.record.name.clone(), stored);
    }

    /// There is nothing when the resource is not among them.
    pub(super) fn output(
        &self,
        resource: &ResourceName,
        output: &OutputName,
    ) -> Result<Option<String>, Failure> {
        let Some(stored) = self.resources.get(resource) else {
            return Ok(None);
        };
        let output = output.as_str();
        let outputs = outputs(self.adapters, stored).map_err(|reason| {
            Failure::new(format!(
                "it needs `{output}` of the resource {resource}, which cannot be told: {reason}"
            ))
        })?;
        match outputs.get(&output.into()) {
            Some(value) => Ok(Some(value.as_str().to_owned())),
            None => Err(Failure::new(format!(
                "it needs `{output}` of the resource {resource}, which has none"
            ))),
        }
    }
}

/// What a resource gives, worked out from what is stored of it alone.
pub(super) fn outputs(adapters: &Adapters, stored: &StoredResource) -> Result<Outputs, Failure> {
    let details = Details::read(&stored.record)?;
    let values = details.values(stored);
    adapters.outputs(&stored.record.kind, &details.record, &values)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::super::testing::{FakeStep, World, declared, name};
    use super::*;

    #[tokio::test]
    async fn outputs_are_those_of_the_resource_as_it_is() {
        let world = World::new().await;
        let dev = |size: &str| vec![declared("api.dev", json!({ "size": size }), &[])];
        let size = async || {
            let mut outputs = world.resources.outputs().await.unwrap();
            let outputs = outputs.remove(&name("api.dev"))?.unwrap();
            Some(outputs[&"SIZE".into()].as_str().to_owned())
        };

        assert_eq!(size().await, None);
        // It is unfinished, and then ready.
        world.fail(FakeStep::Create, "api_dev");
        assert!(world.set_up(dev("1")).await.is_err());
        assert_eq!(size().await.as_deref(), Some("1"));
        world.set_up(dev("1")).await.unwrap();
        assert_eq!(size().await.as_deref(), Some("1"));
        // The config has other settings, and `attach` has got no further.
        world.fail(FakeStep::Check, "2");
        assert!(world.set_up(dev("2")).await.is_err());
        assert_eq!(size().await.as_deref(), Some("1"));
    }

    #[tokio::test]
    async fn without_its_key_an_output_cannot_be_told() {
        let world = World::new().await;
        let dev = vec![declared("api.dev", json!({}), &[])];
        world.set_up(dev).await.unwrap();
        let [mut stored] = world.stored().await.try_into().unwrap();
        for value in &mut stored.values {
            value.text = None;
        }
        let failure = outputs(&world.resources.adapters, &stored).unwrap_err();
        assert!(failure.to_string().contains("`token`"), "{failure}");
    }
}
