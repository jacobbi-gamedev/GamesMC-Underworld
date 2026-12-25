//! Underforge's content as static tables: machines, sources, tools and world rules, and the ids of
//! the blocks and items they refer to.
//!
//! The tables come from `mods/underforge/`. The format is described in
//! `docs/api/content-format.md`. The game reads block, item and recipe files itself.
//!
//! This file is also compiled as a module of the staged native mod, so items inside the crate are
//! reached with `super::`, never `crate::`.
#![forbid(unsafe_code)]

pub mod definitions;
pub mod generated;
pub mod loader;
pub mod recipe;
pub mod yields;
