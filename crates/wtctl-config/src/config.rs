use std::collections::{BTreeMap, HashSet};

use wtctl_model::{Generator, Id, VariableName};

use crate::template::Template;

/// What the config of a project says.
#[derive(Debug, PartialEq, Eq)]
pub struct Config {
    /// The root config, as a message names it.
    pub file: String,
    pub project: Id,
    pub(crate) base_branch: Option<String>,
    pub namespaces: BTreeMap<String, Namespace>,
    /// Every variable, after those it refers to.
    pub(crate) order: Vec<VariableName>,
    /// The folders whose own configs are part of this one. Without `include`,
    /// there is no list.
    pub(crate) included: Option<Vec<String>>,
}

/// One app of the project.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Namespace {
    /// Its folder below the root of the worktree, with `/` between the parts,
    /// or `.` for the root.
    pub path: String,
    pub variables: BTreeMap<String, Value>,
}

/// Where the value of a variable comes from.
#[derive(Debug, PartialEq, Eq)]
pub enum Value {
    /// It is in the config.
    Text(Template),
    /// Each environment has one of its own.
    Generated(Generator),
}

impl Config {
    /// Whether the two configs mean the same, wherever they are.
    #[must_use]
    pub fn says_the_same(&self, other: &Self) -> bool {
        let Self {
            file: _,
            project,
            base_branch,
            namespaces,
            // It follows from the namespaces.
            order: _,
            included,
        } = self;
        *project == other.project
            && *base_branch == other.base_branch
            && *namespaces == other.namespaces
            && *included == other.included
    }

    /// The namespace that a command works on when it names no other, with its
    /// name.
    #[must_use]
    pub fn root_namespace(&self) -> Option<(&String, &Namespace)> {
        self.namespaces.iter().find(|(_, n)| n.path == ".")
    }

    /// The variables of a namespace and all that these refer to, each after those
    /// it refers to itself.
    #[must_use]
    pub fn needed_by(&self, namespace: &str) -> Vec<(&VariableName, &Value)> {
        let mut referred = HashSet::new();
        let mut needed: Vec<_> = self
            .order
            .iter()
            // Whatever refers to a variable has been seen before it this way.
            .rev()
            .filter_map(|name| {
                if name.namespace != namespace && !referred.contains(name) {
                    return None;
                }
                let value = self.namespaces.get(&name.namespace)?;
                let value = value.variables.get(&name.name)?;
                if let Value::Text(template) = value {
                    referred.extend(template.variables(&name.namespace));
                }
                Some((name, value))
            })
            .collect();
        needed.reverse();
        needed
    }
}
