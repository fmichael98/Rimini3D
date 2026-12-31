//! Pebbles of the river set one by one in the mortar of a floor.
//!
//! The pebbles of a street are a picture put down again and again. On a floor
//! of its own, that one looks at from the wall above it, the same dark
//! pebbles would come back every two metres: here each has its place, its
//! outline, its colour and its turn, and the mortar between them is here
//! clean and there brown with earth, as on the photographs of the hollow of
//! Porta Galliana.

use core::f32::consts::TAU;

use glam::{Vec2, Vec3};
use rimini_domain::city::{City, Colour, Monument};
use rimini_domain::math::{sin_cos, to_world};
use rimini_domain::matter::Matter;
use rimini_domain::quay::{Laid, Quay};
use rimini_domain::rng::DetRng;

use super::waves::wave;
use super::{Skin, refined};
use crate::mesh::{Surface, Tint, shade, tint};
use crate::plan::{Region, intersection, triangles};

/// How far apart two pebbles are, about, in metres.
const APART: f32 = 0.195;
/// Half the length of a pebble, from the smallest to the largest, and how
/// much of its length its width is.
const LONG: (f32, f32) = (0.058, 0.11);
/// See [`LONG`].
const WIDE: (f32, f32) = (0.6, 0.95);
/// How much of a pebble stands out of the mortar, in metres: one walks on it.
const OUT: f32 = 0.01;
/// How many fell out and left mortar.
const GONE: f32 = 0.07;
/// The mortar where nobody told its colour.
const MORTAR: Tint = [0.62, 0.54, 0.41, 1.0];
/// The colour of its earth, and how much of it there is where there is most.
const EARTH: ([f32; 3], f32) = ([0.72, 0.6, 0.46], 0.75);
/// No side of a piece of mortar is longer than this: its colour changes.
const PIECE: f32 = 1.0;
/// What pebbles are like against their mortar: most are pale and grey, some
/// brown or yellow, a few dark.
const PEBBLES: [Tint; 7] = [
    [0.86, 0.88, 0.95, 1.0],
    [0.98, 0.98, 1.0, 1.0],
    [0.7, 0.72, 0.8, 1.0],
    [0.84, 0.78, 0.7, 1.0],
    [0.68, 0.6, 0.52, 1.0],
    [1.08, 1.07, 1.06, 1.0],
    [0.5, 0.52, 0.57, 1.0],
];

/// The mortar at a place.
fn mortar(plain: Tint, at: Vec2) -> Tint {
    let earth = ((wave(at, 1.7, 71) - 0.52) * 3.0).clamp(0.0, 1.0) * EARTH.1;
    let light = 0.93 + 0.14 * wave(at, 0.6, 72);
    let mut tint = shade(plain, light);
    for (part, brown) in tint.iter_mut().zip(EARTH.0) {
        *part *= 1.0 - earth + earth * brown;
    }
    tint
}

/// Whether a place is inside some regions.
fn holds(regions: &[Region], at: Vec2) -> bool {
    regions.iter().any(|region| {
        let sides = region.iter().flat_map(|ring| {
            let next = ring.iter().cycle().skip(1);
            ring.iter().zip(next)
        });
        sides
            .filter(|([ax, ay], [bx, by])| {
                (*ay > at.y) != (*by > at.y) && at.x < (bx - ax) * (at.y - ay) / (by - ay) + ax
            })
            .count()
            % 2
            == 1
    })
}

/// Lays the strips of a quay that are pebbles set in mortar, where nobody
/// was before.
pub(super) fn lay(city: &City, quay: &Quay, bounds: &Region, skin: &mut Skin) {
    let set = |laid: Laid| match laid {
        Laid::Set(tone) => Some(tone),
        Laid::Paved(..) | Laid::Grass => None,
    };
    for facet in quay.facets() {
        let Some(tone) = set(facet.laid()) else {
            continue;
        };
        let plain = tone.map_or(MORTAR, |tone: Colour| tint(tone));
        let plan: Region = vec![facet.corners().map(|(place, _)| place.to_array()).to_vec()];
        let wanted = intersection(&[plan], std::slice::from_ref(bounds));
        let free = skin.taken.left(&wanted);
        let (points, indices) = triangles(&free);
        let corners = indices.as_chunks::<3>().0.iter().filter_map(|corner| {
            match corner.map(|index| points.get(index as usize).copied()) {
                [Some(a), Some(b), Some(c)] => Some([a, b, c]),
                _ => None,
            }
        });
        let tile = Surface::Worn.tile_metres();
        for corners in refined(corners.collect(), PIECE) {
            let [a, b, c] = corners;
            let chunk = skin.world.chunk_at((a + b + c) / 3.0);
            chunk
                .made_of(Surface::Worn, Matter::Paving)
                .triangle_tinted(
                    corners.map(|at| to_world(at, facet.height_at(at))),
                    corners.map(|at| at / tile),
                    corners.map(|at| mortar(plain, at)),
                );
        }
        // A pebble lies over the side of its facet: there the next begins.
        let height = |at: Vec2| quay.height_at(at).unwrap_or_else(|| facet.height_at(at));
        // Under a wall nobody sees them.
        let hidden = |at: Vec2| {
            city.monuments().iter().any(|monument| match monument {
                Monument::OldWall(wall) => wall.fills(at, height(at) + 0.05),
                _ => false,
            })
        };
        for at in places(&free).filter(|at| !hidden(*at)) {
            pebble(quay, (at, plain), &height, skin);
        }
    }
}

