//! A front that goes round: built flat, then bent along its wall.
//!
//! What somebody saw of a round front is measured along the wall, so the
//! front is built as any other is, on a flat wall as long as the curve. Then
//! every face of it is cut where the wall turns and each corner is carried to
//! its place: as far along the curve as it was along the flat wall, as far
//! out of it, looking the way the wall looks there. Shutters, bands and
//! awnings follow the curve like everything else.

use glam::{Vec2, Vec3};
use rimini_domain::bent::FrontLine;
use rimini_domain::city::Building;
use rimini_domain::math::to_world;

use super::{Painter, Run, WallPlane, seen};
use crate::mesh::{Chunk, MeshBuffer};

/// Whether a stretch of wall is part of the round front of its house, which
/// is built whole.
pub(super) fn takes(building: &Building, run: &Run) -> bool {
    line_of(building).is_some_and(|line| {
        let point = |at: f32| {
            let point = run.plane.origin + run.plane.along * at;
            Vec2::new(point.x, -point.z)
        };
        let long = run.to - run.from;
        // Both ends, a little inside: the wall that starts at the end of the
        // front touches it with one of its own.
        [0.1, 0.9]
            .iter()
            .all(|share| line.holds(point(run.from + long * share)))
    })
}

fn line_of(building: &Building) -> Option<&FrontLine> {
    building.seen()?.1.front_line()
}

/// Builds the round front of a house, if it has one.
pub(super) fn front(painter: &mut Painter, building: &Building) {
    let Some((_, walls)) = building.seen() else {
        return;
    };
    let Some(line) = walls.front_line() else {
        return;
    };
    let run = Run {
        plane: WallPlane::new(Vec2::ZERO, Vec2::X, 0.0),
        direction: Vec2::X,
        from: 0.0,
        to: line.length(),
        neighbour_top: None,
        public: true,
        round: true,
    };
    let mut flat = Chunk::default();
    let mut hand = Painter {
        style: painter.style,
        chunk: &mut flat,
        rng: painter.rng.clone(),
        plinth_top: painter.plinth_top,
    };
    seen::flat_front(&mut hand, &run, building, walls);
    let breaks: Vec<f32> = line.breaks().collect();
    for (surface, matter, mesh) in flat.pieces() {
        bend(mesh, line, &breaks, painter.chunk.made_of(surface, matter));
    }
}

/// A corner of a face on its way round the bend.
#[derive(Clone, Copy)]
struct Corner {
    at: Vec3,
    normal: Vec3,
    uv: Vec2,
    tangent: Vec3,
    hand: f32,
    tint: [f32; 4],
}

impl Corner {
    /// The corner `share` of the way to another.
    fn towards(&self, other: &Self, share: f32) -> Self {
        let mut tint = self.tint;
        for (mine, theirs) in tint.iter_mut().zip(other.tint) {
            *mine += (theirs - *mine) * share;
        }
        Self {
            at: self.at.lerp(other.at, share),
            normal: self.normal.lerp(other.normal, share),
            uv: self.uv.lerp(other.uv, share),
            tangent: self.tangent.lerp(other.tangent, share),
            hand: self.hand,
            tint,
        }
    }
}

/// Carries the faces of a flat wall (along x, up y, out z) round the bend.
fn bend(flat: &MeshBuffer, line: &FrontLine, breaks: &[f32], into: &mut MeshBuffer) {
    let corner = |index: u32| -> Option<Corner> {
        let index = index as usize;
        let tangent = *flat.tangents.get(index)?;
        Some(Corner {
            at: Vec3::from(*flat.positions.get(index)?),
            normal: Vec3::from(*flat.normals.get(index)?),
            uv: Vec2::from(*flat.uvs.get(index)?),
            tangent: Vec3::new(tangent[0], tangent[1], tangent[2]),
            hand: tangent[3],
            tint: *flat.colours.get(index)?,
        })
    };
    for face in flat.indices.as_chunks::<3>().0 {
        let [Some(a), Some(b), Some(c)] = face.map(corner) else {
            continue;
        };
        let mut left = vec![a, b, c];
        let (low, high) = left.iter().fold((f32::MAX, f32::MIN), |(low, high), one| {
            (low.min(one.at.x), high.max(one.at.x))
        });
        for at in breaks {
            if *at <= low + 1e-3 || *at >= high - 1e-3 {
                continue;
            }
            let (before, after) = parted(&left, *at);
            carry(&before, line, into);
            left = after;
        }
        carry(&left, line, into);
    }
}

/// Cuts a face with straight sides upright at `at`: what is before, what is
/// after.
fn parted(face: &[Corner], at: f32) -> (Vec<Corner>, Vec<Corner>) {
    let (mut before, mut after) = (Vec::new(), Vec::new());
    for (index, one) in face.iter().enumerate() {
        let next = &face[(index + 1) % face.len()];
        let (here, there) = (one.at.x - at, next.at.x - at);
        if here <= 0.0 {
            before.push(*one);
        }
        if here >= 0.0 {
            after.push(*one);
        }
        if here * there < 0.0 {
            let mut cut = one.towards(next, here / (here - there));
            cut.at.x = at;
            before.push(cut);
            after.push(cut);
        }
    }
    (before, after)
}

