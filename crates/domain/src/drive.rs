//! Going around the city in a car, with nothing to win: for the pleasure of
//! it, and to try how it drives.

use glam::{Vec2, Vec3};
use thiserror::Error;

use crate::around::Around;
use crate::car::state::Words;
use crate::car::tuning::Tuning;
use crate::car::{Bump, Car, PUT_BACK_AFTER, Pedals};
use crate::event::ThingEvent;
use crate::math::{TAU, facing, right_of, to_world, wrap_angle, yaw_towards};
use crate::matter::Matter;
use crate::solid::Ray;
use crate::streets::Spot;
use crate::units::{Axis, Ticks};
use crate::walkable::Support;
use crate::world::World;

/// How far from where one asked a street is looked for, in metres.
const AROUND: f32 = 160.0;
/// How much road ahead is enough, in metres.
const OUTLOOK: f32 = 35.0;
/// With nothing overhead up to here one is outdoors, in metres.
const SKY: f32 = 25.0;
/// How long a car floats before it is put back on the road.
const AFLOAT: Ticks = Ticks::from_centis(130);
/// Deeper than this under the ground it has fallen out of the city.
const DEEPEST: f32 = 25.0;
/// Who looks at a car from behind may be anywhere on this ring around it, this
/// far and this high, or in it.
const SEEN_FROM: (f32, f32) = (5.5, 2.4);

/// Why nobody drives there.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum DriveError {
    /// No street is near enough, or none is wide enough.
    #[error("vicino a «{0}» non c'è una strada per l'auto")]
    NoStreet(String),
}

/// What happened to the car.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DriveEvent {
    /// It hit something.
    Bump(Bump),
    /// It went in the river.
    Splash,
    /// It was put back on the road.
    Back,
    /// It lay there, and was put back on its wheels.
    Upright,
}

/// See the [module docs](self).
#[derive(Debug, Clone)]
pub struct Drive {
    car: Car,
    /// What the car can touch.
    around: Around,
    /// How long it still floats, once in the water.
    afloat: Option<Ticks>,
    /// Metres driven.
    driven: f32,
    /// How it drives, whichever way it is put back on the road.
    tuning: Tuning,
}

impl Drive {
    /// A car in the street nearest to a point, looking one way of it: the
    /// one nearer to `yaw`.
    pub fn from(world: &World, name: &str, at: Vec2, yaw: f32) -> Result<Self, DriveError> {
        let car = Self::on_the_road(world, at, yaw);
        let car = car.ok_or_else(|| DriveError::NoStreet(name.to_owned()))?;
        Ok(Self::with(car))
    }

    fn with(car: Car) -> Self {
        Self {
            car,
            around: Around::default(),
            afloat: None,
            driven: 0.0,
            tuning: Tuning::default(),
        }
    }

    /// A car at a very point and turned so, if there is room for it on level
    /// ground; otherwise in the nearest street.
    pub fn just_there(world: &World, name: &str, at: Vec2, yaw: f32) -> Result<Self, DriveError> {
        let car = Car::parked(world, at, yaw);
        let stands = world.holds(at)
            && car.turn().up().y > 0.9
            && !Self::is_over_water(world, at)
            && Self::is_on_the_ground(world, &car)
            && car.has_room(world);
        if stands {
            Ok(Self::with(car))
        } else {
            Self::from(world, name, at, yaw)
        }
    }

    /// Whether no wheel is on the steps of a palace, nor under its portico.
    fn is_on_the_ground(world: &World, car: &Car) -> bool {
        (0..4).all(|wheel| {
            let under = world.walkable().top_support(car.wheel_at(wheel));
            matches!(under, Support::Ground { .. })
        })
    }

    /// Makes the car drive in another way, for good.
    pub fn fit(&mut self, tuning: Tuning) {
        self.tuning = tuning;
        self.car.fit(tuning);
    }

    /// Whether what happens next depends on the car alone, and not on what it
    /// leans on or has thrown about: then it can be written down.
    pub fn is_calm(&self, world: &World) -> bool {
        self.afloat.is_none()
            && !self.car.scrapes()
            && !self.car.is_over()
            && world.things().away().is_empty()
            && self.around.moving().0 == 0
    }

