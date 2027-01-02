//! How it drives, in numbers.

use super::tuning::{Knob, Preset, Tuning};
use super::tyres::BACKWARDS;
use super::*;
use crate::fixtures;
use crate::math::atan2;
use crate::units::TICK_RATE;

/// A car with what is around it.
pub(super) struct Trial {
    pub(super) car: Car,
    around: Around,
}

impl core::ops::Deref for Trial {
    type Target = Car;

    fn deref(&self) -> &Car {
        &self.car
    }
}

impl Trial {
    pub(super) fn parked(world: &World, at: Vec2, yaw: f32) -> Self {
        Self {
            car: Car::parked(world, at, yaw),
            around: Around::default(),
        }
    }

    pub(super) fn step(&mut self, world: &World, pedals: &Pedals, bumps: &mut Vec<Bump>) {
        self.car.step(world, &mut self.around, pedals, bumps);
    }
}

pub(super) const KMH: f32 = 1.0 / 3.6;

fn drive(world: &World, car: &mut Trial, pedals: Pedals, seconds: f32) -> Vec<Bump> {
    let mut bumps = Vec::new();
    for _ in 0..(seconds * TICK_RATE as f32) as u32 {
        car.step(world, &pedals, &mut bumps);
    }
    bumps
}

pub(super) fn gas(gas: f32) -> Pedals {
    Pedals::foot(gas)
}

pub(super) fn steer(gas: f32, steer: f32) -> Pedals {
    Pedals {
        steer: Axis::clamped(steer),
        ..Pedals::foot(gas)
    }
}

/// Steps until something is true, in seconds.
pub(super) fn until(
    world: &World,
    car: &mut Trial,
    pedals: Pedals,
    mut done: impl FnMut(&Car) -> bool,
) -> f32 {
    let mut steps = 0;
    while !done(car) && steps < 60 * TICK_RATE {
        car.step(world, &pedals, &mut Vec::new());
        steps += 1;
    }
    steps as f32 / TICK_RATE as f32
}

#[test]
fn it_stands_still_until_somebody_drives() {
    let world = fixtures::plain();
    let mut car = Trial::parked(&world, Vec2::ZERO, 0.0);
    let bumps = drive(&world, &mut car, Pedals::default(), 3.0);
    assert_eq!((car.at(), car.velocity()), (Vec2::ZERO, Vec2::ZERO));
    assert!(car.height().abs() < 0.01 && car.pitch().abs() < 0.005);
    assert!(bumps.is_empty() && car.wheels().iter().all(Wheel::is_down));
}

#[test]
fn it_goes_and_stops_like_a_car() {
    let world = fixtures::plain();
    let mut car = Trial::parked(&world, Vec2::new(0.0, -2000.0), 0.0);
    let hundred = until(&world, &mut car, gas(1.0), |car| car.speed() >= 100.0 * KMH);
    assert!((4.0..7.0).contains(&hundred), "0-100 in {hundred} s");
    let from = car.at();
    until(&world, &mut car, gas(-1.0), |car| car.speed() < 0.5);
    let braked = car.at().distance(from);
    assert!((26.5..30.0).contains(&braked), "100-0 in {braked} m");
    drive(&world, &mut car, gas(1.0), 45.0);
    let top = car.speed() / KMH;
    // The real one does 185.
    assert!((180.0..188.0).contains(&top), "{top} km/h");
    assert!(car.at().x.abs() < 0.5, "straight");
    assert_eq!(car.gear().0, 5);
}

#[test]
fn it_backs_with_the_pedal_that_brakes() {
    let world = fixtures::plain();
    let mut car = Trial::parked(&world, Vec2::ZERO, 0.0);
    drive(&world, &mut car, gas(-1.0), 5.0);
    assert!(car.is_reversing() && car.speed() > -BACKWARDS - 0.5);
    assert!(car.at().y < -15.0);
}

#[test]
fn it_turns_in_a_street_and_does_not_spin() {
    let world = fixtures::plain();
    // Slowly, all the way round: a circle of seven metres or so.
    let mut car = Trial::parked(&world, Vec2::ZERO, 0.0);
    let (mut low, mut high) = (Vec2::MAX, Vec2::MIN);
    for _ in 0..30 * TICK_RATE {
        let gas = if car.speed() < 2.5 { 0.3 } else { 0.0 };
        car.step(&world, &steer(gas, 1.0), &mut Vec::new());
        (low, high) = (low.min(car.at()), high.max(car.at()));
    }
    let wide = (high - low).max_element();
    assert!((6.0..9.0).contains(&wide), "{wide} m from side to side");
    assert!(high.x > 5.0, "to the right");
    // Fast, the wheel thrown to one side: it turns, and stays on its way.
    for speed in [50.0, 90.0, 130.0] {
        let mut car = Trial::parked(&world, Vec2::new(0.0, -1500.0), 0.0);
        until(&world, &mut car, gas(1.0), |car| car.speed() >= speed * KMH);
        let mut worst = 0.0_f32;
        for _ in 0..3 * TICK_RATE {
            car.step(&world, &steer(0.4, 1.0), &mut Vec::new());
            let aside = car.velocity().dot(right_of(facing(car.yaw())));
            worst = worst.max(atan2(aside.abs(), car.speed()));
        }
        assert!(worst < 0.35, "{speed} km/h: {worst} rad sideways");
        // Front tyres at their limit, and no more than half the gas: a good
        // part of the speed goes in the bend, as in a real one.
        assert!(car.speed() > 6.0, "{speed} km/h: {} m/s", car.speed());
    }
}

