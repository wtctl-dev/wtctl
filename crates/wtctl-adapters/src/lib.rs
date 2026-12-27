//! What every kind of resource has in common, and the adapters that are built in. An
//! adapter creates and removes the resources of one kind.
//!
//! It keeps no record of what it created, and knows neither the order between resources
//! nor where a value comes from. No adapter calls another.

mod adapter;
mod compose;
mod postgres;
mod set;
mod values;
mod written;

pub use adapter::{Adapter, Effect, Failure, LeftBehind, Plan};
pub use set::Adapters;
pub use values::Values;
