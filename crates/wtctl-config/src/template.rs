//! The text of a variable or of a setting of a resource, and the references in it.

use std::mem;
use std::str::FromStr;

use wtctl_model::{
    OutputName, ResourceName, SetName, VariableName, VaultName, is_resource_name, is_variable_name,
};

use crate::name::{is_kept, is_namespace_name};

/// A text in which the values of references are still to be put.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Template {
    parts: Vec<Part>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Part {
    Text(String),
    Reference(Reference),
}

/// What stands between `${` and `}`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reference {
    Variable(RelativeName),
    EnvironmentId,
    /// A variable of the environment that the command was started with.
    Shell(String),
    /// A value that a developer keeps in the vault for the project.
    Vault(VaultName),
    /// Something that a resource gives.
    Output(RelativeOutput),
}

/// The name of a variable, as a text gives it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RelativeName {
    /// It is in the set of variables that the text belongs to.
    Own(String),
    /// It is the same one for every text.
    Full(VariableName),
}

/// An output of a resource, as a text names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelativeOutput {
    /// Without one, it is the namespace that the text belongs to.
    namespace: Option<String>,
    resource: String,
    pub output: OutputName,
}

/// Why a text cannot be split into its parts.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum TemplateError {
    #[error(
        "it holds `${{{0}}}`, but a reference is `${{NAME}}`, `${{namespace.NAME}}`, \
         `${{namespace.variant.NAME}}`, `${{environment.id}}`, `${{shell.NAME}}`, `${{vault.NAME}}`, \
         `${{resource.name.OUTPUT}}` or `${{namespace.resource.name.OUTPUT}}`; for the text \
         `${{`, write `$${{`"
    )]
    NotAReference(String),
    #[error("it holds a `${{` without a `}}`; for the text `${{`, write `$${{`")]
    NoEnd,
}

impl Template {
    #[must_use]
    pub fn parts(&self) -> &[Part] {
        &self.parts
    }

    #[must_use]
    pub fn has_references(&self) -> bool {
        self.references().next().is_some()
    }

    /// The whole text, if it holds no reference.
    pub(crate) fn without_references(&self) -> Option<String> {
        let texts = self.parts.iter().map(|part| match part {
            Part::Text(text) => Some(text.as_str()),
            Part::Reference(_) => None,
        });
        texts.collect()
    }

    /// Nothing but a reference to this variable.
    pub(crate) fn value_of(name: VariableName) -> Self {
        let reference = Reference::Variable(RelativeName::Full(name));
        Self {
            parts: vec![Part::Reference(reference)],
        }
    }

    /// The variables that it refers to when it belongs to `set`.
    pub(crate) fn variables(&self, set: SetName<'_>) -> impl Iterator<Item = VariableName> {
        self.references()
            .filter_map(move |reference| match reference {
                Reference::Variable(name) => Some(name.seen_from(set)),
                Reference::EnvironmentId
                | Reference::Shell(_)
                | Reference::Vault(_)
                | Reference::Output(_) => None,
            })
    }

    /// The outputs that it refers to when it belongs to `namespace`, each with its
    /// resource.
    pub(crate) fn outputs(
        &self,
        namespace: &str,
    ) -> impl Iterator<Item = (ResourceName, &OutputName)> {
        self.references().filter_map(|reference| match reference {
            Reference::Output(output) => Some((output.seen_from(namespace), &output.output)),
            Reference::EnvironmentId
            | Reference::Shell(_)
            | Reference::Vault(_)
            | Reference::Variable(_) => None,
        })
    }

    /// The values of the vault that it refers to.
    pub fn vault_names(&self) -> impl Iterator<Item = &VaultName> {
        self.references().filter_map(|reference| match reference {
            Reference::Vault(name) => Some(name),
            Reference::Variable(_)
            | Reference::EnvironmentId
            | Reference::Shell(_)
            | Reference::Output(_) => None,
        })
    }

    /// The variables of the shell that it refers to.
    pub fn shell_names(&self) -> impl Iterator<Item = &str> {
        self.references().filter_map(|reference| match reference {
            Reference::Shell(name) => Some(name.as_str()),
            Reference::Variable(_)
            | Reference::EnvironmentId
            | Reference::Vault(_)
            | Reference::Output(_) => None,
        })
    }

