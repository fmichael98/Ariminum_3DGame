//! What a car, a body and a shot do to the things of the street, in numbers.

use glam::{Vec2, Vec3};

use crate::around::Around;
use crate::body::{Body, Moves, Stirred};
use crate::car::{Car, NOSE, Pedals};
use crate::event::ThingEvent;
use crate::fixtures::{self, Sample, sample};
use crate::math::{facing, to_plan, to_world};
use crate::rng::DetRng;
use crate::solid::Ray;
use crate::things::manners::BENDS_FROM;
use crate::units::{Axis, DT, TICK_RATE};
use crate::world::World;

const KMH: f32 = 1.0 / 3.6;

/// A car, what is around it and what happened.
struct Trial {
    world: World,
    car: Car,
    around: Around,
    events: Vec<ThingEvent>,
}

impl Trial {
    /// On a wide plain with these things, from a point to the north.
    fn new(things: &[Sample], from: Vec2) -> Self {
        Self::on(fixtures::plain(), things, from, 0.0)
    }

    fn on(world: World, things: &[Sample], from: Vec2, yaw: f32) -> Self {
        let world = fixtures::furnished(world, things);
        Self {
            car: Car::parked(&world, from, yaw),
            around: Around::default(),
            events: Vec::new(),
            world,
        }
    }

    fn step(&mut self, pedals: &Pedals) {
        self.car
            .step(&self.world, &mut self.around, pedals, &mut Vec::new());
        let eyes = [to_world(self.car.at(), 1.5)];
        let people = [self.car.at()];
        self.around
            .settle(&mut self.world, &people, &eyes, &mut self.events);
    }

    fn go(&mut self, pedals: &Pedals, seconds: f32) {
        for _ in 0..(seconds * TICK_RATE as f32) as u32 {
            self.step(pedals);
        }
    }

    fn speed(&self) -> f32 {
        self.car.velocity().length() / KMH
    }

    /// Where the middle of a thing is now, on the plan, and how high.
    fn middle(&self, which: u32) -> Vec3 {
        let things = self.world.things();
        let model = things.model(which).expect("a model");
        let part = things.is_away(which).and_then(|away| away.parts.first());
        let home = things.thing(which).expect("a thing").home();
        part.map_or(home, |part| part.frame).out(model.middle())
    }

    fn is_torn(&self, which: u32) -> bool {
        self.world
            .things()
            .is_away(which)
            .is_some_and(|one| one.torn)
    }

    fn is_bent(&self, which: u32) -> bool {
        let away = self.world.things().is_away(which);
        away.is_some_and(|one| !one.torn && one.bent.is_some())
    }
}

/// A car against one thing, straight on or off its middle, at a speed in
/// km/h: what is left of its speed just after, and the trial.
fn against(kind: &'static str, speed: f32, aside: f32) -> (f32, Trial) {
    let at = Vec2::new(aside, 8.0);
    let mut trial = Trial::new(&[sample(kind, at)], Vec2::ZERO);
    trial.car.launch(speed * KMH);
    let reached = |trial: &Trial| trial.car.at().y > 7.5;
    // Nobody brakes, and up to there it goes as fast as it should.
    let deep = match kind {
        "ombrellone" | "cartello" => 0.1,
        kind => sample(kind, at).size.z,
    };
    let before = |trial: &Trial| trial.car.at().y < 8.0 - NOSE - deep / 2.0 - 0.3;
    let mut steps = 0;
    while !reached(&trial) && trial.speed() > speed * 0.15 && steps < 600 {
        if before(&trial) {
            trial.car.launch(speed * KMH);
        } else {
            steps += 1;
        }
        trial.step(&Pedals::default());
    }
    // Rolling a few metres costs something by itself.
    let mut alone = Trial::new(&[], Vec2::ZERO);
    alone.car.launch(speed * KMH);
    for _ in 0..steps {
        alone.step(&Pedals::default());
    }
    (trial.speed() / alone.speed().max(0.1), trial)
}

