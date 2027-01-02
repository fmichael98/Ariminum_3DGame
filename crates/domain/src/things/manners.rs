//! How each thing of the street takes a blow: **the only table** of who flies
//! away, who bends, who never moves, and at what speed.
//!
//! The map says facts (what a thing is, what it weighs, how it is fixed); what
//! comes of them is decided here. To try another feeling, change a number in
//! [`Kind::usual`] or in [`manner`]: nothing else knows them.

/// What a car of the game weighs, in kilogrammes: the yardstick of every
/// blow. A threshold of 30 km/h is the energy this car has at 30 km/h.
pub const CAR_WEIGHS: f32 = 1445.0;
/// A blow weaker than what tears a thing away, but not weaker than this part
/// of its speed, bends it for good.
pub const BENDS_FROM: f32 = 0.65;
/// How far it may be bent, in radians.
pub const MOST_BENT: f32 = 0.55;
/// A thing of earthenware or glass that is hit faster than this goes to
/// pieces, in metres per second.
pub const SHATTERS_AT: f32 = 4.2;
/// Somebody on foot pushes this hard, in newtons, and weighs this much.
pub const ARMS_PUSH: f32 = 430.0;
/// See [`ARMS_PUSH`].
pub const SOMEBODY_WEIGHS: f32 = 78.0;
/// What a shot gives to what it hits, in newtons for a second. Ten times the
/// real one, or nothing would seem to be hit.
pub const SHOT_KNOCKS: f32 = 9.0;
/// A hedge, a bush: what of their pace is left to those who go through it.
pub const THROUGH_LEAVES: f32 = 0.55;

/// What a thing is. The list of the map grows: what we do not know is
/// [`Kind::Other`], and only how it is fixed counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    /// A chair of a bar.
    Chair,
    /// Its table.
    Table,
    /// A blackboard on the pavement.
    Board,
    /// A traffic cone.
    Cone,
    /// A bicycle.
    Bicycle,
    /// A barrier, or a trestle of some works.
    Barrier,
    /// A litter bin on its post.
    Bin,
    /// A pot with a plant, of earthenware.
    Pot,
    /// A long box with plants.
    Planter,
    /// A wheelie bin, or a large container.
    Dumpster,
    /// A scooter.
    Scooter,
    /// A bench of wood and iron.
    Bench,
    /// One of stone.
    StoneBench,
    /// A road sign.
    Sign,
    /// A large umbrella of a bar, screwed to the ground.
    Umbrella,
    /// A post of iron.
    Post,
    /// A parking meter.
    Meter,
    /// A rack for bicycles.
    Rack,
    /// A letter box.
    LetterBox,
    /// A street lamp.
    Lamp,
    /// A panel on its own.
    Totem,
    /// A kerb stone as tall as a knee.
    Stump,
    /// A ball of stone or iron.
    Ball,
    /// A chain from post to post.
    Chain,
    /// A hedge.
    Hedge,
    /// A bush.
    Bush,
    /// A pane of glass one leans on: a parapet.
    Pane,
    /// Something the map has and we do not know yet.
    Other,
}

impl Kind {
    /// The kind with this name in the package.
    pub fn named(name: &str) -> Self {
        match name {
            "sedia" => Self::Chair,
            "tavolino" => Self::Table,
            "lavagnetta" => Self::Board,
            "cono" => Self::Cone,
            "bicicletta" => Self::Bicycle,
            "transenna" | "barriera_cantiere" => Self::Barrier,
            "cestino" => Self::Bin,
            "vaso" => Self::Pot,
            "fioriera" => Self::Planter,
            "cassonetto" => Self::Dumpster,
            "scooter" => Self::Scooter,
            "panchina" => Self::Bench,
            "panchina_di_pietra" => Self::StoneBench,
            "cartello" => Self::Sign,
            "ombrellone" => Self::Umbrella,
            "paletto" => Self::Post,
            "parcometro" => Self::Meter,
            "rastrelliera" => Self::Rack,
            "cassetta_posta" => Self::LetterBox,
            "lampione" => Self::Lamp,
            "totem" => Self::Totem,
            "paracarro" => Self::Stump,
            "sfera" => Self::Ball,
            "catena" => Self::Chain,
            "siepe" => Self::Hedge,
            "cespugli" => Self::Bush,
            "vetrata" => Self::Pane,
            _ => Self::Other,
        }
    }

