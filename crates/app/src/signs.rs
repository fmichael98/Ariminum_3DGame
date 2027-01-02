//! The names written on the large map: which ones there is room for, where,
//! and along which way. As on a printed map, the squares come first, a long
//! street before a short one, and no name on another.

use std::collections::BTreeMap;

use game_domain::world::{PlaceKind, World};
use glam::Vec2;

use crate::view::View;

/// How tall the letters are, in parts of a screen 1080 high.
pub const STREET_LETTERS: f32 = 19.0;
/// The same, of the places.
pub const PLACE_LETTERS: f32 = 22.0;
/// A letter is about so wide for its height.
const LETTER: f32 = 0.47;
/// From the middle of the screen to the upper edge, in the same parts.
const HALF: f32 = 540.0;
/// How far from its place a name is written: under its dot.
const UNDER: f32 = 20.0;
/// Every so many metres a street could have its name.
const EVERY: f32 = 35.0;
/// The same name is not written again nearer than this.
const AGAIN: f32 = 520.0;
/// A name does not need all of its street: this much of it is enough.
const ENOUGH: f32 = 0.8;
/// Nothing is easier to read with more names than this.
const MOST: usize = 110;

/// What a name is of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Of {
    /// A street.
    Street,
    /// A place.
    Place(PlaceKind),
}

/// A name that is written on the map.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sign<'a> {
    /// What is written.
    pub name: &'a str,
    /// What it is of.
    pub of: Of,
    /// Where on the plan: the middle of the name, or the dot it is under.
    pub at: Vec2,
    /// How it is turned on the screen, clockwise, in radians: never upside
    /// down.
    pub turn: f32,
}

#[derive(Debug)]
struct Street {
    name: String,
    /// Metres, all its parts together.
    long: f32,
    /// Where its name could be, and the way it goes there; the middle of its
    /// longest part is the first.
    spots: Vec<(Vec2, Vec2)>,
}

/// Every name there is: see the [module docs](self).
#[derive(Debug, Default)]
pub struct Signs {
    places: Vec<(String, PlaceKind, Vec2)>,
    /// From the longest.
    streets: Vec<Street>,
}

fn rank(kind: PlaceKind) -> u8 {
    match kind {
        PlaceKind::Square => 0,
        PlaceKind::Monument => 1,
        PlaceKind::Church => 2,
        PlaceKind::Other => 3,
    }
}

impl Signs {
    /// The names of a city.
    pub fn of(world: &World) -> Self {
        let mut places: Vec<_> = world
            .places()
            .iter()
            .map(|place| (place.name.clone(), place.kind, place.at))
            .collect();
        places.sort_by_key(|(_, kind, _)| rank(*kind));
        let mut named: BTreeMap<&str, Vec<&[Vec2]>> = BTreeMap::new();
        for street in world.streets().all() {
            if let Some(name) = street.name() {
                named.entry(name).or_default().push(street.line());
            }
        }
        let mut streets: Vec<Street> = named
            .into_iter()
            .map(|(name, lines)| Street::along(name, &lines))
            .collect();
        streets.sort_by(|one, other| other.long.total_cmp(&one.long));
        Self { places, streets }
    }

    /// The place nearest to a point of the screen, if it is within so much.
    pub fn place_near(&self, view: &View, pointer: Vec2, within: f32) -> Option<(&str, Vec2)> {
        let far = |at: Vec2| view.on_screen(at).distance(pointer);
        self.places
            .iter()
            .map(|(name, _, at)| (name.as_str(), *at))
            .filter(|(_, at)| far(*at) < within)
            .min_by(|(_, one), (_, other)| far(*one).total_cmp(&far(*other)))
    }