    /// Forgets what is around and finds it again, as who reads
    /// [`words`](Self::words) does: from here on both go the same road.
    pub fn anew(&mut self) {
        self.around = Around::default();
    }

    /// The car and how far it has gone, written down; only while
    /// [`is_calm`](Self::is_calm).
    pub fn words(&self) -> Vec<u32> {
        let mut words = vec![self.driven.to_bits()];
        self.car.words(&mut words);
        words
    }

    /// What [`words`](Self::words) told; `None` for what is no car.
    pub fn from_words(words: &[u32]) -> Option<Self> {
        let mut words = Words::of(words);
        let driven = words.number()?;
        let car = Car::from_words(&mut words)?;
        words.is_over().then(|| Self {
            tuning: *car.tuning(),
            car,
            around: Around::default(),
            afloat: None,
            driven,
        })
    }

    /// The nearest place in a street where a car stands on flat ground under
    /// the sky; if there is none, where it stands at all.
    fn on_the_road(world: &World, at: Vec2, yaw: f32) -> Option<Car> {
        let stands = world.streets().stands(at, AROUND);
        let cars = || {
            stands
                .iter()
                .filter(|spot| !Self::is_over_water(world, spot.at))
                .map(|spot| Car::parked(world, spot.at, Self::outlook(world, spot, yaw)))
                .filter(|car| car.has_room(world))
        };
        let flat = |car: &Car| Self::is_on_the_ground(world, car);
        // A street of the map may go through a loggia, where there is no room
        // for who looks at the car from behind.
        let open = |car: &Car| {
            let ahead = facing(car.yaw());
            [-2.0, 0.0, 2.0].iter().all(|&along| {
                let from = to_world(car.at() + ahead * along, car.height() + 1.0);
                let up = Ray::new(from, Vec3::Y);
                up.is_some_and(|up| world.solid().first_hit(&up, SKY).is_none())
            })
        };
        let found = cars().find(|car| flat(car) && open(car));
        found
            .or_else(|| cars().find(flat))
            .or_else(|| cars().next())
    }

    /// Of the two ways of a street, the one with more road ahead; when there
    /// is enough both ways, the one nearer to `yaw`.
    fn outlook(world: &World, spot: &Spot<'_>, yaw: f32) -> f32 {
        let height = world.walkable().top_support(spot.at).height();
        let from = to_world(spot.at, height + 1.0);
        let worth = |along: Vec2| {
            let open = Ray::new(from, Vec3::new(along.x, 0.0, -along.y))
                .and_then(|ray| world.solid().first_hit(&ray, OUTLOOK))
                .map_or(OUTLOOK, |hit| hit.distance);
            open + along.dot(facing(yaw)) * 6.0
        };
        let back = worth(-spot.along) > worth(spot.along);
        yaw_towards(if back { -spot.along } else { spot.along })
    }

    fn is_over_water(world: &World, at: Vec2) -> bool {
        let height = world.walkable().top_support(at).height();
        world.footing(at, height).matter == Matter::Water
    }

    /// The car.
    pub fn car(&self) -> &Car {
        &self.car
    }

    /// Puts the car somewhere else, in the street or not: for pictures.
    pub fn stand_at(&mut self, world: &World, at: Vec2, yaw: f32) {
        self.car = Car::parked(world, at, yaw);
        self.car.fit(self.tuning);
    }

    /// Throws the car over, as after a bad jump: for pictures, and to try how
    /// one gets out of it.
    pub fn throw_over(&mut self) {
        self.car.throw_over();
    }

    /// Puts it on its wheels at the nearest place with room; `false` when
    /// there is none near by.
    fn stand_up(&mut self, world: &World) -> bool {
        let (at, yaw) = (self.car.at(), self.car.yaw());
        let ring = |far: u32| {
            (0..12 * far.min(1) + u32::from(far == 0)).map(move |turn| {
                let way = facing(turn as f32 * TAU / 12.0);
                at + way * far as f32 * 1.2
            })
        };
        let level = |car: &Car| car.turn().up().y > 0.9 && !Self::is_over_water(world, car.at());
        let found = (0..8)
            .flat_map(ring)
            .map(|at| Car::parked(world, at, yaw))
            .find(|car| level(car) && car.has_room(world));
        found.is_some_and(|mut car| {
            car.fit(self.tuning);
            self.car = car;
            true
        })
    }

