//! The city as the rules see it: where one stands, what stops a shot, and
//! the places with a name.
//!
//! The city itself never changes, and every copy of a [`World`] shares it;
//! what changes are its [`Things`], that each copy has for itself. So whoever
//! asks where one can go asks here, and not the [`Walkable`] and the
//! [`Solid`], that do not know that a bench has gone.

use alloc::sync::Arc;

use glam::{Vec2, Vec3};

use crate::body::Body;
use crate::math::to_world;
use crate::matter::Matter;
use crate::solid::{Hit, Ray, Solid};
use crate::streets::Streets;
use crate::things::{Sees, Things};
use crate::walkable::{STEP_RISE, Stature, Support, Walkable};

/// Carriageways are drawn this much lower than the ground of the data, at
/// most (the map says 12 cm): so far down we look for the drawn asphalt.
const DEEPEST_ROAD: f32 = 0.2;
/// How far under the ground of the data water is looked for.
const DEEPEST_WATER: f32 = 15.0;
/// How much of who stands in it is under water.
const WADING: f32 = 1.2;

/// Higher than this over the ground something is a thing one climbs on, not
/// a step of the ground: the map leaves it out of its floors.
const ON_A_THING: f32 = 0.31;
/// Steeper than this (the rise of its normal) nothing carries the feet.
const TOO_STEEP: f32 = 0.5;
/// From this high over the ground one is among the roofs.
const ROOFS_FROM: f32 = 2.0;
/// How many leaves and panes one looks through for what carries the feet.
const LAYERS: usize = 8;

/// What a place is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PlaceKind {
    /// A square.
    Square,
    /// A monument.
    Monument,
    /// A church.
    Church,
    /// Something else, or something the map has and we do not know yet.
    Other,
}

/// A place with a name, and where to stand to have it in front.
#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    /// Its name.
    pub name: String,
    /// What it is.
    pub kind: PlaceKind,
    /// Its middle, on the plan.
    pub at: Vec2,
    /// Where to appear to see it.
    pub seen_from: Vec2,
    /// The yaw that looks at it from there.
    pub yaw: f32,
}

/// What is under the feet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Footing {
    /// Metres above the sea.
    pub height: f32,
    /// What it is made of: for the sound of steps.
    pub matter: Matter,
}

/// See the [module docs](self).
#[derive(Debug, Clone)]
pub struct World {
    walkable: Arc<Walkable>,
    solid: Arc<Solid>,
    places: Arc<[Place]>,
    streets: Arc<Streets>,
    /// Where one begins when nobody says otherwise.
    start: Vec2,
    things: Things,
}

impl World {
    /// Puts the city together.
    pub fn new(walkable: Walkable, solid: Solid, places: Vec<Place>, start: Vec2) -> Self {
        Self {
            walkable: Arc::new(walkable),
            solid: Arc::new(solid),
            places: places.into(),
            streets: Arc::default(),
            start,
            things: Things::default(),
        }
    }

    /// The same with the things of its streets. Those that only rest there are
    /// let down on what is drawn: the asphalt is lower than the data say.
    #[must_use]
    pub fn with_things(mut self, things: Things) -> Self {
        self.things = things.let_down(|at, high| self.footing(at, high).height);
        self
    }

    /// The same city with every thing where the map has put it.
    #[must_use]
    pub fn as_built(&self) -> Self {
        Self {
            things: self.things.as_built(),
            ..self.clone()
        }
    }

    /// The things of its streets.
    pub fn things(&self) -> &Things {
        &self.things
    }

    pub(crate) fn things_mut(&mut self) -> &mut Things {
        &mut self.things
    }

    /// The same with its streets.
    #[must_use]
    pub fn with_streets(mut self, streets: Streets) -> Self {
        self.streets = Arc::new(streets);
        self
    }

    /// The streets.
    pub fn streets(&self) -> &Streets {
        &self.streets
    }

    /// Where one stands and what stops a body, of the city alone.
    pub fn walkable(&self) -> &Walkable {
        &self.walkable
    }

    /// What stops a shot, of the city alone.
    pub fn solid(&self) -> &Solid {
        &self.solid
    }

    /// The places with a name, as the map lists them.
    pub fn places(&self) -> &[Place] {
        &self.places
    }

