//! What a person would feel, with each tuning, in limits that must hold.

use game_domain::car::tuning::Preset;
use game_domain::fixtures;

use super::*;

fn road(bends: &[(f32, f32)]) -> Route {
    Route::of_bends(Vec2::new(0.0, -1500.0), bends)
}

const WEAVE: [(f32, f32); 6] = [
    (60.0, 0.0),
    (25.0, 35.0),
    (25.0, -70.0),
    (25.0, 70.0),
    (25.0, -35.0),
    (40.0, 0.0),
];

/// Half of what is left of a street six metres wide with this car in it.
const ROOM: f32 = (6.0 - WIDE) / 2.0;

#[test]
fn who_has_only_keys_keeps_to_a_street() {
    let world = fixtures::plain();
    for (bends, kmh) in [(&[(400.0, 0.0)][..], 60.0), (&WEAVE, 60.0)] {
        for by in [By::Keys, By::Stick] {
            let (_, feel) = follow(&world, &Tuning::default(), &road(bends), by, kmh);
            assert!(feel.most_aside < ROOM, "{by:?}: {feel:?}");
            assert!(feel.slid < 15.0, "{by:?}: {feel:?}");
        }
    }
}

#[test]
fn a_touch_is_little_and_a_held_key_is_much() {
    let world = fixtures::plain();
    let tuning = Tuning::default();
    for kmh in [50.0, 100.0] {
        let turned = |film: &[Moment]| {
            let (one, other) = (film[0].car.yaw(), film[85.min(film.len() - 1)].car.yaw());
            wrap_angle(one - other).to_degrees()
        };
        let touch = turned(&Trick::Touch.film(&world, &tuning, kmh));
        let hold = turned(&Trick::Hold.film(&world, &tuning, kmh));
        assert!((0.3..5.0).contains(&touch), "{kmh} km/h: {touch}");
        assert!(hold > touch * 10.0, "{kmh} km/h: {touch} and {hold}");
    }
}

#[test]
fn the_hand_brake_starts_a_slide_and_the_gas_keeps_it() {
    let world = fixtures::plain();
    let film = Trick::Slide.film(&world, &Tuning::default(), 60.0);
    let wide = |one: &Moment| -slides(&one.car).to_degrees();
    let speed = |at: usize| film[at].car.velocity().length() * 3.6;
    assert!(wide(&film[42]) > 20.0, "{}", wide(&film[42]));
    assert!(speed(42) > 42.0, "it keeps its speed: {}", speed(42));
    let held = film.iter().filter(|one| wide(one) > 15.0).count() as f32 * DT;
    let most = film.iter().map(wide).fold(0.0, f32::max);
    assert!(held > 2.0, "{held} s, then it is over");
    assert!(most < 65.0, "{most} degrees: it turns round");
    assert!(wide(&film[film.len() - 1]).abs() < 8.0, "straight again");
}

#[test]
fn every_tuning_one_starts_from_can_be_driven() {
    let world = fixtures::plain();
    for preset in Preset::ALL {
        let (_, feel) = follow(&world, &Tuning::of(preset), &road(&WEAVE), By::Stick, 40.0);
        assert!(feel.most_aside < ROOM, "{preset:?}: {feel:?}");
    }
}
