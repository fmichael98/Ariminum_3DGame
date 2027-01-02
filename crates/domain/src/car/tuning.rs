//! How a car drives and is looked at, as a handful of numbers one can change
//! while driving: the only place they are.
//!
//! Every number is a [`Knob`]: it has a name in the files, a group, the least
//! and the most it can be, and what it is in each of the three tunings one
//! starts from. A [`Tuning`] always holds one good value for each of them. It
//! belongs to the game that is played: with the same one, and the same hands,
//! the same road. What they mean, and where they come from, is in
//! `docs/GUIDA.md`.

/// What a knob is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    /// The hands and the front wheels.
    Steering,
    /// How the tyres hold.
    Tyres,
    /// The hand brake.
    HandBrake,
    /// The foot brake.
    Brakes,
    /// What pushes.
    Engine,
    /// What the body does on its springs.
    Weight,
    /// The eyes behind the car.
    Camera,
}

impl Group {
    /// Every one, in the order they are shown.
    pub const ALL: [Self; 7] = [
        Self::Steering,
        Self::Tyres,
        Self::HandBrake,
        Self::Brakes,
        Self::Engine,
        Self::Weight,
        Self::Camera,
    ];
}

/// The tunings one starts from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Preset {
    /// As the driving games of an open city do it.
    #[default]
    City,
    /// As a good car on dry asphalt.
    Real,
    /// As it was before all this could be changed.
    Before,
}

impl Preset {
    /// Every one.
    pub const ALL: [Self; 3] = [Self::City, Self::Real, Self::Before];

    /// Its name in the files.
    pub fn key(self) -> &'static str {
        match self {
            Self::City => "gta",
            Self::Real => "realistica",
            Self::Before => "com-era",
        }
    }
}

/// What is known of a knob.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spec {
    /// Its name in the files.
    pub key: &'static str,
    /// What it is about.
    pub group: Group,
    /// The least and the most it can be, and how much one turn of it is.
    pub least: f32,
    /// See `least`.
    pub most: f32,
    /// See `least`.
    pub step: f32,
    /// What it is in each [`Preset`], in their order.
    presets: [f32; 3],
}