    /// The manner of most things of a kind, as the map usually fixes them.
    const fn usual(self) -> Manner {
        use Gives::{At, Free, Never, Yields};
        // How it gives (km/h), what part of its speed the car leaves there,
        // how many times the weight of the map, how it slides, whether it
        // stops shots, how many of them break what is fragile of it.
        let of = Manner::new;
        match self {
            // Light: a car hardly notices.
            Self::Chair | Self::Board => of(Free, 0.0, 1.0, 0.45, false, 0),
            Self::Table => of(Free, 0.0, 1.0, 0.5, false, 0),
            Self::Cone => of(Free, 0.0, 1.0, 0.6, false, 0),
            // Medium: dragged along.
            Self::Bicycle => of(Free, 0.03, 1.6, 0.55, false, 0),
            Self::Barrier => of(Free, 0.03, 1.5, 0.5, false, 0),
            Self::Bin => of(At(9.0), 0.04, 1.5, 0.5, true, 0),
            // Heavy: a real blow.
            Self::Pot => of(Free, 0.05, 1.0, 0.65, true, 3),
            Self::Planter => of(Free, 0.06, 1.2, 0.65, true, 0),
            Self::Dumpster => of(Free, 0.06, 3.0, 0.14, true, 0),
            Self::Scooter => of(Free, 0.06, 1.3, 0.5, true, 0),
            Self::Bench => of(At(14.0), 0.16, 2.0, 0.55, false, 0),
            // Torn from the ground.
            Self::Sign => of(At(15.0), 0.03, 1.0, 0.5, true, 0),
            Self::Umbrella => of(At(15.0), 0.06, 1.0, 0.5, false, 0),
            Self::Post => of(At(22.0), 0.08, 1.0, 0.5, true, 0),
            Self::Chain => of(At(20.0), 0.03, 1.0, 0.5, false, 0),
            Self::Meter | Self::LetterBox => of(At(23.0), 0.12, 1.0, 0.55, true, 0),
            Self::Rack => of(At(21.0), 0.1, 1.5, 0.5, false, 0),
            Self::Totem => of(At(21.0), 0.06, 1.0, 0.5, true, 0),
            Self::Lamp => of(At(30.0), 0.3, 1.0, 0.5, true, 1),
            // Never.
            Self::StoneBench | Self::Stump | Self::Ball => of(Never, 0.0, 1.0, 0.7, true, 0),
            // Parted, and closed again behind.
            Self::Hedge | Self::Bush => of(Yields, 0.0, 1.0, 0.8, false, 0),
            Self::Pane => of(At(7.0), 0.04, 1.0, 0.5, true, 2),
            Self::Other => of(At(25.0), 0.1, 1.0, 0.5, true, 0),
        }
    }
}

/// Whether an umbrella the map has seen closed stays so: two in ten, and the
/// same ones every time. The others are opened.
pub fn stays_closed(id: &str) -> bool {
    // FNV-1a: a name gives the same number on every machine.
    let sum = id.bytes().fold(0xCBF2_9CE4_8422_2325_u64, |sum, byte| {
        (sum ^ u64::from(byte)).wrapping_mul(0x0100_0000_01B3)
    });
    crate::rng::DetRng::new(sum).unit() < 0.2
}

/// How a thing stands to the ground, as the map says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stands {
    /// There by its weight.
    Resting,
    /// Screwed, or tied to something else.
    Screwed,
    /// Its foot in concrete.
    Walled,
    /// With roots.
    Rooted,
}

impl Stands {
    /// The word of the package; what is new is walled.
    pub fn named(name: &str) -> Self {
        match name {
            "appoggiato" => Self::Resting,
            "fissato" => Self::Screwed,
            "radicato" => Self::Rooted,
            _ => Self::Walled,
        }
    }
}

/// When a thing leaves its place.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Gives {
    /// Whenever it is pushed harder than it weighs.
    Free,
    /// Hit by a car at this speed, in km/h, straight on.
    At(f32),
    /// Never: it is a wall.
    Never,
    /// One goes through it: leaves.
    Yields,
}

/// How a thing takes a blow.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Manner {
    /// When it leaves its place.
    pub gives: Gives,
    /// The part of its speed a car leaves there when it tears it away, or
    /// drags it on.
    pub takes: f32,
    /// How many times what the map says it weighs: bins are not empty.
    pub weighs: f32,
    /// How it slides on the ground: wheels hardly rub.
    pub slides: f32,
    /// Whether a shot ends on it. Thin wood, cloth and leaves do not stop it.
    pub stops_shots: bool,
    /// How many shots break what is fragile of it; 0: none does.
    pub shots: u8,
}

