use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fmt;

use wtctl_model::{Generator, Id, ResourceName, SetName, Setting, SettingText, VariableName};

use crate::env_file::EnvFile;
use crate::pattern::Pattern;
use crate::settings::WorktreeFolder;
use crate::template::Template;

/// What the config of a project says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    /// The root config, as a message names it.
    pub file: String,
    pub project: Id,
    pub(crate) base_branch: Option<String>,
    /// Where new worktrees are created, if it says so.
    pub worktree_folder: Option<WorktreeFolder>,
    pub namespaces: BTreeMap<String, Namespace>,
    /// Every variable and every resource, after those it refers to.
    pub(crate) order: Vec<NodeName>,
    /// The folders whose own configs are part of this one.
    pub(crate) included: Vec<String>,
}

/// One app of the project.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Namespace {
    /// Its folder below the root of the worktree, with `/` between the parts,
    /// or `.` for the root.
    pub path: String,
    pub variables: BTreeMap<String, Value>,
    /// The files that all of these are written into.
    pub env_files: Vec<EnvFile>,
    pub variants: BTreeMap<String, Variant>,
    pub resources: BTreeMap<String, Resource>,
    /// What to copy from the main checkout, although git does not track it.
    pub copy: Vec<Pattern>,
}

/// Other values for the variables of a namespace, such as those for its tests.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Variant {
    /// Those that the config does not list are here too.
    pub variables: BTreeMap<String, Value>,
    /// The files that all of these are written into.
    pub env_files: Vec<EnvFile>,
}

/// The default variables of a namespace, or those of a variant.
#[derive(Debug, Clone, Copy)]
pub struct VariableSet<'a> {
    pub name: SetName<'a>,
    /// The folder of the namespace.
    pub path: &'a str,
    pub variables: &'a BTreeMap<String, Value>,
    pub env_files: &'a [EnvFile],
}

/// Something that an environment owns, as the config declares it.
#[derive(Debug, Clone)]
pub struct Resource {
    pub kind: String,
    /// All others.
    pub settings: Setting<Template>,
}

impl Resource {
    /// What is known of its settings before anybody fills them in.
    pub(crate) fn unfilled(&self) -> Setting {
        self.settings.map(|_, template| {
            template
                .without_references()
                .map_or(SettingText::Open, SettingText::Plain)
        })
    }
}

/// A resource means the same on whichever lines it is.
impl PartialEq for Resource {
    fn eq(&self, other: &Self) -> bool {
        let Self { kind, settings } = self;
        *kind == other.kind && settings.says_the_same(&other.settings)
    }
}

impl Eq for Resource {}

/// The name of something that can refer to others, and that others can refer to.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum NodeName {
    Variable(VariableName),
    Resource(ResourceName),
}

impl NodeName {
    /// The set of variables that a plain name in its texts is looked up in.
    pub(crate) fn set(&self) -> SetName<'_> {
        match self {
            Self::Variable(name) => name.set(),
            // It belongs to the namespace, and not to a variant.
            Self::Resource(name) => SetName::default_of(&name.namespace),
        }
    }

    /// The variable with the same name that has the default value.
    pub(crate) fn default(&self) -> Option<Self> {
        match self {
            Self::Variable(VariableName {
                namespace, name, ..
            }) => Some(Self::Variable(
                SetName::default_of(namespace).variable(name),
            )),
            Self::Resource(_) => None,
        }
    }
}

impl fmt::Display for NodeName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Variable(name) => name.fmt(f),
            // A variable can have the same name.
            Self::Resource(ResourceName { namespace, name }) => {
                write!(f, "{namespace}.resource.{name}")
            }
        }
    }
}

/// What resources need, and the resources themselves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Node<'a> {
    Variable(&'a VariableName, &'a Value),
    Resource(&'a ResourceName, &'a Resource),
}