macro_rules! knobs {
    ($($(#[$doc:meta])* $knob:ident $key:literal $group:ident
        [$least:literal .. $most:literal, $step:literal] $presets:expr;)*) => {
        /// One of the numbers of a [`Tuning`].
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        #[repr(usize)]
        pub enum Knob { $($(#[$doc])* $knob,)* }

        impl Knob {
            /// Every one, a group after the other.
            pub const ALL: &[Self] = &[$(Self::$knob),*];

            /// What is known of it.
            pub const fn spec(self) -> Spec {
                match self {
                    $(Self::$knob => Spec {
                        key: $key,
                        group: Group::$group,
                        least: $least,
                        most: $most,
                        step: $step,
                        presets: $presets,
                    },)*
                }
            }
        }
    };
}

knobs! {
    /// How quickly a held key turns the wheel: whole turns a second, standing;
    /// fast it is less.
    Ready "sterzo.prontezza" Steering [1.0 .. 10.0, 0.2] [4.4, 3.4, 10.0];
    /// The same letting go of it.
    Returns "sterzo.ritorno" Steering [1.0 .. 12.0, 0.25] [5.5, 4.0, 6.25];
    /// How much quicker the hands are against a slide.
    Counters "sterzo.controsterzo" Steering [1.0 .. 3.0, 0.1] [1.8, 1.4, 1.0];
    /// How little a short touch of a key does: 1 is as much as it lasts.
    Touches "sterzo.tocchi" Steering [1.0 .. 2.0, 0.05] [1.3, 1.2, 1.0];
    /// The most the front wheels turn, slowly, in degrees.
    Lock "sterzo.piano" Steering [20.0 .. 45.0, 1.0] [39.0, 36.0, 39.0];
    /// Fast, how far past the best of the tyres the wheel all over goes: 1 is
    /// just there.
    Reach "sterzo.forte" Steering [0.5 .. 1.5, 0.02] [1.04, 1.0, 1.12];
    /// How much the front wheels turn into a slide by themselves.
    Helps "sterzo.aiuto" Steering [0.0 .. 1.0, 0.05] [0.65, 0.4, 0.85];

    /// How much the tyres hold sideways, over the weight.
    Grip "gomme.presa" Tyres [0.7 .. 1.8, 0.02] [1.5, 1.0, 1.7];
    /// How far they slide before they hold the most, in degrees: the more,
    /// the sooner one feels the limit coming.
    Edge "gomme.gradualita" Tyres [5.0 .. 22.0, 0.5] [13.0, 9.0, 7.5];
    /// How much of it is left sliding.
    Keeps "gomme.scivolando" Tyres [0.5 .. 0.98, 0.02] [0.84, 0.78, 0.76];
    /// How well a slide goes on with the gas on it.
    Drifts "gomme.derapata" Tyres [0.0 .. 1.0, 0.05] [0.7, 0.3, 0.0];

    /// How much speed a bend takes, over what it would take a real one.
    Scrubs "gomme.rallenta" Tyres [0.0 .. 1.0, 0.05] [0.45, 1.0, 1.0];

    /// How much speed the hand brake takes.
    Drags "freno-a-mano.frena" HandBrake [0.1 .. 1.0, 0.05] [0.3, 0.7, 0.95];
    /// How well the tail still holds sideways with it.
    Tail "freno-a-mano.tiene" HandBrake [0.2 .. 1.0, 0.05] [0.45, 0.75, 0.95];
    /// How fast the tail comes round at the most, in radians per second.
    Swings "freno-a-mano.gira" HandBrake [1.0 .. 4.0, 0.1] [2.4, 2.6, 2.2];

    /// How hard the brakes stop it.
    Stops "freni.forza" Brakes [0.5 .. 1.5, 0.05] [1.0, 0.85, 1.0];
    /// The part of them that is in front.
    Front "freni.davanti" Brakes [0.5 .. 0.8, 0.02] [0.66, 0.66, 0.66];
    /// How much of the steering is left braking hard.
    Turning "freni.sterzando" Brakes [0.3 .. 1.0, 0.05] [0.7, 0.6, 0.6];

    /// How hard the engine pushes: 1 is as the real one.
    Push "motore.spinta" Engine [0.5 .. 1.6, 0.05] [1.0, 0.8, 1.0];
    /// Where it pushes no more, in km/h.
    Top "motore.massima" Engine [100.0 .. 230.0, 5.0] [185.0, 185.0, 185.0];
    /// How much it holds the car back with no foot on it.
    Holds "motore.freno" Engine [0.0 .. 2.0, 0.1] [1.0, 1.0, 1.0];

    /// How much more the body is seen leaning in a bend, in degrees at the
    /// limit.
    Leans "peso.rollio" Weight [0.0 .. 8.0, 0.25] [3.0, 1.5, 0.0];
    /// The same nodding, with brakes and gas.
    Nods "peso.beccheggio" Weight [0.0 .. 6.0, 0.25] [2.25, 1.0, 0.0];
    /// How high the weight is, in metres: it loads the wheels outside, and
    /// turns it over.
    High "peso.altezza" Weight [0.25 .. 0.6, 0.01] [0.4, 0.55, 0.4];
    /// How much it springs back from a blow.
    Bounces "peso.rimbalzo" Weight [0.0 .. 0.5, 0.02] [0.16, 0.1, 0.0];

    /// How far behind the eyes are, in metres.
    Far "camera.distanza" Camera [3.5 .. 9.0, 0.1] [5.5, 5.5, 5.5];
    /// How high, in metres.
    Over "camera.altezza" Camera [1.9 .. 4.5, 0.1] [2.8, 2.8, 2.8];
    /// How much more they look down (+) or up (−), in degrees.
    Down "camera.inclinazione" Camera [-8.0 .. 12.0, 0.5] [0.0, 0.0, 0.0];
    /// How late they come round behind the car, in hundredths of a second.
    Soft "camera.morbidezza" Camera [10.0 .. 90.0, 2.0] [34.0, 34.0, 18.0];
    /// How far they stay behind when it pushes, in centimetres for every m/s²;
    /// braking they come nearer.
    Lags "camera.ritardo" Camera [0.0 .. 20.0, 1.0] [8.0, 6.0, 0.0];
    /// How wide they see, over what one chose for the whole game.
    Lens "camera.campo" Camera [0.8 .. 1.2, 0.01] [1.0, 1.0, 1.0];
    /// How much wider they see fast, in hundredths.
    Widens "camera.campo-in-velocita" Camera [0.0 .. 30.0, 1.0] [12.0, 10.0, 10.0];
    /// How much a blow shakes them.
    Shakes "camera.scossa" Camera [0.0 .. 2.0, 0.1] [1.0, 1.0, 0.0];
}

/// How many knobs there are.
const COUNT: usize = Knob::ALL.len();

impl Knob {
    /// The one with this name in the files.
    pub fn named(key: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|one| one.spec().key == key)
    }

    /// The nearest it can be to a number; `None` for what is not one.
    fn nearest(self, value: f32) -> Option<f32> {
        let spec = self.spec();
        value.is_finite().then(|| {
            let steps = ((value - spec.least) / spec.step).round();
            (spec.least + steps * spec.step).clamp(spec.least, spec.most)
        })
    }
}

/// See the [module docs](self).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tuning([f32; COUNT]);

impl Default for Tuning {
    fn default() -> Self {
        Self::of(Preset::default())
    }
}

impl Tuning {
    /// One of those one starts from.
    pub fn of(preset: Preset) -> Self {
        let mut values = [0.0; COUNT];
        for (value, knob) in values.iter_mut().zip(Knob::ALL) {
            let usual = knob.spec().presets[preset as usize];
            *value = knob.nearest(usual).unwrap_or(usual);
        }
        Self(values)
    }

    /// Where a knob is.
    pub fn get(&self, knob: Knob) -> f32 {
        self.0[knob as usize]
    }

    /// Puts a knob as near as it goes; nonsense leaves it where it is.
    pub fn set(&mut self, knob: Knob, value: f32) {
        if let Some(value) = knob.nearest(value) {
            self.0[knob as usize] = value;
        }
    }

    /// Turns a knob by some steps.
    pub fn turn(&mut self, knob: Knob, steps: i32) {
        self.set(knob, self.get(knob) + knob.spec().step * steps as f32);
    }

    /// How far a knob is turned: from 0 to 1.
    pub fn part(&self, knob: Knob) -> f32 {
        let spec = knob.spec();
        (self.get(knob) - spec.least) / (spec.most - spec.least)
    }

    /// Which of those one starts from it is, if it is one of them.
    pub fn preset(&self) -> Option<Preset> {
        Preset::ALL.into_iter().find(|one| Self::of(*one) == *self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_knob_has_a_name_of_its_own_and_good_presets() {
        for (at, knob) in Knob::ALL.iter().enumerate() {
            let spec = knob.spec();
            assert_eq!(*knob as usize, at);
            assert_eq!(Knob::named(spec.key), Some(*knob));
            assert!(spec.least < spec.most && spec.step > 0.0);
            for usual in spec.presets {
                assert!((spec.least..=spec.most).contains(&usual), "{}", spec.key);
                let put = knob.nearest(usual).expect("a number");
                assert!((put - usual).abs() < 1e-4, "{}: {put}", spec.key);
            }
        }
        for preset in Preset::ALL {
            assert_eq!(Tuning::of(preset).preset(), Some(preset));
        }
    }

    #[test]
    fn a_knob_is_never_out_of_its_range() {
        let mut tuning = Tuning::default();
        tuning.set(Knob::Grip, 40.0);
        assert_eq!(tuning.get(Knob::Grip), Knob::Grip.spec().most);
        tuning.set(Knob::Grip, f32::NAN);
        assert_eq!(tuning.part(Knob::Grip), 1.0);
        tuning.turn(Knob::Grip, -3);
        assert!((tuning.get(Knob::Grip) - 1.74).abs() < 1e-4);
        assert_eq!(tuning.preset(), None);
    }
}
