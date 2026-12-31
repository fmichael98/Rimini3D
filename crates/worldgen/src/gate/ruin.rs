//! A gate as the centuries left it (`rimini_domain::ruin`): its two faces
//! stone by stone over the dark mortar, the brick somebody patched them
//! with, the mouldings where they still run, and what stands beside it.

use glam::Vec2;
use rimini_domain::city::Arch;
use rimini_domain::gate::ArchSurvey;
use rimini_domain::matter::Matter;
use rimini_domain::rng::DetRng;
use rimini_domain::ruin::{FaceRuin, Make, Ruin};
use rimini_materials::MIXED;

use super::carved;
use super::stones::{Mason, Side, Skin};
use super::walls::{self, Colours, Facing, Heap, Skins};
use super::{Site, imposts, shields};
use crate::mesh::{Chunk, Surface, Tint, World, shade};
use crate::monuments::Frame;
use crate::plan::Region;
use crate::rough::{Rough, roughened};
use crate::shrubs;

/// Istrian stone of average lightness, in the weather for two thousand
/// years: nearly white, a little warm. Tuned on pictures of the model
/// against the photographs, in the sun and in the shade.
const ISTRIAN: Tint = [0.98, 0.915, 0.84, 1.0];
/// The brick of the attic and of the walls beside it on average, as the
/// photographs show it against the stone in the same sun. The sheet of
/// bricks has no colour of its own, but for a mean of [`MIXED`].
const BRICK: Tint = [0.46 / MIXED, 0.315 / MIXED, 0.232 / MIXED, 1.0];
/// The core of a wall: broken brick and pebbles in pale mortar, full of
/// holes; darker than a wall and less red.
const RUBBLE: Tint = [0.6, 0.5, 0.4, 1.0];
/// The large blocks beside the walls: yellow sandstone.
const SAND: Tint = [0.72, 0.56, 0.36, 1.0];
/// The earth under the grass, where it is cut.
const EARTH: Tint = [0.5, 0.4, 0.28, 1.0];
/// How dark the mortar behind the stones is against them.
const JOINTS: f32 = 0.58;
/// The part of the ends of the gate that is stone, from the ground up.
const STONE_ENDS: f32 = 9.5;
/// How far inside its widest stones the ends of the gate are.
const ENDS_BACK: f32 = 0.12;

/// The seed of a purpose, for a gate.
fn seed(arch: &Arch, purpose: u64) -> u64 {
    arch.id().0 ^ purpose.wrapping_mul(0x9E37_79B9_7F4A_7C15)
}

fn skins() -> Skins {
    let skin = |tint: Tint, surface: Surface| Skin {
        tint,
        tile: walls::tile(surface),
        most: surface.lightest(),
    };
    Skins {
        stone: skin(ISTRIAN, Surface::Marble),
        brick: skin(BRICK, Surface::PatchedBrick),
        rubble: skin(RUBBLE, Surface::Pebbles),
        sandstone: skin(SAND, Surface::Sandstone),
        earth: skin(EARTH, Surface::Pebbles),
    }
}

/// The holes of a face as it is seen from its side.
fn holes(face: &FaceRuin, mirrored: bool) -> Vec<Region> {
    let holes = face.pieces.iter().filter(|piece| piece.make == Make::Hole);
    holes
        .map(|piece| walls::region(&walls::seen(&piece.outline, mirrored)))
        .collect()
}

