//! How much of the sky every place of the town sees, and whether the sun
//! reaches it: the soft shade of the day, as a picture of the plan.
//!
//! In an alley one sees a strip of the sky, in a square nearly all of it,
//! under a portico only what comes in from the side; and the foot of a wall
//! is darker than its top. That is what tells a street from a drawing of
//! it. It never changes while one walks: so it is reckoned once, on squares
//! of the plan, and whoever draws asks the square he is over, as for the
//! lamps of the night ([`crate::lamplight`]).
//!
//! It is asked to what is **drawn**, not to the outlines of the map: every
//! triangle is laid on the plan, and each square keeps the highest thing
//! over it and the lowest ceiling over the heads. Trees are left out: light
//! comes through them, and they move.

use glam::{Vec2, Vec3};
use rimini_domain::city::City;
use rimini_domain::math::{TAU, sin_cos};

use crate::mesh::{Surface, World};

/// Side of a square, in metres.
pub const SQUARE: f32 = 1.5;
/// The second height the sky is looked at from, in metres above the ground:
/// the first is the ground itself.
pub const UPSTAIRS: f32 = 7.0;
/// The highest the shade of the third number of a [`Texel`] goes, and the
/// highest ceiling of the fourth, in metres above the ground.
pub const HIGHEST_SHADE: f32 = 32.0;
/// See [`HIGHEST_SHADE`].
pub const HIGHEST_CEILING: f32 = 25.5;

/// How high above the ground the eye of who looks from the ground is.
const LOW_EYE: f32 = 0.3;
/// A ceiling is over the heads: lower than this it is a table.
const OVERHEAD: f32 = 2.0;
/// Something higher than this above the ground, with no way under it, is a
/// house and no pavement.
const A_HOUSE: f32 = 2.2;
/// Ways of the compass the sky is looked at in.
const WAYS: usize = 12;
/// How far one looks for what hides the sky, step by step, in metres.
const STEPS: [f32; 14] = [
    0.75, 1.5, 2.25, 3.0, 4.0, 5.5, 7.5, 10.0, 13.0, 17.0, 23.0, 31.0, 42.0, 58.0,
];
/// How far from step to step one goes towards the sun, and how many times.
const TO_THE_SUN: (f32, usize) = (0.75, 80);

/// What a square of the plan says, each from 0 to 255: how much of the sky
/// one sees from the ground, and from [`UPSTAIRS`]; how high above the
/// ground the shade goes (0: the sun is on the ground; the most:
/// [`HIGHEST_SHADE`]); how high the ceiling is of what is deep under one (0:
/// none; the most: [`HIGHEST_CEILING`]).
pub type Texel = [u8; 4];

/// The light of the day on the plan.
#[derive(Debug, Clone, PartialEq)]
pub struct Skylight {
    /// The south-west corner.
    pub origin: Vec2,
    /// Squares from west to east.
    pub columns: usize,
    /// Squares from south to north.
    pub rows: usize,
    /// Row after row from the south-west.
    pub texels: Vec<Texel>,
}

/// What is drawn, square by square: metres above the sea.
struct Relief {
    origin: Vec2,
    columns: usize,
    rows: usize,
    ground: Vec<f32>,
    /// The highest thing over a square; the ground, if there is nothing.
    top: Vec<f32>,
    /// The lowest ceiling over the heads; no end, if there is none.
    ceiling: Vec<f32>,
}

impl Relief {
    fn of(city: &City, world: &World) -> Self {
        let bounds = city.bounds();
        let size = (bounds.size() / SQUARE).ceil().max(Vec2::ONE);
        let (columns, rows) = (size.x as usize, size.y as usize);
        let ground: Vec<f32> = (0..columns * rows)
            .map(|index| {
                let cell = Vec2::new((index % columns) as f32, (index / columns) as f32);
                city.ground(bounds.min + (cell + 0.5) * SQUARE)
            })
            .collect();
        let mut relief = Self {
            origin: bounds.min,
            columns,
            rows,
            top: ground.clone(),
            ceiling: vec![f32::INFINITY; columns * rows],
            ground,
        };
        for (_, chunk) in world.chunks() {
            for (surface, mesh) in chunk.surfaces() {
                if matches!(
                    surface,
                    Surface::Fronds | Surface::Foliage | Surface::Bark | Surface::PaleBark
                ) {
                    continue;
                }
                for corners in mesh.indices.as_chunks::<3>().0 {
                    let corner = |index: u32| mesh.positions.get(index as usize).copied();
                    if let [Some(a), Some(b), Some(c)] = corners.map(corner) {
                        relief.lay([a, b, c].map(Vec3::from));
                    }
                }
            }
        }
        relief
    }

