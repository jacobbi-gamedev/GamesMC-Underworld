//! Shared definitions for every Underforge feature, independent of Horizon.
//!
//! Features declare what they add in one [`Registry`]. Freezing it checks everything together and
//! gives an immutable [`Catalog`] in the same order on every client and server.
//!
//! This file is also compiled as a module of the staged native mod, so items inside the crate are
//! reached with `super::`, never `crate::`.
#![forbid(unsafe_code)]
// A panic in a native hook can stop the game.
#![cfg_attr(
    not(test),
    deny(
        clippy::expect_used,
        clippy::indexing_slicing,
        clippy::panic,
        clippy::string_slice,
        clippy::todo,
        clippy::unimplemented,
        clippy::unreachable,
        clippy::unwrap_used
    )
)]

pub mod id;
pub mod registry;

pub use id::{Id, IdError, Name};
pub use registry::{Catalog, Definition, Key, Origin, Problem, Problems, Registry};