/// The pieces of a face: patches first, then what is laid over them.
fn face(site: &Site, facing: &Facing, told: &FaceRuin, heap: &mut Heap, seed: u64) {
    let skins = skins();
    let mortar = Skin {
        tint: shade(skins.stone.tint, JOINTS),
        ..skins.stone
    };
    for (at, piece) in told.pieces.iter().enumerate() {
        let own = seed ^ (at as u64 + 1).wrapping_mul(0xD134_2543_DE82_EF95);
        match piece.make {
            Make::Mortar => walls::patch(&mut heap.stone, facing, piece, mortar, own),
            Make::Brick => walls::patch(&mut heap.brick, facing, piece, skins.brick, own),
            Make::Core => walls::patch(&mut heap.core, facing, piece, skins.brick, own),
            Make::Ring => walls::ring(&mut heap.brick, facing, piece, skins.brick),
            Make::Hole => {
                // A hole shows what is around it: bricks above the stone.
                let (_, high) = piece.bounds();
                let deep = told.pieces.iter().any(|other| {
                    other.make == Make::Mortar && {
                        let (from, to) = other.bounds();
                        let middle = piece.outline[0];
                        middle.cmpge(from).all() && high.cmple(to).all()
                    }
                });
                if deep {
                    walls::hole(&mut heap.stone, facing, piece, skins.stone);
                } else {
                    walls::hole(&mut heap.brick, facing, piece, skins.brick);
                }
            }
            Make::Stone | Make::Broken | Make::Sandstone | Make::Rubble | Make::Turf => {
                let mut mason = Mason {
                    mesh: &mut heap.stone,
                    rng: DetRng::new(own),
                };
                let mut seen = piece.clone();
                seen.outline = walls::seen(&piece.outline, facing.mirrored);
                mason.lay(facing.side, &seen, skins.stone);
            }
        }
    }
    let mut mason = Mason {
        mesh: &mut heap.stone,
        rng: DetRng::new(seed ^ 0xBA4D),
    };
    let (side, mirrored) = (facing.side, facing.mirrored);
    carved::band(site, side, &told.ring, mirrored, &mut mason, skins.stone);
    let axis = site.survey.columns().axis;
    for (drums, place) in told.drums.iter().zip([-axis, axis]) {
        let place = if mirrored { -place } else { place };
        carved::column(site, side, place, drums, &mut mason, skins.stone);
    }
    carved::mouldings(site, side, told, mirrored, &mut mason, skins.stone);
    shields(site, side.frame, mason.mesh, skins.stone.tint);
    imposts(site, side.frame, mason.mesh, skins.stone.tint);
}

/// Builds what is left of a gate, on level ground around the middle of its
/// opening.
pub(crate) fn gate(arch: &Arch, survey: &ArchSurvey, ruin: &Ruin, chunk: &mut Chunk) {
    let site = Site::of(arch, survey);
    let outside = Frame::new(arch.centre(), arch.across());
    let inside = Frame::new(arch.centre(), -arch.across());
    let (out_side, in_side) = (
        Side {
            frame: &outside,
            deep: site.deep,
        },
        Side {
            frame: &inside,
            deep: site.deep,
        },
    );
    let colours = [ruin.outer(), ruin.inner()].map(|face| Colours {
        samples: &face.bricks,
        seed: seed(arch, 11),
    });
    let cut = [holes(ruin.outer(), false), holes(ruin.inner(), true)];
    let facings = [
        Facing {
            side: &out_side,
            mirrored: false,
            holes: &cut[0],
            colours: &colours[0],
        },
        Facing {
            side: &in_side,
            mirrored: true,
            holes: &cut[1],
            colours: &colours[1],
        },
    ];
    let skins = skins();
    let mut heap = Heap::default();
    for (facing, (told, own)) in facings.iter().zip([(ruin.outer(), 1), (ruin.inner(), 2)]) {
        face(&site, facing, told, &mut heap, seed(arch, own));
    }
    let mut mason = Mason {
        mesh: &mut heap.stone,
        rng: DetRng::new(seed(arch, 3)),
    };
    carved::vault(&site, &outside, 0.0, &mut mason, skins.stone);
    let bare = (ruin.outer().bare, ruin.inner().bare);
    carved::podium(&site, &outside, bare, &mut mason, skins.stone);
    for end in [-1.0, 1.0] {
        let half = (site.half - ENDS_BACK) * end;
        let ends = (half, site.deep - 0.02, STONE_ENDS.min(site.top));
        carved::flank(&outside, ends, &mut mason, skins.stone);
    }
    for (at, mass) in ruin.masses().iter().enumerate() {
        let own = seed(arch, 100 + at as u64);
        let both = (&facings[0], &facings[1]);
        walls::mass(&mut heap, both, site.deep, mass, (&skins, own));
    }
    chunk
        .made_of(Surface::Marble, Matter::Stone)
        .append(&heap.stone);
    chunk.surface(Surface::PatchedBrick).append(&heap.brick);
    // The core of the walls: stones and broken bricks that stand out of
    // their mortar.
    let rough = Rough {
        edge: 0.12,
        depth: 0.17,
        stone: 0.2,
        tile: 1.5,
        seed: seed(arch, 31),
    };
    roughened(
        &heap.core,
        rough,
        chunk.made_of(Surface::Pebbles, Matter::Stone),
    );
    chunk
        .made_of(Surface::Pebbles, Matter::Stone)
        .append(&heap.earth);
    chunk.surface(Surface::Sandstone).append(&heap.sandstone);
    chunk.surface(Surface::Grass).append(&heap.grass);
}

