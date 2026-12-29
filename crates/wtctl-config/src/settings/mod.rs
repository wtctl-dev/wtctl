//! What is in the files of a config and in that of the user: each setting, the rules for it,
//! and the place that a problem with it has.

mod copy;
mod env_files;
mod folder;
mod generator;
mod included;
mod namespaces;
mod report;
mod resources;
mod root;
mod section;
mod shape;
mod user;
mod variables;
mod variants;
mod worktree_folder;

use std::collections::{BTreeMap, HashMap};

use wtctl_model::Id;

use crate::Problem;
use crate::name::misuses_root;
use folder::Folder;
use included::Included;
use namespaces::ONLY_FOR_ROOT;
use root::Root;
use section::parse;

pub(crate) use env_files::{DeclaredEnvFile, named_twice};
pub(crate) use namespaces::{DeclaredNamespace, DeclaredSet};
pub(crate) use report::Place;
pub(crate) use resources::DeclaredResource;
pub use user::{PoolSettings, UserSettings};
pub(crate) use variables::DeclaredVariable;
pub(crate) use variants::DeclaredVariant;
pub use worktree_folder::{WorktreeFolder, WorktreeFolderError};

/// What the configs of a project say, as far as they keep to the rules. It
/// starts with the root config, and takes the included ones one by one.
#[derive(Default)]
pub(crate) struct Project {
    /// The files, in the order they were read in.
    pub(crate) files: Vec<String>,
    pub(crate) id: Option<Id>,
    pub(crate) base_branch: Option<String>,
    /// Without this, nobody knows whether the root config names a base branch.
    pub(crate) is_base_branch_known: bool,
    pub(crate) worktree_folder: Option<WorktreeFolder>,
    pub(crate) namespaces: BTreeMap<String, DeclaredNamespace>,
    /// The folders whose configs are to be added.
    pub(crate) include: Vec<Folder>,
    /// The rules that are broken.
    pub(crate) problems: Vec<Problem>,
    /// The settings and the names of ranges that wtctl does not know.
    pub(crate) unknown: Vec<Problem>,
    /// The folders of the namespaces in the root config.
    pub(crate) folders: Vec<Folder>,
    /// The file that declares each namespace.
    declared: HashMap<String, String>,
}

impl Project {
    pub(crate) fn from_root(file: &str, text: &str) -> Self {
        let (root, mut report) = parse::<Root>(file, text);
        let is_base_branch_known = report.base_branch.is_some()
            || (root.is_some() && !report.has_problem_with_base_branch());
        if let Some(root) = &root {
            root.check(&mut report);
        }
        let mut root = root.unwrap_or_default();
        let mut declared = HashMap::new();
        if let Some((_, Some(name))) = root.namespace {
            declared.insert(name.clone(), file.to_owned());
            let namespace = DeclaredNamespace {
                path: ".".to_owned(),
                variables: root.variables.map_or_default(|(_, v)| v),
                env_files: root.env_files.map_or_default(|(_, e)| e),
                variants: root.variants.map_or_default(|(_, v)| v),
                resources: root.resources.map_or_default(|(_, r)| r),
                copy: root.copy.map_or_default(|(_, c)| c),
            };
            root.namespaces.insert(name, namespace);
        }
        Self {
            files: vec![file.to_owned()],
            id: root.id,
            base_branch: report.base_branch,
            is_base_branch_known,
            worktree_folder: root.worktree_folder,
            namespaces: root.namespaces,
            include: root.include.map_or_default(|(_, i)| i.folders),
            problems: report.problems,
            unknown: report.unknown,
            folders: report.folders.into_iter().map(|(_, f)| f).collect(),
            declared,
        }
    }

    /// A project whose root config could not be read at all.
    pub(crate) fn without_text(problem: Problem) -> Self {
        let mut project = Self::default();
        project.add_without_text(problem);
        project
    }

    pub(crate) fn add_without_text(&mut self, problem: Problem) {
        self.files.push(problem.file.clone());
        self.problems.push(problem);
    }

    /// Adds the config of an included folder.
    pub(crate) fn add(&mut self, folder: &Folder, file: &str, text: &str) {
        let (included, mut report) = parse::<Included>(file, text);
        if let Some(included) = included {
            match included.namespace {
                None => report.missing("it has no `namespace`, the name of the app"),
                Some((_, None)) => {}
                Some((line, Some(name))) => {
                    if misuses_root(&name, &folder.path) {
                        report.broken_at("namespace", line, ONLY_FOR_ROOT);
                    } else if let Some(other) = self.declared.get(&name) {
                        let message = format!("`{name}` is declared in {other} already");
                        report.broken_at("namespace", line, &message);
                    } else {
                        self.declared.insert(name.clone(), file.to_owned());
                        let namespace = DeclaredNamespace {
                            path: folder.path.clone(),
                            variables: included.variables,
                            env_files: included.env_files,
                            variants: included.variants,
                            resources: included.resources,
                            copy: included.copy,
                        };
                        self.namespaces.insert(name, namespace);
                    }
                }
            }
        }
        self.files.push(file.to_owned());
        self.problems.append(&mut report.problems);
        self.unknown.append(&mut report.unknown);
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::{Fake, config, read_text, worktree};
    use crate::{NAME, validate};

    #[test]
    fn both_forms_give_the_same_namespaces() {
        let one_file = config(
            "  root: {path: ., variables: {A: 1}}\n  \
             web: {path: apps/web, variables: {A: 2, B: {generate: port, range: web}}, \
             resources: {dev: {kind: fake}}, copy: [dist/], env_files: [.env], \
             variants: {test: {variables: {A: 3}, env_files: [.env.test]}}}\n",
        );
        let root = "project: w8n3r6ty\ninclude: [./apps/web/]\nnamespace: root\nvariables: {A: 1}";
        let web = "namespace: web\nvariables: {A: 2, B: {range: web, generate: port}}\n\
            resources: {dev: {kind: fake}}\ncopy: [dist/]\nenv_files: [.env]\n\
            variants: {test: {variables: {A: 3}, env_files: [.env.test]}}";
        let split = worktree(&[(NAME, root), ("apps/web/wtctl.yaml", web)]);

        let split = validate(split.path(), None, |_| false, &Fake).unwrap();
        assert_eq!(split.namespaces, read_text(&one_file).namespaces);
        assert_eq!(split.included, ["apps/web"]);
    }

    #[test]
    fn a_single_app_means_the_same_in_every_way_to_write_it() {
        let namespaces = "  root: {path: ., variables: {A: 1}, resources: {dev: {kind: fake}}, \
            copy: [dist/], env_files: [.env], variants: {test: {variables: {A: 2}}}}\n";
        let namespaces = read_text(&config(namespaces));
        let alone = "project: w8n3r6ty\nbase_branch: main\nnamespace: root\nvariables: {A: 1}\n\
            resources: {dev: {kind: fake}}\ncopy: [dist/]\nenv_files: [.env]\n\
            variants: {test: {variables: {A: 2}}}\n";
        for text in [alone, &format!("{alone}include: []\n")] {
            assert!(read_text(text).says_the_same(&namespaces), "{text}");
        }
    }
}