/// Where the pebbles of some regions are: rows that are not straight, each
/// moved along by half a pebble. The same on the whole plan, so that two
/// pieces of a floor go on with each other's.
fn places(free: &[Region]) -> impl Iterator<Item = Vec2> + '_ {
    let corners = free.iter().flatten().flatten();
    let (low, high) = corners.fold((Vec2::MAX, Vec2::MIN), |(low, high), corner| {
        let corner = Vec2::from_array(*corner);
        (low.min(corner), high.max(corner))
    });
    let cell = |at: f32| (at / APART).floor() as i32;
    let rows = if low.x > high.x {
        0..0
    } else {
        cell(low.y) - 1..cell(high.y) + 2
    };
    rows.flat_map(move |row| (cell(low.x) - 1..cell(high.x) + 2).map(move |column| (column, row)))
        .map(|(column, row)| {
            let mut rng = lot(column, row, 0);
            let aside = if row % 2 == 0 { 0.0 } else { 0.5 };
            let moved = Vec2::new(rng.range(-0.36, 0.36), rng.range(-0.36, 0.36));
            (Vec2::new(column as f32 + aside, row as f32) + moved) * APART
        })
        .filter(|at| holds(free, *at))
}

fn lot(column: i32, row: i32, what: u64) -> DetRng {
    let place = u64::from(column.cast_unsigned()) << 32 | u64::from(row.cast_unsigned());
    DetRng::new(place ^ what ^ 0x434F_4242)
}

/// One pebble, its back a little over the mortar.
fn pebble(quay: &Quay, (at, plain): (Vec2, Tint), height: &dyn Fn(Vec2) -> f32, skin: &mut Skin) {
    const SIDES: usize = 6;
    let millimetres = (at * 1000.0).round();
    let mut rng = lot(millimetres.x as i32, millimetres.y as i32, 1);
    let long = rng.range(LONG.0, LONG.1);
    if rng.unit() < GONE || quay.outline().distance_to_edge(at) < long * 1.12 {
        return;
    }
    let wide = long * rng.range(WIDE.0, WIDE.1);
    let kind = PEBBLES[rng.below(PEBBLES.len() as u32) as usize];
    let under = mortar(plain, at);
    let light = rng.range(0.86, 1.1);
    let own: Tint = std::array::from_fn(|part| {
        // Clean: only a third of the earth of the mortar is on it.
        let clean = (under[part] + 2.0 * plain[part]) / 3.0;
        if part == 3 {
            1.0
        } else {
            clean * kind[part] * light
        }
    });
    let (sin, cos) = sin_cos(rng.range(0.0, TAU));
    let along = Vec2::new(cos, sin);
    let from = Vec2::new(rng.unit(), rng.unit());
    let start = rng.unit();
    let tile = Surface::Worn.tile_metres();
    let stands = OUT * rng.range(0.5, 1.0);
    let mesh = skin
        .world
        .chunk_at(at)
        .made_of(Surface::Worn, Matter::Paving);
    let rim: [u32; SIDES] = std::array::from_fn(|side| {
        let (up, right) = sin_cos((side as f32 + start) / SIDES as f32 * TAU);
        let uneven = rng.range(0.88, 1.1);
        let flat = (along * (right * long) + along.perp() * (up * wide)) * uneven;
        let round = along * right + along.perp() * up;
        let place = at + flat;
        mesh.vertex_along(
            to_world(place, height(place) + stands),
            (to_world(round * 0.55, 1.0), Vec3::X),
            from + flat / tile,
            shade(own, rng.range(0.9, 1.0)),
        )
    });
    // Flat on top: what makes its back round is its light.
    for corner in 1..SIDES - 1 {
        mesh.face(rim[0], rim[corner], rim[corner + 1]);
    }
}

#[cfg(test)]
mod tests {
    use rimini_domain::quay::fixtures::{quay_spec, quayside_parts, town};

    use super::*;
    use crate::ground::ground;
    use crate::mesh::World;

    /// The pebbles of the quay of the fixtures, laid in mortar.
    fn floor() -> (City, World) {
        let mut parts = quayside_parts();
        let mut spec = quay_spec();
        spec.strips.fill(Laid::Set(Some(Colour([205, 191, 166]))));
        let quay = Quay::new(&spec, &town()).expect("a quay");
        parts.terrain = town().with_quays(vec![quay]);
        let city = City::new(parts).expect("a bank");
        let mut world = World::default();
        ground(&city, &mut world);
        (city, world)
    }

    #[test]
    fn one_walks_on_them_and_no_two_are_alike() {
        let (city, world) = floor();
        let mut tops = 0;
        let mut tints = std::collections::BTreeSet::new();
        for (_, chunk) in world.chunks() {
            for (surface, mesh) in chunk.surfaces() {
                if surface != Surface::Worn {
                    continue;
                }
                for (place, colour) in mesh.positions.iter().zip(&mesh.colours) {
                    // On the very edge the ground is that of the street.
                    let at = Vec2::new(place[0], -place[2]);
                    let over = [0.0, 0.02, -0.02]
                        .map(|aside| place[1] - city.ground(at + Vec2::Y * aside))
                        .into_iter()
                        .fold(f32::INFINITY, |a, b| if a.abs() < b.abs() { a } else { b });
                    assert!(over.abs() < 0.02, "{place:?} is {over} over the ground");
                    tops += usize::from(over > 0.004);
                    tints.insert(colour[1].to_bits());
                }
            }
        }
        assert!(tops > 3_000, "{tops} pebbles");
        assert!(tints.len() > tops, "{} tints", tints.len());
    }
}