#[test]
fn every_kind_gives_way_at_its_speed_and_not_before() {
    for (kind, torn_at) in [
        ("cestino", 9.0),
        ("panchina", 14.0),
        ("cartello", 15.0),
        ("ombrellone", 15.0),
        ("paletto", 22.0),
        ("rastrelliera", 21.0),
        ("parcometro", 23.0),
        ("cassetta_posta", 23.0),
        ("lampione", 30.0),
        ("lampione di ghisa", 45.0),
    ] {
        let (_, above) = against(kind, torn_at * 1.15, 0.0);
        assert!(above.is_torn(0), "{kind} holds at {} km/h", torn_at * 1.15);
        let (_, below) = against(kind, torn_at * 0.88, 0.0);
        assert!(below.is_bent(0), "{kind} at {} km/h", torn_at * 0.88);
        assert!(
            below.speed() < torn_at * 0.5,
            "{kind} stops it: {}",
            below.speed()
        );
        let (_, slow) = against(kind, torn_at * BENDS_FROM * 0.85, 0.0);
        let things = slow.world.things();
        assert!(things.is_away(0).is_none(), "{kind} does not feel it");
    }
}

#[test]
fn stones_never_move_at_any_speed() {
    for kind in ["paracarro", "sfera", "panchina_di_pietra"] {
        for speed in [20.0, 60.0, 130.0] {
            let (_, trial) = against(kind, speed, 0.0);
            assert!(trial.world.things().away().is_empty(), "{kind} at {speed}");
            assert!(
                trial.car.at().y < 8.0,
                "{kind} at {speed}: {}",
                trial.car.at()
            );
        }
    }
}

#[test]
fn a_blow_askew_counts_for_what_goes_against_the_thing() {
    // Along the side of the car a lamp is brushed, not hit.
    let (left, askew) = against("lampione", 45.0, 0.93);
    assert!(!askew.is_torn(0), "only brushed");
    assert!(left > 0.6, "{left}");
    let (_, straight) = against("lampione", 45.0, 0.5);
    assert!(straight.is_torn(0), "in full");
}

#[test]
fn a_sign_is_hardly_felt_a_lamp_takes_a_third_and_a_chair_nothing() {
    for (kind, speed, least, most) in [
        ("sedia", 40.0, 0.95, 1.01),
        ("tavolino", 40.0, 0.93, 1.01),
        ("cono", 40.0, 0.95, 1.01),
        ("lavagnetta", 40.0, 0.94, 1.01),
        ("bicicletta", 40.0, 0.82, 0.985),
        ("transenna", 40.0, 0.82, 0.985),
        ("cestino", 40.0, 0.82, 0.985),
        ("cartello", 40.0, 0.90, 0.99),
        ("ombrellone", 40.0, 0.82, 0.97),
        ("vaso", 40.0, 0.70, 0.93),
        ("panchina", 40.0, 0.65, 0.88),
        ("scooter", 40.0, 0.65, 0.92),
        ("cassonetto", 40.0, 0.65, 0.92),
        ("fioriera", 40.0, 0.55, 0.88),
        ("lampione", 50.0, 0.55, 0.75),
        ("lampione di ghisa", 70.0, 0.4, 0.65),
    ] {
        let (left, _) = against(kind, speed, 0.0);
        println!("{kind} at {speed} km/h leaves {left:.2} of the speed");
        assert!((least..most).contains(&left), "{kind}: {left}");
    }
}

