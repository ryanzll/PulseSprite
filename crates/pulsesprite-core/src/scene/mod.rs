//! Desktop-sprite scenes: the data model (`model`), tint helpers (`tint`) and the time-driven
//! runtime that evaluates layers against telemetry (`runtime`).

mod model;
mod runtime;
mod tint;

#[cfg(test)]
mod tests;

pub use model::*;
pub use runtime::*;
pub use tint::*;
