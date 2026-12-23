use std::collections::BTreeMap;
use std::path::Path;

use crate::settings::{DeclaredEnvFile, DeclaredNamespace, DeclaredVariable, DeclaredVariant};
use crate::settings::{Project, named_twice};
use crate::{Config, EnvFile, Kinds, Namespace, Problem, ReadError, Value, Variant, references};

/// A config as it was found. Nothing is known yet about what is in it.
pub struct Source {
    /// What to call it in a message.
    pub file: String,
    /// Or why there is none.
    pub text: Result<String, String>,
}

/// The configs of a project, while they are being put together. Where they come
/// from is up to the caller.
pub struct Parts {
    file: String,
    pub(crate) project: Project,
}

impl Parts {
    /// Starts with the configs that were found at the root. There is nothing to
    /// start with when there are none.
    #[must_use]
    pub fn new(found: Vec<Source>) -> Option<Self> {
        let file = found.first()?.file.clone();
        let project = match only_one(found)? {
            Ok((file, text)) => Project::from_root(&file, &text),
            Err(problem) => Project::without_text(problem),
        };
        Some(Self { file, project })
    }

    /// The name of the root config.
    #[must_use]
    pub fn file(&self) -> &str {
        &self.file
    }

    /// The folders whose configs are to be included.
    #[must_use]
    pub fn folders(&self) -> Vec<String> {
        let folders = self.project.include.iter();
        folders.map(|folder| folder.path.clone()).collect()
    }

    /// Adds the config of each of those folders. `configs_in` gives the ones it
    /// found in a folder, or says what is wrong with the folder.
    pub fn include(&mut self, mut configs_in: impl FnMut(&str) -> Result<Vec<Source>, String>) {
        let project = &mut self.project;
        for folder in project.include.clone() {
            match configs_in(&folder.path).map(only_one) {
                Ok(Some(Ok((file, text)))) => project.add(&folder, &file, &text),
                Ok(Some(Err(problem))) => project.add_without_text(problem),
                Ok(None) => {
                    let message = format!("there is no config in `{}`", folder.path);
                    project.problems.push(folder.place.problem(message));
                }
                Err(message) => project.problems.push(folder.place.problem(message)),
            }
        }
    }

    /// Settings that wtctl does not know are ignored, because a branch can hold
    /// a config for another version of wtctl.
    pub fn finish(self, kinds: &impl Kinds) -> Result<Config, ReadError> {
        let Self { file, mut project } = self;
        for (name, namespace) in &mut project.namespaces {
            namespace.complete_variants(name);
        }
        let mut problems = project.problems;
        problems.extend(named_twice(&project.namespaces));
        // Any other mistake can keep variables and resources out of the project, and each
        // correct reference to one of those would be reported too.
        let order = match references::outputs(&project.namespaces, kinds) {
            Ok(outputs) if problems.is_empty() => references::order(&project.namespaces, &outputs),
            Ok(_) => Err(problems),
            Err(found) => {
                problems.extend(found);
                Err(problems)
            }
        };
        match (project.id, order) {
            (Some(id), Ok(order)) => Ok(Config {
                file,
                project: id,
                base_branch: project.base_branch,
                worktree_folder: project.worktree_folder,
                namespaces: project
                    .namespaces
                    .into_iter()
                    .map(|(name, declared)| (name, declared.into()))
                    .collect(),
                order,
                included: project.include.into_iter().map(|f| f.path).collect(),
            }),
            (_, order) => {
                let mut problems = order.err().unwrap_or_default();
                // File by file, and each from its top.
                let files = project.files;
                problems.sort_by_key(|problem| {
                    let file = files.iter().position(|file| *file == problem.file);
                    (file, problem.line.is_none(), problem.line)
                });
                Err(ReadError::Invalid(problems))
            }
        }
    }
}

impl From<DeclaredNamespace> for Namespace {
    fn from(declared: DeclaredNamespace) -> Self {
        let variants = declared.variants.into_iter();
        let resources = declared.resources.into_iter();
        Self {
            path: declared.path,
            variables: values(declared.variables),
            env_files: files(declared.env_files),
            variants: variants.map(|(name, v)| (name, v.into())).collect(),
            resources: resources.map(|(name, r)| (name, r.resource)).collect(),
            copy: declared.copy,
        }
    }
}

impl From<DeclaredVariant> for Variant {
    fn from(declared: DeclaredVariant) -> Self {
        Self {
            variables: values(declared.variables),
            env_files: files(declared.env_files),
        }
    }
}

fn values(declared: BTreeMap<String, DeclaredVariable>) -> BTreeMap<String, Value> {
    let declared = declared.into_iter();
    declared.map(|(name, v)| (name, v.value)).collect()
}

fn files(declared: Vec<DeclaredEnvFile>) -> Vec<EnvFile> {
    declared.into_iter().map(|declared| declared.file).collect()
}

/// The name and the text of the one config in a folder, if there is a config.
fn only_one(found: Vec<Source>) -> Option<Result<(String, String), Problem>> {
    let mut found = found.into_iter();
    let Source { file, text } = found.next()?;
    let others: Vec<_> = found.map(|other| other.file).collect();
    let text = if !others.is_empty() {
        Err(format!(
            "there can be only one config, but there is also {}; delete all but one",
            others.join(" and ")
        ))
    } else if Path::new(&file)
        .extension()
        .is_some_and(|extension| extension == "toml")
    {
        Err("TOML is not supported yet; write it in YAML, as `wtctl.yaml`".to_owned())
    } else {
        text
    };
    Some(match text {
        Ok(text) => Ok((file, text)),
        Err(message) => Err(Problem {
            file,
            line: None,
            key: None,
            message,
            missing_variable: None,
        }),
    })
}

#[cfg(test)]
mod tests {
    use crate::NAME;
    use crate::testing::{config, problems};

    #[test]
    fn every_problem_is_found_in_the_order_of_the_file() {
        let text = config("  Web:\n    variables:\n      1ST: a\n  web:\n    path: /srv\n");
        let found = problems(&[(NAME, &text["project: w8n3r6ty\n".len()..])]);
        let found: Vec<_> = found
            .iter()
            .map(|p| (p.line, p.key.as_deref().unwrap_or_default()))
            .collect();
        assert_eq!(
            found,
            [
                (Some(3), "namespaces.Web"),
                (Some(3), "namespaces.Web"),
                (Some(5), "namespaces.Web.variables.1ST"),
                (Some(7), "namespaces.web.path"),
                (None, ""),
            ]
        );
    }

    #[test]
    fn only_one_config_in_yaml_is_read() {
        let found = problems(&[(NAME, ""), ("wtctl.yml", "")]);
        assert!(found[0].file.ends_with("wtctl.yaml"), "{found:?}");
        assert!(found[0].message.contains("wtctl.yml;"), "{found:?}");

        let found = problems(&[("wtctl.toml", "project = \"w8n3r6ty\"\n")]);
        assert!(found[0].file.ends_with("wtctl.toml"), "{found:?}");
        assert!(
            found[0].message.contains("TOML is not supported yet"),
            "{found:?}"
        );
    }
}