#[test]
fn whatever_is_knocked_over_comes_to_rest_on_the_ground() {
    for kind in [
        "sedia",
        "tavolino",
        "cono",
        "lavagnetta",
        "bicicletta",
        "transenna",
        "cestino",
        "vaso",
        "fioriera",
        "cassonetto",
        "scooter",
        "panchina",
        "cartello",
        "ombrellone",
        "paletto",
        "parcometro",
        "rastrelliera",
        "cassetta_posta",
        "lampione",
    ] {
        for speed in [35.0, 90.0, 180.0] {
            let (_, mut trial) = against(kind, speed, 0.3);
            let mut highest = 0.0_f32;
            let mut steps = 0;
            let moves = |trial: &Trial| trial.around.moving().0 > 0;
            while moves(&trial) && steps < 15 * TICK_RATE {
                trial.step(&Pedals::foot(-0.3));
                highest = highest.max(trial.middle(0).y);
                steps += 1;
            }
            let tall = trial.world.things().model(0).expect("a model").tall();
            assert!(!moves(&trial), "{kind} at {speed} never rests");
            assert!(
                highest < 7.0 + tall,
                "{kind} at {speed} flies to {highest} m"
            );
            let middle = trial.middle(0);
            let far = to_plan(middle).length();
            assert!(
                (-0.3..tall).contains(&middle.y),
                "{kind} at {speed}: {middle}"
            );
            assert!(far < 170.0, "{kind} at {speed} ends {far} m away");
            // And there it stays: it does not tremble.
            trial.go(&Pedals::default(), 1.0);
            let moved = trial.middle(0).distance(middle);
            assert!(moved < 1e-3, "{kind} trembles by {moved}");
        }
    }
}

/// A car at 40 km/h against a rack, with something else right behind it.
fn through_a_rack(behind: &'static str, aside: f32) -> Trial {
    let things = [
        sample("rastrelliera", Vec2::new(0.0, 8.0)),
        sample(behind, Vec2::new(aside, 14.0)),
    ];
    let mut trial = Trial::new(&things, Vec2::ZERO);
    trial.car.launch(40.0 * KMH);
    trial.go(&Pedals::foot(0.3), 2.0);
    trial
}

#[test]
fn a_blow_goes_through_what_the_car_has_before_it() {
    for behind in ["cestino", "cartello", "paletto", "cassetta_posta"] {
        for aside in [-1.2, -0.7, 0.0, 0.7, 1.2] {
            let trial = through_a_rack(behind, aside);
            let (speed, at) = (trial.speed(), trial.car.at().y);
            println!("{behind} {aside}: {speed:.0} km/h, at {at:.1} m");
            assert!(trial.is_torn(0), "the rack");
            assert!(speed > 15.0, "{behind} at {aside} stops it: {speed} km/h");
            assert!(at > 14.0, "{behind} at {aside}: {at}");
        }
    }
    // A stone is a stone, whatever is in between.
    let stopped = through_a_rack("paracarro", 0.0);
    assert!(stopped.car.at().y < 14.0, "{}", stopped.car.at());
}

#[test]
fn a_lamp_that_falls_goes_dark_and_one_that_bends_does_not() {
    let (_, torn) = against("lampione", 45.0, 0.0);
    assert!(torn.is_torn(0) && !torn.world.things().is_lit(0));
    let glass = |event: &ThingEvent| matches!(event, ThingEvent::Shattered { thing: 0, .. });
    assert!(torn.events.iter().any(glass));
    let (_, bent) = against("lampione", 25.0, 0.0);
    assert!(bent.is_bent(0) && bent.world.things().is_lit(0));
}

#[test]
fn where_something_stood_one_walks_shoots_and_drives_through() {
    let (_, mut trial) = against("lampione", 45.0, 0.0);
    let at = Vec2::new(0.0, 8.0);
    trial.go(&Pedals::foot(0.5), 2.0);
    let mut body = Body::standing(&trial.world, Vec2::new(0.0, 6.5), 0.0);
    let ahead = Moves {
        forward: Axis::clamped(1.0),
        ..Moves::default()
    };
    for _ in 0..40 {
        body.step(&trial.world, &ahead, false, &mut Vec::new());
    }
    assert!(
        body.at().distance(at) > 0.5 && body.at().y > 8.5,
        "{}",
        body.at()
    );
    let built = trial.world.as_built();
    let ray = Ray::new(to_world(Vec2::new(0.0, 5.0), 1.0), Vec3::NEG_Z).expect("a ray");
    assert!(built.first_hit(&ray, 6.0).is_some());
    assert!(trial.world.first_hit(&ray, 6.0).is_none());
}

