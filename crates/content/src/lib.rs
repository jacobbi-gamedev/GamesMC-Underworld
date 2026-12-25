//! Underforge's content as static tables: machines, sources, tools and world rules.
//!
//! The tables come from `mods/underforge/definitions/`. The format is described in
//! `docs/api/content-format.md`. Recipes are not here: the game reads those files itself.
//!
//! This file is also compiled as a module of the staged native mod, so items inside the crate are
//! reached with `super::`, never `crate::`.
#![forbid(unsafe_code)]

pub mod definitions;
pub mod generated;