    /// The place with this name.
    pub fn place(&self, name: &str) -> Option<&Place> {
        self.places.iter().find(|place| place.name == name)
    }

    /// Whether a point is in the city, and not on the lawn beyond it.
    pub fn holds(&self, at: Vec2) -> bool {
        let (low, high) = self.walkable.free_places().bounds();
        at.cmpge(low).all() && at.cmple(high).all()
    }

    /// Where one begins when nobody says otherwise.
    pub fn start(&self) -> Vec2 {
        self.start
    }

    /// What feet at this height stand on. The data of the map put the
    /// carriageways as high as their kerbs: on asphalt, what is drawn wins.
    pub fn footing(&self, at: Vec2, feet: f32) -> Footing {
        let floor = self.bare_footing(at, feet);
        self.things
            .top_at(at, feet + STEP_RISE)
            .filter(|(height, ..)| *height > floor.height)
            .map_or(floor, |(height, matter, _)| Footing { height, matter })
    }

    /// The same without the things of the street.
    fn bare_footing(&self, at: Vec2, feet: f32) -> Footing {
        let ground = match self.walkable.support(at, feet) {
            Support::Floor { height, matter } => return Footing { height, matter },
            Support::Ground { height } => height,
        };
        let above = 0.05;
        let drawn = Ray::new(to_world(at, ground + above), -Vec3::Y)
            .and_then(|down| self.solid.first_hit(&down, above + DEEPEST_ROAD));
        match drawn {
            Some(hit) if hit.matter == Matter::Asphalt => Footing {
                height: hit.point.y.min(ground),
                matter: hit.matter,
            },
            Some(hit) => Footing {
                height: ground,
                matter: hit.matter,
            },
            None => self.in_the_water(at, ground).unwrap_or(Footing {
                height: ground,
                matter: Matter::Other,
            }),
        }
    }

    /// What the feet of somebody at this height stand on, up there too: on
    /// roofs, walls, benches. The data of the map say only the ground and
    /// its floors; for the rest it is the drawn city that carries, where it
    /// looks up. Only who has left the ground gets on a thing.
    pub fn stance(&self, at: Vec2, feet: f32) -> Footing {
        let floor = self.footing(at, feet);
        let ground = self.walkable.terrain().height_at(at);
        if feet <= ground + 0.05 {
            return floor;
        }
        let climbs = if feet > ground + ON_A_THING {
            STEP_RISE
        } else {
            0.0
        };
        let least = floor.height.max(ground + ON_A_THING);
        self.thing_under(at, feet + climbs, least, Sees::All)
            .unwrap_or(floor)
    }

    /// What a wheel rolls on that stands at this height and gets on things up
    /// to `climb` higher: the ground and its floors, and what is drawn on
    /// them, kerbs, steps, edges of flower beds, low walls.
    pub fn rolled(&self, at: Vec2, from: f32, climb: f32) -> Footing {
        let floor = self.bare_footing(at, from + climb - STEP_RISE);
        self.thing_under(at, from + climb, floor.height + 0.03, Sees::Wheels)
            .unwrap_or(floor)
    }

    /// Where a body that goes from one point to another at this height ends:
    /// up on the roofs the data of the map know neither chimneys nor the
    /// walls between two houses, and there the drawn ones stop.
    pub fn past_drawn_walls(&self, from: Vec2, to: Vec2, body: Stature) -> Vec2 {
        let ground = self.walkable.terrain().height_at(from);
        if body.feet < ground + ROOFS_FROM {
            return to;
        }
        let mut to = to;
        for part in [0.25, 0.7] {
            let start = to_world(from, body.feet + body.tall * part);
            let way = to_world(to, body.feet + body.tall * part) - start;
            let reach = way.length() + body.radius;
            let hit = Ray::new(start, way).and_then(|ray| self.solid.first_hit(&ray, reach));
            let Some(hit) = hit.filter(|hit| hit.normal.y.abs() < TOO_STEEP) else {
                continue;
            };
            if hit.matter == Matter::Foliage {
                continue;
            }
            let normal = Vec2::new(hit.normal.x, -hit.normal.z).normalize_or_zero();
            let gap = (to - Vec2::new(hit.point.x, -hit.point.z)).dot(normal);
            to += normal * (body.radius - gap).max(0.0);
        }
        to
    }