/// The way it goes round with the wheel all over at a steady speed.
fn bend(speed: f32) -> f32 {
    let world = fixtures::plain();
    let mut car = Trial::parked(&world, Vec2::new(0.0, -1500.0), 0.0);
    until(&world, &mut car, gas(1.0), |car| car.speed() >= speed * KMH);
    let (mut turned, mut gone) = (0.0, 0.0);
    for step in 0..2 * TICK_RATE {
        let (before, from) = (car.yaw(), car.at());
        let gas = if car.speed() < speed * KMH { 0.6 } else { 0.0 };
        car.step(&world, &steer(gas, 1.0), &mut Vec::new());
        if step > TICK_RATE / 2 {
            turned += wrap_angle(before - car.yaw());
            gone += car.at().distance(from);
        }
    }
    gone / turned
}

#[test]
fn it_takes_the_corners_of_an_old_town() {
    for (speed, widest) in [(20.0, 4.5), (30.0, 6.5), (50.0, 16.0), (80.0, 41.0)] {
        let radius = bend(speed);
        assert!((3.0..widest).contains(&radius), "{speed} km/h: {radius} m");
    }
}

#[test]
fn the_hand_brake_turns_it_round_and_let_go_it_drives_on() {
    let world = fixtures::plain();
    let mut car = Trial::parked(&world, Vec2::ZERO, 0.0);
    until(&world, &mut car, gas(1.0), |car| car.speed() >= 60.0 * KMH);
    let pedals = Pedals {
        hand_brake: true,
        ..steer(0.0, 1.0)
    };
    let (mut slid, mut turned) = (0.0_f32, 0.0);
    let mut go = |car: &mut Trial, pedals: &Pedals, steps: u32| {
        for _ in 0..steps {
            let before = car.yaw();
            car.step(&world, pedals, &mut Vec::new());
            turned -= wrap_angle(car.yaw() - before);
            slid = slid.max(car.sliding());
        }
        turned
    };
    // The corner of a street, to the right.
    let corner = go(&mut car, &pedals, TICK_RATE * 7 / 10);
    assert!((0.7..1.7).contains(&corner), "{corner}");
    let after = go(&mut car, &gas(1.0), TICK_RATE);
    assert!((1.0..2.0).contains(&after), "{after}");
    assert!(slid > 0.5);
    let aside = car.velocity().dot(right_of(facing(car.yaw())));
    assert!(aside.abs() < 0.5 && car.speed() > 30.0 * KMH, "{aside}");
}

/// How fast it turns to the right.
fn turning(car: &Car) -> f32 {
    -car.mass.spin.y
}

#[test]
fn a_key_is_not_a_jerk_and_let_go_it_goes_straight() {
    let world = fixtures::plain();
    for speed in [30.0, 60.0, 90.0, 130.0] {
        let mut car = Trial::parked(&world, Vec2::new(0.0, -1500.0), 0.0);
        until(&world, &mut car, gas(1.0), |car| car.speed() >= speed * KMH);
        let key = |side: f32| Pedals {
            by: By::Keys,
            ..steer(0.3, side)
        };
        drive(&world, &mut car, key(1.0), 0.1);
        let early = turning(&car);
        drive(&world, &mut car, key(1.0), 0.6);
        let late = turning(&car);
        assert!(early < late * 0.4, "{speed} km/h: {early} of {late}");
        drive(&world, &mut car, key(0.0), 0.4);
        assert!(
            turning(&car).abs() < late * 0.12,
            "{speed} km/h: it goes on"
        );
    }
}

#[test]
fn braking_it_keeps_its_line() {
    let world = fixtures::plain();
    for speed in [50.0, 90.0, 130.0] {
        // Just out of a bend, still leaning: the hands are straight.
        let mut car = Trial::parked(&world, Vec2::new(0.0, -1500.0), 0.0);
        until(&world, &mut car, gas(1.0), |car| car.speed() >= speed * KMH);
        drive(&world, &mut car, steer(0.0, 0.5), 0.3);
        drive(&world, &mut car, steer(0.0, 0.0), 0.15);
        let before = car.yaw();
        until(&world, &mut car, gas(-1.0), |car| car.speed() < 1.0);
        let turned = wrap_angle(car.yaw() - before);
        assert!(turned.abs() < 0.06, "{speed} km/h: {turned} rad");
    }
}

#[test]
fn braking_in_a_bend_it_still_turns_and_the_tail_stays_behind() {
    let world = fixtures::plain();
    let pedals = [
        (50.0, 1.0),
        (100.0, 1.0),
        (140.0, 1.0),
        (100.0, 0.5),
        (140.0, 0.5),
    ];
    for (speed, brake) in pedals {
        let mut car = Trial::parked(&world, Vec2::new(0.0, -1500.0), 0.0);
        until(&world, &mut car, gas(1.0), |car| car.speed() >= speed * KMH);
        let before = car.yaw();
        let mut worst = 0.0_f32;
        while car.speed() > 3.0 {
            car.step(&world, &steer(-brake, 0.6), &mut Vec::new());
            let aside = car.velocity().dot(right_of(facing(car.yaw())));
            worst = worst.max(atan2(aside.abs(), car.speed()));
        }
        assert!(worst < 0.3, "{speed} km/h: {worst} rad sideways");
        assert!(wrap_angle(before - car.yaw()) > 0.5);
    }
}

