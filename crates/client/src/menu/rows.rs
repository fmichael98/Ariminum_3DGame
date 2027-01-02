//! What each page has in it, and what its lines hold: no drawing and no
//! hands, so that it can be tried without a window.

use bevy::prelude::*;
use game_app::atlas::Atlas;
use game_app::domain::car::tuning::{Preset, Tuning};
use game_app::settings::{
    Dial, FORMATS, Foes, Hour, Motor, Pixels, Play, Quality, Resolution, Settings, Somewhere,
    next_of,
};

use super::{Page, Tab};
use crate::text;

/// What a page is laid for: what was chosen, and where one is.
#[derive(Debug, Clone, Copy)]
pub(super) struct Seat<'a> {
    pub settings: &'a Settings,
    pub atlas: &'a Atlas,
    /// The places with room for a match.
    pub arenas: &'a [String],
    /// The pixels of the screen; zeros when nobody knows.
    pub screen: (u32, u32),
    /// What is being played, if one plays.
    pub playing: Option<Play>,
    /// What is asked of a place of one's own, and the one that is about to be
    /// thrown away.
    pub column: usize,
    pub sure: Option<usize>,
}

/// A line of a page.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Row {
    Go,
    Play,
    Foes,
    Format,
    Place,
    OnTheMap,
    Hour,
    Places,
    Settings,
    Credits,
    Quit,
    Resume,
    Map,
    KeepHere,
    Tune,
    Leave,
    Tabs,
    Volume,
    Engine,
    Guns,
    Around,
    Motor,
    Resolution,
    Fullscreen,
    Quality,
    Pixels,
    Vsync,
    View,
    Mouse,
    Handling,
    /// A place of one's own, by its number.
    Berth(usize),
    Back,
}

/// What a line looks like, and what hands can do with it.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Shape {
    /// Does something.
    Act,
    /// A few things side by side; one of them is chosen.
    Pick(Vec<&'static str>, usize),
    /// Many things, one seen at a time.
    Turn(String),
    /// A bar, full so far, and what that is.
    Slide(f32, String),
}

const YES_NO: [bool; 2] = [true, false];

fn pick<T: Copy + PartialEq>(all: &[T], now: T, name: impl Fn(T) -> &'static str) -> Shape {
    let names = all.iter().copied().map(name).collect();
    let now = all.iter().position(|one| *one == now).unwrap_or(0);
    Shape::Pick(names, now)
}

fn slide(dial: &Dial, words: String) -> Shape {
    Shape::Slide(dial.part(), words)
}

fn percent_of(dial: &Dial) -> Shape {
    slide(dial, format!("{:.0}%", dial.get() * 100.0))
}

impl Seat<'_> {
    /// Every place one can choose with a line: those with room for a match,
    /// the whole city, one's own.
    fn places(&self) -> Vec<Somewhere> {
        let arenas = self.arenas.iter().cloned().map(Somewhere::Place);
        let mine = self.atlas.berths().iter();
        let mine = mine.map(|berth| Somewhere::Mine(berth.name().to_owned()));
        arenas.chain([Somewhere::Everywhere]).chain(mine).collect()
    }
}

