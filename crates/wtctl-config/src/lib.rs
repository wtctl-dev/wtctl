//! The project config: the committed file that describes a project to wtctl.
//! This crate knows its names and what is in it. It also reads the user's own settings, which
//! belong to a machine and not to a project.
//!
//! It does not know about git, and it does not print.

mod config;
mod create;
mod disk;
mod env_file;
mod file;
mod kinds;
mod name;
mod parts;
mod pattern;
mod problem;
mod references;
mod schema;
mod settings;
mod template;
#[cfg(test)]
mod testing;

pub use config::{Config, Namespace, Node, Resource, Value, VariableSet, Variant};
pub use create::create;
pub use disk::{base_branch, read, validate};
pub use env_file::{EnvFile, EnvFileError};
pub use file::{NAME, find, paths_in};
pub use kinds::Kinds;
pub use parts::{Parts, Source};
pub use pattern::{Pattern, PatternError, Reach};
pub use problem::{Problem, ReadError};
pub use schema::{KindSchema, schema};
pub use settings::{PoolSettings, UserSettings, WorktreeFolder, WorktreeFolderError};
pub use template::{Part, Reference, RelativeName, RelativeOutput, Template, TemplateError};