    /// Lays a triangle on the squares whose middle it is over.
    fn lay(&mut self, triangle: [Vec3; 3]) {
        let [a, b, c] =
            triangle.map(|at| (Vec2::new(at.x, -at.z) - self.origin) / SQUARE - Vec2::splat(0.5));
        let area = (b - a).perp_dot(c - a);
        if area.abs() < 1e-6 {
            // Seen from above it is a line: a wall.
            return;
        }
        // Corners turn to the left for who sees the front: from above, or
        // from below it is a ceiling.
        let looks_down = area < 0.0;
        let low = a.min(b).min(c).ceil().max(Vec2::ZERO);
        let high = a.max(b).max(c).floor();
        if high.min_element() < 0.0 {
            return;
        }
        let last = (
            (high.x as usize).min(self.columns - 1),
            (high.y as usize).min(self.rows - 1),
        );
        for row in low.y as usize..=last.1 {
            for column in low.x as usize..=last.0 {
                let at = Vec2::new(column as f32, row as f32);
                let wa = (b - at).perp_dot(c - at) / area;
                let wb = (c - at).perp_dot(a - at) / area;
                let wc = 1.0 - wa - wb;
                if wa.min(wb).min(wc) < -1e-4 {
                    continue;
                }
                let height = wa * triangle[0].y + wb * triangle[1].y + wc * triangle[2].y;
                let cell = row * self.columns + column;
                self.top[cell] = self.top[cell].max(height);
                if looks_down && height > self.ground[cell] + OVERHEAD {
                    self.ceiling[cell] = self.ceiling[cell].min(height);
                }
            }
        }
    }

    fn cell(&self, at: Vec2) -> Option<usize> {
        let cell = ((at - self.origin) / SQUARE).floor();
        let inside =
            cell.min_element() >= 0.0 && cell.x < self.columns as f32 && cell.y < self.rows as f32;
        inside.then(|| cell.y as usize * self.columns + cell.x as usize)
    }

    fn middle(&self, index: usize) -> Vec2 {
        let cell = Vec2::new((index % self.columns) as f32, (index / self.columns) as f32);
        self.origin + (cell + 0.5) * SQUARE
    }

    fn covered(&self, index: usize) -> bool {
        self.ceiling[index].is_finite()
    }

    /// Whether a square is inside a house: nobody stands there.
    fn solid(&self, index: usize) -> bool {
        !self.covered(index) && self.top[index] > self.ground[index] + A_HOUSE
    }

    /// How much of the sky one sees from a place at a height, each part of
    /// it counted for the light it gives to a level ground. What is over the
    /// place itself hides the sky as far as it goes without a break; farther
    /// off a roof is a house.
    fn sky(&self, at: Vec2, height: f32, ways: &[Vec2]) -> f32 {
        // The part of a circle between two slants, for the level ground.
        let weight = |slant: f32| {
            if slant.is_finite() {
                slant * slant / (1.0 + slant * slant)
            } else {
                1.0
            }
        };
        let own = self
            .cell(at)
            .map_or(f32::INFINITY, |cell| self.ceiling[cell]);
        let seen: f32 = ways
            .iter()
            .map(|way| {
                let (mut low, mut high) = (0.0_f32, f32::INFINITY);
                let mut under = own > height && own.is_finite();
                for distance in STEPS {
                    let Some(cell) = self.cell(at + *way * distance) else {
                        break;
                    };
                    let ceiling = self.ceiling[cell];
                    under &= ceiling.is_finite() && ceiling > height;
                    if under {
                        high = high.min((ceiling - height) / distance);
                    } else {
                        low = low.max((self.top[cell] - height) / distance);
                    }
                }
                (weight(high) - weight(low)).max(0.0)
            })
            .sum();
        seen / ways.len() as f32
    }

