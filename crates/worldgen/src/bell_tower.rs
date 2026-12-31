//! A plain tower for bells as somebody saw it ([`BellTowerLook`]): a shaft
//! of brick with its slits and its clock, a cell open in a round arch on
//! each side with the bells hanging in it, a course of stone under the
//! arches and a cornice over them, a flat block of stone on top, a cross.
//!
//! Built on level ground at height zero, like every monument.

use glam::{Vec2, Vec3};
use rimini_domain::clock_tower::{BellTowerLook, ClockTower};
use rimini_domain::math::{TAU, sin_cos, to_world};
use rimini_domain::matter::Matter;

use crate::mesh::{Chunk, MeshBuffer, Surface, Tint, shade, tint};
use crate::monuments::{Frame, curve, intrados};
use crate::turned::{Shading, around, bar, sweep};

/// The pale stone of the courses, of the block on top and of the dial.
const STONE: Tint = [0.84, 0.83, 0.79, 1.0];
/// What is dark: iron, strokes, a slit; the bronze of the bells.
const DARK: Tint = [0.03, 0.03, 0.034, 1.0];
const BRONZE: Tint = [0.07, 0.062, 0.045, 1.0];
/// How thick the walls of the cell are, in metres.
const WALL: f32 = 0.45;
/// The course under the arches and the cornice over them: how far out, how
/// high.
const COURSE: (f32, f32) = (0.2, 0.3);
const CORNICE: (f32, f32) = (0.18, 0.23);
/// Pieces a dial is made of.
const ROUND: u8 = 32;
/// How far the dial stands out of the brick, and its strokes out of it.
const PROUD: (f32, f32) = (0.06, 0.075);
/// The bells: how high each is, and where along the face it hangs, as a
/// part of the width of the arch.
const BELLS: [(f32, f32); 3] = [(0.5, -0.3), (0.62, 0.0), (0.44, 0.29)];
/// The bars of a cross, and how far from its top its arms are, as a part of
/// its height; how long each arm is, as a part of it too.
const CROSS: (f32, f32, f32) = (0.045, 0.2, 0.19);

/// What the tower is made of, each for its material.
#[derive(Default)]
struct Parts {
    brick: MeshBuffer,
    stone: MeshBuffer,
    iron: MeshBuffer,
    bronze: MeshBuffer,
}

/// A tower being built.
struct Work<'a> {
    look: &'a BellTowerLook,
    /// Half its side, and where its parts end.
    half: f32,
    levels: [f32; 4],
    brick: Tint,
    centre: Vec2,
    /// Its four faces: the one of the clock first.
    faces: [Frame; 4],
}

/// Builds the tower.
pub(crate) fn seen(tower: &ClockTower, look: &BellTowerLook, chunk: &mut Chunk) {
    let faces = [0.0_f32, 1.0, 2.0, 3.0].map(|turn| {
        let (sin, cos) = sin_cos(TAU * turn / 4.0);
        let towards = tower.towards();
        let towards = Vec2::new(
            towards.x * cos - towards.y * sin,
            towards.x * sin + towards.y * cos,
        );
        // `x` along the face, `z` out of it.
        Frame {
            origin: to_world(tower.centre(), 0.0),
            x: to_world(towards.perp(), 0.0),
            z: to_world(towards, 0.0),
        }
    });
    let work = Work {
        look,
        half: tower.side() * 0.5,
        levels: tower.levels(),
        brick: tint(look.colour),
        centre: tower.centre(),
        faces,
    };
    let mut parts = Parts::default();
    work.shaft(&mut parts);
    work.cell(&mut parts);
    work.top(&mut parts);
    // The faces are mapped like stone: bricks are laid in their own size.
    let laid = Surface::Stone.tile_metres() / Surface::PaleBrick.tile_metres();
    for uv in &mut parts.brick.uvs {
        *uv = uv.map(|along| along * laid);
    }
    for (surface, matter, mesh) in [
        (Surface::PaleBrick, Matter::Brick, parts.brick),
        (Surface::Marble, Matter::Stone, parts.stone),
        (Surface::Metal, Matter::Iron, parts.iron),
        (Surface::Metal, Matter::Bronze, parts.bronze),
    ] {
        chunk.made_of(surface, matter).append(&mesh);
    }
}