/// A day on foot among some things.
struct Stroll {
    world: World,
    body: Body,
    around: Around,
    events: Vec<ThingEvent>,
    heard: Vec<Stirred>,
}

impl Stroll {
    fn new(things: &[Sample], from: Vec2, yaw: f32) -> Self {
        let world = fixtures::furnished(fixtures::plain(), things);
        Self {
            body: Body::standing(&world, from, yaw),
            around: Around::default(),
            events: Vec::new(),
            heard: Vec::new(),
            world,
        }
    }

    fn step(&mut self, moves: &Moves) {
        self.body.step(&self.world, moves, false, &mut self.heard);
        self.around
            .live(&mut self.world, &[&self.body], &[], &mut self.events);
    }

    fn go(&mut self, moves: Moves, seconds: f32) {
        for _ in 0..(seconds * TICK_RATE as f32) as u32 {
            self.step(&moves);
        }
    }

    fn shoot(&mut self, from: Vec3, at: Vec3) {
        let ray = Ray::new(from, at - from).expect("a ray");
        let mut met: Vec<_> = self.world.things().pierced(&ray, 50.0);
        met.extend(
            self.world
                .first_hit(&ray, 50.0)
                .filter(|hit| hit.of.is_some()),
        );
        let shots: Vec<_> = met.into_iter().map(|hit| (ray, hit)).collect();
        self.around
            .live(&mut self.world, &[&self.body], &shots, &mut self.events);
    }

    fn middle(&self, which: u32) -> Vec3 {
        let things = self.world.things();
        let middle = things.model(which).expect("a model").middle();
        things.frame(which, 0).expect("it is there").out(middle)
    }
}

const AHEAD: fn(f32) -> Moves = |forward| Moves {
    forward: Axis::clamped(forward),
    ..Moves::default()
};

#[test]
fn walking_against_a_chair_moves_it_and_a_bin_goes_slowly() {
    let went = |kind| {
        let things = [sample(kind, Vec2::new(0.0, 2.0))];
        let mut stroll = Stroll::new(&things, Vec2::ZERO, 0.0);
        stroll.go(AHEAD(1.0), 3.0);
        let went = to_plan(stroll.middle(0)).distance(Vec2::new(0.0, 2.0));
        println!("{kind}: pushed {went:.2} m in about two seconds and a half");
        (went, stroll)
    };
    let (chair, stroll) = went("sedia");
    assert!(chair > 1.5, "{chair}");
    assert!(
        stroll.body.at().y > 2.5,
        "and one goes on: {}",
        stroll.body.at()
    );
    let (bin, _) = went("cassonetto");
    assert!((0.4..chair).contains(&bin), "{bin}");
    assert!(went("vaso").0 < 0.15 && went("fioriera").0 < 0.15);
    let (_, bench) = went("panchina");
    assert!(bench.world.things().away().is_empty() && bench.body.at().y < 1.6);
}