    /// Those there is room for in a view. What is in `taken`, points of the
    /// plan, is left free.
    pub fn seen(&self, view: &View, taken: &[Vec2]) -> Vec<Sign<'_>> {
        let mut room = Room::default();
        for at in taken {
            room.take(Strip::dot(view.on_screen(*at) * HALF));
        }
        let mut signs = Vec::new();
        for (name, kind, at) in &self.places {
            if signs.len() < MOST && view.shows(*at, 0.1) {
                let dot = view.on_screen(*at) * HALF;
                let strip = Strip::of(name, PLACE_LETTERS, dot - Vec2::Y * UNDER, Vec2::X);
                if room.has(&strip) {
                    room.take(strip);
                    signs.push(Sign {
                        name,
                        of: Of::Place(*kind),
                        at: *at,
                        turn: 0.0,
                    });
                }
            }
        }
        let scale = HALF / view.reach();
        for street in &self.streets {
            let wide = width(&street.name, STREET_LETTERS);
            // From here on they are all shorter; some have a shorter name.
            if signs.len() >= MOST || street.long * scale < wide * ENOUGH {
                continue;
            }
            let mut written: Vec<Vec2> = Vec::new();
            for (at, along) in &street.spots {
                if !view.shows(*at, -0.05) {
                    continue;
                }
                let middle = view.on_screen(*at) * HALF;
                let again = |other: &Vec2| other.distance(middle) < AGAIN;
                let strip = Strip::of(&street.name, STREET_LETTERS, middle, *along);
                if written.iter().any(again) || !room.has(&strip) {
                    continue;
                }
                room.take(strip);
                written.push(middle);
                signs.push(Sign {
                    name: &street.name,
                    of: Of::Street,
                    at: *at,
                    turn: upright(*along),
                });
            }
        }
        signs.truncate(MOST);
        signs
    }
}

impl Street {
    fn along(name: &str, lines: &[&[Vec2]]) -> Self {
        let length = |line: &[Vec2]| -> f32 {
            let parts = line.windows(2);
            parts.map(|two| two[0].distance(two[1])).sum()
        };
        let mut lines: Vec<(f32, &[Vec2])> =
            lines.iter().map(|line| (length(line), *line)).collect();
        lines.sort_by(|(one, _), (other, _)| other.total_cmp(one));
        let mut spots = Vec::new();
        for (long, line) in &lines {
            // The middle, then away from it on both sides.
            let many = (long / 2.0 / EVERY) as i32;
            let steps = (0..=many).flat_map(|step| [step, -step]).skip(1);
            spots.extend(steps.filter_map(|step| spot(line, long / 2.0 + step as f32 * EVERY)));
        }
        Self {
            name: name.to_owned(),
            long: lines.iter().map(|(long, _)| long).sum(),
            spots,
        }
    }
}

/// The point so far along a line, and the way the line goes around it.
fn spot(line: &[Vec2], far: f32) -> Option<(Vec2, Vec2)> {
    let at = |far: f32| {
        let mut left = far.max(0.0);
        for two in line.windows(2) {
            let long = two[0].distance(two[1]);
            if left <= long && long > 0.0 {
                return Some(two[0].lerp(two[1], left / long));
            }
            left -= long;
        }
        line.last().copied()
    };
    // A name is long: a little bend does not turn it.
    let (before, after) = (at(far - EVERY / 2.0)?, at(far + EVERY / 2.0)?);
    let along = (after - before).try_normalize()?;
    Some((at(far)?, along))
}

/// The angle on the screen of a way on the plan, that leaves the letters
/// upright.
fn upright(along: Vec2) -> f32 {
    let along = if along.x < 0.0 { -along } else { along };
    (-along.y).atan2(along.x)
}

fn width(name: &str, letters: f32) -> f32 {
    name.chars().count() as f32 * letters * LETTER
}

/// The room a name takes: a strip, as so many points in a row.
#[derive(Debug, Clone, Copy)]
struct Strip {
    middle: Vec2,
    along: Vec2,
    /// From the middle to an end.
    half: f32,
    /// How far from its middle line nothing else may be.
    thick: f32,
}

impl Strip {
    fn of(name: &str, letters: f32, middle: Vec2, along: Vec2) -> Self {
        Self {
            middle,
            along,
            half: width(name, letters) / 2.0,
            thick: letters * 0.62,
        }
    }

    fn dot(middle: Vec2) -> Self {
        Self {
            middle,
            along: Vec2::X,
            half: 0.0,
            thick: 16.0,
        }
    }

