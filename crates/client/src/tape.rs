//! «Here there is a problem»: a key keeps the last twenty seconds of a drive,
//! and three more, in a file that can be sent and driven again, the very
//! same. Nothing of who plays is in it.

use std::collections::VecDeque;
use std::time::Duration;

use bevy::prelude::*;
use game_app::chase::Shot;
use game_app::reel::{Facts, Glance};

use crate::car::is_driving;
use crate::config::ClientConfig;
use crate::flow::{MapOrigin, Screen, Session, Step};
use crate::look::{Fonts, palette, written};
use crate::tuner::Shelves;
use crate::{pad, text};

/// The shelf of the files.
const SHELF: &str = "registrazioni";
/// How much is still kept after one asks, in seconds of who plays.
const AFTER: f32 = 3.0;
/// How long what the eyes saw is remembered.
const KEPT: f32 = 26.0;
/// How long it is said where the file is.
const SAID_FOR: f32 = 12.0;

/// What the eyes have seen lately, a frame after the other.
#[derive(Resource, Debug, Default)]
pub struct Film {
    frames: VecDeque<Glance>,
    lasts: f32,
}

impl Film {
    /// A frame, drawn at a step of the game, so long after the one before.
    pub fn saw(&mut self, step: u64, lasted: Duration, shot: &Shot) {
        let lasted = lasted.as_secs_f32() * 1000.0;
        self.lasts += lasted;
        self.frames.push_back(Glance {
            step,
            lasted,
            eyes: shot.eyes.to_array(),
            ahead: shot.ahead.to_array(),
            wide: shot.wide,
        });
        while self.lasts > KEPT * 1000.0
            && let Some(old) = self.frames.pop_front()
        {
            self.lasts -= old.lasted;
        }
    }
}

/// How long until the file is written, once one has asked.
#[derive(Resource, Debug, Default)]
pub struct Keep(Option<f32>);

impl Keep {
    /// Keeps the last moments, and a few seconds more.
    pub fn ask(&mut self) {
        self.0.get_or_insert(AFTER);
    }
}

/// A line that says something for a while: how long it still does.
#[derive(Component, Debug)]
struct Says(f32);

/// See the [module docs](self).
#[derive(Debug)]
pub struct TapePlugin;

impl Plugin for TapePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Film>()
            .init_resource::<Keep>()
            .add_systems(OnEnter(Screen::Playing), begin)
            .add_systems(
                Update,
                (ask, keep)
                    .chain()
                    .in_set(Step::Effects)
                    .run_if(in_state(Screen::Playing))
                    .run_if(is_driving),
            )
            .add_systems(Update, hush);
    }
}

fn begin(mut film: ResMut<Film>, mut asked: ResMut<Keep>) {
    *film = Film::default();
    *asked = Keep::default();
}

fn say(commands: &mut Commands, lines: &Query<Entity, With<Says>>, fonts: &Fonts, words: &str) {
    for old in lines {
        commands.entity(old).despawn();
    }
    commands
        .spawn((
            Says(SAID_FOR),
            Node {
                position_type: PositionType::Absolute,
                top: px(24),
                width: percent(100),
                justify_content: JustifyContent::Center,
                ..default()
            },
            GlobalZIndex(8),
        ))
        .with_children(|row| {
            row.spawn((
                Node {
                    padding: UiRect::axes(px(18), px(8)),
                    border_radius: BorderRadius::all(px(8)),
                    ..default()
                },
                BackgroundColor(palette::DARK),
            ))
            .with_child(written(&fonts.bold, 21.0, palette::AMBER, words));
        });
}

/// F8; on the pad LB held, and View.
fn ask(
    keys: Res<ButtonInput<KeyCode>>,
    pads: Query<&Gamepad>,
    fonts: Res<Fonts>,
    lines: Query<Entity, With<Says>>,
    mut asked: ResMut<Keep>,
    mut commands: Commands,
) {
    let by_pad =
        pad::held(&pads, GamepadButton::LeftTrigger) && pad::pressed(&pads, GamepadButton::Select);
    if (keys.just_pressed(KeyCode::F8) || by_pad) && asked.0.is_none() {
        asked.ask();
        say(&mut commands, &lines, &fonts, text::tape::MARKED);
    }
}

fn keep(
    time: Res<Time<Real>>,
    session: Res<Session>,
    film: Res<Film>,
    (config, origin, shelves): (Res<ClientConfig>, Option<Res<MapOrigin>>, Res<Shelves>),
    fonts: Res<Fonts>,
    lines: Query<Entity, With<Says>>,
    mut asked: ResMut<Keep>,
    mut commands: Commands,
) {
    let Some(left) = &mut asked.0 else { return };
    *left -= time.delta_secs();
    if *left > 0.0 {
        return;
    }
    asked.0 = None;
    let Some(tape) = session.0.tape() else { return };
    let facts = Facts {
        game: config.version.commit.clone(),
        map: origin.map_or_else(String::new, |origin| origin.0.version.commit.clone()),
    };
    let frames: Vec<Glance> = film.frames.iter().copied().collect();
    let text = tape.write(&facts, session.0.now(), &frames);
    // The next number: no date, and nothing else of who plays.
    let names = shelves.0.names(SHELF);
    let last = names.iter().filter_map(|name| {
        let number = name.strip_prefix("problema-")?;
        number.parse::<u32>().ok()
    });
    let name = format!("problema-{:03}", last.max().unwrap_or(0) + 1);
    let words = match shelves.0.keep(SHELF, &name, &text) {
        Ok(path) => text::tape::kept(&path),
        Err(problem) => text::tape::not_kept(&problem.to_string()),
    };
    say(&mut commands, &lines, &fonts, &words);
}

fn hush(time: Res<Time<Real>>, mut lines: Query<(Entity, &mut Says)>, mut commands: Commands) {
    for (line, mut says) in &mut lines {
        says.0 -= time.delta_secs();
        if says.0 <= 0.0 {
            commands.entity(line).despawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_last_moments_are_remembered() {
        let shot = Shot {
            eyes: Vec3::ZERO,
            ahead: Vec3::NEG_Z,
            up: Vec3::Y,
            wide: 1.0,
        };
        let mut film = Film::default();
        for step in 0..4000 {
            film.saw(step, Duration::from_millis(20), &shot);
        }
        let long = film.frames.len() as f32 * 0.02;
        assert!((KEPT - 0.1..KEPT + 0.1).contains(&long), "{long}");
        assert_eq!(film.frames.back().map(|last| last.step), Some(3999));
    }
}
