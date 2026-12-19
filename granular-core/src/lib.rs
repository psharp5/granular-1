//! Motore granulare polifonico per M-VAVE FM-1. `no_std`, senza allocatore, solo interi.
//! Implementazione originale ispirata al concetto di granulatore, non al firmware di Evil Pet.
#![cfg_attr(not(test), no_std)]

pub mod engine;
pub mod fixed;
pub mod fx;
pub mod lfo;
pub mod drums;
pub mod speech;
pub mod source;
#[rustfmt::skip]
pub mod tables;

pub use engine::{p, Dot, GranularEngine, Params, GRAIN_MODES, NP};
pub use fixed::{Q23_MAX, Q23_MIN, SAMPLE_RATE};
pub use source::{SourceKind, SOURCE_LEN};

#[cfg(test)]
mod tests;
