//! The great cornice of a church or of a palace: a bed of stone with a
//! broader face over it, that goes round under the eaves. On a gable end it
//! turns the corner, comes back a little way along the front and stops,
//! while its twin goes up the two slopes to the ridge.

use glam::{Vec2, Vec3};
use rimini_domain::city::{Building, RoofShape};
use rimini_domain::matter::Matter;
use rimini_domain::seen::{Cross, Crown};

use super::{Run, WallPlane};
use crate::mesh::{Chunk, MeshBuffer, Surface, Tint, shade};
use crate::roof::EAVES_BOX;

/// The profile in shares of its reach and of its height, from the wall
/// under it to the wall over it: the bed, then the face.
const PROFILE: [(f32, f32); 6] = [
    (0.0, 0.0),
    (0.6, 0.0),
    (0.6, 0.46),
    (1.0, 0.46),
    (1.0, 1.0),
    (0.0, 1.0),
];
/// The same for a cove: a hollow quarter round under a narrow edge, as the
/// eaves of plastered palaces have it.
const COVE: [(f32, f32); 11] = [
    (0.0, 0.0),
    (0.08, 0.0),
    (0.08, 0.1),
    (0.12, 0.3),
    (0.23, 0.51),
    (0.42, 0.68),
    (0.65, 0.79),
    (0.92, 0.84),
    (0.92, 0.9),
    (1.0, 0.9),
    (1.0, 1.0),
];
/// How much darker the bed is than the face: it is in its shade.
const BED: f32 = 0.95;
/// How steep a roof is where nobody said.
const USUAL_PITCH: f32 = 0.36;
/// A corner of the outline and the end of a wall closer than this, in
/// metres, are the same.
const SAME: f32 = 0.05;
/// The cross on a gable: how thick it is, how high its arms are and how far
/// they go, in shares of its height.
const CROSS: (f32, f32, f32) = (0.06, 0.74, 0.24);
/// How high the lower arms of a double cross are, in shares of its height.
const LOWER_ARMS: f32 = 0.56;
/// The iron of the cross, painted pale.
const PALE_IRON: Tint = [0.3, 0.31, 0.32, 1.0];

/// How far the end of a cornice goes on (or stays back) for every metre it
/// stands out, to meet the one of the next wall; nothing where the wall ends
/// against a neighbour and the cornice is cut square.
fn mitre(building: &Building, end: Vec2, along: Vec2, at_the_start: bool) -> Option<f32> {
    let corners = building.outline().points();
    let index = corners
        .iter()
        .position(|corner| corner.distance(end) < SAME)?;
    let next = if at_the_start {
        (index + corners.len() - 1) % corners.len()
    } else {
        (index + 1) % corners.len()
    };
    let way = (corners[next] - corners[index]).try_normalize()?;
    let (before, after) = if at_the_start {
        (-way, along)
    } else {
        (along, way)
    };
    let fold = 1.0 + before.dot(after);
    // The tangent of half the angle the outline turns by.
    (fold > 0.2).then(|| before.perp_dot(after) / fold)
}

/// Whoever lays the cornice along a wall.
struct Mason<'a> {
    plane: &'a WallPlane,
    mesh: &'a mut MeshBuffer,
    crown: Crown,
    tint: Tint,
}

