//! What who plays has marked on the city: the places of their own to begin
//! from, and where they are going. Kept as lines a person can read and
//! change, in the folder one finds; what is not understood is left out.

use game_domain::world::World;
use glam::Vec2;

/// How near one has arrived, in metres.
pub const ARRIVED: f32 = 12.0;
/// The longest name, in letters.
pub const LONGEST: usize = 28;
/// The most places one can keep.
const MOST: usize = 200;
/// What is this near to a place is that place, in metres; and how far a
/// street gives its name to what is beside it.
const THERE: f32 = 3.0;
const BESIDE: f32 = 40.0;

/// Where somebody is, and which way they look.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stand {
    /// On the plan.
    pub at: Vec2,
    /// Metres above the sea.
    pub height: f32,
    /// 0 = north, growing towards west.
    pub yaw: f32,
}

impl Stand {
    fn is_sound(&self) -> bool {
        self.at.is_finite() && self.height.is_finite() && self.yaw.is_finite()
    }
}

/// A place of one's own to begin from.
#[derive(Debug, Clone, PartialEq)]
pub struct Berth {
    name: String,
    stand: Stand,
}

impl Berth {
    /// One with a name; `None` if nothing is left of the name, or the place is
    /// nowhere.
    pub fn new(name: &str, stand: Stand) -> Option<Self> {
        let name = sound_name(name)?;
        stand.is_sound().then_some(Self { name, stand })
    }

    /// Its name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Where one begins, and which way one looks.
    pub fn stand(&self) -> Stand {
        self.stand
    }
}

/// A name as it is kept: on one line, not too long; `None` if it is empty.
pub fn sound_name(name: &str) -> Option<String> {
    let words: Vec<&str> = name.split_whitespace().collect();
    let name: String = words.join(" ").chars().take(LONGEST).collect();
    let name = name.trim();
    (!name.is_empty()).then(|| name.to_owned())
}

/// See the [module docs](self).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Atlas {
    berths: Vec<Berth>,
    goal: Option<Vec2>,
}

const HEAD: &str = "# Ariminum: i tuoi luoghi di partenza e la destinazione.\n\
                    # luogo = est, nord, quota, gradi | nome\n";

