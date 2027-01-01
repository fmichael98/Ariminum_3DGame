//! # game-lite
//!
//! The city made light for a browser (docs/adr/0008).
//!
//! * [`zone`] — the file of a part of the city: numbers a graphics card takes
//!   as they are, and the same triangles for the shots;
//! * [`far`] — the same city as it is seen from afar;
//! * [`index`] — the sheet that says which files there are;
//! * [`cook`] — makes all of them from the package of the map.

pub mod cook;
pub mod far;
pub mod index;
pub mod zone;
