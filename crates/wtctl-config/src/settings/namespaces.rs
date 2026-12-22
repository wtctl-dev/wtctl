use std::collections::BTreeMap;

use serde::de::MapAccess;
use wtctl_model::SetName;

use super::copy::copy;
use super::env_files::{DeclaredEnvFile, env_files};
use super::folder::folder;
use super::report::Report;
use super::resources::{DeclaredResource, Resources};
use super::section::{Section, section, text, unknown};
use super::variables::{DeclaredVariable, Variables};
use super::variants::{DeclaredVariant, Variants};
use crate::Pattern;
use crate::name::{is_kept, is_namespace_name, misuses_root};

pub(super) const ONLY_FOR_ROOT: &str = "the name `root` is for the namespace whose folder is `.`; \
    give this one another name";

/// An app as a config declares it.
#[derive(Default)]
pub(crate) struct DeclaredNamespace {
    pub(crate) path: String,
    pub(crate) variables: BTreeMap<String, DeclaredVariable>,
    pub(crate) env_files: Vec<DeclaredEnvFile>,
    pub(crate) variants: BTreeMap<String, DeclaredVariant>,
    pub(crate) resources: BTreeMap<String, DeclaredResource>,
    pub(crate) copy: Vec<Pattern>,
}

/// The default variables of a namespace, or those of a variant.
pub(crate) struct DeclaredSet<'a> {
    pub(crate) name: SetName<'a>,
    pub(crate) variables: &'a BTreeMap<String, DeclaredVariable>,
    pub(crate) env_files: &'a [DeclaredEnvFile],
}

impl DeclaredNamespace {
    /// Gives each variant the variables that it does not list, so that everything after this
    /// sees all that it has. `name` is that of the namespace.
    pub(crate) fn complete_variants(&mut self, name: &str) {
        let default = SetName::default_of(name);
        for variant in self.variants.values_mut() {
            for (key, variable) in &self.variables {
                let variables = &mut variant.variables;
                variables
                    .entry(key.clone())
                    .or_insert_with(|| variable.taken_over(default.variable(key)));
            }
        }
    }

    /// The default variables, and then each variant. `name` is that of the namespace.
    pub(crate) fn sets<'a>(&'a self, name: &'a str) -> impl Iterator<Item = DeclaredSet<'a>> {
        let default = DeclaredSet {
            name: SetName::default_of(name),
            variables: &self.variables,
            env_files: &self.env_files,
        };
        let variants = self
            .variants
            .iter()
            .map(move |(variant, content)| DeclaredSet {
                name: SetName {
                    namespace: name,
                    variant: Some(variant),
                },
                variables: &content.variables,
                env_files: &content.env_files,
            });
        std::iter::once(default).chain(variants)
    }
}

#[derive(Default)]
pub(super) struct Namespaces {
    pub(super) by_name: BTreeMap<String, DeclaredNamespace>,
}

impl Section for Namespaces {
    fn set<'de, A: MapAccess<'de>>(
        &mut self,
        key: &str,
        line: u64,
        values: &mut A,
        report: &mut Report,
    ) -> Result<(), A::Error> {
        check_namespace_name(key, line, report);
        let start = OneNamespace {
            name: key.to_owned(),
            has_path: false,
            content: DeclaredNamespace::default(),
        };
        let namespace = section(start, values, report)?;
        if !namespace.has_path {
            report.broken(
                line,
                "it has no `path`, the folder of the app; `.` is the root of the worktree",
            );
        }
        self.by_name.insert(namespace.name, namespace.content);
        Ok(())
    }
}

struct OneNamespace {
    name: String,
    has_path: bool,
    content: DeclaredNamespace,
}

impl Section for OneNamespace {
    fn set<'de, A: MapAccess<'de>>(
        &mut self,
        key: &str,
        line: u64,
        values: &mut A,
        report: &mut Report,
    ) -> Result<(), A::Error> {
        match key {
            "path" => {
                if let Some(written) = text(values, report)? {
                    self.has_path = true;
                    match folder(&written) {
                        Ok(path) => {
                            let mut others = report.folders.iter();
                            if let Some((other, _)) = others.find(|(_, f)| f.path == path) {
                                let message =
                                    format!("`{path}` is the folder of `{other}` already");
                                report.broken(line, message);
                            }
                            if misuses_root(&self.name, &path) {
                                report.broken(line, ONLY_FOR_ROOT);
                            }
                            let folder = report.folder(path.clone(), line);
                            report.folders.push((self.name.clone(), folder));
                            self.content.path = path;
                        }
                        Err(reason) => report.broken(line, reason),
                    }
                }
            }
            "variables" => {
                self.content.variables = section(Variables::default(), values, report)?.by_name;
            }
            "resources" => {
                self.content.resources = section(Resources::default(), values, report)?.by_name;
            }
            "env_files" => self.content.env_files = env_files(values, report)?,
            "variants" => {
                self.content.variants = section(Variants::default(), values, report)?.by_name;
            }
            "copy" => self.content.copy = copy(values, report)?,
            _ => unknown(line, values, report)?,
        }
        Ok(())
    }
}

/// Takes the name of a namespace that is the value of a setting.
pub(super) fn namespace_name<'de, A: MapAccess<'de>>(
    line: u64,
    values: &mut A,
    report: &mut Report,
) -> Result<Option<String>, A::Error> {
    let name = text(values, report)?;
    match &name {
        Some(name) => check_namespace_name(name, line, report),
        None => report.broken(line, "it has no value, the name of the app"),
    }
    Ok(name)
}

fn check_namespace_name(name: &str, line: u64, report: &mut Report) {
    if !is_namespace_name(name) {
        report.broken(
            line,
            "the name of a namespace holds only lower-case letters, digits and hyphens, \
             starts with a letter, and is at most 32 characters long",
        );
    } else if is_kept(name) {
        let message = format!(
            "`{name}` is kept for references such as `${{environment.id}}`; give the namespace \
             another name, while its folder can stay as it is"
        );
        report.broken(line, message);
    }
}
