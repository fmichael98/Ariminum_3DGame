//! The whole state of a car as plain words: to write it down, and to find the
//! very same car again, bit for bit, on another machine.

use glam::{Vec2, Vec3};

use super::springs::Ground;
use super::tuning::{Knob, Tuning};
use super::{Car, Wheel};
use crate::around::Mass;
use crate::matter::Matter;
use crate::turn::Turn;

/// Words read one after the other: what is missing, or is no good number,
/// ends the reading.
#[derive(Debug)]
pub struct Words<'a>(core::slice::Iter<'a, u32>);

impl<'a> Words<'a> {
    /// From the first.
    pub fn of(words: &'a [u32]) -> Self {
        Self(words.iter())
    }

    /// A whole number.
    pub fn whole(&mut self) -> Option<u32> {
        self.0.next().copied()
    }

    /// A number.
    pub fn number(&mut self) -> Option<f32> {
        let number = f32::from_bits(self.whole()?);
        number.is_finite().then_some(number)
    }

    fn yes(&mut self) -> Option<bool> {
        match self.whole()? {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        }
    }

    fn two(&mut self) -> Option<Vec2> {
        Some(Vec2::new(self.number()?, self.number()?))
    }

    fn three(&mut self) -> Option<Vec3> {
        Some(Vec3::new(self.number()?, self.number()?, self.number()?))
    }

    /// Whether nothing is left.
    pub fn is_over(&self) -> bool {
        self.0.len() == 0
    }
}

impl Tuning {
    /// All of it, a word for every knob.
    pub fn words(&self, out: &mut Vec<u32>) {
        out.extend(Knob::ALL.iter().map(|knob| self.get(*knob).to_bits()));
    }

    /// What [`words`](Self::words) wrote.
    pub fn from_words(words: &mut Words<'_>) -> Option<Self> {
        let mut tuning = Self::default();
        for knob in Knob::ALL {
            tuning.set(*knob, words.number()?);
        }
        Some(tuning)
    }
}

impl Car {
    /// All of it.
    pub fn words(&self, out: &mut Vec<u32>) {
        let Self {
            mass,
            yaw,
            hands,
            helm,
            steer,
            gear,
            changing,
            hurry,
            wheels,
            sliding,
            gas,
            answers,
            brake,
            braking,
            pulse,
            tuning,
            skid,
            leans,
            shock,
            burning,
            in_leaves,
            scrapes,
            lying,
        } = self;
        let Mass {
            place,
            turn,
            velocity,
            spin,
        } = mass;
        let mut numbers = Vec::from(turn.xyzw());
        for three in [place, velocity, spin] {
            numbers.extend(three.to_array());
        }
        numbers.extend([
            yaw, hands, helm, steer, changing, hurry, sliding, gas, answers, brake, pulse, skid,
            shock, burning,
        ]);
        numbers.extend(leans.iter().flat_map(Vec2::to_array));
        for wheel in wheels {
            let Wheel {
                ground,
                matter: _,
                turn,
                load,
                carries,
                pressed,
                grips: _,
                slips,
            } = wheel;
            numbers.extend(ground.words());
            numbers.extend([turn, load, carries, pressed, slips]);
        }
        out.extend(numbers.into_iter().map(f32::to_bits));
        for wheel in wheels {
            // The names of the matters stay, their order may not: but a
            // recording is read by the game that made it.
            let matter = wheel.matter.and_then(|matter| {
                let place = Matter::ALL.iter().position(|one| *one == matter)?;
                u32::try_from(place + 1).ok()
            });
            out.extend([matter.unwrap_or(0), u32::from(wheel.grips)]);
        }
        out.extend([
            *gear as u32,
            u32::from(*braking),
            u32::from(*in_leaves),
            u32::from(*scrapes),
            *lying,
        ]);
        tuning.words(out);
    }

    /// The car [`words`](Self::words) told; `None` for what is none.
    pub fn from_words(words: &mut Words<'_>) -> Option<Self> {
        let turn = Turn::exactly([
            words.number()?,
            words.number()?,
            words.number()?,
            words.number()?,
        ])?;
        let mass = Mass {
            place: words.three()?,
            turn,
            velocity: words.three()?,
            spin: words.three()?,
        };
        let mut next = || words.number();
        let [yaw, hands, helm, steer, changing, hurry, sliding] = [
            next()?,
            next()?,
            next()?,
            next()?,
            next()?,
            next()?,
            next()?,
        ];
        let [gas, answers, brake, pulse, skid, shock, burning] = [
            next()?,
            next()?,
            next()?,
            next()?,
            next()?,
            next()?,
            next()?,
        ];
        let leans = [words.two()?, words.two()?];
        let mut wheels = [Wheel::default(); 4];
        for wheel in &mut wheels {
            let mut ground = [0.0; 7];
            for one in &mut ground {
                *one = words.number()?;
            }
            wheel.ground = Ground::from_words(ground);
            wheel.turn = words.number()?;
            wheel.load = words.number()?;
            wheel.carries = words.number()?;
            wheel.pressed = words.number()?;
            wheel.slips = words.number()?;
        }
        for wheel in &mut wheels {
            wheel.matter = match words.whole()? {
                0 => None,
                place => Some(*Matter::ALL.get(place as usize - 1)?),
            };
            wheel.grips = words.yes()?;
        }
        let gear = words.whole()? as usize;
        Some(Self {
            mass,
            yaw,
            hands,
            helm,
            steer,
            gear: (gear < super::tyres::GEARS.len()).then_some(gear)?,
            changing,
            hurry,
            wheels,
            sliding,
            gas,
            answers,
            brake,
            braking: words.yes()?,
            pulse,
            skid,
            leans,
            shock,
            burning,
            in_leaves: words.yes()?,
            scrapes: words.yes()?,
            lying: words.whole()?,
            tuning: Tuning::from_words(words)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::around::Around;
    use crate::car::Pedals;
    use crate::fixtures;
    use crate::units::Axis;

    #[test]
    fn a_car_written_down_is_the_same_car_and_drives_on_the_same() {
        let world = fixtures::world();
        let mut car = Car::parked(&world, Vec2::new(-20.0, 0.0), 0.3);
        let pedals = Pedals {
            steer: Axis::clamped(0.4),
            ..Pedals::foot(1.0)
        };
        let mut around = Around::default();
        for _ in 0..90 {
            car.step(&world, &mut around, &pedals, &mut Vec::new());
        }
        let mut words = Vec::new();
        car.words(&mut words);
        let mut read = Words::of(&words);
        let mut other = Car::from_words(&mut read).expect("a car");
        assert!(read.is_over());
        assert_eq!(car, other);
        let (mut one, mut two) = (Around::default(), Around::default());
        for _ in 0..90 {
            car.step(&world, &mut one, &pedals, &mut Vec::new());
            other.step(&world, &mut two, &pedals, &mut Vec::new());
        }
        assert_eq!(car, other);
        assert!(Car::from_words(&mut Words::of(&words[..words.len() - 1])).is_none());
        words[0] = f32::NAN.to_bits();
        assert!(Car::from_words(&mut Words::of(&words)).is_none());
    }
}
