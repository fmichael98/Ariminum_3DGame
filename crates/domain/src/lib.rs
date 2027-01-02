//! # game-domain
//!
//! The rules of the game, and nothing else: no engine, no files, no clock,
//! no hidden randomness. The same map, seed and inputs give the same match
//! on every machine, bit for bit; that is what a server and its players
//! will need to agree on.
//!
//! * [`world`] — the city as the rules see it: where one stands
//!   ([`walkable`]), what stops a shot ([`solid`]), the named places;
//! * [`body`] — somebody who walks, runs, jumps, crouches and slides;
//! * [`weapon`] — guns: rate of fire, spread, recoil, reloading;
//! * [`target`] and [`range`] — the first game mode, a shooting range;
//! * [`fighter`] — somebody with a body, guns and a life to lose;
//! * [`skirmish`] — the second mode, a match; [`mind`] — who plays it
//!   without a person, finding the way with [`nav`];
//! * [`car`] — a car with its weight, tyres and springs; [`drive`] — going
//!   around in it, along the [`streets`];
//! * [`things`] — the things of the street one can push, bend and break;
//!   [`around`] moves them;
//! * [`event`] — what happened in a step, for eyes and ears;
//! * [`matter`] — what things are made of, for whatever hits them;
//! * [`math`], [`rng`], [`units`], [`grid`] — the tools of the above.

extern crate alloc;

pub mod around;
pub mod body;
pub mod car;
pub mod drive;
pub mod event;
pub mod fighter;
pub mod grid;
pub mod math;
pub mod matter;
pub mod mind;
pub mod nav;
pub mod range;
pub mod rng;
pub mod skirmish;
pub mod solid;
pub mod streets;
pub mod target;
pub mod things;
pub mod turn;
pub mod units;
pub mod walkable;
pub mod weapon;
pub mod world;

#[cfg(any(test, feature = "fixtures"))]
pub mod fixtures;