#[test]
fn a_street_corner_takes_little_more_than_a_second() {
    let world = fixtures::plain();
    let mut car = Trial::parked(&world, Vec2::new(0.0, -1500.0), 0.0);
    until(&world, &mut car, gas(1.0), |car| car.speed() >= 50.0 * KMH);
    let before = car.yaw();
    drive(&world, &mut car, steer(0.3, 1.0), 0.1);
    assert!(turning(&car) > 0.5, "it answers at once: {}", turning(&car));
    drive(&world, &mut car, steer(0.3, 1.0), 1.05);
    let turned = wrap_angle(before - car.yaw());
    assert!(turned > 1.4, "{turned} rad");
}

#[test]
fn one_sees_the_wheels_turned() {
    let world = fixtures::plain();
    for (speed, least) in [(5.0, 0.6), (50.0, 0.5), (120.0, 0.4)] {
        let mut car = Trial::parked(&world, Vec2::new(0.0, -1500.0), 0.0);
        until(&world, &mut car, gas(1.0), |car| car.speed() >= speed * KMH);
        drive(&world, &mut car, steer(0.3, 1.0), 0.3);
        let seen = car.towards(&car, 0.0).steer;
        assert!(seen > least, "{speed} km/h: {seen}");
    }
}

#[test]
fn from_side_to_side_it_does_not_swing_out() {
    let world = fixtures::plain();
    let mut car = Trial::parked(&world, Vec2::new(0.0, -1500.0), 0.0);
    until(&world, &mut car, gas(1.0), |car| car.speed() >= 80.0 * KMH);
    let mut worst = 0.0_f32;
    for step in 0..5 * TICK_RATE {
        let side = if step / 40 % 2 == 0 { 1.0 } else { -1.0 };
        car.step(&world, &steer(0.5, side), &mut Vec::new());
        let aside = car.velocity().dot(right_of(facing(car.yaw())));
        worst = worst.max(atan2(aside.abs(), car.speed()));
    }
    assert!(worst < 0.12, "{worst} rad sideways");
    // Throwing it about costs speed, more than half the gas gives back.
    assert!(car.speed() > 60.0 * KMH, "{} km/h", car.speed() / KMH);
}

#[test]
fn it_changes_gear_once_and_not_back_and_forth() {
    let world = fixtures::plain();
    let mut car = Trial::parked(&world, Vec2::new(0.0, -1500.0), 0.0);
    let (mut changes, mut before) = (0, car.gear().0);
    // As long as it takes a real one to get to the end of fourth.
    for _ in 0..18 * TICK_RATE {
        car.step(&world, &gas(1.0), &mut Vec::new());
        changes += usize::from(car.gear().0 != before);
        before = car.gear().0;
    }
    assert_eq!((changes, before), (4, 5));
    // At the pace of a town it does not stay in first.
    let mut calm = Trial::parked(&world, Vec2::new(0.0, -1500.0), 0.0);
    for _ in 0..20 * TICK_RATE {
        let foot = if calm.speed() < 40.0 * KMH { 0.4 } else { 0.0 };
        calm.step(&world, &gas(foot), &mut Vec::new());
    }
    assert!(
        calm.gear().0 >= 2 && calm.gear().1 < 0.7,
        "{:?}",
        calm.gear()
    );
    until(&world, &mut car, gas(-1.0), |car| car.speed() < 1.0);
    assert_eq!(car.gear().0, 1);
}

#[test]
fn a_hedge_only_slows_it() {
    let world = fixtures::world();
    let from = fixtures::HEDGE_AT - Vec2::new(12.0, 0.0);
    let mut car = Trial::parked(&world, from, -core::f32::consts::FRAC_PI_2);
    let mut brushed = false;
    let mut bumps = Vec::new();
    for _ in 0..3 * TICK_RATE {
        car.step(&world, &gas(0.8), &mut bumps);
        brushed |= car.is_in_leaves();
    }
    assert!(brushed && car.at().x > fixtures::HEDGE_AT.x, "{}", car.at());
    assert!(!bumps.iter().any(|bump| matches!(bump, Bump::Wall(_))));
}

#[test]
fn walls_stop_it_and_are_heard() {
    let world = fixtures::world();
    // Towards the front of the house, from the west, head on and askew.
    for aside in [0.0, 0.5] {
        let yaw = -core::f32::consts::FRAC_PI_2 + aside;
        let mut car = Trial::parked(&world, Vec2::new(-12.0, -4.0 - aside * 14.0), yaw);
        let mut bumps = Vec::new();
        for _ in 0..6 * TICK_RATE {
            car.step(&world, &gas(1.0), &mut bumps);
            let nose = car.at() + facing(car.yaw()) * NOSE;
            // Askew it scrapes along, up to where the house ends.
            if nose.y > 7.5 {
                break;
            }
            assert!(nose.x < 10.15 && car.at().x < 10.0, "{nose}");
        }
        let hit = |bump: &Bump| matches!(bump, Bump::Wall(speed) if *speed > 4.0);
        assert!(bumps.iter().any(hit), "{bumps:?}");
    }
}

#[test]
fn a_step_shakes_it_and_a_slope_does_not_move_it() {
    let world = fixtures::slope(0.12);
    let mut car = Trial::parked(&world, Vec2::ZERO, 0.0);
    assert!(car.pitch() > 0.1);
    drive(&world, &mut car, Pedals::default(), 3.0);
    assert!(car.at().length() < 0.05, "{}", car.at());
    drive(&world, &mut car, gas(1.0), 3.0);
    assert!(car.at().y > 8.0 && car.height() > 0.9);
}

