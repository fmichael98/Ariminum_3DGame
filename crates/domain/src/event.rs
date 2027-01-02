//! What happened in a step, for who draws, sounds or tells of it.

use glam::Vec3;

use crate::body::Stirred;
use crate::drive::DriveEvent;
use crate::fighter::Zone;
use crate::matter::Matter;
use crate::range::RangeEvent;
use crate::solid::{Hit, Ray};
use crate::weapon::{Gun, Report};

/// Somebody in the game, by number.
pub type Who = usize;

/// The person who plays.
pub const PLAYER: Who = 0;

/// What happened in a step.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Event {
    /// A body did something that is heard.
    Body(Who, Stirred),
    /// A gun did something other than firing.
    Gun(Who, Report),
    /// A shot left, along this line, and ended there.
    Shot {
        /// Whose.
        who: Who,
        /// The line.
        ray: Ray,
        /// Where it ended; nothing when it went into the sky.
        end: Option<Struck>,
    },
    /// Something happened at the range.
    Range(RangeEvent),
    /// Something happened in the match.
    Match(MatchEvent),
    /// Something happened to the car.
    Drive(DriveEvent),
    /// Something happened to a thing of the street.
    Thing(ThingEvent),
}

/// What happened to a thing of the street.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ThingEvent {
    /// It hit something, or something hit it, hard enough to be heard.
    Knocked {
        /// Which.
        thing: u32,
        /// Where.
        at: Vec3,
        /// Of what.
        matter: Matter,
        /// In metres per second.
        hard: f32,
    },
    /// It was bent, and stays so.
    Bent {
        /// Which.
        thing: u32,
        /// Where.
        at: Vec3,
        /// Of what.
        matter: Matter,
    },
    /// It was torn from the ground.
    Torn {
        /// Which.
        thing: u32,
        /// Where.
        at: Vec3,
        /// Of what.
        matter: Matter,
    },
    /// Something of it went to pieces.
    Shattered {
        /// Which.
        thing: u32,
        /// Where.
        at: Vec3,
        /// What did.
        matter: Matter,
        /// How large it was, in metres.
        size: f32,
    },
    /// A shot went through it.
    Pierced(Hit),
    /// It is where the map has put it again.
    Back {
        /// Which.
        thing: u32,
    },
}

/// What a shot ended on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Struck {
    /// The city.
    City(Hit),
    /// A target, here.
    Target(Vec3),
    /// Somebody, here.
    Fighter {
        /// Who.
        who: Who,
        /// Where in the world.
        at: Vec3,
        /// Where of the body.
        zone: Zone,
    },
}

/// What happened in a match.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MatchEvent {
    /// The clock started.
    Started,
    /// Somebody was hurt, and is still standing.
    Hurt {
        /// Who.
        who: Who,
        /// By whom.
        by: Who,
        /// Where of the body.
        zone: Zone,
    },
    /// Somebody went down.
    Down {
        /// Who.
        who: Who,
        /// By whom; by the edge of the arena when it is oneself.
        by: Who,
        /// With what.
        gun: Gun,
        /// Where of the body.
        zone: Zone,
    },
    /// Somebody is back.
    Back(Who),
    /// It is over.
    Over,
}
