//! # game-map
//!
//! Driven adapter: reads the **package of the map** (format 1), the contract
//! written in `docs/PACCHETTO.md` of the repository of the map, and gives a
//! city to play in and to draw.
//!
//! * [`package`] — the folder, and how its files come together;
//! * [`glb`] — the drawn city: meshes, materials, trees;
//! * [`walk`] — `camminabile.json`: ground, floors, obstacles;
//! * [`things`] — `oggetti.json` and `oggetti.glb`: the things of the street,
//!   one by one; [`panes`], the glass one leans on;
//! * [`lights`] — `luci.json`: the lights of the night;
//! * [`places`] — `luoghi.json`: names, start, sun;
//! * [`picture`] — pictures and their smaller copies; [`patterns`], how each
//!   surface is kept from showing that its own comes back.

pub mod glb;
pub mod lights;
pub mod package;
pub mod panes;
pub mod patterns;
pub mod picture;
pub mod places;
pub mod things;
pub mod walk;

pub use package::{Package, PackageError};
