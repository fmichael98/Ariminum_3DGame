//! What a frame costs, pass by pass: shown with F3, and written in the log
//! after pictures.

use std::time::Instant;

use bevy::diagnostic::{Diagnostic, DiagnosticsStore};
use bevy::prelude::*;

/// Where the times of the card are filed, and how they end.
const ROOT: &str = "render/";
const ON_THE_CARD: &str = "/elapsed_gpu";
const ON_THE_PROCESSOR: &str = "/elapsed_cpu";

/// How long the card takes for each pass, in milliseconds, the longest first.
pub fn passes(diagnostics: &DiagnosticsStore) -> Vec<(String, f64)> {
    filed(diagnostics, ON_THE_CARD)
}

/// How long it takes to ask the card for each pass.
pub fn askings(diagnostics: &DiagnosticsStore) -> Vec<(String, f64)> {
    filed(diagnostics, ON_THE_PROCESSOR)
}

/// How long the card works on a frame, if it says so, in milliseconds.
pub fn on_the_card(diagnostics: &DiagnosticsStore) -> Option<f32> {
    let passes = passes(diagnostics);
    // A pass inside another is already counted with it.
    let whole = passes.iter().filter(|(name, _)| !name.contains('/'));
    let sum: f64 = whole.map(|(_, time)| time).sum();
    (sum > 0.0).then_some(sum as f32)
}

/// How long the game itself works on a frame, and the slowest frame of late.
#[derive(Resource, Debug, Default)]
pub struct Work {
    began: Option<Instant>,
    /// Milliseconds of the main thread for a frame, softly.
    pub thinking: f32,
    /// The slowest frame of the last seconds, in milliseconds.
    pub slowest: f32,
    slowest_for: f32,
}

/// How long the slowest frame is remembered, in seconds.
const REMEMBERED: f32 = 3.0;

/// At the beginning of a frame.
pub fn begin(mut work: ResMut<Work>) {
    work.began = Some(Instant::now());
}

/// At its end.
pub fn end(time: Res<Time<Real>>, mut work: ResMut<Work>) {
    let Some(began) = work.began.take() else {
        return;
    };
    let took = began.elapsed().as_secs_f32() * 1000.0;
    work.thinking += (took - work.thinking) * 0.05;
    let frame = time.delta_secs();
    work.slowest_for += frame;
    if frame * 1000.0 >= work.slowest || work.slowest_for > REMEMBERED {
        work.slowest = frame * 1000.0;
        work.slowest_for = 0.0;
    }
}

fn filed(diagnostics: &DiagnosticsStore, end: &str) -> Vec<(String, f64)> {
    let mut passes: Vec<(String, f64)> = diagnostics
        .iter()
        .filter_map(|one| {
            let name = one.path().as_str().strip_prefix(ROOT)?.strip_suffix(end)?;
            Some((name.to_owned(), Diagnostic::average(one)?))
        })
        .collect();
    passes.sort_by(|(_, one), (_, other)| other.total_cmp(one));
    passes
}