#[test]
fn one_walks_on_an_open_umbrella_with_its_slope_and_under_it() {
    let things = [sample("ombrellone", Vec2::new(0.0, 5.0))];
    let mut stroll = Stroll::new(&things, Vec2::new(0.9, 2.0), 0.0);
    // Under it: only the pole stops.
    stroll.go(AHEAD(1.0), 1.5);
    assert!(stroll.body.at().y > 7.0 && stroll.body.feet() < 0.01);
    let world = &stroll.world;
    let high = |x: f32, y: f32| world.footing(Vec2::new(x, y), 2.6).height;
    let (edge, tip) = (2.78 - 0.56, 2.78 - 0.08);
    assert!((high(0.0, 3.51) - edge).abs() < 0.01, "{}", high(0.0, 3.51));
    assert!((high(0.0, 4.25) - f32::midpoint(edge, tip)).abs() < 0.01);
    assert!(high(0.0, 3.4) < 0.01, "beside it there is nothing");
    // On it, across.
    let world = stroll.world.clone();
    let mut up = Body::standing(&world, Vec2::new(-1.3, 5.2), -1.57);
    up.lift(2.4);
    let mut heights = Vec::new();
    for _ in 0..50 {
        up.step(&world, &AHEAD(0.6), false, &mut Vec::new());
        heights.push(up.feet());
    }
    let most = heights.iter().copied().fold(0.0, f32::max);
    assert!(most > 2.55 && !up.is_airborne(), "{most}");
    for two in heights[10..].windows(2) {
        assert!((two[0] - two[1]).abs() < 0.06, "it is a slope: {two:?}");
    }
}

#[test]
fn who_is_on_an_umbrella_that_is_torn_away_falls() {
    let things = [sample("ombrellone", Vec2::new(0.0, 8.0))];
    let mut trial = Trial::new(&things, Vec2::ZERO);
    let mut up = Body::standing(&trial.world, Vec2::new(0.9, 8.6), 0.0);
    up.lift(2.5);
    for _ in 0..30 {
        up.step(&trial.world, &Moves::default(), false, &mut Vec::new());
    }
    assert!(up.feet() > 2.2, "{}", up.feet());
    trial.car.launch(40.0 * KMH);
    for _ in 0..120 {
        trial.step(&Pedals::default());
        up.step(&trial.world, &Moves::default(), false, &mut Vec::new());
    }
    assert!(trial.is_torn(0) && up.feet() < 0.6, "{}", up.feet());
    // Its foot stays where it was, and two parts lie about.
    let things = trial.world.things();
    assert_eq!(
        things.frame(0, 0),
        Some(things.thing(0).expect("it").home())
    );
    assert_eq!(things.is_away(0).expect("torn").parts.len(), 2);
}

#[test]
fn a_light_table_tips_over_under_who_stands_on_its_edge() {
    let stand = |off: Vec2| {
        let things = [sample("tavolino", Vec2::ZERO)];
        let mut stroll = Stroll::new(&things, off, 0.0);
        stroll.body.lift(1.0);
        stroll.go(Moves::default(), 2.5);
        stroll
    };
    let middle = stand(Vec2::ZERO);
    assert!(
        (middle.body.feet() - 0.74).abs() < 0.03,
        "{}",
        middle.body.feet()
    );
    assert!(middle.world.things().away().is_empty());
    let edge = stand(Vec2::new(0.27, 0.0));
    let turn = edge.world.things().frame(0, 0).expect("it is there").turn;
    assert!(turn.up().y < 0.5, "it has turned over: {}", turn.up());
    assert!(edge.body.feet() < 0.74);
}

#[test]
fn benches_bins_and_planters_bear_somebody() {
    for (kind, high) in [("panchina", 0.48), ("cassonetto", 1.36), ("fioriera", 1.3)] {
        let things = [sample(kind, Vec2::ZERO)];
        let mut stroll = Stroll::new(&things, Vec2::new(0.1, 0.1), 0.0);
        stroll.body.lift(2.0);
        stroll.go(Moves::default(), 2.0);
        assert!((stroll.body.feet() - high).abs() < 0.02, "{kind}");
    }
}

