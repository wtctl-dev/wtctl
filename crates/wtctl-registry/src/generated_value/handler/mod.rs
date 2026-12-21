//! What each kind of value does over its life: how it is made, renewed and
//! destroyed.

mod port;
mod text;

use wtctl_model::{Generator, VariableName};

use super::store::Store;
use crate::ChangeError;
use port::Port;
use text::Text;

/// The value that a handler works on, and what it can use for that.
pub(super) struct Context<'a> {
    pub(super) environment: &'a str,
    pub(super) name: &'a VariableName,
    pub(super) store: &'a Store<'a>,
}

/// Looks after one value of an environment. There is one for each kind of
/// generator.
pub(super) trait ValueHandler {
    fn create(&self, context: &Context<'_>) -> Result<String, ChangeError>;

    /// Makes a value in place of `old`, which the same kind has made. `old` is
    /// destroyed by then, so it can be given again.
    fn renew(&self, context: &Context<'_>, old: &str) -> Result<String, ChangeError>;

    /// Deletes the value. A kind that holds more than its row gives that back
    /// here too.
    fn destroy(&self, context: &Context<'_>) -> Result<(), ChangeError> {
        context.store.delete(context.environment, context.name)?;
        Ok(())
    }
}

pub(super) fn handler(generator: Generator) -> Box<dyn ValueHandler> {
    match generator {
        Generator::Port { range } => Box::new(Port { range }),
        Generator::Text { length, .. } => Box::new(Text { length }),
    }
}

#[cfg(test)]
pub(super) use port::tests::take_ports;
