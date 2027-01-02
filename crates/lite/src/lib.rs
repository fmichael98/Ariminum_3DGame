//! # game-lite
//!
//! The city made light for a browser (docs/adr/0010).
//!
//! * [`zone`] — the file of a part of the city: numbers a graphics card takes
//!   as they are, and the same triangles for the shots;
//! * [`far`] — the same city as it is seen from afar;
//! * [`index`] — the sheet that says which files there are;
//! * [`package`] — the package of the map, from a folder or from a zip that
//!   nobody has to trust;
//! * [`cook`] — makes all of them from the package of the map;
//! * [`windows`] — what the zip of the game for Windows says of itself.

pub mod cook;
pub mod far;
pub mod index;
pub mod package;
pub mod windows;
pub mod zone;