/// Where the value of a variable comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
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
            worktree_folder,
            namespaces,
            // It follows from the namespaces.
            order: _,
            included,
        } = self;
        *project == other.project
            && *base_branch == other.base_branch
            && *worktree_folder == other.worktree_folder
            && *namespaces == other.namespaces
            && *included == other.included
    }

    /// Every text that can hold references, of variables and of resources.
    pub fn templates(&self) -> impl Iterator<Item = &Template> {
        let nodes = self.order.iter().filter_map(|name| self.node(name));
        nodes.flat_map(|node| node.templates())
    }

    /// The namespace that a command works on when it names no other, with its
    /// name.
    #[must_use]
    pub fn root_namespace(&self) -> Option<(&String, &Namespace)> {
        self.namespaces.iter().find(|(_, n)| n.path == ".")
    }

    /// The default variables of each namespace and those of each variant.
    pub fn sets(&self) -> impl Iterator<Item = VariableSet<'_>> {
        self.namespaces.iter().flat_map(|(name, namespace)| {
            let default = VariableSet {
                name: SetName::default_of(name),
                path: &namespace.path,
                variables: &namespace.variables,
                env_files: &namespace.env_files,
            };
            let variants = namespace.variants.iter();
            let variants = variants.map(|(variant, content)| VariableSet {
                name: SetName {
                    namespace: name,
                    variant: Some(variant),
                },
                path: &namespace.path,
                variables: &content.variables,
                env_files: &content.env_files,
            });
            std::iter::once(default).chain(variants)
        })
    }

    /// The variables of a set and all variables that these refer to, each after those it
    /// refers to itself. What the settings of a resource refer to is not among them.
    #[must_use]
    pub fn needed_by(&self, set: SetName<'_>) -> Vec<(&VariableName, &Value)> {
        let nodes = self.reached(|node| match node {
            Node::Variable(name, _) => name.set() == set,
            Node::Resource(..) => false,
        });
        let variables = nodes.into_iter().filter_map(|node| match node {
            Node::Variable(name, value) => Some((name, value)),
            Node::Resource(..) => None,
        });
        variables.collect()
    }

    /// Every resource, and all variables that these refer to, each after those it refers
    /// to itself.
    #[must_use]
    pub fn needed_by_resources(&self) -> Vec<Node<'_>> {
        self.reached(|node| matches!(node, Node::Resource(..)))
    }

    /// What `is_start` chooses, and all variables that it refers to, in their order.
    fn reached(&self, is_start: impl Fn(&Node) -> bool) -> Vec<Node<'_>> {
        let mut referred = HashSet::new();
        let mut reached: Vec<_> = self
            .order
            .iter()
            // Whatever refers to a variable has been seen before it this way.
            .rev()
            .filter_map(|name| {
                let node = self.node(name)?;
                let is_referred = match node {
                    Node::Variable(name, _) => referred.contains(name),
                    Node::Resource(..) => false,
                };
                if !is_referred && !is_start(&node) {
                    return None;
                }
                let templates = node.templates().into_iter();
                referred.extend(templates.flat_map(|text| text.variables(name.set())));
                Some(node)
            })
            .collect();
        reached.reverse();
        reached
    }

    /// Leaves out every resource that is not among these.
    pub fn retain_resources(&mut self, kept: &BTreeSet<ResourceName>) {
        for (namespace, content) in &mut self.namespaces {
            content.resources.retain(|name, _| {
                kept.contains(&ResourceName {
                    namespace: namespace.clone(),
                    name: name.clone(),
                })
            });
        }
        self.order.retain(|node| match node {
            NodeName::Variable(_) => true,
            NodeName::Resource(name) => kept.contains(name),
        });
    }

    fn node<'a>(&'a self, name: &'a NodeName) -> Option<Node<'a>> {
        match name {
            NodeName::Variable(name) => {
                let namespace = self.namespaces.get(&name.namespace)?;
                let variables = match &name.variant {
                    None => &namespace.variables,
                    Some(variant) => &namespace.variants.get(variant)?.variables,
                };
                let value = variables.get(&name.name)?;
                Some(Node::Variable(name, value))
            }
            NodeName::Resource(name) => {
                let namespace = self.namespaces.get(&name.namespace)?;
                let resource = namespace.resources.get(&name.name)?;
                Some(Node::Resource(name, resource))
            }
        }
    }

    /// Whether a variable that the set needs refers to an output of a resource.
    #[must_use]
    pub fn needs_outputs(&self, set: SetName<'_>) -> bool {
        let needed = self.needed_by(set).into_iter();
        let mut templates = needed.filter_map(|(_, value)| value.template());
        templates.any(|text| text.outputs(set.namespace).next().is_some())
    }
}

impl Value {
    /// The text that can hold references.
    #[must_use]
    pub const fn template(&self) -> Option<&Template> {
        match self {
            Self::Text(template) => Some(template),
            Self::Generated(_) => None,
        }
    }
}

impl<'a> Node<'a> {
    /// The texts that can hold references.
    #[must_use]
    pub fn templates(&self) -> Vec<&'a Template> {
        match self {
            Self::Variable(_, value) => value.template().into_iter().collect(),
            Self::Resource(_, resource) => {
                let texts = resource.settings.texts().into_iter();
                texts.map(|setting| setting.text).collect()
            }
        }
    }
}
