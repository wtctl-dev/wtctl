use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

use wtctl_model::{Generator, Id, VariableName};

use crate::file::find;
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

    /// The namespace whose folder holds `folder`, which is relative to the root
    /// of the worktree. Of several, it is the one whose folder is the deepest.
    #[must_use]
    pub fn namespace_of(&self, folder: &Path) -> Option<(&String, &Namespace)> {
        let depth = |path: &str| {
            if path == "." {
                0
            } else {
                path.split('/').count()
            }
        };
        self.namespaces
            .iter()
            // This compares whole names of folders, and not their first letters.
            .filter(|(_, n)| n.path == "." || folder.starts_with(&n.path))
            .max_by_key(|(_, n)| depth(&n.path))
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

    /// Whether each namespace has a config of its own.
    #[must_use]
    pub fn has_include(&self) -> bool {
        self.included.is_some()
    }

    /// A config that is in `folder`, or between it and the folder of its
    /// namespace, and is not part of this one. Whoever put it there would not
    /// expect the variables of that namespace.
    #[must_use]
    pub fn not_included(&self, root: &Path, folder: &Path) -> Option<PathBuf> {
        let end = match self.namespace_of(folder) {
            Some((_, namespace)) if namespace.path != "." => Path::new(&namespace.path),
            _ => Path::new(""),
        };
        folder
            .ancestors()
            .take_while(|f| !f.as_os_str().is_empty() && f.starts_with(end))
            .filter(|f| {
                !self
                    .included
                    .iter()
                    .flatten()
                    .any(|included| *f == Path::new(included))
            })
            .filter_map(|f| find(&root.join(f)))
            .find(|file| *file != Path::new(&self.file))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{config, read_text};

    #[test]
    fn a_folder_belongs_to_the_deepest_namespace_around_it() {
        let nested = "  web: {path: ./apps/web/}\n  api: {path: apps/web/api}\n";
        let with_root = read_text(&config(&format!("  app: {{path: .}}\n{nested}")));
        let without_root = read_text(&config(nested));

        for (folder, namespace) in [
            ("", None),
            ("docs", None),
            ("apps", None),
            ("apps/web-admin", None),
            ("apps/web", Some("web")),
            ("apps/web/src/", Some("web")),
            ("apps/web/api/src", Some("api")),
        ] {
            let found = |config: &Config| {
                let (name, _) = config.namespace_of(Path::new(folder))?;
                Some(name.clone())
            };
            assert_eq!(found(&without_root).as_deref(), namespace, "{folder}");
            let namespace = namespace.unwrap_or("app");
            assert_eq!(found(&with_root).as_deref(), Some(namespace), "{folder}");
        }
    }
}
