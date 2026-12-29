use std::collections::{BTreeMap, BTreeSet};

use wtctl_adapters::Failure;
use wtctl_model::{
    OutputName, ResourceName, ResourceSecret, ResourceState, ResourceText, Setting, SettingPath,
    Uses,
};

use super::super::settings::LONGEST_SETTING;
use super::given::Given;

/// A resource that the config asks for. Its references are filled in, apart from outputs of
/// other resources.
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
    pub(crate) secret: Vec<Fragment>,
}

/// A part of a text.
pub(crate) enum Fragment {
    Text(String),
    /// It is known once the resource is recorded.
    Output {
        resource: ResourceName,
        output: OutputName,
    },
}

impl Declared {
    /// The resources that say where this one is. `is_place` tells which settings do.
    pub(super) fn hosts(&self, is_place: impl Fn(&SettingPath) -> bool) -> BTreeSet<ResourceName> {
        let places = self.named.iter().filter(|(path, _)| is_place(path));
        let fragments = places.flat_map(|(_, named)| &named.secret);
        let hosts = fragments.filter_map(|fragment| match fragment {
            Fragment::Output { resource, .. } => Some(resource.clone()),
            Fragment::Text(_) => None,
        });
        hosts.collect()
    }

    /// What the texts stand for that an adapter does not see. There is nothing in the place
    /// of one that needs an output of a resource that is not in `given`.
    pub(super) fn fill(&self, given: &Given) -> Result<FilledIn, Failure> {
        let filled = self.named.iter().map(|(path, named)| {
            let text = fill(path, &named.secret, given)?;
            Ok((path.clone(), text.map(ResourceText::from)))
        });
        filled.collect::<Result<_, _>>().map(FilledIn)
    }

    /// The secrets to store for the resource when it is kept, in the `state` it is in. One
    /// that is ready has its values already, so when they cannot be told, it goes on with
    /// those that are stored.
    pub(super) fn secrets_when_kept(
        &self,
        state: ResourceState,
        given: &Given,
    ) -> Result<Vec<ResourceSecret>, Failure> {
        match (self.fill(given), state) {
            (Ok(filled), _) => Ok(filled.secrets()),
            (Err(_), ResourceState::Ready) => Ok(Vec::new()),
            (Err(reason), ResourceState::Creating | ResourceState::Renewing) => Err(reason),
        }
    }
}

/// The text of the setting at `path`, unless an output is not there yet.
fn fill(
    path: &SettingPath,
    fragments: &[Fragment],
    given: &Given,
) -> Result<Option<String>, Failure> {
    let mut text = String::new();
    for fragment in fragments {
        match fragment {
            Fragment::Text(part) => text.push_str(part),
            Fragment::Output { resource, output } => match given.output(resource, output)? {
                Some(part) => text.push_str(&part),
                None => return Ok(None),
            },
        }
        // The config counts an output by its reference alone, and the value can be far
        // longer.
        if text.len() > LONGEST_SETTING {
            return Err(Failure::new(format!(
                "with the values of its references in place, its setting `{path}` is longer \
                 than {LONGEST_SETTING} bytes"
            )));
        }
    }
    Ok(Some(text))
}

/// The secrets of a resource by the settings that stand for them.
pub(super) struct FilledIn(pub(super) BTreeMap<SettingPath, Option<ResourceText>>);

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::super::NotSetUp;
    use super::super::testing::{World, declared, name, using_dev};
    use super::*;

    #[tokio::test]
    async fn outputs_cannot_make_a_setting_too_long() {
        let world = World::new().await;
        // Each address takes up more than 10 bytes.
        let app = using_dev("api.app", LONGEST_SETTING / 10);
        let wanted = vec![declared("api.dev", json!({}), &[]), app];
        let (_, error) = *world.set_up(wanted).await.unwrap_err();
        assert!(
            matches!(&error, NotSetUp::NotCreated { resource, reason }
                if *resource == name("api.app")
                    && reason.to_string().contains("`server.password` is longer than")),
            "{error:?}"
        );
    }
}