impl Mason<'_> {
    /// Runs the profile from one end to the other. `line` says how high its
    /// foot is at a place along the wall; `ends` are the places, each with
    /// how far it moves for every metre out; where that is nothing the end
    /// is closed.
    fn run(&mut self, ends: [(f32, Option<f32>); 2], line: &dyn Fn(f32) -> f32) {
        let tile = Surface::Plaster.tile_metres();
        let Crown { reach, height, .. } = self.crown;
        let plane = self.plane;
        let [(from, back), (to, on)] = ends;
        let at = |place: f32, turn: Option<f32>, sign: f32, (out, up): (f32, f32)| {
            let along = place + sign * out * reach * turn.unwrap_or(0.0);
            plane.at(along, line(along) + up * height, out * reach)
        };
        let left = |point| at(from, back, -1.0, point);
        let right = |point| at(to, on, 1.0, point);
        let profile: &[(f32, f32)] = if self.crown.cove { &COVE } else { &PROFILE };
        for (step, pair) in profile.windows(2).enumerate() {
            let (low, high) = (pair[0], pair[1]);
            let down = if self.crown.cove {
                // Down the hollow, whichever way it goes there.
                (plane.normal * ((low.0 - high.0) * reach) + Vec3::Y * ((low.1 - high.1) * height))
                    .normalize_or(-Vec3::Y)
            } else if (low.1 - high.1).abs() < 1e-6 {
                plane.normal * (low.0 - high.0).signum()
            } else {
                -Vec3::Y
            };
            let tint = if step < 2 {
                shade(self.tint, BED)
            } else {
                self.tint
            };
            let corners = [left(low), right(low), right(high), left(high)];
            self.mesh
                .quad_mapped(corners, plane.along, down, tile, tint);
        }
        // The two ends: the bed and the face, each a square.
        for (closed, side) in [(back.is_none(), -1.0), (on.is_none(), 1.0)] {
            if !closed {
                continue;
            }
            let end = |point| {
                if side < 0.0 {
                    left(point)
                } else {
                    right(point)
                }
            };
            // Under a cove the end is cut in steps, one for each of its pieces.
            let steps: Vec<((f32, f32), (f32, f32))> = if self.crown.cove {
                COVE.windows(2)
                    .filter(|pair| pair[1].1 > pair[0].1)
                    .map(|pair| ((0.0, pair[0].1), (pair[1].0, pair[1].1)))
                    .collect()
            } else {
                vec![((0.0, 0.0), (0.6, 0.46)), ((0.0, 0.46), (1.0, 1.0))]
            };
            for (low, high) in steps {
                let mut face = [low, (high.0, low.1), high, (low.0, high.1)].map(end);
                if side < 0.0 {
                    face.reverse();
                }
                self.mesh.quad_mapped(
                    face,
                    -plane.normal * side,
                    -Vec3::Y,
                    tile,
                    shade(self.tint, BED),
                );
            }
        }
    }
}

/// The cornice of a stretch of wall. `rise` is how high the ridge is over
/// the eaves where the wall is a gable end: there the cornice only turns the
/// corners, and its twin goes up the slopes.
pub(super) fn great_cornice(
    building: &Building,
    run: &Run,
    crown: Crown,
    rise: Option<f32>,
    tint: Tint,
    chunk: &mut Chunk,
) {
    let (from, to) = (run.from, run.to);
    let on_the_plan = |at: f32| {
        let point = run.plane.origin + run.plane.along * at;
        Vec2::new(point.x, -point.z)
    };
    let (start, end) = match building.seen().and_then(|(_, seen)| seen.front_line()) {
        // Laid out flat for now: its corners are where the front will be.
        Some(line) if run.round => {
            let long = line.length();
            // A step inside, at each end: the stretch it is on.
            let ends = [line.at(0.0, 0.5), line.at(long, long - 0.5)];
            (
                mitre(building, ends[0].foot, ends[0].faces.perp(), true),
                mitre(building, ends[1].foot, ends[1].faces.perp(), false),
            )
        }
        _ => (
            mitre(building, on_the_plan(from), run.direction, true),
            mitre(building, on_the_plan(to), run.direction, false),
        ),
    };
    // It hangs under the tiles, that come down past the wall.
    let drop = if building.roof().is_none_or(|roof| roof == RoofShape::Flat) {
        0.0
    } else {
        let half = if rise.is_some() {
            (to - from) * 0.5
        } else {
            half_depth(building, run)
        };
        let up = building.roof_height().unwrap_or(half * USUAL_PITCH);
        EAVES_BOX + crown.reach * up / half.max(0.1)
    };
    let foot = building.eaves() - drop - crown.height;
    let mut mason = Mason {
        plane: &run.plane,
        mesh: chunk.made_of(Surface::Plaster, Matter::Stone),
        crown,
        tint,
    };
    let level = |_: f32| foot;
    let Some(rise) = rise else {
        mason.run([(from, start), (to, end)], &level);
        return;
    };
    match crown.returns {
        Some(long) if long * 2.0 < to - from => {
            mason.run([(from, start), (from + long, None)], &level);
            mason.run([(to - long, None), (to, end)], &level);
        }
        _ => mason.run([(from, start), (to, end)], &level),
    }
    // Up the slopes: at the ridge the two meet, each cut upright.
    let middle = f32::midpoint(from, to);
    let half = (to - from) * 0.5;
    let line = |at: f32| {
        building.eaves() + rise * (1.0 - (at - middle).abs() / half) - EAVES_BOX - crown.height
    };
    mason.run([(from, start), (middle, Some(0.0))], &line);
    mason.run([(middle, Some(0.0)), (to, end)], &line);
}