impl Row {
    pub(super) fn name(self, seat: &Seat<'_>) -> String {
        let name = match self {
            Self::Go => text::menu::GO,
            Self::Play => text::menu::PLAY,
            Self::Foes => text::menu::FOES,
            Self::Format => text::menu::FORMAT,
            Self::Place => text::menu::PLACE,
            Self::OnTheMap => text::menu::ON_THE_MAP,
            Self::Hour => text::menu::HOUR,
            Self::Places => text::menu::PLACES,
            Self::Settings => text::menu::SETTINGS,
            Self::Credits => text::menu::CREDITS,
            Self::Quit => text::menu::QUIT,
            Self::Resume => text::menu::RESUME,
            Self::Map => text::menu::MAP,
            Self::KeepHere => text::menu::KEEP_HERE,
            Self::Tune => text::menu::TUNE,
            Self::Leave => text::menu::LEAVE,
            Self::Tabs => "",
            Self::Volume => text::menu::VOLUME,
            Self::Engine => text::menu::ENGINE,
            Self::Guns => text::menu::GUNS,
            Self::Around => text::menu::AROUND,
            Self::Motor => text::menu::MOTOR,
            Self::Resolution => text::menu::RESOLUTION,
            Self::Fullscreen => text::menu::FULLSCREEN,
            Self::Quality => text::menu::QUALITY,
            Self::Pixels => text::menu::PIXELS,
            Self::Vsync => text::menu::VSYNC,
            Self::View => text::menu::VIEW,
            Self::Mouse => text::menu::MOUSE,
            Self::Handling => text::menu::TYRES,
            Self::Berth(at) => {
                let berth = seat.atlas.berths().get(at);
                return berth.map_or_else(String::new, |berth| berth.name().to_owned());
            }
            Self::Back => text::menu::BACK,
        };
        name.to_owned()
    }

    /// The one that matters most in a page: larger.
    pub(super) fn is_first(self) -> bool {
        matches!(self, Self::Go | Self::Resume)
    }

    pub(super) fn shape(self, seat: &Seat<'_>, page: Page) -> Shape {
        let chosen = seat.settings;
        match self {
            Self::Play => pick(&Play::ALL, chosen.play, text::play),
            Self::Foes => pick(&Foes::ALL, chosen.foes, text::foes),
            Self::Format => pick(&FORMATS, chosen.format, text::format),
            Self::Place => Shape::Turn(text::place(&chosen.place)),
            Self::Hour => pick(&Hour::ALL, chosen.hour, text::hour),
            Self::Tabs => {
                let now = Tab::ALL.iter().position(|tab| page == Page::Settings(*tab));
                Shape::Pick(text::menu::TABS.to_vec(), now.unwrap_or(0))
            }
            Self::Volume => percent_of(&chosen.volume),
            Self::Engine => percent_of(&chosen.engine),
            Self::Guns => percent_of(&chosen.guns),
            Self::Around => percent_of(&chosen.around),
            Self::Motor => Shape::Turn(text::motor(chosen.motor).to_owned()),
            Self::Resolution => Shape::Turn(text::resolution(chosen.resolution, seat.screen)),
            Self::Fullscreen => pick(&YES_NO, chosen.fullscreen, text::yes),
            Self::Quality => pick(&Quality::ALL, chosen.quality, text::quality),
            Self::Pixels => Shape::Turn(text::pixels(chosen.pixels)),
            Self::Vsync => pick(&YES_NO, chosen.vsync, text::yes),
            Self::View => slide(&chosen.view, format!("{:.0}°", chosen.view.get())),
            Self::Mouse => {
                let words = format!("{:.1}", chosen.mouse.get()).replace('.', ",");
                slide(&chosen.mouse, words)
            }
            Self::Handling => Shape::Turn(text::tuner::preset(chosen.tuning.preset()).to_owned()),
            Self::Berth(at) => {
                let mut names = text::menu::BERTH.to_vec();
                if seat.sure == Some(at) {
                    names[2] = text::menu::SURE;
                }
                Shape::Pick(names, seat.column)
            }
            _ => Shape::Act,
        }
    }

    /// Chooses one of the things that are side by side.
    pub(super) fn choose(self, settings: &mut Settings, at: usize) {
        fn put<T: Copy>(all: &[T], at: usize, into: &mut T) {
            if let Some(one) = all.get(at) {
                *into = *one;
            }
        }
        match self {
            Self::Play => put(&Play::ALL, at, &mut settings.play),
            Self::Foes => put(&Foes::ALL, at, &mut settings.foes),
            Self::Format => put(&FORMATS, at, &mut settings.format),
            Self::Hour => put(&Hour::ALL, at, &mut settings.hour),
            Self::Fullscreen => put(&YES_NO, at, &mut settings.fullscreen),
            Self::Vsync => put(&YES_NO, at, &mut settings.vsync),
            Self::Quality => put(&Quality::ALL, at, &mut settings.quality),
            _ => {}
        }
    }