    /// The highest drawn thing that carries the feet, between two heights.
    fn thing_under(&self, at: Vec2, from: f32, least: f32, sees: Sees) -> Option<Footing> {
        let mut top = from;
        for _ in 0..LAYERS {
            let down = Ray::new(to_world(at, top), -Vec3::Y)?;
            let hit = self.hit(&down, (top - least).max(0.0), sees)?;
            let gives = matches!(hit.matter, Matter::Foliage | Matter::Water | Matter::Glass);
            if hit.normal.y >= TOO_STEEP && !gives {
                return Some(Footing {
                    height: hit.point.y,
                    matter: hit.matter,
                });
            }
            top = hit.point.y - 0.01;
        }
        None
    }

    fn hit(&self, ray: &Ray, reach: f32, sees: Sees) -> Option<Hit> {
        let wall = self.solid.first_hit(ray, reach);
        let reach = wall.map_or(reach, |hit| hit.distance);
        self.things.first_hit(ray, reach, sees).or(wall)
    }

    /// The first thing that stops a shot within `reach` metres.
    pub fn first_hit(&self, ray: &Ray, reach: f32) -> Option<Hit> {
        self.hit(ray, reach, Sees::Shots)
    }

    /// The first thing in the way of who looks on: not what flies about.
    pub fn first_standing(&self, ray: &Ray, reach: f32) -> Option<Hit> {
        self.hit(ray, reach, Sees::Standing)
    }

    /// Whether nothing stands between two points.
    pub fn is_clear(&self, from: Vec3, to: Vec3) -> bool {
        let distance = from.distance(to);
        Ray::new(from, to - from).is_none_or(|ray| self.first_hit(&ray, distance - 0.01).is_none())
    }

    /// The nearest place to `at` where a body does not touch what stops it.
    pub fn push_out(&self, at: Vec2, body: Stature) -> Vec2 {
        let mut at = self.walkable.push_out(at, body);
        let rescue = self.walkable.rescue();
        for _ in 0..3 {
            let ground = self.walkable.terrain().height_at(at);
            let freed = self.things.push_out(at, body, ground, rescue);
            if freed == at {
                break;
            }
            at = self.walkable.push_out(freed, body);
        }
        at
    }

    /// Whether a body can be here without touching anything.
    pub fn has_room(&self, at: Vec2, body: Stature) -> bool {
        self.push_out(at, body).distance_squared(at) < 1e-6
    }

    /// Whether somebody here brushes against leaves.
    pub fn is_in_leaves(&self, at: Vec2, body: Stature) -> bool {
        self.walkable.is_in_leaves(at, body) || {
            let ground = self.walkable.terrain().height_at(at);
            self.things.is_in_leaves(at, body, ground)
        }
    }

    /// The highest surface at a point, whatever the height; not an umbrella,
    /// nor anything else of the street.
    pub fn top_support(&self, at: Vec2) -> Support {
        self.walkable.top_support(at)
    }

    /// The data go straight over rivers, as if frozen: where only water is
    /// drawn, one is in it up to the chest.
    fn in_the_water(&self, at: Vec2, ground: f32) -> Option<Footing> {
        let down = Ray::new(to_world(at, ground), -Vec3::Y)?;
        let hit = self.solid.first_hit(&down, DEEPEST_WATER)?;
        (hit.matter == Matter::Water).then_some(Footing {
            height: hit.point.y - WADING,
            matter: Matter::Water,
        })
    }

    /// Whether somebody has fallen in a river, and cannot get out.
    pub fn is_sunk(&self, body: &Body) -> bool {
        let ground = self.walkable.terrain().height_at(body.at());
        // Cheap first: nearly everybody is on the ground.
        !body.is_airborne()
            && body.feet() < ground - WADING / 2.0
            && self.footing(body.at(), body.feet()).matter == Matter::Water
    }

    /// Whether a body can be put down here: on a free square, with room.
    pub fn is_free(&self, at: Vec2, radius: f32, tall: f32) -> bool {
        let feet = self.walkable.top_support(at).height();
        self.walkable.free_places().holds(at) && self.has_room(at, Stature { radius, feet, tall })
    }

