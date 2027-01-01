//! Window and web page for the solar balloon launch simulator.

pub mod app;
mod dial;
pub mod renderer;
pub mod scenery;
pub mod shapes;
pub mod stage;
mod timeline;
#[cfg(target_arch = "wasm32")]
mod web;
