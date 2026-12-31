//! How many pixels are worth drawing: fewer when the card cannot keep up
//! with the screen, all of them again when it can.

/// How much of the width and of the height of the screen is drawn.
pub const PARTS: [f32; 6] = [1.0, 0.88, 0.77, 0.67, 0.59, 0.5];
/// What of the work does not depend on the pixels: shapes, shadows.
const FIXED: f32 = 0.3;
/// How long it is too much before fewer are drawn, and too little before
/// more are; then how long one waits to see what comes of it. In seconds.
const PATIENCE_DOWN: f32 = 0.6;
const PATIENCE_UP: f32 = 4.0;
const WAIT: f32 = 2.5;
/// Which part of the time there is may be used, and which one must be left
/// after a step up.
const FULL: f32 = 0.92;
const EASY: f32 = 0.8;

/// See the [module docs](self).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Pace {
    step: usize,
    over: f32,
    under: f32,
    wait: f32,
}

impl Pace {
    /// The part of each side that is drawn now.
    pub fn part(&self) -> f32 {
        PARTS.get(self.step).copied().unwrap_or(1.0)
    }

    /// What the work of now would be at another step.
    fn guess(&self, work: f32, step: usize) -> f32 {
        let cost = |part: f32| FIXED + (1.0 - FIXED) * part * part;
        let there = PARTS.get(step).copied().unwrap_or(1.0);
        work * cost(there) / cost(self.part())
    }

    /// A frame has passed: `work` is how long the card worked on it, `there`
    /// is how long there is between two pictures of the screen, both in
    /// milliseconds.
    pub fn feel(&mut self, seconds: f32, work: f32, there: f32) {
        self.wait -= seconds;
        if self.wait > 0.0 || !work.is_finite() || work <= 0.0 {
            (self.over, self.under) = (0.0, 0.0);
            return;
        }
        let up = self.step.checked_sub(1);
        if work > there * FULL {
            (self.over, self.under) = (self.over + seconds, 0.0);
        } else if up.is_some_and(|up| self.guess(work, up) < there * EASY) {
            (self.over, self.under) = (0.0, self.under + seconds);
        } else {
            (self.over, self.under) = (0.0, 0.0);
        }
        let last = PARTS.len() - 1;
        if self.over > PATIENCE_DOWN && self.step < last {
            // As far down as it takes, at once: every change is a hiccup.
            self.step = (self.step + 1..=last)
                .find(|step| self.guess(work, *step) < there * FULL)
                .unwrap_or(last);
            self.wait = WAIT;
        } else if self.under > PATIENCE_UP
            && let Some(up) = up
        {
            self.step = up;
            self.wait = WAIT;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Some seconds with a card that takes this long to draw every pixel.
    fn play(pace: &mut Pace, whole: f32, there: f32, seconds: u32) -> u32 {
        let mut changes = 0;
        for _ in 0..seconds * 60 {
            let before = pace.part();
            let part = before * before;
            let work = whole * (FIXED + (1.0 - FIXED) * part);
            pace.feel(1.0 / 60.0, work, there);
            changes += u32::from(pace.part() != before);
        }
        changes
    }

    #[test]
    fn a_quick_card_draws_everything() {
        let mut pace = Pace::default();
        assert_eq!(play(&mut pace, 5.0, 8.3, 60), 0);
        assert_eq!(pace.part(), 1.0);
    }

    #[test]
    fn a_slow_card_draws_less_and_settles() {
        let mut pace = Pace::default();
        assert_eq!(play(&mut pace, 14.0, 8.3, 20), 1, "one step is enough");
        let part = pace.part();
        assert!((0.5..0.8).contains(&part), "{part}");
        assert_eq!(play(&mut pace, 14.0, 8.3, 120), 0, "and it stays there");
        // An easier place: back up, without going to and fro.
        assert!(play(&mut pace, 5.0, 8.3, 60) >= 2);
        assert_eq!(pace.part(), 1.0);
        assert_eq!(play(&mut pace, 5.0, 8.3, 60), 0);
    }

    #[test]
    fn who_does_not_know_does_nothing() {
        let mut pace = Pace::default();
        for work in [f32::NAN, 0.0, -1.0] {
            for _ in 0..600 {
                pace.feel(1.0 / 60.0, work, 8.3);
            }
        }
        assert_eq!(
            pace,
            Pace {
                wait: pace.wait,
                ..Pace::default()
            }
        );
    }
}