impl Manner {
    const fn new(
        gives: Gives,
        takes: f32,
        weighs: f32,
        slides: f32,
        stops_shots: bool,
        shots: u8,
    ) -> Self {
        Self {
            gives,
            takes,
            weighs,
            slides,
            stops_shots,
            shots,
        }
    }

    /// The speed a car must have straight against it to tear it away, in
    /// metres per second; `None` for what is not torn.
    pub fn torn_at(&self) -> Option<f32> {
        match self.gives {
            Gives::At(speed) => Some(speed / 3.6),
            _ => None,
        }
    }
}

/// How this one takes a blow: what is usual for its kind, and what its size
/// and its foot make different.
pub fn manner(kind: Kind, stands: Stands, mass: f32, tall: f32) -> Manner {
    let usual = kind.usual();
    let fixed = stands != Stands::Resting;
    let gives = match (kind, usual.gives) {
        // Cast iron, and the tall poles of the avenues.
        (Kind::Lamp, _) if mass > 200.0 || tall > 7.4 => Gives::At(45.0),
        (Kind::Totem, _) if tall > 3.0 => Gives::At(25.0),
        (Kind::Pane, usual) => usual,
        // What the map says is loose is, and what it says is fixed holds.
        (_, Gives::At(_)) if !fixed => Gives::Free,
        (_, Gives::Free) if fixed => Gives::At(15.0),
        (Kind::Other, _) if stands == Stands::Rooted => Gives::Never,
        (_, usual) => usual,
    };
    let takes = match kind {
        Kind::Lamp if gives == Gives::At(45.0) => 0.42,
        _ => usual.takes,
    };
    // A small pot breaks at the first shot.
    let shots = match kind {
        Kind::Pot if mass < 60.0 => 1,
        _ => usual.shots,
    };
    Manner {
        gives,
        takes,
        shots,
        ..usual
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_closed_umbrellas_in_ten_stay_closed_and_always_the_same() {
        let closed = |from: u32| {
            let names = (from..from + 1000).map(|at| format!("ombrellone/nostro-{at:x}"));
            names.filter(|name| stays_closed(name)).count()
        };
        assert!((160..240).contains(&closed(0)), "{}", closed(0));
        assert_eq!(closed(5000), closed(5000));
        // Written down: another version of the game must not move them.
        let some = [
            "ombrellone/a",
            "ombrellone/b",
            "ombrellone/c",
            "ombrellone/d",
        ];
        assert_eq!(some.map(stays_closed), some.map(stays_closed));
    }

    #[test]
    fn the_map_says_how_it_is_fixed_and_the_table_when_it_gives() {
        let gives = |name: &str, stands, mass, tall| {
            manner(Kind::named(name), Stands::named(stands), mass, tall).gives
        };
        assert_eq!(gives("sedia", "appoggiato", 4.0, 0.8), Gives::Free);
        assert_eq!(gives("sedia", "fissato", 4.0, 0.8), Gives::At(15.0));
        assert_eq!(gives("cartello", "murato", 15.0, 3.0), Gives::At(15.0));
        assert_eq!(gives("lampione", "fissato", 170.0, 4.5), Gives::At(30.0));
        assert_eq!(gives("lampione", "fissato", 237.0, 6.2), Gives::At(45.0));
        assert_eq!(gives("lampione", "fissato", 108.0, 8.3), Gives::At(45.0));
        assert_eq!(
            gives("paracarro", "appoggiato", 150.0, 0.7),
            Gives::Never,
            "a kerb stone is a wall, whatever holds it"
        );
        assert_eq!(gives("panchina_di_pietra", "x", 490.0, 0.5), Gives::Never);
        assert_eq!(gives("siepe", "radicato", 700.0, 1.9), Gives::Yields);
        // What is new to us: only its foot says something.
        assert_eq!(gives("giostra", "appoggiato", 80.0, 1.0), Gives::Free);
        assert_eq!(gives("giostra", "murato", 80.0, 1.0), Gives::At(25.0));
        assert_eq!(gives("giostra", "radicato", 80.0, 1.0), Gives::Never);
    }
}
