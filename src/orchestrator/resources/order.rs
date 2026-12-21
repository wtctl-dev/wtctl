use std::collections::BTreeMap;

use wtctl_model::{ResourceName, StoredResource, Uses};

use super::Declared;

/// Something that can use other resources.
pub(super) trait Linked {
    fn name(&self) -> &ResourceName;
    fn uses(&self) -> &Uses;
}

impl Linked for Declared {
    fn name(&self) -> &ResourceName {
        &self.name
    }

    fn uses(&self) -> &Uses {
        &self.uses
    }
}

impl Linked for StoredResource {
    fn name(&self) -> &ResourceName {
        &self.record.name
    }

    fn uses(&self) -> &Uses {
        &self.record.uses
    }
}

/// Each resource after those it uses, and otherwise by namespace and name. This is the
/// order to create them in, and the reverse of that to remove them.
pub(super) fn sorted<T: Linked>(mut resources: Vec<T>) -> Vec<T> {
    resources.sort_by(|a, b| a.name().cmp(b.name()));
    let places: BTreeMap<_, _> = resources
        .iter()
        .enumerate()
        .map(|(index, resource)| (resource.name(), index))
        .collect();
    let used_by: Vec<Vec<usize>> = resources
        .iter()
        .map(|resource| {
            // One that is not among them has no place.
            let used = resource.uses().resources.iter();
            let mut used: Vec<_> = used.filter_map(|name| places.get(name).copied()).collect();
            used.sort_unstable();
            used
        })
        .collect();

    // Records of different times could form a circle. Each resource is entered once, so
    // that ends too.
    let mut entered = vec![false; resources.len()];
    let mut order = Vec::with_capacity(resources.len());
    for start in 0..resources.len() {
        let mut path = vec![Visit::Enter(start)];
        while let Some(visit) = path.pop() {
            match visit {
                Visit::Leave(index) => order.push(index),
                Visit::Enter(index) if entered[index] => {}
                Visit::Enter(index) => {
                    entered[index] = true;
                    path.push(Visit::Leave(index));
                    path.extend(used_by[index].iter().rev().copied().map(Visit::Enter));
                }
            }
        }
    }
    let mut resources: Vec<_> = resources.into_iter().map(Some).collect();
    let sorted = order.into_iter();
    sorted.filter_map(|index| resources[index].take()).collect()
}

enum Visit {
    Enter(usize),
    /// All that it uses is in the order by now.
    Leave(usize),
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::super::testing::declared;
    use super::*;

    #[test]
    fn a_resource_comes_after_those_it_uses() {
        for (resources, expected) in [
            (
                vec![
                    ("web.dev", vec![]),
                    ("api.test", vec![]),
                    ("api.dev", vec![]),
                ],
                ["api.dev", "api.test", "web.dev"].as_slice(),
            ),
            (
                // A diamond, with a link to one that is not among them.
                vec![
                    ("a.top", vec!["b.left", "b.right"]),
                    ("b.left", vec!["c.base", "c.gone"]),
                    ("b.right", vec!["c.base"]),
                    ("c.base", vec![]),
                ],
                &["c.base", "b.left", "b.right", "a.top"],
            ),
            (
                vec![("a.one", vec!["b.two"]), ("b.two", vec!["a.one"])],
                &["b.two", "a.one"],
            ),
        ] {
            let resources = resources.into_iter();
            let resources = resources.map(|(name, uses)| declared(name, json!({}), &uses));
            let sorted = sorted(resources.collect());
            let names: Vec<_> = sorted.iter().map(|r| r.name.to_string()).collect();
            assert_eq!(names, expected);
        }
    }
}