    /// The free place nearest to a point, within a few steps; the point
    /// itself when there is none.
    pub fn free_near(&self, wanted: Vec2, radius: f32, tall: f32) -> Vec2 {
        if self.is_free(wanted, radius, tall) {
            return wanted;
        }
        self.walkable
            .free_places()
            .near(wanted, 40.0)
            .filter(|at| self.is_free(*at, radius, tall))
            .min_by(|one, other| {
                one.distance_squared(wanted)
                    .total_cmp(&other.distance_squared(wanted))
            })
            .unwrap_or(wanted)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;

    #[test]
    fn on_the_road_the_feet_are_on_the_asphalt() {
        let world = fixtures::world();
        let road = world.footing(fixtures::ROAD_AT, 0.0);
        assert_eq!(road.matter, Matter::Asphalt);
        assert!((road.height + 0.12).abs() < 1e-4);
        let square = world.footing(Vec2::ZERO, 0.0);
        assert_eq!((square.height, square.matter), (0.0, Matter::Paving));
        let step = world.footing(fixtures::STEPS_AT, 0.0);
        assert_eq!((step.height, step.matter), (0.25, Matter::Stone));
    }

    #[test]
    fn roofs_and_blocks_carry_who_is_up_there_and_nobody_else() {
        let world = fixtures::world();
        let roof = fixtures::ROOF_AT;
        let up = world.stance(roof, 12.0);
        assert_eq!(up.matter, Matter::Terracotta, "not the ivy, not the glass");
        assert!((up.height - 10.0).abs() < 1e-3, "{}", up.height);
        // A step up the slope is climbed; from the street it is not reached.
        assert!((world.stance(roof, 9.8).height - 10.0).abs() < 1e-3);
        assert_eq!(world.stance(roof, 0.0).height, 0.0);
        assert_eq!(world.stance(roof, 5.0).height, 0.0);
        let block = fixtures::BLOCK_AT;
        assert_eq!(
            world.stance(block, 0.0).height,
            0.0,
            "one walks at its foot"
        );
        assert_eq!(world.stance(block, 1.0).height, fixtures::BLOCK_TOP);
        // A car stays on the road.
        assert_eq!(world.footing(roof, 12.0).height, 0.0);
    }

    #[test]
    fn a_wheel_gets_on_what_is_low_enough() {
        let world = fixtures::world();
        let block = fixtures::BLOCK_AT;
        assert_eq!(world.rolled(block, 0.0, 0.4).height, 0.0, "too high");
        let on = world.rolled(block, 0.5, 0.4);
        assert_eq!((on.height, on.matter), (fixtures::BLOCK_TOP, Matter::Stone));
        let second = fixtures::STEPS_AT + Vec2::X;
        assert_eq!(world.rolled(second, 0.0, 0.4).height, 0.0);
        assert_eq!(world.rolled(second, 0.25, 0.4).height, 0.5);
    }

    #[test]
    fn up_there_the_drawn_walls_stop_too() {
        let world = fixtures::world();
        let body = |feet| Stature {
            radius: 0.32,
            feet,
            tall: 1.8,
        };
        // The front of the house, from the west.
        let (from, to) = (Vec2::new(9.6, 3.0), Vec2::new(9.75, 3.1));
        let stopped = world.past_drawn_walls(from, to, body(4.0));
        assert!(
            (stopped - Vec2::new(9.68, 3.1)).length() < 1e-3,
            "{stopped}"
        );
        // Over it, and on the ground where the data say all, nothing changes.
        assert_eq!(world.past_drawn_walls(from, to, body(9.0)), to);
        assert_eq!(world.past_drawn_walls(from, to, body(0.0)), to);
    }

    #[test]
    fn a_river_is_not_walked_on() {
        let world = fixtures::world();
        let pond = world.footing(fixtures::POND_AT, 0.0);
        assert_eq!(pond.matter, Matter::Water);
        assert!((pond.height + 2.7).abs() < 1e-4, "{}", pond.height);
    }

    #[test]
    fn nobody_is_put_down_in_a_wall() {
        let world = fixtures::world();
        assert!(world.is_free(Vec2::ZERO, 0.32, 1.8));
        let wall = Vec2::new(9.9, 0.0);
        assert!(!world.is_free(wall, 0.32, 1.8));
        let near = world.free_near(wall, 0.32, 1.8);
        assert!(world.is_free(near, 0.32, 1.8) && near.distance(wall) < 3.0);
        assert!(world.place("Piazza di prova").is_some() && world.place("Atlantide").is_none());
    }
}