impl Atlas {
    /// Reads what [`write`](Self::write) wrote, or what a person changed of it.
    pub fn read(text: &str) -> Self {
        let mut read = Self::default();
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let (numbers, name) = value.split_once('|').unwrap_or((value, ""));
            let numbers: Option<Vec<f32>> = numbers
                .split(',')
                .map(|one| one.trim().parse().ok())
                .collect();
            match (key.trim(), numbers.as_deref()) {
                ("luogo", Some(&[east, north, height, degrees])) => {
                    let stand = Stand {
                        at: Vec2::new(east, north),
                        height,
                        yaw: degrees.to_radians(),
                    };
                    if let Some(berth) = Berth::new(name, stand) {
                        read.add(&berth);
                    }
                }
                ("destinazione", Some(&[east, north])) => read.go_to(Vec2::new(east, north)),
                _ => {}
            }
        }
        read
    }

    /// Lines to keep.
    pub fn write(&self) -> String {
        let berth = |Berth { name, stand }: &Berth| {
            let (at, height) = (stand.at, stand.height);
            let degrees = stand.yaw.to_degrees();
            format!(
                "luogo = {:.2}, {:.2}, {height:.2}, {degrees:.1} | {name}\n",
                at.x, at.y
            )
        };
        let goal = |at: Vec2| format!("destinazione = {:.1}, {:.1}\n", at.x, at.y);
        core::iter::once(HEAD.to_owned())
            .chain(self.berths.iter().map(berth))
            .chain(self.goal.map(goal))
            .collect()
    }

    /// The places, the oldest first.
    pub fn berths(&self) -> &[Berth] {
        &self.berths
    }

    /// The place with a name.
    pub fn berth(&self, name: &str) -> Option<&Berth> {
        self.berths.iter().find(|berth| berth.name == name)
    }

    /// Adds a place, with another name if its own is taken: says which, or
    /// `None` when there are too many.
    pub fn add(&mut self, berth: &Berth) -> Option<&str> {
        if self.berths.len() >= MOST {
            return None;
        }
        let name = self.free_name(&berth.name, None);
        let stand = berth.stand;
        self.berths.push(Berth { name, stand });
        self.berths.last().map(Berth::name)
    }

    /// Gives a place another name: says which, or `None` if nothing changed.
    pub fn rename(&mut self, index: usize, name: &str) -> Option<&str> {
        let name = self.free_name(&sound_name(name)?, Some(index));
        let berth = self.berths.get_mut(index)?;
        berth.name = name;
        Some(&berth.name)
    }

    /// Forgets a place.
    pub fn remove(&mut self, index: usize) -> Option<Berth> {
        (index < self.berths.len()).then(|| self.berths.remove(index))
    }

    /// The name, or the same with the first number that makes it one of its
    /// own.
    fn free_name(&self, name: &str, but: Option<usize>) -> String {
        let taken = |name: &str| {
            let mut all = self.berths.iter().enumerate();
            all.any(|(at, berth)| Some(at) != but && berth.name == name)
        };
        if !taken(name) {
            return name.to_owned();
        }
        let stem: String = name.chars().take(LONGEST - 4).collect();
        let stem = stem.trim_end();
        (2..=MOST + 1)
            .map(|number| format!("{stem} {number}"))
            .find(|name| !taken(name))
            .unwrap_or_else(|| name.to_owned())
    }

    /// What a point of the city is called: a place of one's own, one of the
    /// map, or the street it is in.
    pub fn called(&self, world: &World, at: Vec2) -> Option<String> {
        let mut mine = self.berths.iter();
        let mine = mine.find(|berth| berth.stand.at.distance(at) < THERE);
        let mut places = world.places().iter();
        let place = places.find(|place| place.at.distance(at) < THERE);
        let street = || world.streets().near(at, BESIDE, false)?.name;
        mine.map(Berth::name)
            .or_else(|| place.map(|place| place.name.as_str()))
            .or_else(street)
            .map(str::to_owned)
    }

    /// Where one is going.
    pub fn goal(&self) -> Option<Vec2> {
        self.goal
    }

    /// Goes there from now on.
    pub fn go_to(&mut self, at: Vec2) {
        if at.is_finite() {
            self.goal = Some(at);
        }
    }

    /// Goes nowhere any more.
    pub fn forget_the_goal(&mut self) {
        self.goal = None;
    }

    /// Somebody is here: if it is where they were going, they have arrived,
    /// and it is no goal any more.
    pub fn arrive(&mut self, at: Vec2) -> bool {
        let there = self.goal.is_some_and(|goal| goal.distance(at) < ARRIVED);
        if there {
            self.goal = None;
        }
        there
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stand(east: f32) -> Stand {
        Stand {
            at: Vec2::new(east, -20.5),
            height: 6.25,
            yaw: 1.2,
        }
    }

    fn mine(name: &str, east: f32) -> Berth {
        Berth::new(name, stand(east)).expect("a place")
    }

    #[test]
    fn what_is_written_is_read_back() {
        let mut atlas = Atlas::default();
        atlas.add(&mine("Casa | mia = bella", 3.0));
        atlas.add(&mine("Sotto l'Arco", -712.25));
        atlas.go_to(Vec2::new(-4310.5, 22.0));
        let back = Atlas::read(&atlas.write());
        assert_eq!(back.write(), atlas.write());
        assert_eq!(back.goal(), Some(Vec2::new(-4310.5, 22.0)));
        let names: Vec<&str> = back.berths().iter().map(Berth::name).collect();
        assert_eq!(names, ["Casa | mia = bella", "Sotto l'Arco"]);
        let there = back.berth("Sotto l'Arco").expect("kept").stand();
        assert_eq!(there.at, Vec2::new(-712.25, -20.5));
        assert!((there.yaw - 1.2).abs() < 0.002 && there.height == 6.25);
    }

    #[test]
    fn nonsense_is_left_out() {
        let odd = "luogo = 1, 2\nluogo = a, 2, 3, 4 | x\nluogo = 1, 2, 3, NaN | y\n\
                   luogo = 1, 2, 3, 4 |   \ndestinazione = qui\nche cosa?\nluogo = 1,2,3,4|z";
        let read = Atlas::read(odd);
        assert_eq!(read.berths().len(), 1);
        assert_eq!((read.berths()[0].name(), read.goal()), ("z", None));
    }

    #[test]
    fn every_place_has_a_name_of_its_own() {
        let mut atlas = Atlas::default();
        assert_eq!(atlas.add(&mine("Casa", 0.0)), Some("Casa"));
        assert_eq!(atlas.add(&mine("  Casa ", 1.0)), Some("Casa 2"));
        assert_eq!(atlas.add(&mine("Casa", 2.0)), Some("Casa 3"));
        assert_eq!(atlas.rename(2, "Casa 2"), Some("Casa 2 2"));
        assert_eq!(atlas.rename(2, "Mare\n d'inverno"), Some("Mare d'inverno"));
        assert_eq!(atlas.rename(2, "Mare d'inverno"), Some("Mare d'inverno"));
        assert_eq!(atlas.rename(2, "  "), None);
        assert_eq!(atlas.rename(9, "x"), None);
        assert_eq!(atlas.remove(1).map(|one| one.stand.at.x), Some(1.0));
        assert_eq!((atlas.remove(7), atlas.berths().len()), (None, 2));
        let long = "x".repeat(90);
        assert_eq!(atlas.add(&mine(&long, 0.0)).map(str::len), Some(LONGEST));
        let second = atlas.add(&mine(&long, 0.0)).expect("another").to_owned();
        assert!(second.ends_with("x 2") && second.len() <= LONGEST);
        assert!(Berth::new("Luna", stand(f32::NAN)).is_none());
        for _ in 0..2 * MOST {
            atlas.add(&mine("Tante", 0.0));
        }
        assert_eq!(atlas.berths().len(), MOST);
    }

    #[test]
    fn a_point_is_called_as_what_is_there() {
        let world = game_domain::fixtures::world();
        let mut atlas = Atlas::default();
        let name = |atlas: &Atlas, at| atlas.called(&world, at);
        assert_eq!(name(&atlas, Vec2::ONE).as_deref(), Some("Piazza di prova"));
        let road = Vec2::new(3.0, -20.5);
        assert_eq!(name(&atlas, road).as_deref(), Some("Via di prova"));
        assert_eq!(name(&atlas, Vec2::splat(800.0)), None);
        atlas.add(&mine("Casa", 3.0));
        assert_eq!(name(&atlas, road).as_deref(), Some("Casa"));
    }

    #[test]
    fn a_goal_is_there_until_one_arrives() {
        let mut atlas = Atlas::default();
        assert!(!atlas.arrive(Vec2::ZERO));
        atlas.go_to(Vec2::new(100.0, 0.0));
        atlas.go_to(Vec2::new(f32::NAN, 0.0));
        assert!(!atlas.arrive(Vec2::new(100.0 - ARRIVED, 0.0)));
        assert_eq!(atlas.goal(), Some(Vec2::new(100.0, 0.0)));
        assert!(atlas.arrive(Vec2::new(95.0, 3.0)));
        assert_eq!(atlas.goal(), None);
        atlas.go_to(Vec2::ONE);
        atlas.forget_the_goal();
        assert_eq!(atlas.goal(), None);
    }
}