#[test]
fn a_shot_knocks_what_is_light_and_breaks_what_is_fragile() {
    let from = Vec3::new(0.0, 1.5, 6.0);
    let mut stroll = Stroll::new(&[sample("sedia", Vec2::ZERO)], Vec2::new(0.0, -6.0), 0.0);
    stroll.shoot(from, Vec3::new(0.0, 0.7, 0.0));
    stroll.go(Moves::default(), 1.5);
    let moved = stroll.middle(0).with_y(0.0).length();
    assert!(moved > 0.1, "{moved}");
    // The glass of a lamp goes at once, and its pole stays.
    let mut stroll = Stroll::new(&[sample("lampione", Vec2::ZERO)], Vec2::new(0.0, -6.0), 0.0);
    stroll.shoot(from, Vec3::new(0.0, 4.3, 0.0));
    let things = stroll.world.things();
    assert!(!things.is_lit(0) && !things.is_away(0).expect("hit").torn);
    assert_eq!(
        things.frame(0, 0),
        Some(things.thing(0).expect("it").home())
    );
    let glass = |event: &&ThingEvent| matches!(event, ThingEvent::Shattered { .. });
    assert_eq!(stroll.events.iter().filter(glass).count(), 1);
    // A pot holds two, and a pane one.
    for (kind, holds) in [("vaso", 2), ("vetrata", 1)] {
        let mut stroll = Stroll::new(&[sample(kind, Vec2::ZERO)], Vec2::new(0.0, -6.0), 0.0);
        for shot in 0..=holds {
            let torn = |one: &Stroll| one.world.things().frame(0, 0).is_none();
            assert!(!torn(&stroll), "{kind} after {shot}");
            stroll.shoot(from, Vec3::new(0.0, 0.3, 0.0));
            stroll.go(Moves::default(), 0.1);
            assert_eq!(torn(&stroll), shot == holds, "{kind} after {}", shot + 1);
        }
    }
}

#[test]
fn thin_things_and_cloth_let_a_shot_by_and_bins_and_stones_do_not() {
    for (kind, stops) in [
        ("sedia", false),
        ("panchina", false),
        ("lavagnetta", false),
        ("siepe", false),
        ("cassonetto", true),
        ("paracarro", true),
        ("vaso", true),
        ("vetrata", true),
    ] {
        let world = fixtures::furnished(fixtures::plain(), &[sample(kind, Vec2::ZERO)]);
        let (from, to) = (Vec3::new(0.0, 0.3, 5.0), Vec3::new(0.0, 0.3, -5.0));
        assert_eq!(!world.is_clear(from, to), stops, "{kind}");
    }
}

#[test]
fn a_hedge_slows_who_goes_through_it_on_foot_and_by_car() {
    let things = [Sample {
        yaw: 1.57,
        ..sample("siepe", Vec2::new(0.0, 3.0))
    }];
    let mut through = Stroll::new(&things, Vec2::ZERO, 0.0);
    let mut beside = Stroll::new(&[], Vec2::ZERO, 0.0);
    through.go(AHEAD(1.0), 1.0);
    beside.go(AHEAD(1.0), 1.0);
    let (slow, quick) = (through.body.at().y, beside.body.at().y);
    assert!(slow > 2.5 && slow < quick - 0.3, "{slow} {quick}");
    let (left, trial) = against("siepe", 50.0, 0.0);
    assert!(
        left < 0.99 && trial.world.things().away().is_empty(),
        "{left}"
    );
}

#[test]
fn nothing_comes_back_under_somebody_s_eyes_nor_on_somebody() {
    let things = [sample("sedia", Vec2::new(0.0, 8.0))];
    let mut trial = Trial::new(&things, Vec2::ZERO);
    trial.car.launch(40.0 * KMH);
    trial.go(&Pedals::default(), 1.0);
    trial.go(&Pedals::default(), 30.0);
    assert!(trial.is_torn(0), "in full view it stays where it is");
    let mut events = Vec::new();
    // Far away, and nobody where it was.
    let far = [to_world(Vec2::new(0.0, -400.0), 1.5)];
    let there = [Vec2::new(0.5, 8.0)];
    for _ in 0..30 {
        trial
            .around
            .settle(&mut trial.world, &there, &far, &mut events);
    }
    assert!(trial.is_torn(0), "somebody is standing there");
    let away = [Vec2::new(0.0, -400.0)];
    for _ in 0..30 {
        trial
            .around
            .settle(&mut trial.world, &away, &far, &mut events);
    }
    assert!(trial.world.things().away().is_empty());
    assert!(events.contains(&ThingEvent::Back { thing: 0 }));
}