    /// Points along it, no farther from each other than it is thick.
    fn points(&self) -> impl Iterator<Item = Vec2> + use<> {
        let many = (self.half / self.thick).ceil().max(1.0);
        let (middle, step) = (self.middle, self.along * self.half / many);
        (-(many as i32)..=many as i32).map(move |at| middle + step * at as f32)
    }

    fn touches(&self, other: &Self) -> bool {
        let gap = self.thick + other.thick;
        let far = self.middle.distance(other.middle);
        if far > self.half + other.half + gap {
            return false;
        }
        self.points()
            .any(|one| other.points().any(|two| one.distance(two) < gap))
    }
}

/// What is already taken.
#[derive(Debug, Default)]
struct Room(Vec<Strip>);

impl Room {
    fn has(&self, strip: &Strip) -> bool {
        !self.0.iter().any(|other| other.touches(strip))
    }

    fn take(&mut self, strip: Strip) {
        self.0.push(strip);
    }
}

#[cfg(test)]
mod tests {
    use game_domain::fixtures;
    use game_domain::streets::{self, Streets};

    use super::*;

    fn town(lines: &[(&str, &[Vec2])]) -> Signs {
        let streets = lines.iter().filter_map(|(name, line)| {
            let name = (!name.is_empty()).then(|| (*name).to_owned());
            streets::Street::new(name, line.to_vec(), true)
        });
        Signs::of(&fixtures::world().with_streets(Streets::new(streets.collect())))
    }

    fn view(reach: f32) -> View {
        let city = (Vec2::splat(-4000.0), Vec2::splat(4000.0));
        let mut view = View::around(Vec2::ZERO, city, 1.6);
        view.zoom((view.reach() / reach).ln() / 1.25_f32.ln(), Vec2::ZERO);
        view
    }

