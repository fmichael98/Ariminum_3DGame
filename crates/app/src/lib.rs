//! # game-app
//!
//! The game in progress ([`session`]) and the doors through which the
//! outside comes in ([`ports`]). What is drawn of the city passes through
//! here as plain numbers ([`scenery`]): neither the format of the map nor
//! the engine is known; [`chart`] is the same city from above, [`layers`]
//! what of it lies on what, [`tangents`] how its pictures run.
//!
//! A city is prepared from what is near who plays ([`errands`]), on every
//! core ([`parallel`]), and what it took time to work out is [`kept`] for
//! the next time. What the player chose is in [`settings`]; [`pace`] is how
//! much of the screen is worth drawing, [`chase`] from where a car is seen.
//! How that car drives is kept by [`handling`]; its last moments, to be driven
//! again, by [`reel`]; who drives it with nobody there is in [`trial`].
//! What who plays has marked on the city is in [`atlas`]; what of it is seen
//! on the large map in [`view`], and the names written there in [`signs`].
//!
//! That the pictures of the surfaces come back is not to be seen: [`weave`]
//! says how each may be taken apart, [`whole`] counts its repetitions.

pub mod atlas;
pub mod chart;
pub mod chase;
pub mod errands;
pub mod handling;
pub mod kept;
pub mod layers;
pub mod pace;
pub mod parallel;
pub mod ports;
pub mod reel;
pub mod scenery;
pub mod session;
pub mod settings;
pub mod signs;
pub mod tangents;
pub mod trial;
pub mod view;
pub mod weave;
pub mod whole;

pub use game_domain as domain;