/// How far the ridge of a building is from a wall under its eaves.
fn half_depth(building: &Building, run: &Run) -> f32 {
    let inwards = Vec2::new(-run.direction.y, run.direction.x);
    let (mut low, mut high) = (f32::MAX, f32::MIN);
    for corner in building.outline().points() {
        let deep = corner.dot(inwards);
        (low, high) = (low.min(deep), high.max(deep));
    }
    ((high - low) * 0.5).max(0.5)
}

/// A cross on the tip of a gable, a little behind its face.
pub(super) fn cross(plane: &WallPlane, tip: (f32, f32), cross: Cross, chunk: &mut Chunk) {
    let (thick, arms, reach) = CROSS;
    let (tile, high) = (Surface::Metal.tile_metres(), cross.height);
    let wide = thick * high;
    let mesh = chunk.made_of(Surface::Metal, Matter::Iron);
    let mut bar = |from: f32, size: Vec3| {
        let foot = plane.at(tip.0, tip.1 + from, -wide);
        mesh.slab(foot, plane.along, size, tile, PALE_IRON);
    };
    bar(-0.1, Vec3::new(wide, high + 0.1, wide));
    let long = high * reach * 2.0;
    if cross.double {
        // The longer pair lower down, and a shorter one over it.
        bar(high * LOWER_ARMS, Vec3::new(long, wide, wide * 0.9));
        bar(high * arms, Vec3::new(long * 0.72, wide * 0.8, wide * 0.8));
    } else {
        bar(high * arms, Vec3::new(long, wide, wide * 0.9));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cross_is_as_high_as_it_was_seen_and_has_the_arms_it_was_seen_with() {
        let plane = WallPlane::new(Vec2::ZERO, Vec2::X, 0.0);
        let drawn = |double: bool| {
            let mut chunk = Chunk::default();
            let sign = Cross {
                height: 1.8,
                double,
            };
            cross(&plane, (6.0, 17.0), sign, &mut chunk);
            let mut points = Vec::new();
            for (_, mesh) in chunk.surfaces() {
                points.extend(mesh.positions.iter().map(|point| Vec3::from(*point)));
            }
            (points, chunk.triangle_count())
        };
        let ((one, few), (two, more)) = (drawn(false), drawn(true));
        for points in [&one, &two] {
            let top = points.iter().map(|point| point.y).fold(f32::MIN, f32::max);
            assert!((top - 18.8).abs() < 1e-3, "{top}");
            // As far on one side as on the other.
            let far = |sign: f32| {
                let out = points.iter().map(|point| (point.x - 6.0) * sign);
                out.fold(f32::MIN, f32::max)
            };
            assert!((far(1.0) - far(-1.0)).abs() < 1e-3 && far(1.0) > 0.4);
        }
        assert!(more > few);
    }
}