    fn dial(self, settings: &mut Settings) -> Option<&mut Dial> {
        Some(match self {
            Self::Volume => &mut settings.volume,
            Self::Engine => &mut settings.engine,
            Self::Guns => &mut settings.guns,
            Self::Around => &mut settings.around,
            Self::View => &mut settings.view,
            Self::Mouse => &mut settings.mouse,
            _ => return None,
        })
    }

    /// Fills its bar so far, from 0 to 1.
    pub(super) fn fill(self, settings: &mut Settings, part: f32) {
        if let Some(dial) = self.dial(settings) {
            dial.set_part(part);
        }
    }

    /// What was chosen once this line is turned by some steps.
    pub(super) fn turned(self, seat: &Seat<'_>, page: Page, steps: i32) -> Settings {
        let mut settings = seat.settings.clone();
        if let Shape::Pick(names, now) = self.shape(seat, page) {
            let next = (now as i32 + steps).rem_euclid(names.len().max(1) as i32);
            self.choose(&mut settings, next as usize);
            return settings;
        }
        if let Some(dial) = self.dial(&mut settings) {
            dial.turn(steps);
            return settings;
        }
        match self {
            Self::Motor => settings.motor = next_of(&Motor::ALL, settings.motor, steps),
            Self::Pixels => settings.pixels = next_of(&Pixels::ALL, settings.pixels, steps),
            Self::Handling => {
                let now = settings.tuning.preset();
                // One's own first goes back to the usual one.
                settings.tuning = Tuning::of(
                    now.map_or_else(Preset::default, |now| next_of(&Preset::ALL, now, steps)),
                );
            }
            Self::Resolution => {
                let all = Resolution::choices(seat.screen);
                settings.resolution = next_of(&all, settings.resolution, steps);
            }
            Self::Place => {
                let all = seat.places();
                let now = all.iter().position(|one| *one == settings.place);
                let next = match now {
                    Some(now) => (now as i32 + steps).rem_euclid(all.len() as i32) as usize,
                    None if steps < 0 => all.len() - 1,
                    None => 0,
                };
                if let Some(place) = all.get(next) {
                    settings.place = place.clone();
                }
            }
            _ => {}
        }
        settings
    }
}

impl Page {
    /// Its lines, from the first.
    pub(super) fn rows(self, seat: &Seat<'_>) -> Vec<Row> {
        let chosen = seat.settings;
        let driving = seat.playing == Some(Play::Drive);
        let some = |is_there: bool, row: Row| is_there.then_some(row);
        match self {
            Self::None | Self::Map | Self::Name => Vec::new(),
            Self::Main => {
                let shoots = chosen.play == Play::Shooter;
                let fights = shoots && chosen.foes != Foes::Targets;
                let rows = [
                    Some(Row::Go),
                    Some(Row::Play),
                    some(shoots, Row::Foes),
                    some(fights, Row::Format),
                    Some(Row::Place),
                    Some(Row::OnTheMap),
                    Some(Row::Places),
                    Some(Row::Hour),
                    Some(Row::Settings),
                    Some(Row::Credits),
                    Some(Row::Quit),
                ];
                rows.into_iter().flatten().collect()
            }
            Self::Pause => {
                let rows = [
                    Some(Row::Resume),
                    Some(Row::Map),
                    Some(Row::KeepHere),
                    Some(Row::Places),
                    some(driving, Row::Tune),
                    Some(Row::Hour),
                    Some(Row::Settings),
                    Some(Row::Leave),
                    Some(Row::Quit),
                ];
                rows.into_iter().flatten().collect()
            }
            Self::Settings(Tab::Sound) => vec![
                Row::Tabs,
                Row::Volume,
                Row::Engine,
                Row::Guns,
                Row::Around,
                Row::Motor,
                Row::Back,
            ],
            Self::Settings(Tab::Picture) => vec![
                Row::Tabs,
                Row::Resolution,
                Row::Fullscreen,
                Row::Quality,
                Row::Pixels,
                Row::Vsync,
                Row::View,
                Row::Back,
            ],
            Self::Settings(Tab::Hands) => vec![Row::Tabs, Row::Mouse, Row::Handling, Row::Back],
            Self::Places => (0..seat.atlas.berths().len())
                .map(Row::Berth)
                .chain(seat.playing.map(|_| Row::KeepHere))
                .chain([Row::Back])
                .collect(),
            Self::Credits => vec![Row::Back],
        }
    }
}

