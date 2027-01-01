//! Physics of a solar balloon launch.
//!
//! Conventions: right-handed, Z up, ground at `z = 0`, SI units throughout. Temperatures are in
//! kelvin. Everything is `f64`: one substep of gravity moves a point only a few micrometres, which
//! `f32` cannot represent once the balloon is tens of metres up.
//!
//! The simulation has no randomness, so the same settings and inputs always give the same launch.

pub mod envelope;
pub mod field;
pub mod forecast;
pub mod params;
pub mod shade;
pub mod thermal;
pub mod world;

pub use params::{Controls, Params, Steer};
pub use world::{Phase, Readout, World};

/// Length of one call to [`World::step`].
pub const FRAME_DT_S: f64 = 1.0 / 60.0;