#[test]
fn the_same_pedals_give_the_same_road() {
    let world = fixtures::world();
    let run = || {
        let mut car = Trial::parked(&world, Vec2::new(-20.0, 0.0), 0.3);
        drive(&world, &mut car, steer(1.0, 0.4), 4.0);
        drive(&world, &mut car, steer(-1.0, -0.8), 2.0);
        car.car
    };
    assert_eq!(run(), run());
}

/// A road with a ramp ten metres long that goes up by a seventh, and ends.
fn ramp() -> World {
    fixtures::road(|at| {
        if (0.0..=10.0).contains(&at.y) {
            at.y * 0.15
        } else {
            0.0
        }
    })
}

fn flies(car: &Car) -> bool {
    car.wheels().iter().all(|wheel| !wheel.is_down())
}

#[test]
fn a_ramp_is_one_jump_and_a_landing_without_a_hop() {
    let world = ramp();
    for (speed, longest) in [(30.0, 0.35), (50.0, 0.55), (80.0, 0.75)] {
        let mut car = Trial::parked(&world, Vec2::new(0.0, -150.0), 0.0);
        let (mut jumps, mut before) = (Vec::new(), false);
        let (mut lands, mut settled) = (None, 0);
        for step in 0..2400 {
            let foot = if car.speed() < speed * KMH { 1.0 } else { 0.0 };
            car.step(&world, &gas(foot), &mut Vec::new());
            let now = flies(&car);
            match (before, now) {
                (false, true) => jumps.push(1),
                (true, true) => *jumps.last_mut().expect("it flies") += 1,
                (true, false) => lands = Some(step),
                _ => {}
            }
            before = now;
            if lands.is_some() && (car.height().abs() > 0.03 || car.pitch().abs() > 0.03) {
                settled = step;
            }
            if car.at().y > 110.0 {
                break;
            }
        }
        // A wheel that only just touches for an instant is not a hop.
        let hops = jumps.iter().skip(1).filter(|steps| **steps > 2).count();
        assert_eq!(hops, 0, "{speed} km/h: {jumps:?}");
        let air = jumps[0] as f32 / TICK_RATE as f32;
        assert!(air < longest, "{speed} km/h: {air} s in the air");
        let quiet = (settled - lands.expect("it lands")) as f32 / TICK_RATE as f32;
        assert!(quiet < 0.7, "{speed} km/h: still after {quiet} s");
    }
}

#[test]
fn dropped_on_its_wheels_it_settles_in_one_go() {
    let world = fixtures::plain();
    let mut car = Trial::parked(&world, Vec2::ZERO, 0.0);
    car.car.mass.place.y += 1.2;
    let (mut lowest, mut after) = (f32::MAX, f32::MIN);
    for _ in 0..2 * TICK_RATE {
        car.step(&world, &Pedals::default(), &mut Vec::new());
        if car.height() < lowest {
            (lowest, after) = (car.height(), f32::MIN);
        }
        after = after.max(car.height());
    }
    assert!(lowest > -0.3, "it does not sink: {lowest}");
    assert!(
        after < 0.03 && car.height().abs() < 0.01,
        "up again: {after}"
    );
}

/// Up a pavement this high: how much of its speed is left at the least, and
/// how high it has gone.
fn up_a_kerb(high: f32, speed: f32) -> (f32, f32) {
    let world = fixtures::kerb(0.0, high);
    let from = if speed > 50.0 { -60.0 } else { -25.0 };
    let mut car = Trial::parked(&world, Vec2::new(0.0, from), 0.0);
    let foot = |car: &Car| if car.speed() < speed * KMH { 0.5 } else { 0.0 };
    while car.at().y < -4.0 {
        let pedals = gas(foot(&car));
        car.step(&world, &pedals, &mut Vec::new());
    }
    let before = car.speed();
    let (mut least, mut top) = (before, 0.0_f32);
    for _ in 0..4 * TICK_RATE {
        let pedals = gas(foot(&car));
        car.step(&world, &pedals, &mut Vec::new());
        (least, top) = (least.min(car.speed()), top.max(car.height()));
    }
    (least / before, top)
}

#[test]
fn kerbs_and_steps_are_climbed_at_any_pace() {
    for high in [0.12, 0.2, 0.25, 0.35] {
        for speed in [10.0, 40.0, 80.0] {
            let (left, top) = up_a_kerb(high, speed);
            assert!(left > 0.8, "{high} m at {speed} km/h: {left} is left");
            assert!(top > high - 0.01, "it is up");
            assert!(top < high + 0.15, "{high} m at {speed} km/h: up to {top}");
        }
    }
    let (left, _) = up_a_kerb(0.5, 30.0);
    assert!(left < 0.1, "half a metre is a wall");
}

#[test]
fn brake_and_gas_together_burn_on_the_spot_and_swing_round_the_front() {
    let world = fixtures::plain();
    // With the brake, and with the hand brake too.
    for (hands, by_hand) in [
        (0.0, false),
        (1.0, false),
        (-1.0, false),
        (1.0, true),
        (-1.0, true),
    ] {
        let round = hands != 0.0;
        let both = |steer: f32| Pedals {
            gas: Axis::clamped(1.0),
            brake: Axis::clamped(if by_hand { 0.0 } else { 1.0 }),
            hand_brake: by_hand,
            steer: Axis::clamped(steer),
            ..Pedals::default()
        };
        let mut car = Trial::parked(&world, Vec2::ZERO, 0.0);
        let nose = |car: &Car| car.at() + facing(car.yaw()) * (WHEELBASE / 2.0);
        let front = nose(&car);
        let (mut far, mut turned) = (0.0_f32, 0.0);
        for _ in 0..4 * TICK_RATE {
            let before = car.yaw();
            car.step(&world, &both(hands), &mut Vec::new());
            turned -= wrap_angle(car.yaw() - before);
            far = far.max(nose(&car).distance(front));
        }
        assert!(far < 0.3, "the front goes {far} m away");
        let [left, _, rear, _] = car.wheels();
        assert!(rear.slips() > 0.9 && left.slips() < 0.5, "it smokes behind");
        assert!(car.is_braking() && car.gear().1 > 0.8);
        if round {
            assert!(turned * hands > core::f32::consts::TAU, "{turned}");
        } else {
            assert!(turned.abs() < 0.02, "{turned}");
        }
        // The brake let go, it leaves.
        drive(&world, &mut car, gas(1.0), 1.5);
        assert!(car.speed() > 6.0 && car.burning() == 0.0);
    }
}

