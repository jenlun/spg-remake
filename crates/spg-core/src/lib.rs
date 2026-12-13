//! Sequencer Plus Gold remake — core song model and pure editing operations.
//!
//! Spec: `docs/spec/*.md` (derived from the SpG v4 reference manual).

pub mod edit;
pub mod measures;
pub mod model;
pub mod ops;
pub mod render;
pub mod time;
pub mod transforms;

pub use model::*;
pub use time::{Tick, TimeSig, Unit};
