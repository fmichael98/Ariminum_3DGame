//! How it drives, as curves: printed for `docs/GUIDA.md` and for the charts.
//! `cargo test --release -p game-domain -- --ignored --nocapture the_curves`.

use super::tests::{KMH, Trial, gas, steer, until};
use super::tuning::Preset;
use super::*;
use crate::fixtures;

/// Gravity, as the instruments of a real car would read it.
const G: f32 = 9.81;

/// Up to a speed, in metres per second, on a plain.
fn at_speed(world: &World, speed: f32) -> Trial {
    let mut car = Trial::parked(world, Vec2::new(0.0, -1900.0), 0.0);
    until(world, &mut car, gas(1.0), |car| car.speed() >= speed);
    car
}

fn aside(car: &Car) -> f32 {
    let right = right_of(facing(car.yaw()));
    crate::math::atan2(car.velocity().dot(right), car.speed()).to_degrees()
}

#[test]
#[ignore = "prints curves, checks nothing"]
fn the_curves() {
    let world = fixtures::plain();
    going(&world);
    braking(&world);
    bends(&world);
    steering(&world);
    falling(&world);
    sliding_sideways();
    burning();
}

/// Brake and gas together on several grounds: how far the middle of the
/// front wheels, and that of the car, go in a whole turn.
fn burning() {
    println!(
        "# sgommata: fondo, pendenza, da km/h, sterzo, s per un giro, asse davanti m, centro m"
    );
    for (matter, name) in [
        (Matter::Asphalt, "asfalto"),
        (Matter::Paving, "lastre"),
        (Matter::Gravel, "ghiaia"),
        (Matter::Earth, "terra"),
    ] {
        for (steep, from, hands) in [
            (0.0, 0.0, 1.0),
            (0.0, 0.0, -1.0),
            (0.0, 0.0, 0.5),
            (0.05, 0.0, 1.0),
            (0.0, 15.0, 1.0),
        ] {
            let world = fixtures::sheet(steep, matter);
            let mut car = at_speed(&world, from * KMH);
            let nose = |car: &Car| car.at() + facing(car.yaw()) * (WHEELBASE / 2.0);
            let both = Pedals {
                brake: Axis::clamped(1.0),
                ..steer(1.0, hands)
            };
            let (mut turned, mut count) = (0.0_f32, 0);
            let (mut front, mut middle) = (Vec::new(), Vec::new());
            while turned.abs() < core::f32::consts::TAU && count < 1200 {
                let before = car.yaw();
                car.step(&world, &both, &mut Vec::new());
                turned += wrap_angle(car.yaw() - before);
                // Once it is there, if it was going.
                if count > 40 {
                    front.push(nose(&car));
                    middle.push(car.at());
                }
                count += 1;
            }
            let wide = |path: &[Vec2]| {
                path.iter()
                    .map(|at| at.distance(path[0]))
                    .fold(0.0_f32, f32::max)
            };
            println!(
                "sgommata,{name},{steep},{from},{hands},{:.2},{:.2},{:.2}",
                count as f32 * DT,
                wide(&front),
                wide(&middle)
            );
        }
    }
}

fn steps(seconds: f32) -> u32 {
    (seconds * TICK_RATE as f32) as u32
}

fn going(world: &World) {
    println!("# accelera: s, km/h, m/s2, marcia, beccheggio gradi");
    let mut car = Trial::parked(world, Vec2::new(0.0, -1900.0), 0.0);
    let mut before = 0.0;
    for step in 0..steps(40.0) {
        car.step(world, &gas(1.0), &mut Vec::new());
        let quick = (car.speed() - before) * TICK_RATE as f32;
        before = car.speed();
        if step % 6 == 0 {
            let (time, kmh) = (step as f32 * DT, car.speed() / KMH);
            let (gear, pitch) = (car.gear().0, car.pitch().to_degrees());
            println!("accelera,{time:.2},{kmh:.1},{quick:.2},{gear},{pitch:.2}");
        }
    }
}

fn braking(world: &World) {
    println!("# frena: da km/h, s, km/h, m/s2, beccheggio gradi, metri");
    for from in [50.0, 100.0, 150.0] {
        let mut car = at_speed(world, from * KMH);
        let (start, mut before) = (car.at(), car.speed());
        for step in 0..steps(6.0) {
            car.step(world, &gas(-1.0), &mut Vec::new());
            let quick = (before - car.speed()) * TICK_RATE as f32;
            before = car.speed();
            let (time, kmh) = ((step + 1) as f32 * DT, car.speed() / KMH);
            let (pitch, far) = (car.pitch().to_degrees(), car.at().distance(start));
            println!("frena,{from},{time:.3},{kmh:.1},{quick:.2},{pitch:.2},{far:.2}");
            if car.speed() < 0.05 {
                break;
            }
        }
    }
}

