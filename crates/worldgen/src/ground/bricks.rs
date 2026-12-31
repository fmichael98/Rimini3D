//! Bricks laid on the ground in straight rows, on edge.
//!
//! One picture of bricks put down again and again shows from any stair above
//! it: its darkest bricks come back every metre and a half, in lines across
//! the whole square. But two rows touch only at their joint. So a square is
//! laid a few rows at a time, each handful taken from a place of its own on
//! the picture and of a shade of its own: no two alike, and no seam.

use glam::Vec2;
use rimini_domain::math::to_world;
use rimini_domain::rng::DetRng;
use rimini_materials::PALE_BRICK_COURSES;

use super::refined;
use super::run::Run;
use super::waves::wave;
use crate::mesh::{Surface, Tint, World, shade};
use crate::plan::{Region, intersection, triangles};

/// How many rows go down together: so many, one or two more or less.
const HANDFUL: i32 = 6;
const MORE: u32 = 4;
/// A handful goes this far over the one before it, in metres.
const OVER: f32 = 0.001;
/// The shade changes along a row: no side of a piece is longer than this,
/// in metres.
const PIECE: f32 = 2.6;
/// How much darker a handful can be than the next, and how much darker the
/// bricks are where they stay damp, in patches this many metres across (by
/// eye, on a photograph of the court of piazza sull'Acqua from above).
const SHADES: f32 = 0.07;
const DAMP: (f32, f32) = (0.3, 3.4);

/// The row a handful begins with. The same everywhere on the plan, so that
/// two pieces of a square go on with each other's rows.
fn first_row(handful: i32) -> i32 {
    handful * HANDFUL + lot(handful, 0).below(MORE) as i32
}

fn lot(handful: i32, what: u64) -> DetRng {
    DetRng::new((u64::from(handful.unsigned_abs()) << 3) ^ (u64::from(handful < 0) << 2) ^ what)
}

/// Lays some regions in bricks whose rows run along `run`, at the height the
/// ground has at each place.
pub(super) fn lay(
    regions: &[Region],
    height: &dyn Fn(Vec2) -> f32,
    tint: Tint,
    run: &Run,
    world: &mut World,
) {
    let tile = Surface::PaleBrick.tile_metres();
    let row = tile / PALE_BRICK_COURSES as f32;
    let corners = regions.iter().flatten().flatten();
    // Along the rows and across them, in metres.
    let (low, high) = corners
        .map(|corner| run.uv(Vec2::from_array(*corner), tile) * tile)
        .fold((Vec2::MAX, Vec2::MIN), |(low, high), at| {
            (low.min(at), high.max(at))
        });
    if low.x > high.x {
        return;
    }
    let mut handful = (low.y / row / HANDFUL as f32).floor() as i32 - 1;
    while (first_row(handful) as f32) * row < high.y {
        let (from, to) = (first_row(handful) as f32, first_row(handful + 1) as f32);
        let across = (from * row, to * row + OVER);
        let place = |along: f32, down: f32| {
            let at = run.origin + run.along * (along - run.start) - run.along.perp() * down;
            at.to_array()
        };
        // Counter-clockwise: `down` is to the right of the rows.
        let band: Region = vec![vec![
            place(low.x - 1.0, across.1),
            place(high.x + 1.0, across.1),
            place(high.x + 1.0, across.0),
            place(low.x - 1.0, across.0),
        ]];
        let mut lot = lot(handful, 1);
        let from_there = Vec2::new(
            lot.unit(),
            lot.below(PALE_BRICK_COURSES) as f32 / PALE_BRICK_COURSES as f32,
        );
        let own = 1.0 - SHADES * lot.unit();
        let (points, indices) = triangles(&intersection(regions, &[band]));
        let pieces = indices.as_chunks::<3>().0.iter().filter_map(|corner| {
            match corner.map(|index| points.get(index as usize).copied()) {
                [Some(a), Some(b), Some(c)] => Some([a, b, c]),
                _ => None,
            }
        });
        for corners in refined(pieces.collect(), PIECE) {
            let [a, b, c] = corners;
            let mesh = world
                .chunk_at((a + b + c) / 3.0)
                .surface(Surface::PaleBrick);
            mesh.triangle_tinted(
                corners.map(|at| to_world(at, height(at))),
                corners.map(|at| run.uv(at, tile) + from_there),
                corners.map(|at| shade(tint, own * (1.0 - DAMP.0 * wave(at, DAMP.1, 31)))),
            );
        }
        handful += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::area;

    /// A court with a corner cut off, its rows running askew.
    fn court() -> (Vec<Region>, Run) {
        let outline = vec![[-6.0, -4.0], [7.0, -5.0], [7.5, 4.0], [1.0, 6.0]];
        let along = Vec2::new(0.8, 0.6);
        (vec![vec![outline]], Run::by_the_compass(along))
    }

    /// The triangles as laid: on the plan, on the picture, and their tints.
    fn laid() -> Vec<[(Vec2, Vec2, f32); 3]> {
        let (regions, run) = court();
        let mut world = World::default();
        lay(&regions, &|_| 0.6, [0.5, 0.2, 0.1, 1.0], &run, &mut world);
        let meshes = world.chunks().flat_map(|(_, chunk)| chunk.surfaces());
        meshes
            .flat_map(|(_, mesh)| {
                mesh.indices.as_chunks::<3>().0.iter().map(|corners| {
                    corners.map(|index| {
                        let index = index as usize;
                        let [x, _, z] = mesh.positions[index];
                        let picture = Vec2::from_array(mesh.uvs[index]);
                        (Vec2::new(x, -z), picture, mesh.colours[index][0])
                    })
                })
            })
            .collect()
    }

    #[test]
    fn the_rows_cover_the_court_once_and_look_up() {
        let doubled = |piece: &[(Vec2, Vec2, f32); 3]| {
            (piece[1].0 - piece[0].0).perp_dot(piece[2].0 - piece[0].0)
        };
        let pieces = laid();
        assert!(pieces.iter().all(|piece| doubled(piece) > 0.0));
        let covered: f32 = pieces.iter().map(|piece| doubled(piece) * 0.5).sum();
        let whole = area(&court().0);
        assert!((covered / whole - 1.0).abs() < 0.01, "{covered} of {whole}");
    }

    #[test]
    fn a_row_goes_on_from_handful_to_handful_and_no_two_are_alike() {
        let run = court().1;
        let tile = Surface::PaleBrick.tile_metres();
        let mut taken = std::collections::BTreeSet::new();
        for piece in laid() {
            for (place, picture, _) in piece {
                let moved = picture - run.uv(place, tile);
                // By whole rows: a joint stays a joint.
                let rows = moved.y * PALE_BRICK_COURSES as f32;
                assert!((rows - rows.round()).abs() < 1e-2, "{rows}");
                taken.insert(((moved.x * 500.0).round() as i32, rows.round() as i32));
            }
        }
        // Eleven metres of rows, six or so at a time.
        assert!(taken.len() > 20, "{}", taken.len());
        let shades: std::collections::BTreeSet<u32> = laid()
            .iter()
            .map(|piece| (piece[0].2 * 1e4) as u32)
            .collect();
        assert!(shades.len() > 40, "{}", shades.len());
    }
}
