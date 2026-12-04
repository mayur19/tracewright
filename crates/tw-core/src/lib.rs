//! Core types for Tracewright: the board model, exact integer geometry,
//! the design-rule checker and the scorer that decides whether a routed
//! board passes.
//!
//! All coordinates are integer nanometres (`i64`). Distances are compared
//! exactly using squared values in `i128`, so a track that sits exactly at
//! the clearance limit passes and one a nanometre closer fails, on every
//! machine.

pub mod board;
pub mod drc;
pub mod fingerprint;
pub mod geom;
pub mod notimpl;
pub mod score;
pub mod spatial;

pub use board::*;
pub use notimpl::NotImplemented;