/// What grows on a gate, once it stands where it stands: `level` is the
/// height of its foot.
pub(crate) fn plants(arch: &Arch, ruin: &Ruin, level: f32, world: &mut World) {
    let deep = arch.depth() * 0.5;
    let outside = Frame::new(arch.centre(), arch.across());
    for (face, way) in [(ruin.outer(), 1.0), (ruin.inner(), -1.0)] {
        for (at, tuft) in face.tufts.iter().enumerate() {
            let out = -outside.z * way;
            let place = outside.at(tuft.at.x, tuft.at.y + level, 0.0) + out * (deep + tuft.out);
            let size = Vec2::new(tuft.wide, tuft.wide * 0.8);
            let own = seed(arch, 1000 + at as u64) ^ u64::from(way.to_bits());
            shrubs::out_of_a_joint(place, out, (size.x, size.y), tuft.dry, own, world);
        }
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec3;
    use rimini_domain::city::ElementId;
    use rimini_domain::fixtures;

    use super::*;

    fn ruined() -> Arch {
        let mut spec = fixtures::roman_gate();
        spec.stumps.clear();
        spec.remains.clear();
        spec.ruin = Some(Box::new(fixtures::ruined_gate()));
        Arch::new(
            ElementId(1),
            None,
            Vec2::ZERO,
            Vec2::X,
            15.2,
            4.1,
            17.2,
            8.84,
            10.0,
        )
        .and_then(|arch| arch.surveyed(&spec))
        .expect("a gate that fits")
    }

    fn built() -> Chunk {
        let arch = ruined();
        let survey = arch.survey().expect("measured");
        let mut chunk = Chunk::default();
        gate(&arch, survey, survey.ruin().expect("told"), &mut chunk);
        chunk
    }

    fn corners(chunk: &Chunk, wanted: Surface) -> Vec<Vec3> {
        chunk
            .surfaces()
            .filter(|(surface, _)| *surface == wanted)
            .flat_map(|(_, mesh)| mesh.positions.iter().map(|p| Vec3::from_array(*p)))
            .collect()
    }

    #[test]
    fn a_ruined_gate_is_what_was_told_and_one_walks_through_it() {
        let chunk = built();
        for (surface, mesh) in chunk.surfaces() {
            let mut folded = 0;
            for triangle in mesh.indices.chunks(3) {
                let [a, b, c] =
                    [0, 1, 2].map(|at| Vec3::from_array(mesh.positions[triangle[at] as usize]));
                let normal = (b - a).cross(c - a);
                let stored = Vec3::from_array(mesh.normals[triangle[0] as usize]);
                let right = normal.length() < 1e-6 || normal.normalize().dot(stored) > -0.05;
                // Only the broken core folds over itself, and the curls of the
                // heads in the shields do, here and there.
                assert!(
                    right || matches!(surface, Surface::Pebbles | Surface::Marble),
                    "{a} {b} {c}"
                );
                folded += usize::from(!right);
                assert!(folded * 100 < mesh.triangle_count(), "{folded}");
            }
        }
        let stone = corners(&chunk, Surface::Marble);
        let brick = corners(&chunk, Surface::PatchedBrick);
        // Nothing stands in the opening, from the podium up to where the arch
        // springs; the podium comes in by a foot, and no further.
        let in_the_way = stone.iter().chain(&brick).any(|p| {
            let clear = if p.y > 1.66 { 4.42 - 0.2 } else { 4.42 - 0.42 };
            p.x.abs() < clear && (0.05..5.2).contains(&p.y) && p.z.abs() < 1.9
        });
        assert!(!in_the_way);
        // The outer face looks south (+z): the wall of brick with its slope
        // goes 12 m out to the east, the lump of rubble 15 m to the west.
        let east = brick.iter().map(|p| p.x).fold(0.0, f32::max);
        assert!((11.9..=12.0).contains(&east), "{east}");
        let core = corners(&chunk, Surface::Pebbles);
        let west = core.iter().map(|p| -p.x).fold(0.0, f32::max);
        assert!((14.7..15.1).contains(&west), "{west}");
        // A column whole outside, broken at 8.3 m inside on the right; no
        // capital there.
        let by = |p: &&Vec3| (p.x - 5.95).abs() < 0.7;
        assert!(stone.iter().filter(by).any(|p| p.z > 2.4 && p.y > 10.6));
        assert!(!stone.iter().filter(by).any(|p| p.z < -2.3 && p.y > 8.5));
        assert!(stone.iter().filter(by).any(|p| p.z < -2.4 && p.y > 7.0));
        // The architrave runs where it was told and nowhere else.
        let runs = |x: f32| {
            let over = |p: &Vec3| (p.x - x).abs() < 1.1 && (11.7..12.3).contains(&p.y);
            stone.iter().any(|p| over(p) && p.z > 2.05 + 0.12)
        };
        assert!(runs(2.0) && !runs(-2.5));
    }

    #[test]
    fn it_is_always_the_same_and_costs_what_it_is_said_to() {
        let chunk = built();
        assert_eq!(chunk, built());
        let count = chunk.triangle_count();
        assert!((6_000..120_000).contains(&count), "{count}");
    }

    #[test]
    fn who_walks_is_stopped_by_what_stands_beside_the_gate() {
        let arch = ruined();
        let stops = arch.stumps();
        let inside = |point: Vec2| {
            stops
                .iter()
                .find(|(plan, _)| plan.contains(point))
                .map(|(_, high)| *high)
        };
        // The wall east of the gate, a metre behind its outer face; the
        // block on the ground in front; the lump to the west.
        assert!(inside(Vec2::new(8.5, -1.0)).is_some_and(|high| high > 8.0));
        assert!(inside(Vec2::new(13.2, -2.5)).is_some_and(|high| (high - 0.9).abs() < 0.01));
        assert!(inside(Vec2::new(-9.0, -1.4)).is_some());
        // Nothing where nothing stands, and no merlon at the feet of anybody.
        assert!(inside(Vec2::new(0.5, -1.5)).is_none());
        // The inner face lost its podium on the right: one walks up to the
        // wall there, and not elsewhere.
        let podium = arch.dressing();
        let covered = |point: Vec2| {
            podium.iter().any(|(plan, high)| {
                *high < 2.0
                    && rimini_domain::shape::Polygon::new(plan.iter().copied())
                        .is_ok_and(|plan| plan.contains(point))
            })
        };
        assert!(!covered(Vec2::new(6.0, 2.2)) && covered(Vec2::new(-6.0, 2.2)));
        assert!(covered(Vec2::new(6.0, -2.2)));
    }
}