impl Work<'_> {
    /// A square block around the tower: how far from its axis it reaches,
    /// from where to where it goes up.
    fn block(&self, mesh: &mut MeshBuffer, reach: f32, (from, to): (f32, f32)) {
        let size = Vec3::new(reach * 2.0, to - from, reach * 2.0);
        let base = to_world(self.centre, from);
        let tile = Surface::Marble.tile_metres();
        mesh.slab(base, self.faces[0].x, size, tile, STONE);
    }

    /// The brick up to the cell, and what is on the face of the clock.
    fn shaft(&self, parts: &mut Parts) {
        let (half, sill) = (self.half, self.levels[1]);
        let whole = [(-half, 0.0), (half, 0.0), (half, sill), (-half, sill)];
        for face in &self.faces {
            face.upright(&mut parts.brick, 1.0, half, &whole, self.brick);
        }
        let front = &self.faces[0];
        for &(at, wide, tall) in &self.look.slits {
            let (x, low, high) = (wide * 0.5, at - tall * 0.5, at + tall * 0.5);
            let slit = [(-x, low), (x, low), (x, high), (-x, high)];
            front.upright(&mut parts.iron, 1.0, half + 0.01, &slit, DARK);
        }
        if let Some(dial) = self.look.dial {
            self.dial(parts, dial);
        }
        self.block(&mut parts.stone, half + COURSE.0, (sill - COURSE.1, sill));
    }

    /// The clock: a pale disc in a dark rim, a stroke for each hour, two
    /// hands. No figures: from the ground they are strokes.
    fn dial(&self, parts: &mut Parts, (height, radius): (f32, f32)) {
        let front = &self.faces[0];
        let on = |radius: f32, turn: f32| {
            let (sin, cos) = sin_cos(turn);
            (radius * sin, height + radius * cos)
        };
        let disc = |radius: f32| -> Vec<(f32, f32)> {
            (0..ROUND)
                .map(|step| on(radius, TAU * f32::from(step) / f32::from(ROUND)))
                .collect()
        };
        let (face, stroke) = (self.half + PROUD.0, self.half + PROUD.1);
        front.upright(&mut parts.iron, 1.0, face - 0.012, &disc(radius), DARK);
        front.upright(&mut parts.stone, 1.0, face, &disc(radius * 0.93), STONE);
        // The rim, out of the wall.
        let rim = disc(radius);
        for (index, a) in rim.iter().enumerate() {
            let b = rim[(index + 1) % rim.len()];
            let corners = [
                front.at(a.0, a.1, self.half),
                front.at(b.0, b.1, self.half),
                front.at(b.0, b.1, face - 0.012),
                front.at(a.0, a.1, face - 0.012),
            ];
            let out = front.at(a.0, a.1, 0.0) - front.at(0.0, height, 0.0);
            Frame::panel(&mut parts.iron, corners, out, front.z, DARK);
        }
        let mut line = |turn: f32, (from, to): (f32, f32), wide: f32| {
            let (sin, cos) = sin_cos(turn);
            let (along, aside) = (Vec2::new(sin, cos), Vec2::new(cos, -sin) * wide * 0.5);
            let at = |far: f32, hand: f32| {
                let point = along * far + aside * hand;
                (point.x, height + point.y)
            };
            let corners = [at(from, -1.0), at(from, 1.0), at(to, 1.0), at(to, -1.0)];
            front.upright(&mut parts.iron, 1.0, stroke, &corners, DARK);
        };
        for hour in 0..12_u8 {
            let wide = if hour % 3 == 0 { 0.075 } else { 0.045 };
            let turn = TAU * f32::from(hour) / 12.0;
            line(turn, (radius * 0.68, radius * 0.88), wide);
        }
        // Ten past twelve.
        line(TAU * 0.014, (-radius * 0.1, radius * 0.5), 0.07);
        line(TAU / 6.0, (-radius * 0.12, radius * 0.74), 0.05);
    }

    /// The cell: four walls, each open in an arch, its floor, its ceiling,
    /// and the bells.
    fn cell(&self, parts: &mut Parts) {
        let [_, sill, belfry, _] = self.levels;
        let (wide, crown) = self.look.arch;
        let (clear, top) = (wide * 0.5, belfry - CORNICE.1);
        let springing = crown - clear;
        let arch = curve(0.0, clear, springing, clear);
        for face in &self.faces {
            let within = self.half - WALL;
            // Outside, and inside where it is always in the shade.
            for (way, z, reach, tone) in [
                (1.0, self.half, self.half, self.brick),
                (-1.0, within, within, shade(self.brick, 0.75)),
            ] {
                for (x0, x1) in [(-reach, -clear), (clear, reach)] {
                    let jamb = [(x0, sill), (x1, sill), (x1, top), (x0, top)];
                    face.upright(&mut parts.brick, way, z, &jamb, tone);
                }
                for pair in arch.windows(2) {
                    let ((x0, y0), (x1, y1)) = (pair[0], pair[1]);
                    let over = [(x0, y0), (x1, y1), (x1, top), (x0, top)];
                    face.upright(&mut parts.brick, way, z, &over, tone);
                }
            }
            let through = Frame {
                origin: face.at(0.0, 0.0, self.half - WALL * 0.5),
                x: face.x,
                z: face.z,
            };
            let deep = shade(self.brick, 0.85);
            intrados(&through, &mut parts.brick, &arch, sill, WALL * 0.5, deep);
        }
        let inside = self.half - 0.02;
        self.block(&mut parts.stone, inside, (sill - 0.02, sill + 0.01));
        self.block(&mut parts.stone, inside, (top - 0.05, top));
        self.bells(parts, wide, springing);
    }

    /// Three bells on a beam, across the face of the clock.
    fn bells(&self, parts: &mut Parts, wide: f32, springing: f32) {
        let front = &self.faces[0];
        let beam = springing - 0.35;
        let reach = self.half - WALL;
        let (from, to) = (front.at(-reach, beam, 0.0), front.at(reach, beam, 0.0));
        bar(&mut parts.iron, from, to, (0.06, 0.06), 4, DARK);
        for (high, along) in BELLS {
            let at = front.at(wide * along, 0.0, 0.0);
            let profile = [
                (0.5, -1.0),
                (0.4, -0.85),
                (0.3, -0.5),
                (0.24, -0.15),
                (0.0, 0.0),
            ]
            .map(|(out, up)| (out * high, beam - 0.05 + up * high));
            sweep(
                &mut parts.bronze,
                Vec2::new(at.x, -at.z),
                &around(Vec2::X, 10, 0.0),
                &profile,
                Shading::Round,
                BRONZE,
            );
        }
    }

    /// The cornice, the block of stone, the cross.
    fn top(&self, parts: &mut Parts) {
        let [_, _, belfry, top] = self.levels;
        self.block(
            &mut parts.stone,
            self.half + CORNICE.0,
            (belfry - CORNICE.1, belfry),
        );
        if top - belfry > 0.05 {
            self.block(&mut parts.stone, self.look.cap * 0.5, (belfry, top));
        }
        let high = self.look.cross;
        if high > 0.0 {
            let (thick, down, arm) = CROSS;
            let front = &self.faces[0];
            let arms = top + high * (1.0 - down);
            for (from, to) in [
                (front.at(0.0, top, 0.0), front.at(0.0, top + high, 0.0)),
                (
                    front.at(-high * arm, arms, 0.0),
                    front.at(high * arm, arms, 0.0),
                ),
            ] {
                bar(&mut parts.iron, from, to, (thick, thick), 4, DARK);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use rimini_domain::city::{Colour, ElementId};
    use rimini_domain::clock_tower::ClockTowerSpec;

    use super::*;

    fn tower() -> ClockTower {
        let look = BellTowerLook {
            arch: (1.8, 22.5),
            dial: Some((16.5, 0.7)),
            slits: vec![(14.0, 0.4, 0.8)],
            cap: 3.2,
            cross: 2.6,
            colour: Colour([143, 111, 98]),
        };
        let spec = ClockTowerSpec {
            id: ElementId(4),
            name: None,
            centre: Vec2::new(3.0, 8.0),
            side: 3.7,
            towards: Vec2::new(0.0, -1.0),
            base: 0.0,
            porch: 0.0,
            shaft: 19.2,
            belfry: 5.0,
            spire: 1.2,
            dials: 1,
            survey: None,
        };
        let tower = ClockTower::new(spec).expect("a tower");
        tower.seen(look).expect("as it was seen")
    }

    fn corners(chunk: &Chunk, wanted: (Surface, Matter)) -> Vec<[Vec3; 3]> {
        chunk
            .pieces()
            .filter(|(surface, matter, _)| (*surface, *matter) == wanted)
            .flat_map(|(_, _, mesh)| {
                let faces = mesh.indices.as_chunks::<3>().0.iter();
                faces.map(|face| face.map(|index| Vec3::from(mesh.positions[index as usize])))
            })
            .collect()
    }

    /// Whether the straight way from one place to another meets no face.
    fn clear(chunk: &Chunk, from: Vec3, to: Vec3) -> bool {
        let way = to - from;
        let meets = |[a, b, c]: [Vec3; 3]| {
            let (one, two) = (b - a, c - a);
            let p = way.cross(two);
            let det = one.dot(p);
            if det.abs() < 1e-9 {
                return false;
            }
            let u = (from - a).dot(p) / det;
            let q = (from - a).cross(one);
            let v = way.dot(q) / det;
            let t = two.dot(q) / det;
            u >= 0.0 && v >= 0.0 && u + v <= 1.0 && (0.0..=1.0).contains(&t)
        };
        let bricks = corners(chunk, (Surface::PaleBrick, Matter::Brick));
        !bricks.into_iter().any(meets)
    }

    #[test]
    fn one_sees_through_its_cell_and_not_through_its_shaft() {
        let tower = tower();
        let mut chunk = Chunk::default();
        seen(&tower, tower.look().expect("seen"), &mut chunk);
        let (south, north) = (Vec2::new(3.0, 0.0), Vec2::new(3.0, 16.0));
        let at = |plan: Vec2, up: f32| to_world(plan, up);
        assert!(clear(&chunk, at(south, 20.0), at(north, 20.0)));
        assert!(!clear(&chunk, at(south, 15.0), at(north, 15.0)));
        // Beside the arch there is brick, and over it.
        let aside = Vec2::X * 1.2;
        assert!(!clear(
            &chunk,
            at(south + aside, 20.0),
            at(north + aside, 20.0)
        ));
        assert!(!clear(&chunk, at(south, 23.5), at(north, 23.5)));
        assert_ne!(
            corners(&chunk, (Surface::Metal, Matter::Bronze)),
            Vec::<[Vec3; 3]>::new()
        );
    }

    #[test]
    fn its_clock_is_where_it_was_seen_and_looks_where_the_tower_does() {
        let tower = tower();
        let mut chunk = Chunk::default();
        seen(&tower, tower.look().expect("seen"), &mut chunk);
        // The face looks south, 1.85 m from the middle: the disc is there.
        let disc: Vec<[Vec3; 3]> = corners(&chunk, (Surface::Marble, Matter::Stone))
            .into_iter()
            .filter(|face| {
                let out = -(8.0 - 1.85) + PROUD.0;
                face.iter().all(|corner| (corner.z - out).abs() < 1e-3)
            })
            .filter(|face| face.iter().all(|corner| corner.y < 18.0))
            .collect();
        let area: f32 = disc
            .iter()
            .map(|[a, b, c]| (*b - *a).cross(*c - *a).z * 0.5)
            .sum();
        let whole = core::f32::consts::PI * (0.7 * 0.93_f32).powi(2);
        assert!((area - whole).abs() < 0.03, "{area} for {whole}");
        for corner in disc.iter().flatten() {
            assert!((corner.y - 16.5).abs() < 0.66 && (corner.x - 3.0).abs() < 0.66);
        }
        // Nothing of it is higher than its cross.
        let highest = chunk
            .surfaces()
            .flat_map(|(_, mesh)| mesh.positions.iter())
            .map(|position| position[1])
            .fold(f32::MIN, f32::max);
        assert!(
            (highest - (19.2 + 5.0 + 1.2 + 2.6)).abs() < 1e-3,
            "{highest}"
        );
    }
}