    fn references(&self) -> impl Iterator<Item = &Reference> {
        self.parts.iter().filter_map(|part| match part {
            Part::Text(_) => None,
            Part::Reference(reference) => Some(reference),
        })
    }
}

impl FromStr for Template {
    type Err = TemplateError;

    fn from_str(written: &str) -> Result<Self, TemplateError> {
        let mut parts = Vec::new();
        let mut text = String::new();
        let mut rest = written;
        while let Some((before, after)) = rest.split_once("${") {
            if let Some(before) = before.strip_suffix('$') {
                text.push_str(before);
                text.push_str("${");
                rest = after;
                continue;
            }
            text.push_str(before);
            let (inside, after) = after.split_once('}').ok_or(TemplateError::NoEnd)?;
            if !text.is_empty() {
                parts.push(Part::Text(mem::take(&mut text)));
            }
            parts.push(Part::Reference(inside.parse()?));
            rest = after;
        }
        text.push_str(rest);
        if !text.is_empty() {
            parts.push(Part::Text(text));
        }
        Ok(Self { parts })
    }
}

impl FromStr for Reference {
    type Err = TemplateError;

    fn from_str(inside: &str) -> Result<Self, TemplateError> {
        let (prefix, name) = match inside.split_once('.') {
            Some((prefix, name)) => (Some(prefix), name),
            None => (None, inside),
        };
        match prefix {
            Some("environment") if name == "id" => Ok(Self::EnvironmentId),
            Some("shell") if is_variable_name(name) => Ok(Self::Shell(name.to_owned())),
            Some("vault") if let Ok(name) = name.parse() => Ok(Self::Vault(name)),
            Some("resource") if let Some(output) = RelativeOutput::parse(None, name) => {
                Ok(Self::Output(output))
            }
            Some(namespace)
                if can_name_set(namespace)
                    && let Some(name) = name.strip_prefix("resource.")
                    && let Some(output) = RelativeOutput::parse(Some(namespace), name) =>
            {
                Ok(Self::Output(output))
            }
            Some(namespace) if can_name_set(namespace) => {
                let (variant, name) = match name.split_once('.') {
                    Some((variant, name)) => (Some(variant), name),
                    None => (None, name),
                };
                if !variant.is_none_or(can_name_set) || !is_variable_name(name) {
                    return Err(TemplateError::NotAReference(inside.to_owned()));
                }
                let set = SetName { namespace, variant };
                Ok(Self::Variable(RelativeName::Full(set.variable(name))))
            }
            None if is_variable_name(name) => {
                Ok(Self::Variable(RelativeName::Own(name.to_owned())))
            }
            _ => Err(TemplateError::NotAReference(inside.to_owned())),
        }
    }
}

/// Whether a namespace can have this name. The rules for that of a variant are the same.
fn can_name_set(name: &str) -> bool {
    is_namespace_name(name) && !is_kept(name)
}

impl RelativeOutput {
    /// Parses a text such as `dev.URL` or `stack.ports.db`.
    fn parse(namespace: Option<&str>, text: &str) -> Option<Self> {
        let (resource, output) = text.split_once('.')?;
        let is_output = match output.split_once('.') {
            None => is_variable_name(output),
            // The config gives the second part, as it does the name of a resource.
            Some((group, name)) => is_variable_name(group) && is_resource_name(name),
        };
        (is_resource_name(resource) && is_output).then(|| Self {
            namespace: namespace.map(ToOwned::to_owned),
            resource: resource.to_owned(),
            output: output.into(),
        })
    }

    /// The resource that is meant by a text of `namespace`.
    #[must_use]
    pub fn seen_from(&self, namespace: &str) -> ResourceName {
        ResourceName {
            namespace: self.namespace.as_deref().unwrap_or(namespace).to_owned(),
            name: self.resource.clone(),
        }
    }
}

impl RelativeName {
    /// The variable that is meant by a text of `set`.
    #[must_use]
    pub fn seen_from(&self, set: SetName<'_>) -> VariableName {
        match self {
            Self::Own(name) => set.variable(name),
            Self::Full(name) => name.clone(),
        }
    }
}

