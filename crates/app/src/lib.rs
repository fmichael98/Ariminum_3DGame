//! # game-app
//!
//! The game in progress ([`session`]) and the doors through which the
//! outside comes in ([`ports`]). What is drawn of the city passes through
//! here as plain numbers ([`scenery`]): neither the format of the map nor
//! the engine is known; [`chart`] is the same city from above. What the player chose is in
//! [`settings`]; [`pace`] is how much of the screen is worth drawing, [`seen`]
//! what stands between the steps of the game and the frames of a view.

pub mod chart;
pub mod layers;
pub mod pace;
pub mod ports;
pub mod scenery;
pub mod seen;
pub mod session;
pub mod settings;

pub use game_domain as domain;