    /// Up to which height, above the sea, a place is in the shade; `rise`
    /// is how much the sun climbs for every metre towards it.
    fn shade(&self, index: usize, towards: Vec2, rise: f32) -> f32 {
        let (at, ground) = (self.middle(index), self.ground[index]);
        let mut under = self.covered(index);
        let (mut low, mut high) = (f32::NEG_INFINITY, f32::INFINITY);
        for step in 1..=TO_THE_SUN.1 {
            let distance = step as f32 * TO_THE_SUN.0;
            let Some(cell) = self.cell(at + towards * distance) else {
                break;
            };
            under &= self.covered(cell);
            if under {
                high = high.min(self.ceiling[cell] - distance * rise);
            } else if cell != index {
                low = low.max(self.top[cell] - distance * rise);
            }
        }
        if high < ground + LOW_EYE {
            // The sun does not come in under this roof.
            return f32::INFINITY;
        }
        low
    }

    /// Whether a square is well under a roof: covered, and so are, or are
    /// walls, the four beside it. The edge of the eaves is not.
    fn deep(&self, index: usize) -> bool {
        let (column, row) = (index % self.columns, index / self.columns);
        self.covered(index)
            && column > 0
            && row > 0
            && column + 1 < self.columns
            && row + 1 < self.rows
            && [
                index - 1,
                index + 1,
                index - self.columns,
                index + self.columns,
            ]
            .into_iter()
            .all(|beside| self.covered(beside) || self.solid(beside))
    }
}

/// The squares inside the houses next to an open one see from the ground
/// what those see: the foot of a wall falls half on one and half on the
/// other.
fn spread(relief: &Relief, seen: &mut [f32]) {
    let open = |index: usize| !relief.solid(index);
    let before = seen.to_vec();
    for (index, part) in seen.iter_mut().enumerate() {
        if open(index) {
            continue;
        }
        let (column, row) = (index % relief.columns, index / relief.columns);
        let (mut total, mut count) = (0.0, 0.0);
        for other_row in row.saturating_sub(1)..(row + 2).min(relief.rows) {
            for other in column.saturating_sub(1)..(column + 2).min(relief.columns) {
                let beside = other_row * relief.columns + other;
                if open(beside) {
                    total += before[beside];
                    count += 1.0;
                }
            }
        }
        if count > 0.0 {
            *part = total / count;
        }
    }
}

