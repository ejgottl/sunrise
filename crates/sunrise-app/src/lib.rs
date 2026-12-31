//! Window and web page for the solar balloon launch simulator.

pub mod app;
pub mod renderer;
pub mod shapes;
pub mod stage;
#[cfg(target_arch = "wasm32")]
mod web;