#[test]
fn a_bar_is_driven_through_without_being_held() {
    let bar = fixtures::bar(Vec2::new(-5.0, 10.0), 4, 4);
    let mut trial = Trial::new(&bar, Vec2::ZERO);
    trial.car.launch(50.0 * KMH);
    let mut slowest = f32::MAX;
    for _ in 0..3 * TICK_RATE {
        trial.step(&Pedals::foot(1.0));
        slowest = slowest.min(trial.speed());
        let up = trial.car.turn().up().y;
        assert!(up > 0.97, "a table turns it over: {up}");
    }
    let (_, most) = trial.around.moving();
    println!("{most} things moving at once, never slower than {slowest:.0} km/h");
    assert!(most > 12 && slowest > 20.0, "{most} {slowest}");
    assert!(trial.car.at().y > 30.0, "{}", trial.car.at());
}

#[test]
fn a_car_is_never_held_by_something_loose() {
    // A bin between the car and a wall that nothing moves.
    let mut things = vec![sample("cassonetto", Vec2::new(0.0, 4.0))];
    for east in -4..=4 {
        things.push(sample(
            "panchina_di_pietra",
            Vec2::new(east as f32 * 1.9, 6.0),
        ));
    }
    let mut trial = Trial::new(&things, Vec2::ZERO);
    trial.go(&Pedals::foot(0.6), 6.0);
    let bin = trial.middle(0);
    assert!(bin.y > -0.2 && bin.y < 3.0, "{bin}");
    let at = trial.car.at();
    trial.go(&Pedals::foot(-0.8), 4.0);
    assert!(trial.car.at().distance(at) > 5.0, "and it gets away again");
}

#[test]
fn the_same_way_gives_the_same_wreck() {
    let drive = || {
        let bar = fixtures::bar(Vec2::new(-5.0, 10.0), 3, 3);
        let mut trial = Trial::new(&bar, Vec2::ZERO);
        trial.car.launch(60.0 * KMH);
        let mut rng = DetRng::new(5);
        for _ in 0..4 * TICK_RATE {
            let pedals = Pedals {
                steer: Axis::clamped(rng.between(-1.0, 1.0)),
                ..Pedals::foot(0.5)
            };
            trial.step(&pedals);
        }
        (trial.car.at(), trial.world.things().away().clone())
    };
    let (one, other) = (drive(), drive());
    assert_eq!(one, other);
    assert!(one.1.len() > 3);
}

#[test]
fn a_minute_among_everything() {
    drive_among_everything(1);
}

/// `cargo test --release -p game-domain -- --ignored --nocapture half_an_hour`
#[test]
#[ignore = "it takes five minutes"]
fn half_an_hour_among_everything() {
    drive_among_everything(30);
}