#[test]
fn an_ordinary_bend_does_not_lift_a_side() {
    let world = fixtures::plain();
    for speed in [40.0, 70.0, 100.0, 140.0] {
        let mut car = Trial::parked(&world, Vec2::new(0.0, -1500.0), 0.0);
        until(&world, &mut car, gas(1.0), |car| car.speed() >= speed * KMH);
        for step in 0..4 * TICK_RATE {
            let side = if step < 2 * TICK_RATE { 1.0 } else { -1.0 };
            car.step(&world, &steer(0.4, side), &mut Vec::new());
            assert!(car.roll().abs() < 0.12, "{speed} km/h: {}", car.roll());
            let up = car.wheels().iter().filter(|wheel| !wheel.is_down());
            assert!(up.count() < 2, "{speed} km/h");
        }
    }
}

/// A ramp for the wheels of the right side only.
fn half_a_ramp() -> World {
    fixtures::road(|at| {
        if at.x > 0.0 && (0.0..=12.0).contains(&at.y) {
            at.y * 0.16
        } else {
            0.0
        }
    })
}

#[test]
fn a_ramp_taken_askew_makes_it_roll_and_it_comes_to_rest() {
    let world = half_a_ramp();
    let mut over = 0;
    for speed in [50.0, 65.0, 80.0, 95.0] {
        let mut car = Trial::parked(&world, Vec2::new(0.0, -120.0), 0.0);
        let mut leant = 0.0_f32;
        let (mut rest, mut since) = (None, 0);
        // It may come down on its wheels and roll on: no longer than a car
        // that is simply let go.
        let flat = fixtures::plain();
        let mut other = Trial::parked(&flat, Vec2::ZERO, 0.0);
        until(&flat, &mut other, gas(1.0), |car| {
            car.speed() >= speed * KMH
        });
        let coasts = until(&flat, &mut other, gas(0.0), |car| car.speed() < 0.3);
        // In the air the engine does not hold it back: that much longer.
        let limit = ((coasts + 3.0) * TICK_RATE as f32) as u32;
        while since < limit && rest.is_none() {
            since += u32::from(car.at().y > 0.0);
            let fast = car.speed() >= speed * KMH || car.at().y > 0.0;
            let pedals = gas(if fast { 0.0 } else { 1.0 });
            car.step(&world, &pedals, &mut Vec::new());
            leant = leant.max(car.roll().abs());
            assert!(car.at().is_finite() && car.height() > -0.6);
            if car.at().y > 20.0 && car.velocity().length() < 0.3 {
                rest = Some(since);
            }
        }
        over += u32::from(leant > 1.2);
        assert!(rest.is_some(), "{speed} km/h: it never stops");
    }
    assert!(over >= 1, "it went over {over} times of four");
}

#[test]
fn let_go_it_slows_down_and_stops() {
    let world = fixtures::plain();
    let mut car = Trial::parked(&world, Vec2::ZERO, 0.0);
    until(&world, &mut car, gas(1.0), |car| car.speed() >= 80.0 * KMH);
    let whole = until(&world, &mut car, gas(0.0), |car| car.speed() < 0.3);
    assert!((12.0..19.0).contains(&whole), "{whole} s");
}

#[test]
fn down_a_steep_bank_it_rolls_over_and_over_and_stops_at_the_bottom() {
    // Flat, then a bank down to the east by four in five, then flat.
    let world = fixtures::road(|at| -(at.x + 20.0).clamp(0.0, 25.0) * 0.8);
    let mut car = Trial::parked(&world, Vec2::new(-17.0, 0.0), 0.0);
    // Thrown over the edge, already on its side.
    car.car.mass.turn = Turn::looking(0.0, 0.0, 1.4);
    car.car.mass.place.y += 1.0;
    car.car.mass.velocity = Vec3::new(5.0, 0.0, 0.0);
    car.car.mass.spin = Vec3::new(0.0, 0.0, -3.0);
    let (mut rolled, mut before) = (0.0, car.roll());
    let mut stopped = 0;
    for step in 0..25 * TICK_RATE {
        car.step(&world, &Pedals::default(), &mut Vec::new());
        rolled += wrap_angle(car.roll() - before);
        before = car.roll();
        if car.velocity().length() > 0.3 {
            stopped = step;
        }
    }
    assert!(rolled.abs() > 3.0, "{rolled} rad");
    assert!(
        stopped < 15 * TICK_RATE,
        "still moving after {stopped} steps"
    );
    assert!(car.at().x > -5.0 && car.height() > -21.5, "{}", car.at());
}