    fn names<'a>(signs: &'a [Sign<'_>]) -> Vec<&'a str> {
        signs.iter().map(|sign| sign.name).collect()
    }

    #[test]
    fn a_name_goes_along_its_street_and_is_never_upside_down() {
        let ways = [
            (Vec2::new(-300.0, 200.0), Vec2::new(300.0, 200.0), 0.0),
            (Vec2::new(300.0, 200.0), Vec2::new(-300.0, 200.0), 0.0),
            (Vec2::new(-200.0, -80.0), Vec2::new(200.0, 320.0), -0.785),
            (Vec2::new(200.0, 320.0), Vec2::new(-200.0, -80.0), -0.785),
        ];
        for (from, to, turn) in ways {
            let signs = town(&[("Corso d'Augusto", &[from, to])]);
            let seen = signs.seen(&view(260.0), &[]);
            let corso = seen.iter().find(|sign| sign.of == Of::Street);
            let corso = corso.expect("there is room");
            assert!((corso.turn - turn).abs() < 0.01, "{}", corso.turn);
            assert!(corso.at.distance(from.midpoint(to)) < 1.0);
        }
    }

    #[test]
    fn from_far_away_only_what_is_long_has_a_name() {
        let corso = [Vec2::new(-900.0, 300.0), Vec2::new(900.0, 300.0)];
        let alley = [Vec2::new(20.0, 100.0), Vec2::new(60.0, 100.0)];
        let signs = town(&[("Vicolo", &alley), ("Corso", &corso), ("", &alley)]);
        let near = signs.seen(&view(160.0), &[]);
        assert!(names(&near).contains(&"Vicolo"), "{near:?}");
        let far = signs.seen(&view(1500.0), &[]);
        assert!(names(&far).contains(&"Corso") && !names(&far).contains(&"Vicolo"));
        // What is out of the picture is not written.
        assert!(!names(&signs.seen(&view(60.0), &[])).contains(&"Corso"));
    }

    #[test]
    fn a_street_in_many_pieces_has_its_name_once_and_again_far_away() {
        let pieces: Vec<[Vec2; 2]> = (-40..40)
            .map(|at| {
                [
                    Vec2::new(at as f32 * 20.0, 90.0),
                    Vec2::new((at + 1) as f32 * 20.0, 90.0),
                ]
            })
            .collect();
        let pieces: Vec<(&str, &[Vec2])> = pieces
            .iter()
            .map(|piece| ("Via Roma", &piece[..]))
            .collect();
        let signs = town(&pieces);
        let many = |reach: f32| {
            let seen = signs.seen(&view(reach), &[]);
            names(&seen)
                .iter()
                .filter(|name| **name == "Via Roma")
                .count()
        };
        assert_eq!(many(900.0), 2, "1600 metres, and 520 parts are 870");
        assert!((2..=4).contains(&many(260.0)), "{}", many(260.0));
    }

    #[test]
    fn no_name_is_on_another_nor_on_a_mark() {
        let lines: Vec<(String, [Vec2; 2])> = (0..90)
            .map(|at| {
                let turn = at as f32 * 0.7;
                let middle = Vec2::from_angle(at as f32 * 2.4) * (at as f32 * 4.0);
                let way = Vec2::from_angle(turn) * 130.0;
                (format!("Via numero {at}"), [middle - way, middle + way])
            })
            .collect();
        let lines: Vec<(&str, &[Vec2])> = lines
            .iter()
            .map(|(name, line)| (name.as_str(), &line[..]))
            .collect();
        let signs = town(&lines);
        let view = view(300.0);
        let mark = Vec2::new(40.0, 40.0);
        let seen = signs.seen(&view, &[mark]);
        assert!(seen.len() > 12, "{}", seen.len());
        let strips: Vec<Strip> = seen
            .iter()
            .map(|sign| {
                let at = view.on_screen(sign.at) * HALF;
                let (sin, cos) = (-sign.turn).sin_cos();
                match sign.of {
                    Of::Street => Strip::of(sign.name, STREET_LETTERS, at, Vec2::new(cos, sin)),
                    Of::Place(_) => {
                        Strip::of(sign.name, PLACE_LETTERS, at - Vec2::Y * UNDER, Vec2::X)
                    }
                }
            })
            .collect();
        for (at, strip) in strips.iter().enumerate() {
            assert!(!strip.touches(&Strip::dot(view.on_screen(mark) * HALF)));
            for (other, two) in strips.iter().enumerate().skip(at + 1) {
                assert!(!strip.touches(two), "{:?} {:?}", seen[at], seen[other]);
            }
        }
    }

    /// As large as from Viserba to Le Befane: some thousands of streets.
    #[test]
    fn a_large_city_is_written_in_the_time_of_a_frame() {
        let lines: Vec<(String, [Vec2; 2])> = (0..4600)
            .map(|at| {
                let middle = Vec2::new((at % 70) as f32, (at / 70) as f32) * 110.0 - 3800.0;
                let way = Vec2::from_angle(at as f32 * 0.9) * 90.0;
                (
                    format!("Via dei {}", at % 1900),
                    [middle - way, middle + way],
                )
            })
            .collect();
        let lines: Vec<(&str, &[Vec2])> = lines
            .iter()
            .map(|(name, line)| (name.as_str(), &line[..]))
            .collect();
        let signs = town(&lines);
        for reach in [60.0, 260.0, 1000.0, 4000.0] {
            let view = view(reach);
            let from = std::time::Instant::now();
            let seen = signs.seen(&view, &[]).len();
            let took = from.elapsed().as_secs_f32() * 1000.0;
            println!("{reach} m: {seen} names in {took:.2} ms");
            assert!(seen <= MOST);
            // Ten times what it takes, not to depend on who measures.
            assert!(took < 60.0, "{took} ms at {reach} m");
        }
    }

    #[test]
    fn a_place_is_found_under_the_pointer() {
        let signs = Signs::of(&fixtures::world());
        let view = view(200.0);
        let at = fixtures::world().places()[0].at;
        let there = view.on_screen(at);
        let found = signs.place_near(&view, there + 0.01, 0.03);
        assert_eq!(found, Some(("Piazza di prova", at)));
        assert_eq!(signs.place_near(&view, there + 0.2, 0.03), None);
    }
}