/// Puts a face where it goes on the curve.
fn carry(face: &[Corner], line: &FrontLine, into: &mut MeshBuffer) {
    if face.len() < 3 {
        return;
    }
    let first = into.positions.len() as u32;
    let middle = face.iter().map(|corner| corner.at.x).sum::<f32>() / face.len() as f32;
    for corner in face {
        let spot = line.at(corner.at.x, middle);
        let (out, along) = (spot.faces, spot.faces.perp());
        let turned = |way: Vec3| {
            (to_world(along, 0.0) * way.x + Vec3::Y * way.y + to_world(out, 0.0) * way.z)
                .normalize_or(Vec3::Y)
        };
        let (normal, tangent) = (turned(corner.normal), turned(corner.tangent));
        into.positions
            .push(to_world(spot.foot + spot.out * corner.at.z, corner.at.y).into());
        into.normals.push(normal.into());
        into.uvs.push(corner.uv.into());
        into.tangents
            .push([tangent.x, tangent.y, tangent.z, corner.hand]);
        into.colours.push(corner.tint);
    }
    for next in 1..face.len() as u32 - 1 {
        into.indices.extend([first, first + next, first + next + 1]);
    }
}

#[cfg(test)]
mod tests {
    use rimini_domain::city::{BuildingKind, BuildingSpec, ElementId, RoofShape};
    use rimini_domain::lot::{HouseLook, Lot, LotSpec};
    use rimini_domain::math::sin_cos;
    use rimini_domain::seen::{Course, OpeningKind, OpeningSpec, SeenWallsSpec, Side};
    use rimini_domain::shape::Polygon;

    use super::*;
    use crate::mesh::Surface;

    const RADIUS: f32 = 17.0;

    /// A quarter of a ring eight metres wide, round the origin, in chords of
    /// about a metre: a house on the corner of two streets.
    fn round_house() -> Building {
        let ring = |radius: f32, steps: u8| {
            (0..=steps).map(move |step| {
                let (sin, cos) =
                    sin_cos(core::f32::consts::FRAC_PI_2 * f32::from(step) / f32::from(steps));
                Vec2::new(radius * cos, radius * sin)
            })
        };
        let inner: Vec<Vec2> = ring(RADIUS - 8.0, 12).collect();
        let corners: Vec<Vec2> = ring(RADIUS, 24).chain(inner.into_iter().rev()).collect();
        let outline = Polygon::new(corners.clone()).expect("an outline");
        let window = |axis, bottom| {
            OpeningSpec::plain(OpeningKind::Window, axis, (bottom, bottom + 1.8), 1.0)
        };
        let spec = LotSpec {
            from: Vec2::new(RADIUS, 0.0),
            to: Vec2::new(0.0, RADIUS),
            depth: None,
            look: HouseLook {
                eaves: Some(9.0),
                curved: true,
                ..HouseLook::default()
            },
        };
        let lot = Lot::new(spec, &outline, &[]).expect("a front that goes round");
        Building::new(BuildingSpec {
            height: Some(11.0),
            eaves: Some(9.0),
            roof: Some(RoofShape::Hipped),
            lot: Some(lot),
            seen: Some(SeenWallsSpec {
                walls: vec![(
                    Side::Front,
                    vec![window(3.0, 1.0), window(13.0, 1.0), window(24.0, 5.0)],
                )],
                courses: vec![Course {
                    heights: (4.0, 4.3),
                    out: 0.1,
                }],
                ..SeenWallsSpec::default()
            }),
            ..BuildingSpec::new(ElementId(9), corners, BuildingKind::House)
        })
        .expect("a house")
    }

    fn built() -> Chunk {
        let house = round_house();
        let style = super::super::Style::of(&house);
        let mut chunk = Chunk::default();
        let mut painter = Painter {
            style: &style,
            chunk: &mut chunk,
            rng: rimini_domain::rng::DetRng::new(1),
            plinth_top: None,
        };
        front(&mut painter, &house);
        chunk
    }

    #[test]
    fn a_round_front_is_round_and_looks_outwards_all_along() {
        let chunk = built();
        let mut long = [f32::MAX, f32::MIN];
        for (surface, mesh) in chunk.surfaces() {
            for (at, normal) in mesh.positions.iter().zip(&mesh.normals) {
                let (plan, way) = (Vec2::new(at[0], -at[2]), Vec2::new(normal[0], -normal[2]));
                // From the panes in their recess to the edge of the band.
                let off = plan.length() - RADIUS;
                assert!((-0.6..0.4).contains(&off), "{surface:?} {off} at {plan}");
                if surface == Surface::Plaster && way.length() > 0.99 && off.abs() < 0.03 {
                    let turn = turn(plan);
                    long = [long[0].min(turn), long[1].max(turn)];
                }
            }
        }
        // From one street to the other.
        assert!(long[0] < 0.01 && long[1] > 1.56, "{long:?}");
    }

    fn turn(plan: Vec2) -> f32 {
        plan.y.atan2(plan.x)
    }

    #[test]
    fn the_wall_is_whole_but_for_its_windows_and_every_face_turns_with_it() {
        let chunk = built();
        let mut area = 0.0;
        for (surface, mesh) in chunk.surfaces() {
            for face in mesh.indices.as_chunks::<3>().0 {
                let [a, b, c] = face.map(|index| Vec3::from(mesh.positions[index as usize]));
                let across = (b - a).cross(c - a);
                let way = Vec3::from(mesh.normals[face[0] as usize]);
                // Turned inside out on the way, a face would not be seen.
                assert!(across.dot(way) >= -1e-4, "{surface:?} {across} {way}");
                let middle = (a + b + c) / 3.0;
                let away = Vec3::new(middle.x, 0.0, middle.z).normalize();
                let off = Vec2::new(middle.x, middle.z).length() - RADIUS;
                if surface == Surface::Plaster && off.abs() < 0.04 && across.dot(away) > 0.0 {
                    area += across.dot(away) * 0.5;
                }
            }
        }
        let front = core::f32::consts::FRAC_PI_2 * RADIUS;
        let wanted = 9.0 * front - 3.0 * 1.8;
        assert!((area - wanted).abs() < 0.03 * wanted, "{area} of {wanted}");
    }
}
