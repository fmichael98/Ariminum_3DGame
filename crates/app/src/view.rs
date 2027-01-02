//! What of the city is seen on the large map: around which point, and how
//! much of it. North is always up.
//!
//! On the screen a point is so far from the middle, to the right and up, that
//! the upper edge is at 1: whatever the screen, and however many its pixels.

use glam::Vec2;

/// The least that is seen from the middle to the upper edge, in metres.
const NEAREST: f32 = 35.0;
/// What is seen when the map opens, if the city is not smaller.
const USUAL: f32 = 260.0;
/// What a notch of the wheel divides it by.
const NOTCH: f32 = 1.25;
/// How much room is left around the whole city.
const MARGIN: f32 = 1.06;

/// See the [module docs](self).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    middle: Vec2,
    /// Metres from the middle to the upper edge.
    reach: f32,
    /// Width of the screen over its height.
    wide: f32,
    /// The south-west and the north-east corner of the city.
    city: (Vec2, Vec2),
}

impl View {
    /// What is seen at first of a city, between its south-west and its
    /// north-east corner, around a point.
    pub fn around(at: Vec2, city: (Vec2, Vec2), wide: f32) -> Self {
        let mut view = Self {
            middle: at,
            reach: USUAL,
            wide: 1.0,
            city,
        };
        view.fit(wide);
        view
    }

    /// The screen is so wide now, for its height.
    pub fn fit(&mut self, wide: f32) {
        if wide.is_finite() && wide > 0.1 {
            self.wide = wide;
        }
        self.keep_inside();
    }

    /// The point in the middle.
    pub fn middle(&self) -> Vec2 {
        self.middle
    }

    /// Metres from the middle to the upper edge.
    pub fn reach(&self) -> f32 {
        self.reach
    }

    /// Width of the screen over its height.
    pub fn wide(&self) -> f32 {
        self.wide
    }

    /// Where a point of the city is on the screen.
    pub fn on_screen(&self, at: Vec2) -> Vec2 {
        (at - self.middle) / self.reach
    }

    /// Which point of the city is there on the screen.
    pub fn on_plan(&self, place: Vec2) -> Vec2 {
        self.middle + place * self.reach
    }

    /// Whether something there can be seen, or nearly.
    pub fn shows(&self, at: Vec2, margin: f32) -> bool {
        let place = self.on_screen(at).abs();
        place.x < self.wide + margin && place.y < 1.0 + margin
    }

    /// Sees nearer (+) or farther (−): what is there on the screen stays
    /// where it is.
    pub fn zoom(&mut self, notches: f32, about: Vec2) {
        if !notches.is_finite() {
            return;
        }
        let fixed = self.on_plan(about);
        self.reach *= NOTCH.powf(-notches.clamp(-40.0, 40.0));
        self.reach = self.reach.clamp(NEAREST, self.farthest());
        self.middle = fixed - about * self.reach;
        self.keep_inside();
    }

    /// The sheet is dragged so far on the screen.
    pub fn drag(&mut self, by: Vec2) {
        if by.is_finite() {
            self.middle -= by * self.reach;
            self.keep_inside();
        }
    }

    /// As much as it takes to see the whole city.
    fn farthest(&self) -> f32 {
        let half = (self.city.1 - self.city.0) / 2.0;
        (half.y.max(half.x / self.wide) * MARGIN).max(NEAREST)
    }

    /// The middle of the screen is always on the city.
    fn keep_inside(&mut self) {
        self.reach = self.reach.clamp(NEAREST, self.farthest());
        let (low, high) = self.city;
        self.middle = self.middle.clamp(low.min(high), high.max(low));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// From Viserba to the south of the motorway.
    const LARGE: (Vec2, Vec2) = (Vec2::new(-5010.0, -4750.0), Vec2::new(2980.0, 4900.0));
    const WIDE: f32 = 16.0 / 9.0;

    #[test]
    fn what_is_under_the_pointer_stays_there() {
        let mut view = View::around(Vec2::new(-300.0, 80.0), LARGE, WIDE);
        let about = Vec2::new(1.1, -0.4);
        let there = view.on_plan(about);
        for notches in [1.0, 3.0, -2.5] {
            view.zoom(notches, about);
            assert!(view.on_screen(there).distance(about) < 1e-3);
        }
        assert!((view.on_plan(view.on_screen(there)) - there).length() < 1e-2);
    }

    #[test]
    fn a_large_city_is_seen_whole_and_a_door_from_near_by() {
        let mut view = View::around(Vec2::ZERO, LARGE, WIDE);
        view.zoom(-100.0, Vec2::ZERO);
        for corner in [LARGE.0, LARGE.1] {
            view.middle = (LARGE.0 + LARGE.1) / 2.0;
            assert!(view.shows(corner, 0.0), "{}", view.on_screen(corner));
        }
        view.zoom(100.0, Vec2::ZERO);
        assert_eq!(view.reach(), NEAREST);
        // Of a tall screen the width decides.
        let mut narrow = View::around(Vec2::ZERO, LARGE, 0.5);
        narrow.zoom(-100.0, Vec2::ZERO);
        narrow.middle = (LARGE.0 + LARGE.1) / 2.0;
        assert!(narrow.shows(LARGE.1, 0.0));
    }

    #[test]
    fn one_does_not_get_lost_out_of_the_city() {
        let mut view = View::around(Vec2::splat(90_000.0), LARGE, WIDE);
        assert_eq!(view.middle(), LARGE.1);
        for _ in 0..99 {
            view.drag(Vec2::new(0.9, 0.7));
        }
        assert_eq!(view.middle(), LARGE.0);
        view.drag(Vec2::new(f32::NAN, 0.0));
        view.zoom(f32::NAN, Vec2::ZERO);
        assert_eq!(view.middle(), LARGE.0);
        // Dragged to the right, one sees what was to the left.
        view.middle = Vec2::ZERO;
        view.drag(Vec2::new(0.5, 0.0));
        assert!((view.middle().x + 0.5 * view.reach()).abs() < 1e-3);
    }

    #[test]
    fn a_small_city_opens_whole() {
        let yard = (Vec2::splat(-30.0), Vec2::splat(30.0));
        let view = View::around(Vec2::ZERO, yard, WIDE);
        assert_eq!(view.reach(), NEAREST);
    }
}