#[test]
fn on_its_side_it_stays_and_thrown_over_it_rolls() {
    let world = fixtures::plain();
    for side in [1.0, -1.0] {
        let mut car = Trial::parked(&world, Vec2::ZERO, 0.0);
        car.car.mass.turn = Turn::looking(0.0, 0.0, side * 1.5);
        car.car.mass.place.y = 1.0;
        drive(&world, &mut car, Pedals::default(), 2.0);
        let (roll, lies) = (car.roll(), car.is_over());
        assert!(lies && (roll * side - 1.57).abs() < 0.2, "{roll}");
    }
    let mut car = Trial::parked(&world, Vec2::ZERO, 0.0);
    car.car.throw_over();
    let (mut rolled, mut before) = (0.0, car.roll());
    for _ in 0..4 * TICK_RATE {
        car.step(&world, &Pedals::default(), &mut Vec::new());
        rolled += wrap_angle(car.roll() - before);
        before = car.roll();
    }
    assert!(rolled.abs() > 1.3, "{rolled} rad");
    assert!(
        car.is_over() || rolled.abs() > 5.0,
        "like a toy: {rolled} rad"
    );
}

#[test]
fn lying_there_it_is_still_and_hands_rock_it() {
    let world = fixtures::plain();
    let mut car = Trial::parked(&world, Vec2::ZERO, 0.0);
    car.car.mass.turn = Turn::looking(0.0, 0.0, 3.0);
    car.car.mass.place.y = 1.3;
    drive(&world, &mut car, Pedals::default(), 3.0);
    assert!(car.is_over() && car.lying() > TICK_RATE, "{}", car.lying());
    let before = car.car.mass;
    drive(&world, &mut car, Pedals::default(), 2.0);
    let moved = car.car.mass.place.distance(before.place);
    assert!(moved < 0.01, "it trembles: {moved}");
    drive(&world, &mut car, steer(0.0, 1.0), 0.5);
    assert!(car.car.mass.spin.length() > 0.2, "it rocks");
}

#[test]
fn in_the_air_hands_tilt_it_a_little() {
    let world = fixtures::plain();
    let after = |pedals: Pedals| {
        let mut car = Trial::parked(&world, Vec2::ZERO, 0.0);
        car.car.mass.place.y += 12.0;
        drive(&world, &mut car, pedals, 0.8);
        assert!(flies(&car));
        (car.pitch(), car.roll())
    };
    let lean = |lean: f32| Pedals {
        lean: Axis::clamped(lean),
        ..Pedals::default()
    };
    assert!(after(Pedals::default()).0.abs() < 0.02);
    assert!((0.15..1.0).contains(&-after(lean(1.0)).0), "nose down");
    assert!((0.15..1.0).contains(&after(lean(-1.0)).0), "nose up");
    assert!(
        (0.15..1.0).contains(&after(steer(0.0, 1.0)).1),
        "to the right"
    );
}

#[test]
fn nothing_goes_through_a_wall_at_top_speed() {
    let world = fixtures::world();
    for aside in [0.0, 0.35] {
        let yaw = -core::f32::consts::FRAC_PI_2 + aside;
        let mut car = Trial::parked(&world, Vec2::new(-10.0, -3.0), yaw);
        car.car.mass.velocity = to_world(facing(yaw), 0.0) * 62.0;
        for _ in 0..2 * TICK_RATE {
            car.step(&world, &gas(1.0), &mut Vec::new());
            if car.at().y.abs() > 7.0 {
                break;
            }
            let nose = car.mass.place + car.turn().ahead() * NOSE;
            assert!(nose.x < 10.4 && car.at().x < 10.0, "{nose}");
        }
    }
}

/// How much faster it goes at every step, in m/s², until something is true.
fn pulls(
    world: &World,
    car: &mut Trial,
    pedals: Pedals,
    mut done: impl FnMut(&Car) -> bool,
) -> Vec<f32> {
    let mut all = Vec::new();
    while !done(car) && all.len() < 60 * TICK_RATE as usize {
        let before = car.speed();
        car.step(world, &pedals, &mut Vec::new());
        all.push((car.speed() - before) * TICK_RATE as f32);
    }
    all
}

fn mean(of: &[f32]) -> f32 {
    of.iter().sum::<f32>() / of.len().max(1) as f32
}

/// The numbers of the real car it is measured against are in `docs/GUIDA.md`.
#[test]
fn it_pushes_as_a_real_one_most_at_the_start_and_less_and_less() {
    let world = fixtures::plain();
    let mut car = Trial::parked(&world, Vec2::new(0.0, -1900.0), 0.0);
    let mut reached = |kmh: f32| until(&world, &mut car, gas(1.0), |car| car.speed() >= kmh * KMH);
    let fifty = reached(50.0);
    let eighty = fifty + reached(80.0);
    let hundred = eighty + reached(100.0);
    let and_twenty = hundred + reached(120.0);
    let and_sixty = and_twenty + reached(160.0);
    assert!((1.4..1.9).contains(&fifty), "0-50 in {fifty} s");
    assert!((5.0..6.3).contains(&hundred), "0-100 in {hundred} s");
    let between = and_twenty - eighty;
    assert!((3.8..5.2).contains(&between), "80-120 in {between} s");
    assert!((13.0..16.0).contains(&and_sixty), "0-160 in {and_sixty} s");
    // A change of gear is felt: for a moment nothing pushes.
    let mut car = Trial::parked(&world, Vec2::new(0.0, -1900.0), 0.0);
    let all = pulls(&world, &mut car, gas(1.0), |car| car.speed() > 110.0 * KMH);
    let gaps: Vec<_> = all
        .chunk_by(|one, other| (*one < 0.5) == (*other < 0.5))
        .collect();
    let gaps: Vec<_> = gaps.iter().filter(|gap| gap[0] < 0.5).collect();
    assert!((2..=3).contains(&gaps.len()), "{} changes", gaps.len());
    for gap in gaps {
        assert!((6..16).contains(&gap.len()), "for {} steps", gap.len());
    }
}

