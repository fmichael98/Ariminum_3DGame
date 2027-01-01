//! # game-browser
//!
//! Driving adapter: the game for a page of a browser (docs/adr/0008).
//! Commands go in as numbers, what there is to see and hear comes out as
//! JSON, and the steps are counted here. The rules are the same as ever;
//! this crate has none of its own.
//!
//! * [`commands`] — what the hands ask, as a row of numbers;
//! * [`play`] — the city that arrives a little at a time, and the game in it;
//! * [`shown`] — what the page is told.
//!
//! What is here in `lib.rs` is only the door to JavaScript.

pub mod commands;
pub mod play;
pub mod shown;

use wasm_bindgen::prelude::*;

use crate::commands::Commands;
use crate::play::Play;

fn words(problem: impl core::fmt::Display) -> JsError {
    JsError::new(&problem.to_string())
}

/// The game, for the page.
#[wasm_bindgen]
#[derive(Debug)]
pub struct Ariminum {
    play: Play,
}

#[wasm_bindgen]
impl Ariminum {
    /// A city without drawn things yet: `camminabile.json` and `luoghi.json`
    /// of the package of the map.
    #[wasm_bindgen(constructor)]
    pub fn new(walk: &[u8], places: &[u8]) -> Result<Self, JsError> {
        let play = Play::new(walk, places).map_err(words)?;
        Ok(Self { play })
    }

    /// Takes the file of a zone; gives how many triangles it has for the
    /// shots.
    #[wasm_bindgen(js_name = addZone)]
    pub fn add_zone(&mut self, file: &[u8]) -> Result<usize, JsError> {
        self.play.add_zone(file).map_err(words)
    }

    /// Begins a game: `poligono` or `guida`, at a named place.
    pub fn begin(&mut self, mode: &str, place: &str, seed: u32) -> Result<(), JsError> {
        self.play.begin(mode, place, seed.into()).map_err(words)
    }

    /// Ends it. The city stays.
    pub fn leave(&mut self) {
        self.play.leave();
    }

    /// Lets some time pass with these commands (see [`commands`]) and tells
    /// what there is to see: JSON, empty when nobody is playing.
    pub fn advance(&mut self, seconds: f32, commands: &[f32]) -> Result<String, JsError> {
        let commands = Commands::read(commands).map_err(words)?;
        let shown = self.play.advance(seconds, &commands);
        shown.map_or_else(
            || Ok(String::new()),
            |shown| serde_json::to_string(&shown).map_err(words),
        )
    }

    /// Which part of the way between two points of the world is free of
    /// walls: for the eyes behind a car.
    #[wasm_bindgen(js_name = freePart)]
    pub fn free_part(&self, from: &[f32], to: &[f32]) -> f32 {
        let point = |numbers: &[f32]| numbers.first_chunk::<3>().copied();
        match (point(from), point(to)) {
            (Some(from), Some(to)) => self.play.free_part(from.into(), to.into()),
            _ => 1.0,
        }
    }
}