/// A town of everything there is, and so many minutes in it: nothing flies for
/// ever, sinks, trembles, nor holds the car.
fn drive_among_everything(minutes: u32) {
    let kinds = [
        "sedia",
        "tavolino",
        "cono",
        "lavagnetta",
        "bicicletta",
        "transenna",
        "cestino",
        "vaso",
        "fioriera",
        "cassonetto",
        "scooter",
        "panchina",
        "cartello",
        "ombrellone",
        "paletto",
        "parcometro",
        "rastrelliera",
        "cassetta_posta",
        "lampione",
        "lampione di ghisa",
        "paracarro",
        "sfera",
        "siepe",
        "panchina_di_pietra",
        "vetrata",
    ];
    let mut rng = DetRng::new(77);
    let mut things = Vec::new();
    for row in 0..14 {
        for column in 0..14 {
            let corner = Vec2::new(column as f32, row as f32) * 11.0 - 77.0;
            let kind = kinds[rng.below(kinds.len()).unwrap_or(0)];
            let off = Vec2::new(rng.between(0.0, 6.0), rng.between(0.0, 6.0));
            things.push(Sample {
                yaw: rng.between(-3.0, 3.0),
                ..sample(kind, corner + off)
            });
        }
    }
    things.extend(fixtures::bar(Vec2::new(85.0, -20.0), 5, 5));
    let mut trial = Trial::new(&things, Vec2::new(-90.0, -90.0));
    let (mut still, mut longest, mut homes) = (0_u32, 0_u32, 0);
    let mut moving = vec![0_u32; things.len()];
    let mut goal = Vec2::ZERO;
    let mut pedals = Pedals::default();
    let mut before = trial.car.at();
    for step in 0..minutes * 60 * TICK_RATE {
        if step % (3 * TICK_RATE) == 0 || trial.car.at().distance(goal) < 6.0 {
            goal = Vec2::new(rng.between(-85.0, 100.0), rng.between(-85.0, 85.0));
        }
        let way = goal - trial.car.at();
        let ahead = facing(trial.car.yaw());
        let aside = ahead.perp_dot(way.normalize_or_zero());
        // Held by a stone for two seconds, one backs, as anybody would.
        let backs = still > 2 * TICK_RATE && still < 5 * TICK_RATE;
        let foot = if backs { -0.8 } else { 0.9 };
        pedals = Pedals {
            steer: Axis::clamped(if backs { aside } else { -aside } * 1.6),
            ..Pedals::foot(foot)
        };
        trial.step(&pedals);
        still = if trial.car.velocity().length() < 0.5 {
            still + 1
        } else if backs && trial.car.at().distance(before) < 2.5 {
            still
        } else {
            before = trial.car.at();
            0
        };
        longest = longest.max(still);
        for (which, away) in trial.world.things().away() {
            let count = &mut moving[*which as usize];
            *count = if away.moves() { *count + 1 } else { 0 };
            assert!(*count < 25 * TICK_RATE, "{which} never rests");
            for part in &away.parts {
                let place = part.frame.place;
                assert!(place.is_finite() && place.y < 25.0, "{place}");
                let low = part.outline.as_ref().map_or(0.0, |line| line.low);
                assert!(low > -0.9, "{which} sinks to {low}");
                assert!(part.velocity.length() < 45.0);
            }
        }
        homes += trial
            .events
            .drain(..)
            .filter(|event| matches!(event, ThingEvent::Back { .. }))
            .count();
    }
    let (_, most) = trial.around.moving();
    println!("{homes} went home, {most} moved at once, held for {longest} steps at most");
    assert!(longest < 12 * TICK_RATE, "held for {longest} steps");
    assert!(
        pedals != Pedals::default() && homes >= minutes as usize / 2,
        "{homes}"
    );
}

#[test]
fn steps_are_the_same_whatever_the_screen_does() {
    // The screen only says how many steps go by between two pictures.
    let drive = |frames: f32| {
        let bar = fixtures::bar(Vec2::new(-5.0, 10.0), 2, 3);
        let mut trial = Trial::new(&bar, Vec2::ZERO);
        trial.car.launch(50.0 * KMH);
        let (mut owed, mut steps) = (0.0_f32, 0);
        while steps < 3 * TICK_RATE {
            owed += 1.0 / frames;
            while owed >= DT && steps < 3 * TICK_RATE {
                trial.step(&Pedals::foot(0.4));
                owed -= DT;
                steps += 1;
            }
        }
        (trial.car.at(), trial.world.things().away().clone())
    };
    let sixty = drive(60.0);
    assert_eq!(drive(30.0), sixty);
    assert_eq!(drive(144.0), sixty);
}