/// The light of the day on the plan of a town, with the sun `towards` a
/// direction of the world.
#[must_use]
pub fn skylight(city: &City, world: &World, towards: Vec3) -> Skylight {
    let relief = Relief::of(city, world);
    let ways: Vec<Vec2> = (0..WAYS)
        .map(|way| {
            let (sin, cos) = sin_cos((way as f32 + 0.5) * TAU / WAYS as f32);
            Vec2::new(cos, sin)
        })
        .collect();
    let along = Vec2::new(towards.x, -towards.z);
    let rise = towards.y / along.length().max(1e-3);
    let along = along.normalize_or(Vec2::NEG_Y);
    let count = relief.columns * relief.rows;
    let mut from_the_ground = Vec::with_capacity(count);
    let mut from_upstairs = Vec::with_capacity(count);
    for index in 0..count {
        let (at, ground) = (relief.middle(index), relief.ground[index]);
        // Who is over a roof looks from the roof.
        let above = if relief.solid(index) || relief.covered(index) {
            relief.top[index] + LOW_EYE
        } else {
            f32::NEG_INFINITY
        };
        let upstairs = relief.sky(at, (ground + UPSTAIRS).max(above), &ways);
        from_upstairs.push(upstairs);
        from_the_ground.push(if relief.solid(index) {
            upstairs
        } else {
            relief.sky(at, ground + LOW_EYE, &ways)
        });
    }
    spread(&relief, &mut from_the_ground);
    let byte = |part: f32| (part.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
    let texels = (0..count)
        .map(|index| {
            let ground = relief.ground[index];
            let ceiling = if relief.deep(index) {
                relief.ceiling[index] - ground
            } else {
                0.0
            };
            [
                byte(from_the_ground[index]),
                byte(from_upstairs[index]),
                byte((relief.shade(index, along, rise) - ground) / HIGHEST_SHADE),
                byte(ceiling / HIGHEST_CEILING),
            ]
        })
        .collect();
    Skylight {
        origin: relief.origin,
        columns: relief.columns,
        rows: relief.rows,
        texels,
    }
}

impl Skylight {
    /// What the square over a place of the plan says; nothing outside.
    #[must_use]
    pub fn at(&self, place: Vec2) -> Option<Texel> {
        let cell = ((place - self.origin) / SQUARE).floor();
        if cell.min_element() < 0.0 || cell.x >= self.columns as f32 {
            return None;
        }
        self.texels
            .get(cell.y as usize * self.columns + cell.x as usize)
            .copied()
    }
}

#[cfg(test)]
mod tests {
    use rimini_domain::floor::fixtures::square_parts;

    use super::*;
    use crate::{Detail, build_with};

    /// A sun halfway up, over the south.
    const SOUTH: Vec3 = Vec3::new(0.0, 1.0, 1.0);

    fn lit() -> (City, Skylight) {
        let city = City::new(square_parts()).expect("a city");
        let world = build_with(&city, Detail::Light);
        let light = skylight(&city, &world, SOUTH);
        (city, light)
    }

    /// Open places of the plan at a distance from the walls of the houses
    /// that begin on the ground, and what they say.
    fn before_the_walls(city: &City, light: &Skylight, distance: f32) -> Vec<(Vec2, Texel)> {
        city.buildings()
            .iter()
            .filter(|building| building.base() < 0.5)
            .flat_map(|building| building.outline().edges())
            .filter(|(a, b)| a.distance(*b) > 8.0)
            .filter_map(|(a, b)| {
                let out = -(b - a).try_normalize()?.perp();
                let at = a.midpoint(b) + out * distance;
                let open = city.building_at(at).is_none();
                open.then(|| light.at(at).map(|texel| (at, texel)))?
            })
            .collect()
    }

    #[test]
    fn a_wall_hides_half_of_the_sky_at_its_foot_and_less_farther_off() {
        let (city, light) = lit();
        let mean = |distance: f32| {
            let seen = before_the_walls(&city, &light, distance);
            assert!(seen.len() > 3, "{}", seen.len());
            seen.iter()
                .map(|(_, texel)| f32::from(texel[0]))
                .sum::<f32>()
                / seen.len() as f32
        };
        let (near, far) = (mean(1.2), mean(9.0));
        assert!((40.0..175.0).contains(&near), "{near}");
        assert!(far > near + 25.0, "{far} against {near}");
        // From upstairs one always sees more of it than from the ground.
        for (at, texel) in before_the_walls(&city, &light, 1.2) {
            assert!(texel[1] + 3 >= texel[0], "{at}: {texel:?}");
        }
    }

    #[test]
    fn the_shade_lies_behind_the_houses_and_not_before_them() {
        let (city, light) = lit();
        let (mut before, mut behind) = (0, 0);
        for building in city.buildings().iter().filter(|one| one.base() < 0.5) {
            for (a, b) in building
                .outline()
                .edges()
                .filter(|(a, b)| a.distance(*b) > 8.0)
            {
                let Some(out) = (b - a).try_normalize().map(|along| -along.perp()) else {
                    continue;
                };
                let at = a.midpoint(b) + out * 1.6;
                if city.building_at(at).is_some() {
                    continue;
                }
                let Some(texel) = light.at(at) else { continue };
                // The sun is over the south: the north side is in the shade
                // to near the top of the house.
                if out.y > 0.9 {
                    assert!(texel[2] > 20, "{at}: {texel:?}");
                    behind += 1;
                } else if out.y < -0.9 && texel[2] == 0 {
                    before += 1;
                }
            }
        }
        assert!(behind > 0 && before > 0, "{behind} behind, {before} before");
    }

    #[test]
    fn under_a_portico_one_sees_less_sky_than_before_it_and_a_ceiling() {
        let (city, light) = lit();
        let deep: Vec<Texel> = light
            .texels
            .iter()
            .copied()
            .filter(|texel| texel[3] > 0)
            .collect();
        assert!(deep.len() > 10, "{}", deep.len());
        let mean = |texels: &[Texel]| {
            texels.iter().map(|texel| f32::from(texel[0])).sum::<f32>() / texels.len() as f32
        };
        let before: Vec<Texel> = before_the_walls(&city, &light, 4.0)
            .into_iter()
            .map(|(_, texel)| texel)
            .collect();
        assert!(
            mean(&deep) + 25.0 < mean(&before),
            "{} against {}",
            mean(&deep),
            mean(&before)
        );
    }

    #[test]
    fn the_same_town_is_always_lit_the_same() {
        assert_eq!(lit().1, lit().1);
    }
}
