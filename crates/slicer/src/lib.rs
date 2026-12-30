//! Runs OrcaSlicer as a separate program and reads what it produced.
//!
//! This crate does not know the printer. It returns codes and numbers, never sentences.

pub mod engine;
pub mod result;
pub mod run;
pub mod settings;

pub use result::Sliced;
pub use run::{Job, SliceError, slice};
pub use settings::{Material, Quality};