#[cfg(test)]
impl Template {
    /// A text without references, whatever is in it.
    pub(crate) fn of(text: &str) -> Self {
        let parts = (!text.is_empty()).then(|| Part::Text(text.to_owned()));
        Self {
            parts: parts.into_iter().collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(text: &str) -> Part {
        Part::Text(text.to_owned())
    }

    fn variable(set: Option<SetName<'_>>, name: &str) -> Part {
        Part::Reference(Reference::Variable(match set {
            None => RelativeName::Own(name.to_owned()),
            Some(set) => RelativeName::Full(set.variable(name)),
        }))
    }

    #[test]
    fn a_text_is_split_at_its_references() {
        let id = || Part::Reference(Reference::EnvironmentId);
        let shell = |name: &str| Part::Reference(Reference::Shell(name.to_owned()));
        let vault = |name: &str| Part::Reference(Reference::Vault(name.parse().unwrap()));
        let output = |namespace: Option<&str>, resource: &str, output: &str| {
            Part::Reference(Reference::Output(RelativeOutput {
                namespace: namespace.map(ToOwned::to_owned),
                resource: resource.to_owned(),
                output: output.into(),
            }))
        };
        let default_of = |namespace| Some(SetName::default_of(namespace));
        let test_of_api = Some(SetName {
            namespace: "api",
            variant: Some("test"),
        });
        for (written, parts) in [
            ("", vec![]),
            ("${PORT}", vec![variable(None, "PORT")]),
            ("${api-2.PORT}", vec![variable(default_of("api-2"), "PORT")]),
            ("${api.test.PORT}", vec![variable(test_of_api, "PORT")]),
            ("shop-${environment.id}", vec![text("shop-"), id()]),
            ("${shell.HOME}/data", vec![shell("HOME"), text("/data")]),
            (
                "user:${vault.API_TOKEN}@",
                vec![text("user:"), vault("API_TOKEN"), text("@")],
            ),
            (
                "${A}${A}://${web._b}/}",
                vec![
                    variable(None, "A"),
                    variable(None, "A"),
                    text("://"),
                    variable(default_of("web"), "_b"),
                    text("/}"),
                ],
            ),
            (
                "${resource.dev.URL}?a=${api.resource.dev-2.HOST_1}",
                vec![
                    output(None, "dev", "URL"),
                    text("?a="),
                    output(Some("api"), "dev-2", "HOST_1"),
                ],
            ),
            (
                "${resource.resource.URL}",
                vec![output(None, "resource", "URL")],
            ),
            (
                "${resource.dev.ports.db}${api.resource.dev.ports.db-2}",
                vec![
                    output(None, "dev", "ports.db"),
                    output(Some("api"), "dev", "ports.db-2"),
                ],
            ),
            ("pa$$word$", vec![text("pa$$word$")]),
            ("$A {B} $", vec![text("$A {B} $")]),
            ("$${PORT}", vec![text("${PORT}")]),
            ("$$${PORT}", vec![text("$${PORT}")]),
            (
                "$${${A}$${",
                vec![text("${"), variable(None, "A"), text("${")],
            ),
        ] {
            assert_eq!(written.parse(), Ok(Template { parts }), "{written}");
        }
    }

    #[test]
    fn anything_else_in_braces_is_refused() {
        for inside in [
            "",
            " PORT",
            "PORT:-3000",
            "1ST",
            "api.",
            ".PORT",
            "Api.PORT",
            "api.PORT.x",
            "environment.name",
            "environment.id ",
            "shell.",
            "shell.1ST",
            "shell.api.PORT",
            "vault.",
            "vault.stripe-key",
            "resource.dev",
            "resource.dev.",
            "resource..URL",
            "resource.Dev.URL",
            "resource.dev.ports.",
            "resource.dev..db",
            "resource.dev.ports.Db",
            "resource.dev.ports.db.x",
            "api.resource.dev",
            "api.resource.dev.1ST",
            "api.Dev.URL",
            "api.vault.KEY",
            "api.dev.test.URL",
            "vault.resource.dev.URL",
            "api.web.resource.dev.URL",
            "${A",
        ] {
            let parsed = format!("a${{{inside}}}").parse::<Template>();
            let error = TemplateError::NotAReference(inside.to_owned());
            assert_eq!(parsed, Err(error), "{inside}");
        }
        for written in ["http://${HOST", "${", "${A} ${"] {
            assert_eq!(written.parse::<Template>(), Err(TemplateError::NoEnd));
        }
    }
}