    /// Metres driven since the beginning.
    pub fn driven(&self) -> f32 {
        self.driven
    }

    /// The street the car is in, if it is in one with a name.
    pub fn street<'a>(&self, world: &'a World) -> Option<&'a str> {
        world.streets().near(self.car.at(), 14.0, false)?.name
    }

    /// The pedals of who follows the streets at a pace, in metres per second:
    /// for pictures and for trials with nobody at the wheel.
    pub fn along_the_street(&self, world: &World, pace: f32) -> Pedals {
        let car = &self.car;
        let ahead = facing(car.yaw());
        let sees = 7.0 + car.speed().abs() * 0.7;
        let there = car.at() + ahead * sees;
        let Some(spot) = world.streets().near(there, 30.0, true) else {
            return Pedals::default();
        };
        let along = if spot.along.dot(ahead) < 0.0 {
            -spot.along
        } else {
            spot.along
        };
        let wanted = yaw_towards(spot.at + along * 3.0 - car.at());
        let aside = wrap_angle(car.yaw() - wanted);
        let slower = pace * (1.0 - aside.abs().min(1.0) * 0.65);
        Pedals {
            steer: Axis::clamped(aside * 2.6),
            ..Pedals::foot((slower - car.speed()) * 0.4)
        }
    }

    /// Advances by one step; `back` puts the car on the nearest street.
    pub fn step(
        &mut self,
        world: &World,
        pedals: &Pedals,
        back: bool,
        events: &mut Vec<DriveEvent>,
    ) {
        let floats = self.car.is_afloat();
        let mut lost = back;
        match self.afloat {
            None if floats => {
                self.afloat = Some(AFLOAT);
                events.push(DriveEvent::Splash);
            }
            None => {}
            Some(left) => {
                self.afloat = left.less_one();
                lost |= self.afloat.is_none();
            }
        }
        let under = world.walkable().terrain().height_at(self.car.at());
        lost |= self.car.height() < under - DEEPEST;
        if !lost && self.car.lying() >= PUT_BACK_AFTER {
            // Nobody gets out to push: it is on its wheels again, near by.
            lost = !self.stand_up(world);
            if !lost {
                events.push(DriveEvent::Upright);
                return;
            }
        }
        if lost && let Some(mut car) = Self::on_the_road(world, self.car.at(), self.car.yaw()) {
            car.fit(self.tuning);
            self.car = car;
            self.afloat = None;
            events.push(DriveEvent::Back);
            return;
        }
        // Nobody drives in the water.
        let pedals = if self.afloat.is_some() {
            Pedals::default()
        } else {
            *pedals
        };
        let mut bumps = Vec::new();
        let before = self.car.at();
        self.car.step(world, &mut self.around, &pedals, &mut bumps);
        self.driven += self.car.at().distance(before);
        events.extend(bumps.into_iter().map(DriveEvent::Bump));
    }

    /// What the last step has done to the things of the street is written in
    /// the world: to be called after every [`step`](Self::step).
    pub fn settle(&mut self, world: &mut World, events: &mut Vec<ThingEvent>) {
        let (at, high) = (self.car.at(), self.car.height());
        let ahead = facing(self.car.yaw());
        let ways = [ahead, -ahead, right_of(ahead), -right_of(ahead)];
        let mut eyes = vec![to_world(at, high + 1.3)];
        eyes.extend(ways.map(|way| to_world(at + way * SEEN_FROM.0, high + SEEN_FROM.1)));
        self.around.settle(world, &[at], &eyes, events);
    }

    /// How many loose things are moving around the car, and the most so far.
    pub fn moving(&self) -> (usize, usize) {
        self.around.moving()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;
    use crate::units::TICK_RATE;

    #[test]
    fn one_begins_in_the_nearest_street() {
        let world = fixtures::world();
        let yaw = -1.2;
        let drive = Drive::from(&world, "Piazza", Vec2::new(0.0, -10.0), yaw);
        let drive = drive.expect("a street");
        assert!((drive.car().at().y - fixtures::ROAD_AT.y).abs() < 0.1);
        assert!(facing(drive.car().yaw()).x > 0.99, "to the east");
        assert_eq!(drive.street(&world), Some("Via di prova"));
        let far = Drive::from(&world, "Luna", Vec2::new(900.0, 0.0), 0.0);
        assert_eq!(far.err(), Some(DriveError::NoStreet("Luna".to_owned())));
    }

    #[test]
    fn one_begins_just_there_if_a_car_fits() {
        let world = fixtures::world();
        let start = |at: Vec2| Drive::just_there(&world, "Mio", at, 0.7).map(|drive| drive.car);
        let yard = Vec2::new(0.0, -8.0);
        let car = start(yard).expect("a car");
        assert!(car.at().distance(yard) < 0.05 && (car.yaw() - 0.7).abs() < 1e-4);
        for taken in [fixtures::STEPS_AT, fixtures::POND_AT, fixtures::FENCE_AT] {
            let car = start(taken).expect("a street");
            assert!((car.at().y - fixtures::ROAD_AT.y).abs() < 0.1, "{taken}");
        }
        assert!(start(Vec2::new(900.0, 0.0)).is_err(), "out of the city");
    }

    #[test]
    fn one_begins_under_the_sky() {
        let world = fixtures::vaulted(4.0);
        let drive = Drive::from(&world, "Piazza", Vec2::new(20.0, -20.0), -1.5).expect("a street");
        let east = drive.car().at().x;
        assert!((-6.0..4.0).contains(&east), "{east} is under the vault");
    }

    #[test]
    fn who_ends_in_the_river_is_put_back_on_the_road() {
        let world = fixtures::world();
        let mut drive = Drive::from(&world, "Piazza", Vec2::ZERO, 0.0).expect("a street");
        drive.car = Car::parked(&world, fixtures::POND_AT, 0.0);
        let mut events = Vec::new();
        for _ in 0..4 * TICK_RATE {
            drive.step(&world, &Pedals::default(), false, &mut events);
        }
        // It may knock against the bank meanwhile.
        events.retain(|event| !matches!(event, DriveEvent::Bump(_)));
        assert_eq!(events, [DriveEvent::Splash, DriveEvent::Back]);
        assert!((drive.car().at().y - fixtures::ROAD_AT.y).abs() < 0.1);
    }

    #[test]
    fn who_lies_on_the_roof_is_put_on_the_wheels_near_by() {
        let world = fixtures::world();
        let mut drive = Drive::from(&world, "Piazza", Vec2::ZERO, 0.0).expect("a street");
        drive.car.lay_over();
        let at = drive.car.at();
        let (mut events, mut steps) = (Vec::new(), 0);
        while !events.contains(&DriveEvent::Upright) {
            drive.step(&world, &Pedals::default(), false, &mut events);
            steps += 1;
            assert!(steps < 12 * TICK_RATE, "nobody helps");
        }
        assert!(steps > PUT_BACK_AFTER, "not before it is still");
        assert!(!drive.car().is_over() && drive.car().has_room(&world));
        assert!(drive.car().at().distance(at) < 6.0);
    }

    #[test]
    fn who_is_stuck_asks_to_be_put_back() {
        let world = fixtures::world();
        let mut drive = Drive::from(&world, "Piazza", Vec2::ZERO, 0.0).expect("a street");
        let gas = Pedals {
            steer: Axis::clamped(0.5),
            ..Pedals::foot(1.0)
        };
        let mut events = Vec::new();
        for _ in 0..2 * TICK_RATE {
            drive.step(&world, &gas, false, &mut events);
        }
        assert!(drive.driven() > 5.0);
        drive.step(&world, &gas, true, &mut events);
        assert_eq!(events.last(), Some(&DriveEvent::Back));
        assert_eq!(drive.car().speed(), 0.0);
    }
}
