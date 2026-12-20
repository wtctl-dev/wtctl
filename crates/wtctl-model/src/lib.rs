//! The vocabulary every part of wtctl shares: its types, its error codes, and
//! the pure rules between them.
//!
//! It does no I/O and does not use the async runtime.

mod error_code;
mod id;

pub use error_code::ErrorCode;
pub use id::Id;