#[test]
fn the_brakes_come_in_pulse_and_let_go_at_the_end() {
    let world = fixtures::plain();
    let stops = |from: f32, pedal: f32| {
        let mut car = Trial::parked(&world, Vec2::new(0.0, -1900.0), 0.0);
        until(&world, &mut car, gas(1.0), |car| car.speed() >= from * KMH);
        let mut dips = 0.0_f32;
        let all = pulls(&world, &mut car, gas(-pedal), |car| {
            dips = dips.min(car.pitch());
            car.speed() < 0.05
        });
        let all: Vec<f32> = all.into_iter().map(|one| -one).collect();
        (all, dips.to_degrees())
    };
    let (all, dips) = stops(100.0, 1.0);
    let most = all.iter().copied().fold(0.0, f32::max);
    assert!(all[0] < most * 0.35, "at once {} of {most}", all[0]);
    let full = all
        .iter()
        .position(|one| *one > most * 0.85)
        .expect("it brakes");
    assert!((4..15).contains(&full), "whole after {full} steps");
    // The wheels are kept from locking: it pulses, a little.
    let steady = &all[full..all.len() - 25];
    let pulses = steady
        .windows(2)
        .filter(|two| (two[0] < mean(steady)) != (two[1] < mean(steady)));
    assert!(pulses.count() >= 8);
    let least = steady.iter().copied().fold(f32::MAX, f32::min);
    assert!(least > most * 0.75, "from {most} to {least}");
    // The slower, the better the tyres hold; and the last metre is soft.
    let (long, _) = stops(160.0, 1.0);
    let part = long.len() / 4;
    let (fast, slow) = (mean(&long[part / 2..part]), mean(&long[part * 2..part * 3]));
    assert!(slow > fast * 1.015, "{fast} at first, {slow} later");
    let last = all[all.len() - 3];
    assert!(last < most * 0.6, "{last} at the end");
    assert!((-3.5..-1.5).contains(&dips), "the nose goes down {dips}");
    // With a trigger as much as one asks.
    let (half, _) = stops(100.0, 0.4);
    let (middle, whole) = (half.len() / 2, mean(steady));
    let part = half[middle] / whole;
    assert!((0.35..0.65).contains(&part), "{part} of it");
}

/// The tightest it goes round at a steady speed, and how far its tyres slide
/// in front and behind.
fn tightest(speed: f32, preset: Preset) -> (f32, f32, f32) {
    let world = fixtures::plain();
    let mut car = Trial::parked(&world, Vec2::new(0.0, -1500.0), 0.0);
    car.car.fit(Tuning::of(preset));
    until(&world, &mut car, gas(1.0), |car| car.speed() >= speed * KMH);
    let (mut turned, mut gone, mut front, mut behind) = (0.0, 0.0, 0.0_f32, 0.0_f32);
    for step in 0..2 * TICK_RATE {
        let (before, from) = (car.yaw(), car.at());
        let gas = if car.speed() < speed * KMH { 0.7 } else { 0.2 };
        car.step(&world, &steer(gas, 1.0), &mut Vec::new());
        if step > TICK_RATE * 3 / 4 {
            turned += wrap_angle(before - car.yaw());
            gone += car.at().distance(from);
            let aside = car.velocity().dot(right_of(facing(car.yaw())));
            let swing = turning(&car) * WHEELBASE / 2.0;
            let angle = |aside: f32| atan2(aside, car.speed());
            front = front.max((angle(aside + swing) - car.steer).abs());
            behind = behind.max(angle(aside - swing).abs());
        }
    }
    (gone / turned, front, behind)
}

#[test]
fn fast_it_goes_round_as_tight_as_its_tyres_hold() {
    for preset in Preset::ALL {
        let edge = Tuning::of(preset).get(Knob::Edge).to_radians();
        for speed in [50.0, 80.0, 110.0, 130.0] {
            let (radius, front, behind) = tightest(speed, preset);
            let metres = speed * KMH;
            let best = metres * metres / (Tuning::of(preset).get(Knob::Grip) * 0.95 * HEAVY);
            assert!(
                (0.85..1.25).contains(&(radius / best)),
                "{preset:?} {speed} km/h: {radius} m, and {best} is the best"
            );
            // At the limit the nose goes wide, a little: not the tail.
            assert!(front > behind, "{preset:?} {speed}: {front} {behind}");
            assert!(behind < edge * 1.15, "{preset:?} {speed}: {behind}");
        }
    }
}

/// A car stands on the wheels of its right side, leaning this much.
fn leaning(world: &World, degrees: f32) -> Trial {
    let mut car = Trial::parked(world, Vec2::ZERO, 0.0);
    let turn = Turn::looking(0.0, 0.0, degrees.to_radians());
    let foot = turn.out(Vec3::new(TRACK / 2.0 + 0.1, -WEIGHT_AT, 0.0));
    car.car.mass.turn = turn;
    car.car.mass.place.y = -foot.y + 0.01;
    car
}