/// The most places of one's own that are seen together.
pub(super) const SEEN: usize = 9;

/// Those of the lines that are seen when one of them is chosen: of the many
/// places of one's own only some, with the chosen one among them.
pub(super) fn seen(rows: &[Row], line: usize) -> Vec<Row> {
    let many = rows
        .iter()
        .filter(|row| matches!(row, Row::Berth(_)))
        .count();
    let chosen = line.min(many.saturating_sub(1));
    let first = (chosen + 1 + SEEN / 2).min(many).saturating_sub(SEEN);
    let here = |row: &Row| match row {
        Row::Berth(at) => (first..first + SEEN).contains(at),
        _ => true,
    };
    rows.iter().copied().filter(here).collect()
}

#[cfg(test)]
mod tests {
    use game_app::atlas::{Berth, Stand};
    use game_app::domain::mind::Level;

    use super::*;

    fn atlas(many: usize) -> Atlas {
        let mut atlas = Atlas::default();
        for at in 0..many {
            let stand = Stand {
                at: Vec2::splat(at as f32),
                height: 0.0,
                yaw: 0.0,
            };
            atlas.add(&Berth::new("Casa", stand).expect("a place"));
        }
        atlas
    }

    fn seat<'a>(settings: &'a Settings, atlas: &'a Atlas, arenas: &'a [String]) -> Seat<'a> {
        Seat {
            settings,
            atlas,
            arenas,
            screen: (2560, 1440),
            playing: None,
            column: 0,
            sure: None,
        }
    }

    const PAGES: [Page; 8] = [
        Page::Main,
        Page::Pause,
        Page::Settings(Tab::Sound),
        Page::Settings(Tab::Picture),
        Page::Settings(Tab::Hands),
        Page::Places,
        Page::Credits,
        Page::Map,
    ];

    #[test]
    fn every_choice_turns_and_turns_back() {
        let arenas = ["Piazza A".to_owned(), "Piazza B".to_owned()];
        let atlas = atlas(2);
        let settings = Settings {
            place: Somewhere::Place(arenas[0].clone()),
            ..Settings::default()
        };
        for page in PAGES {
            let seat = seat(&settings, &atlas, &arenas);
            for row in page.rows(&seat) {
                assert_eq!(row.name(&seat).is_empty(), row == Row::Tabs, "{row:?}");
                let before = row.shape(&seat, page);
                // Those two do not change what is kept.
                if before == Shape::Act || matches!(row, Row::Tabs | Row::Berth(_)) {
                    continue;
                }
                let there = row.turned(&seat, page, if row == Row::Volume { -1 } else { 1 });
                let turned = Seat {
                    settings: &there,
                    ..seat
                };
                // What is at its end already stays there.
                let at_the_end = matches!(before, Shape::Slide(part, _) if part >= 1.0);
                assert_eq!(row.shape(&turned, page) == before, at_the_end, "{row:?}");
                let back = row.turned(&turned, page, if row == Row::Volume { 1 } else { -1 });
                if !at_the_end {
                    assert_eq!(back.write(), settings.write(), "{row:?}");
                }
            }
        }
    }

    #[test]
    fn what_is_of_the_opponents_is_only_in_the_shooter() {
        let atlas = Atlas::default();
        let rows = |play, foes| {
            let settings = Settings {
                play,
                foes,
                ..Settings::default()
            };
            Page::Main.rows(&seat(&settings, &atlas, &[]))
        };
        let easy = Foes::Fighters(Level::Easy);
        let match_ = rows(Play::Shooter, easy);
        assert!(match_.contains(&Row::Foes) && match_.contains(&Row::Format));
        let range = rows(Play::Shooter, Foes::Targets);
        assert!(range.contains(&Row::Foes) && !range.contains(&Row::Format));
        for play in [Play::Drive, Play::Explore] {
            let rows = rows(play, easy);
            assert!(!rows.contains(&Row::Foes) && !rows.contains(&Row::Format));
        }
    }

    #[test]
    fn settings_are_open_while_one_plays_and_credits_are_not() {
        let (settings, atlas) = (Settings::default(), Atlas::default());
        for play in Play::ALL {
            let seat = Seat {
                playing: Some(play),
                ..seat(&settings, &atlas, &[])
            };
            let rows = Page::Pause.rows(&seat);
            assert!(rows.contains(&Row::Settings) && rows.contains(&Row::Map));
            assert!(!rows.contains(&Row::Credits));
            assert_eq!(rows.contains(&Row::Tune), play == Play::Drive);
        }
        let rows = Page::Main.rows(&seat(&settings, &atlas, &[]));
        assert!(rows.contains(&Row::Credits));
    }

    #[test]
    fn every_sound_has_a_bar() {
        let (settings, atlas) = (Settings::default(), Atlas::default());
        let seat = seat(&settings, &atlas, &[]);
        let page = Page::Settings(Tab::Sound);
        for row in [Row::Volume, Row::Engine, Row::Guns, Row::Around] {
            assert!(page.rows(&seat).contains(&row));
            let mut changed = settings.clone();
            row.fill(&mut changed, 0.5);
            let half = Seat {
                settings: &changed,
                ..seat
            };
            assert_eq!(row.shape(&half, page), Shape::Slide(0.5, "50%".to_owned()));
        }
    }

    #[test]
    fn a_resolution_is_one_of_the_screen() {
        let (mut settings, atlas) = (Settings::default(), Atlas::default());
        let page = Page::Settings(Tab::Picture);
        let mut words = Vec::new();
        for _ in 0..4 {
            let seat = seat(&settings, &atlas, &[]);
            let Shape::Turn(now) = Row::Resolution.shape(&seat, page) else {
                panic!("many, one at a time")
            };
            words.push(now);
            settings = Row::Resolution.turned(&seat, page, 1);
        }
        let all = [
            "2560 × 1440 (schermo)",
            "1280 × 720",
            "1600 × 900",
            "1920 × 1080",
        ];
        assert_eq!(words, all);
        assert_eq!(settings.resolution, Resolution::Screen);
    }

    #[test]
    fn ones_own_places_are_among_those_to_begin_from() {
        let arenas = ["Piazza A".to_owned()];
        let atlas = atlas(2);
        let mut settings = Settings {
            place: Somewhere::Place("Ponte".to_owned()),
            ..Settings::default()
        };
        // A place chosen on the map is not in the list: one begins from an
        // end of it.
        let back = Row::Place.turned(&seat(&settings, &atlas, &arenas), Page::Main, -1);
        assert_eq!(back.place, Somewhere::Mine("Casa 2".to_owned()));
        let mut words = Vec::new();
        for _ in 0..4 {
            settings = Row::Place.turned(&seat(&settings, &atlas, &arenas), Page::Main, 1);
            words.push(text::place(&settings.place));
        }
        assert_eq!(
            words,
            ["Piazza A", "Tutta la città", "Casa (mio)", "Casa 2 (mio)"]
        );
    }

    #[test]
    fn of_many_places_one_sees_some_and_always_the_chosen_one() {
        let (settings, atlas) = (Settings::default(), atlas(30));
        let rows = Page::Places.rows(&seat(&settings, &atlas, &[]));
        assert_eq!(rows.len(), 31);
        for line in 0..rows.len() {
            let seen = seen(&rows, line);
            assert!(
                seen.contains(&rows[line]) && seen.contains(&Row::Back),
                "{line}"
            );
            assert_eq!(seen.len(), SEEN + 1);
        }
        assert_eq!(seen(&rows, 0)[0], Row::Berth(0));
        let few = [Row::Berth(0), Row::Back];
        assert_eq!(seen(&few, 1), few);
    }
}