fn bends(world: &World) {
    println!(
        "# curva: tenuta, km/h, gas, g di lato, raggio m, s fino al 90%, deriva gradi, rollio gradi"
    );
    for preset in Preset::ALL {
        let name = preset.key();
        for kmh in [30.0, 50.0, 80.0, 110.0, 130.0, 160.0] {
            for foot in [-1.0, -0.5, 0.0, 0.3, 1.0] {
                let mut car = at_speed(world, kmh * KMH);
                car.car.fit(Tuning::of(preset));
                let mut turning = Vec::new();
                let (mut slid, mut leant, mut g, mut radius) =
                    (0.0_f32, 0.0_f32, 0.0_f32, f32::MAX);
                for step in 0..steps(2.0) {
                    let yaw = car.yaw();
                    car.step(world, &steer(foot, 1.0), &mut Vec::new());
                    let spin = wrap_angle(yaw - car.yaw()) * TICK_RATE as f32;
                    turning.push(spin);
                    slid = slid.max(aside(&car).abs());
                    leant = leant.max(car.roll().abs().to_degrees());
                    if step == steps(0.9) {
                        let speed = car.velocity().length();
                        (g, radius) = (spin * speed / G, speed / spin.max(1e-3));
                    }
                }
                let steady = turning[steps(0.9) as usize];
                let rises = turning.iter().position(|spin| *spin > steady * 0.9);
                let rises = rises.unwrap_or(0) as f32 * DT;
                println!(
                    "curva,{name},{kmh},{foot},{g:.2},{radius:.1},{rises:.2},{slid:.1},{leant:.1}"
                );
            }
        }
    }
}

fn steering(world: &World) {
    println!("# sterzo: km/h, s, giro gradi/s, g di lato (tasto premuto 1 s, poi lasciato)");
    for kmh in [50.0, 110.0] {
        let mut car = at_speed(world, kmh * KMH);
        for step in 0..steps(2.0) {
            let yaw = car.yaw();
            let hand = if step < steps(1.0) { 1.0 } else { 0.0 };
            car.step(world, &steer(0.3, hand), &mut Vec::new());
            let spin = wrap_angle(yaw - car.yaw()) * TICK_RATE as f32;
            let (time, g) = ((step + 1) as f32 * DT, spin * car.speed() / G);
            println!("sterzo,{kmh},{time:.3},{:.2},{g:.3}", spin.to_degrees());
        }
    }
}

fn falling(world: &World) {
    println!("# ribalta: rollio iniziale gradi, rollio dopo 4 s, s prima di fermarsi");
    for lean in (20..=90).step_by(5) {
        let mut car = Trial::parked(world, Vec2::ZERO, 0.0);
        let angle = (lean as f32).to_radians();
        // Standing on the two wheels of its right side.
        let turn = Turn::looking(0.0, 0.0, angle);
        let foot = turn.out(Vec3::new(TRACK / 2.0 + 0.1, -WEIGHT_AT, 0.0));
        car.car.mass.turn = turn;
        car.car.mass.place.y = -foot.y + 0.01;
        let mut still = 0;
        for step in 0..steps(4.0) {
            car.step(world, &Pedals::default(), &mut Vec::new());
            let moves = car.car.mass.velocity.length() > 0.1 || car.car.mass.spin.length() > 0.1;
            still = if moves { step } else { still };
        }
        println!(
            "ribalta,{lean},{:.0},{:.2}",
            car.roll().to_degrees(),
            still as f32 * DT
        );
    }
}

fn sliding_sideways() {
    println!(
        "# di lato: km/h, cordolo cm, rollio massimo gradi, rollio alla fine, giri, s prima di fermarsi, m"
    );
    for high in [0.0, 0.08, 0.15, 0.25] {
        // The kerb is across the north: it slides there on its right side.
        let world = if high > 0.0 {
            fixtures::kerb(0.0, high)
        } else {
            fixtures::plain()
        };
        for kmh in [20.0, 30.0, 40.0, 60.0, 80.0] {
            let east = core::f32::consts::FRAC_PI_2;
            let mut car = Trial::parked(&world, Vec2::new(0.0, -1.5), east);
            car.car.mass.velocity = to_world(Vec2::Y * kmh * KMH, 0.0);
            report(&world, &mut car, &format!("{kmh},{:.0}", high * 100.0));
        }
    }
    println!("# lanciata: rad/s di rollio");
    let world = fixtures::plain();
    for spin in [2.0, 4.0, 6.5, 9.0] {
        let mut car = Trial::parked(&world, Vec2::ZERO, 0.0);
        let ahead = car.turn().ahead();
        car.car.mass.place.y += 0.8;
        car.car.mass.velocity = ahead * 14.0;
        car.car.mass.spin = ahead * spin;
        report(&world, &mut car, &format!("lancio,{spin}"));
    }
}

/// How it rolls, until it is still.
fn report(world: &World, car: &mut Trial, name: &str) {
    let from = car.at();
    let (mut most, mut rolled, mut before, mut still) = (0.0_f32, 0.0_f32, car.roll(), 0);
    for step in 0..15 * TICK_RATE {
        car.step(world, &Pedals::default(), &mut Vec::new());
        rolled += wrap_angle(car.roll() - before);
        before = car.roll();
        most = most.max(rolled.abs());
        let moves = car.car.mass.velocity.length() > 0.2 || car.car.mass.spin.length() > 0.2;
        still = if moves { step } else { still };
    }
    println!(
        "lato,{name},{:.0},{:.0},{:.2},{:.1},{:.1}",
        most.to_degrees(),
        car.roll().to_degrees(),
        rolled / core::f32::consts::TAU,
        still as f32 * DT,
        car.at().distance(from)
    );
}