#[test]
fn it_falls_back_on_its_wheels_as_long_as_its_weight_is_over_them() {
    let world = fixtures::plain();
    let tips = atan2(TRACK / 2.0, WEIGHT_AT).to_degrees();
    assert!((60.0..63.0).contains(&tips), "{tips}");
    for (lean, stands) in [(tips - 20.0, true), (tips - 4.0, true), (tips + 8.0, false)] {
        let mut car = leaning(&world, lean);
        drive(&world, &mut car, Pedals::default(), 4.0);
        assert_eq!(!car.is_over(), stands, "from {lean}: {}", car.roll());
        let level = if stands { 0.0 } else { 90.0 };
        assert!(
            (car.roll().to_degrees() - level).abs() < 6.0,
            "{}",
            car.roll()
        );
    }
}

/// Thrown sideways to the north at a speed, over a kerb this high: how far
/// it leans at the most, in degrees.
fn sideways(high: f32, speed: f32) -> f32 {
    let world = if high > 0.0 {
        fixtures::kerb(0.0, high)
    } else {
        fixtures::plain()
    };
    let east = core::f32::consts::FRAC_PI_2;
    let mut car = Trial::parked(&world, Vec2::new(0.0, -1.5), east);
    car.car.mass.velocity = to_world(Vec2::Y * speed * KMH, 0.0);
    let (mut rolled, mut most, mut before) = (0.0, 0.0_f32, car.roll());
    for _ in 0..5 * TICK_RATE {
        car.step(&world, &Pedals::default(), &mut Vec::new());
        rolled += wrap_angle(car.roll() - before);
        before = car.roll();
        most = most.max(f32::abs(rolled).to_degrees());
    }
    most
}

#[test]
fn on_the_flat_it_slides_and_a_kerb_turns_it_over() {
    for speed in [20.0, 50.0, 80.0, 110.0] {
        let leant = sideways(0.0, speed);
        assert!(leant < 7.0, "{speed} km/h: it leans {leant} degrees");
    }
    for speed in [15.0, 25.0] {
        let leant = sideways(0.15, speed);
        assert!(leant < 40.0, "{speed} km/h: {leant} degrees");
    }
    for speed in [60.0, 80.0] {
        let leant = sideways(0.15, speed);
        assert!(leant > 80.0, "{speed} km/h: {leant} degrees");
    }
}

#[test]
fn while_it_tumbles_nobody_steers_it() {
    let world = fixtures::plain();
    let after = |pedals: Pedals| {
        let mut car = Trial::parked(&world, Vec2::ZERO, 0.0);
        car.car.mass.turn = Turn::looking(0.0, 0.0, 2.6);
        car.car.mass.place.y = 1.3;
        car.car.mass.velocity = Vec3::new(9.0, 0.0, -6.0);
        drive(&world, &mut car, pedals, 0.7);
        assert!(car.velocity().length() > 2.0, "it still goes");
        car.car.mass
    };
    let wild = Pedals {
        steer: Axis::clamped(1.0),
        ..Pedals::foot(1.0)
    };
    assert_eq!(after(Pedals::default()), after(wild));
}

#[test]
fn on_any_ground_a_whole_turn_leaves_the_front_wheels_where_they_are() {
    let mine = |car: &Car| car.at() + facing(car.yaw()) * (WHEELBASE / 2.0);
    for matter in [
        Matter::Asphalt,
        Matter::Paving,
        Matter::Gravel,
        Matter::Earth,
    ] {
        let world = fixtures::sheet(0.03, matter);
        for hands in [1.0, -1.0] {
            let mut car = Trial::parked(&world, Vec2::ZERO, 0.0);
            let pedals = Pedals {
                brake: Axis::clamped(1.0),
                ..steer(1.0, hands)
            };
            let (front, middle) = (mine(&car), car.at());
            let (mut turned, mut far, mut round) = (0.0_f32, 0.0_f32, 0.0_f32);
            for _ in 0..5 * TICK_RATE {
                let before = car.yaw();
                car.step(&world, &pedals, &mut Vec::new());
                turned += wrap_angle(car.yaw() - before);
                far = far.max(mine(&car).distance(front));
                round = round.max(car.at().distance(middle));
            }
            assert!(
                turned.abs() > core::f32::consts::TAU,
                "{matter:?}: {turned}"
            );
            assert!(far < 0.35, "{matter:?}: the front goes {far} m away");
            // The tail goes all the way round them.
            assert!((round - WHEELBASE).abs() < 0.35, "{matter:?}: {round}");
        }
    }
}

#[test]
fn the_speed_it_says_is_the_road_it_makes() {
    let world = fixtures::plain();
    let mut car = Trial::parked(&world, Vec2::new(0.0, -1900.0), 0.0);
    for speed in [30.0, 50.0, 90.0, 130.0, 180.0] {
        until(&world, &mut car, gas(1.0), |car| car.speed() >= speed * KMH);
        let (from, mut said, mut made) = (car.at(), 0.0, 0.0);
        for _ in 0..TICK_RATE {
            let before = car.at();
            car.step(&world, &gas(0.3), &mut Vec::new());
            said += car.speed() / TICK_RATE as f32;
            made += car.at().distance(before);
        }
        let straight = car.at().distance(from);
        assert!((said / made - 1.0).abs() < 0.01, "{said} {made}");
        assert!((said / straight - 1.0).abs() < 0.01, "{said} {straight}");
    }
    // Wheels that spin on the spot are not speed.
    let mut car = Trial::parked(&world, Vec2::ZERO, 0.0);
    let pedals = Pedals {
        brake: Axis::clamped(1.0),
        ..gas(1.0)
    };
    drive(&world, &mut car, pedals, 2.0);
    assert!(car.burning() > 0.9 && car.speed().abs() < 0.3);
}
