//! Reading SkyCtl's stacks and grading them: how sharp, noisy, dim or patchy each one is against the others of its folder.
//!
//! The code is SkyCtl's (`crates/stack` at v0.30.0, MIT, see `LICENSE-skyctl`), reduced to what a finished stack needs. The original crate
//! also holds the live stacking server, which does not build on Windows (ADR 0004). `tests/same_as_skyctl.rs` compares the two, so do not
//! change the numbers here: change them in SkyCtl and copy the files again.
#![allow(clippy::all)]

pub mod colour;
pub mod fits;
mod image;
pub mod measure;
mod quilt;
