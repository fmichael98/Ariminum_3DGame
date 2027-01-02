//! The streets of the city, by their middle line: which one somebody is in,
//! and where a car can be put down.

use glam::Vec2;

use crate::grid::{Area, Grid};
use crate::math::closest_on_segment;

/// Side of the cells that file the stretches, in metres.
const CELL: f32 = 40.0;

/// A street, or a part of one.
#[derive(Debug, Clone, PartialEq)]
pub struct Street {
    name: Option<String>,
    line: Vec<Vec2>,
    drivable: bool,
}

impl Street {
    /// A street along a line; `None` when there is no line.
    pub fn new(name: Option<String>, line: Vec<Vec2>, drivable: bool) -> Option<Self> {
        let sound = line.len() >= 2 && line.iter().all(|point| point.is_finite());
        sound.then_some(Self {
            name,
            line,
            drivable,
        })
    }

    /// Its name, if it has one.
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// Its middle line: two points or more.
    pub fn line(&self) -> &[Vec2] {
        &self.line
    }
}

/// A point of a street.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spot<'a> {
    /// The name of the street, if it has one.
    pub name: Option<&'a str>,
    /// The nearest point of its middle line.
    pub at: Vec2,
    /// Along the line, one of the two ways.
    pub along: Vec2,
}

/// See the [module docs](self).
#[derive(Debug, Clone)]
pub struct Streets {
    all: Vec<Street>,
    /// Which street, and which stretch of it.
    stretches: Vec<(usize, usize)>,
    grid: Grid,
}

impl Default for Streets {
    fn default() -> Self {
        Self::new(Vec::new())
    }
}

impl Streets {
    /// Files some streets.
    pub fn new(streets: Vec<Street>) -> Self {
        let mut stretches = Vec::new();
        let mut areas = Vec::new();
        for (at, street) in streets.iter().enumerate() {
            for (part, ends) in street.line.windows(2).enumerate() {
                if let Some(area) = Area::around(ends.iter().copied()) {
                    stretches.push((at, part));
                    areas.push(area);
                }
            }
        }
        Self {
            grid: Grid::new(&areas, CELL),
            all: streets,
            stretches,
        }
    }

    /// Every street, or part of one.
    pub fn all(&self) -> &[Street] {
        &self.all
    }

    /// The nearest point of a street within some metres; of one for cars, if
    /// asked.
    pub fn near(&self, at: Vec2, within: f32, for_cars: bool) -> Option<Spot<'_>> {
        self.all_near(at, within, for_cars)
            .min_by(|(one, _), (other, _)| one.total_cmp(other))
            .map(|(_, spot)| spot)
    }

    /// The nearest point of every stretch around, with how far it is.
    fn all_near(
        &self,
        at: Vec2,
        within: f32,
        for_cars: bool,
    ) -> impl Iterator<Item = (f32, Spot<'_>)> {
        self.grid
            .near(Area::square(at, within))
            .filter_map(move |index| {
                let (street, part) = self.stretches[index];
                let street = &self.all[street];
                let (a, b) = (street.line[part], street.line[part + 1]);
                let nearest = closest_on_segment(at, a, b);
                let far = nearest.distance(at);
                (far <= within && (street.drivable || !for_cars)).then(|| {
                    let spot = Spot {
                        name: street.name.as_deref(),
                        at: nearest,
                        along: (b - a).normalize_or(Vec2::Y),
                    };
                    (far, spot)
                })
            })
    }

    /// The points of streets for cars around somewhere, the nearest first: a
    /// place for a car is one of these.
    pub fn stands(&self, at: Vec2, within: f32) -> Vec<Spot<'_>> {
        let mut stands = Vec::new();
        for index in self.grid.near(Area::square(at, within)) {
            let (street, part) = self.stretches[index];
            let street = &self.all[street];
            if !street.drivable {
                continue;
            }
            let (a, b) = (street.line[part], street.line[part + 1]);
            let pieces = (a.distance(b) / 4.0).ceil().max(1.0) as usize;
            for piece in 0..=pieces {
                let point = a.lerp(b, piece as f32 / pieces as f32);
                stands.push(Spot {
                    name: street.name.as_deref(),
                    at: point,
                    along: (b - a).normalize_or(Vec2::Y),
                });
            }
        }
        stands.retain(|spot| spot.at.distance(at) <= within);
        stands.sort_by(|one, other| {
            let far = |spot: &Spot<'_>| spot.at.distance_squared(at);
            far(one).total_cmp(&far(other))
        });
        stands
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_is_in_the_nearest_street() {
        let line = |east: f32| vec![Vec2::new(east, -50.0), Vec2::new(east, 50.0)];
        let street = |name: &str, east, cars| Street::new(Some(name.to_owned()), line(east), cars);
        let streets: Vec<Street> = [street("Corso", 0.0, true), street("Vicolo", 8.0, false)]
            .into_iter()
            .flatten()
            .collect();
        let streets = Streets::new(streets);
        let at = Vec2::new(7.0, 3.0);
        let name = |cars| streets.near(at, 20.0, cars).and_then(|spot| spot.name);
        assert_eq!((name(false), name(true)), (Some("Vicolo"), Some("Corso")));
        assert_eq!(streets.near(Vec2::new(90.0, 0.0), 20.0, false), None);
        let stands = streets.stands(at, 12.0);
        assert!(stands.len() > 3 && stands[0].at.distance(Vec2::new(0.0, 2.0)) < 3.0);
        assert!(Street::new(None, vec![Vec2::ZERO], true).is_none());
    }
}
