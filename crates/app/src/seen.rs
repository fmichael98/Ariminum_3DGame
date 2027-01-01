//! Between the steps of the game and the eyes of who plays: what is asked
//! for until a step takes it, and where things are between the last two.
//!
//! The game goes at its pace and the screen at another: every view needs
//! these two, whatever draws it.

use game_domain::car::{Car, Pose};
use game_domain::fighter::Fighter;
use game_domain::math::{lerp, wrap_angle};
use glam::{Vec2, Vec3};

use crate::session::{Input, Session};

/// What the player asks for, until a step takes it. What is pressed for an
/// instant stays asked until then; a fast screen loses nothing.
#[derive(Debug, Default, Clone, Copy)]
pub struct Asked {
    /// What is held down now.
    pub held: Input,
    /// What was pressed since the last step.
    pub pressed: Input,
}

impl Asked {
    /// The input of the next step.
    pub fn take(&mut self) -> Input {
        let pressed = core::mem::take(&mut self.pressed);
        let mut input = self.held;
        input.moves.turn = pressed.moves.turn;
        input.moves.tilt = pressed.moves.tilt;
        input.moves.jump |= pressed.moves.jump;
        input.moves.ghost = pressed.moves.ghost;
        input.hands.trigger |= pressed.hands.trigger;
        input.hands.reload |= pressed.hands.reload;
        input.hands.take = pressed.hands.take;
        input.start = pressed.start;
        input.back = pressed.back;
        input
    }
}

/// What the eyes see from: position, and how the kicks have moved the view.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Eyes {
    /// In the world.
    pub at: Vec3,
    /// To the left and up, in radians.
    pub recoil: Vec2,
    /// How near the sights are to the eye.
    pub aim: f32,
}

/// Where somebody stands and looks.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Stand {
    /// The feet, in the world.
    pub feet: Vec3,
    /// Which way they look.
    pub yaw: f32,
    /// Up or down.
    pub pitch: f32,
}

impl Stand {
    fn of(fighter: &Fighter) -> Self {
        let body = fighter.body();
        Self {
            feet: Vec3::new(body.at().x, body.feet(), -body.at().y),
            yaw: body.yaw(),
            pitch: body.pitch(),
        }
    }

    fn between(self, now: Self, part: f32) -> Self {
        if self.feet.distance_squared(now.feet) > 4.0 {
            return now;
        }
        Self {
            feet: self.feet.lerp(now.feet, part),
            yaw: self.yaw + wrap_angle(now.yaw - self.yaw) * part,
            pitch: lerp(self.pitch, now.pitch, part),
        }
    }
}

/// The eyes, and everybody, at the last two steps.
#[derive(Debug, Default, Clone)]
pub struct Seen {
    before: Eyes,
    now: Eyes,
    people: Vec<(Stand, Stand)>,
    car: Option<(Car, Car)>,
}

impl Seen {
    /// The eyes this part of the way from the step before last to the last
    /// (from 0 to 1).
    pub fn between(&self, part: f32) -> Eyes {
        let part = part.clamp(0.0, 1.0);
        Eyes {
            at: self.before.at.lerp(self.now.at, part),
            recoil: self.before.recoil.lerp(self.now.recoil, part),
            aim: self.before.aim + (self.now.aim - self.before.aim) * part,
        }
    }

    /// Where somebody is drawn, this part of the way.
    pub fn stand(&self, who: usize, part: f32) -> Stand {
        let (before, now) = self.people.get(who).copied().unwrap_or_default();
        before.between(now, part.clamp(0.0, 1.0))
    }

    /// The car, if one drives, this part of the way.
    pub fn car(&self, part: f32) -> Option<Pose> {
        let (before, now) = self.car.as_ref()?;
        Some(before.towards(now, part.clamp(0.0, 1.0)))
    }

    /// Everything as it is now, at the beginning of a game.
    pub fn at_rest(session: &Session) -> Self {
        let eyes = eyes_of(session);
        let here = |fighter| (Stand::of(fighter), Stand::of(fighter));
        Self {
            before: eyes,
            now: eyes,
            people: session.fighters().iter().map(here).collect(),
            car: car_of(session).map(|car| (car.clone(), car)),
        }
    }

    /// Nothing moves while the game waits: without this, what is drawn would
    /// go back and forth between the last two steps, sixty times a second.
    pub fn rest(&mut self) {
        self.before = self.now;
        for (before, now) in &mut self.people {
            *before = *now;
        }
        if let Some((before, now)) = &mut self.car {
            before.clone_from(now);
        }
    }

    /// A step has been made: what was now is before.
    pub fn follow(&mut self, session: &Session) {
        for ((before, now), fighter) in self.people.iter_mut().zip(session.fighters()) {
            *before = *now;
            *now = Stand::of(fighter);
        }
        if let (Some((before, now)), Some(car)) = (&mut self.car, car_of(session)) {
            // Put back on the road, it does not fly there.
            let jumped = car.at().distance_squared(now.at()) > 9.0;
            *before = if jumped { car.clone() } else { now.clone() };
            *now = car;
        }
        let now = eyes_of(session);
        // Being put somewhere else is not a movement to smooth out.
        let jumped = now.at.distance_squared(self.now.at) > 4.0;
        self.before = if jumped { now } else { self.now };
        self.now = now;
    }
}

fn car_of(session: &Session) -> Option<Car> {
    session.drive().map(|drive| drive.car().clone())
}

fn eyes_of(session: &Session) -> Eyes {
    Eyes {
        at: session.body().eye(),
        recoil: session.arms().recoil(),
        aim: session.arms().aim(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_click_shorter_than_a_step_is_not_lost_and_counts_once() {
        let mut asked = Asked::default();
        asked.pressed.hands.trigger = true;
        asked.pressed.start = true;
        asked.pressed.moves.turn = 0.2;
        let first = asked.take();
        assert!(first.hands.trigger && first.start);
        assert_eq!(first.moves.turn, 0.2);
        assert_eq!(asked.take(), Input::default());
        asked.held.hands.trigger = true;
        assert!(asked.take().hands.trigger && asked.take().hands.trigger);
    }

    #[test]
    fn nothing_shakes_while_the_game_waits() {
        let stand = |east: f32| Stand {
            feet: Vec3::new(east, 0.0, 0.0),
            ..Stand::default()
        };
        let eyes = |east: f32| Eyes {
            at: Vec3::new(east, 1.7, 0.0),
            ..Eyes::default()
        };
        let mut seen = Seen {
            before: eyes(1.0),
            now: eyes(1.1),
            people: vec![(stand(4.0), stand(4.2))],
            car: None,
        };
        seen.rest();
        for part in [0.0, 0.4, 0.99] {
            assert_eq!(seen.between(part).at.x, 1.1);
            assert_eq!(seen.stand(0, part).feet.x, 4.2);
        }
    }

    #[test]
    fn the_eyes_are_drawn_between_two_steps() {
        let eyes = |x| Eyes {
            at: Vec3::new(x, 0.0, 0.0),
            ..Eyes::default()
        };
        let seen = Seen {
            before: eyes(1.0),
            now: eyes(3.0),
            people: Vec::new(),
            car: None,
        };
        assert_eq!(seen.between(0.5).at.x, 2.0);
        assert_eq!(seen.between(7.0).at.x, 3.0);
    }
}
