//! The model of the car is as large as the rules say, and the rules as the
//! real one is.

use std::path::Path;

use game_domain::car::{NOSE, TAIL, TALL, TRACK, WHEEL_RADIUS, WHEELBASE, WIDE};

/// How much the two may differ, in metres.
const SAME: f32 = 0.01;

#[test]
fn the_model_the_rules_and_the_real_car_are_as_large() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/veicoli/rav4.glb");
    let bytes = std::fs::read(file).expect("the model");
    let model = gltf::Gltf::from_slice(&bytes).expect("a model");
    let (mut low, mut high) = ([f32::MAX; 3], [f32::MIN; 3]);
    let mut wheels = Vec::new();
    for node in model.nodes() {
        let Some(mesh) = node.mesh() else { continue };
        let boxes = mesh.primitives().map(|part| part.bounding_box());
        let (at, ..) = node.transform().decomposed();
        if node.name() == Some("CORPO") {
            for one in boxes {
                for axis in 0..3 {
                    low[axis] = low[axis].min(one.min[axis]);
                    high[axis] = high[axis].max(one.max[axis]);
                }
            }
        } else {
            let round = boxes.map(|one| one.max[1]).fold(0.0, f32::max);
            wheels.push((at, round));
        }
    }
    // Ahead is towards −z.
    let close = |one: f32, other: f32| (one - other).abs() < SAME;
    assert!(
        close(-low[2], NOSE) && close(high[2], TAIL),
        "{low:?} {high:?}"
    );
    assert!(close(high[1], TALL), "{high:?}");
    // With its mirrors it is wider than its sides, by a hand on each.
    assert!((0.05..0.15).contains(&(high[0] - WIDE / 2.0)), "{high:?}");
    assert_eq!(wheels.len(), 4);
    for ([x, y, z], round) in wheels {
        assert!(close(x.abs(), TRACK / 2.0) && close(z.abs(), WHEELBASE / 2.0));
        assert!(close(y, WHEEL_RADIUS) && close(round, WHEEL_RADIUS));
    }
    // A five-door RAV4 of 2000: see docs/GUIDA.md.
    for (ours, least, most) in [
        (NOSE + TAIL, 4.20, 4.26),
        (WIDE, 1.735, 1.785),
        (TALL, 1.705, 1.71),
        (WHEELBASE, 2.49, 2.49),
        (TRACK, 1.495, 1.525),
        // 215/70 R16: 356 millimetres, a little less under the weight.
        (WHEEL_RADIUS, 0.34, 0.356),
    ] {
        assert!((least - 1e-4..=most + 1e-4).contains(&ours), "{ours}");
    }
}
