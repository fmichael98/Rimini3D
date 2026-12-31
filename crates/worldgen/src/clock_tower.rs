//! A clock tower over its loggia, built from what somebody measured
//! ([`TowerSurvey`]): the front wall of the loggia with its two arches and
//! the blind one between them ([`front`]), the shaft with its sunk panels and
//! its dials ([`dials`]), the cell of the bells open on four sides
//! ([`cell`]), the spire that goes up in a curve, the iron on top.
//!
//! Built on level ground at height zero, like every monument; the frame has
//! `x` along the face with the dials and `z` out of it.

mod cell;
mod dials;
mod front;

use glam::{Vec2, Vec3};
use rimini_domain::clock_tower::{ClockTower, TowerSurvey};
use rimini_domain::math::{TAU, sin_cos, to_world};
use rimini_domain::matter::Matter;

use crate::arcade::moulding::{Bed, sweep as moulding};
use crate::mesh::{Chunk, MeshBuffer, Surface, Tint, shade};
use crate::monuments::{Frame, curve, facing, intrados};
use crate::turned::{Shading, around, bar, sweep};

/// The pale stone, the brick, the plaster of the cell, the terracotta ring
/// of the calendar, what is dark, the bronze of the bell, bronze gone green.
const STONE: Tint = [0.88, 0.87, 0.84, 1.0];
const BRICK: Tint = [0.56, 0.385, 0.27, 1.0];
const SALMON: Tint = [0.45, 0.28, 0.17, 1.0];
const RED: Tint = [0.4, 0.13, 0.06, 1.0];
const DARK: Tint = [0.02, 0.02, 0.024, 1.0];
const BRONZE: Tint = [0.05, 0.046, 0.036, 1.0];
const VERDIGRIS: Tint = [0.05, 0.17, 0.12, 1.0];
/// The cornices under the bells and over them: how far out, how high.
const CORNICE: (f32, f32) = (0.29, 0.36);
/// The course between the two dials.
const COURSE: (f32, f32) = (0.17, 0.42);
/// The profile of a cornice: how far out, how high, as parts of it.
const CYMA: [(f32, f32); 9] = [
    (0.0, 0.0),
    (0.16, 0.0),
    (0.2, 0.16),
    (0.42, 0.36),
    (0.52, 0.5),
    (0.88, 0.62),
    (1.0, 0.7),
    (1.0, 1.0),
    (0.0, 1.03),
];
/// The sunk panels of the brick: how far in from the edge the first one is,
/// how much further the one within it, and how deep each is.
const PANEL: (f32, f32, f32) = (0.55, 0.17, 0.045);

/// What the tower is made of, each for its material.
#[derive(Default)]
struct Parts {
    stone: MeshBuffer,
    brick: MeshBuffer,
    plaster: MeshBuffer,
    /// Stone somebody carved or painted: the dials, the shield.
    carved: MeshBuffer,
    iron: MeshBuffer,
    bronze: MeshBuffer,
}

/// A block of the tower: `x` and `z` from where to where, `y` too.
fn block(
    frame: &Frame,
    mesh: &mut MeshBuffer,
    (x, y, z): ((f32, f32), (f32, f32), (f32, f32)),
    tint: Tint,
) {
    let base = frame.at(f32::midpoint(x.0, x.1), y.0, f32::midpoint(z.0, z.1));
    let size = Vec3::new(x.1 - x.0, y.1 - y.0, z.1 - z.0);
    mesh.slab(base, frame.x, size, Surface::Stone.tile_metres(), tint);
}

/// The profile of a cornice `reach` metres out and `high` metres high.
fn cyma((reach, high): (f32, f32)) -> Vec<(f32, f32)> {
    CYMA.map(|(out, up)| (out * reach, up * high)).to_vec()
}

/// A tower being built.
struct Work<'a> {
    tower: &'a ClockTower,
    survey: &'a TowerSurvey,
    /// Its middle is the middle of the tower.
    frame: Frame,
    /// Half its side.
    half: f32,
}

/// Builds the tower.
pub(crate) fn surveyed(tower: &ClockTower, survey: &TowerSurvey, chunk: &mut Chunk) {
    // `z` of the frame is up x along: out of the face when one goes along
    // it with the face on the left.
    let mut frame = Frame::new(tower.centre(), tower.towards().perp());
    let out = to_world(tower.towards(), 0.0);
    if frame.z.dot(out) < 0.0 {
        frame = Frame::new(tower.centre(), -tower.towards().perp());
    }
    let work = Work {
        tower,
        survey,
        frame,
        half: tower.side() * 0.5,
    };
    let mut parts = Parts::default();
    work.loggia(&mut parts);
    work.terrace(&mut parts);
    work.shaft(&mut parts);
    work.dials(&mut parts);
    work.cell(&mut parts);
    work.spire(&mut parts);
    work.iron(&mut parts);
    // The faces are mapped like stone: bricks are laid in their own size.
    let laid = Surface::Stone.tile_metres() / Surface::PaleBrick.tile_metres();
    for uv in &mut parts.brick.uvs {
        *uv = uv.map(|along| along * laid);
    }
    for (surface, matter, mesh) in [
        (Surface::Marble, Matter::Stone, parts.stone),
        (Surface::PaleBrick, Matter::Brick, parts.brick),
        (Surface::Plaster, Matter::Plaster, parts.plaster),
        (Surface::Plaster, Matter::Stone, parts.carved),
        (Surface::Metal, Matter::Iron, parts.iron),
        (Surface::Metal, Matter::Bronze, parts.bronze),
    ] {
        chunk.made_of(surface, matter).append(&mesh);
    }
}

impl Work<'_> {
    /// A square slab around the tower that stands `out` metres out of a
    /// square of half side `half`.
    fn course(&self, mesh: &mut MeshBuffer, half: f32, out: f32, y: (f32, f32), tint: Tint) {
        let reach = (-half - out, half + out);
        block(&self.frame, mesh, (reach, y, reach), tint);
    }

    /// A cornice all around the tower, with its top at `top`.
    fn cornice(&self, mesh: &mut MeshBuffer, (reach, high): (f32, f32), top: f32) {
        let half = self.half;
        let ring = [(half, half), (-half, half), (-half, -half), (half, -half)];
        let bed = Bed::level(&self.frame, top - high);
        moulding(mesh, &bed, &ring, &cyma((reach, high)), true, STONE);
        // What one sees of its top from above.
        self.course(mesh, half, 0.0, (top - 0.02, top), STONE);
    }

    /// The four faces of the tower, the one with the dials first.
    fn faces(&self) -> [Frame; 4] {
        [0.0_f32, 1.0, 2.0, 3.0].map(|turn| {
            let (sin, cos) = sin_cos(TAU * turn / 4.0);
            Frame {
                origin: self.frame.origin,
                x: self.frame.x * cos + self.frame.z * sin,
                z: self.frame.z * cos - self.frame.x * sin,
            }
        })
    }

    /// The brick up to the bells, two panels sunk one in the other on every
    /// face, and the courses of stone around it.
    fn shaft(&self, parts: &mut Parts) {
        let survey = self.survey;
        let [_, shaft, belfry, _] = self.tower.levels();
        // Under the bells: a flat band, brick again, the cornice.
        let band = (shaft - 0.8, shaft - 0.52);
        let belt = (survey.belt - COURSE.1, survey.belt);
        for (index, face) in self.faces().into_iter().enumerate() {
            for (from, to) in [(survey.brick, belt.0), (belt.1, band.0)] {
                let panel = (from + 0.48, to - 0.42);
                self.sunk(&face, &mut parts.brick, (from, to), panel);
            }
            let strip = |low: f32, high: f32| {
                let half = self.half;
                [(-half, low), (half, low), (half, high), (-half, high)]
            };
            let last = strip(band.1, shaft - CORNICE.1);
            face.upright(&mut parts.brick, 1.0, self.half, &last, BRICK);
            // Two slits light the stairs, on the side to the right
            // of who looks at the dials.
            if index == 1 {
                for low in [9.65, 14.45] {
                    let slit = [(0.3, low), (0.6, low), (0.6, low + 1.0), (0.3, low + 1.0)];
                    let deep = self.half - 2.0 * PANEL.2 + 0.012;
                    face.upright(&mut parts.iron, 1.0, deep, &slit, DARK);
                }
            }
        }
        self.cornice(&mut parts.stone, COURSE, belt.1);
        self.course(&mut parts.stone, self.half, 0.05, band, STONE);
        self.cornice(&mut parts.stone, CORNICE, shaft);
        self.cornice(&mut parts.stone, CORNICE, belfry);
    }

    /// A face of brick between two heights with a panel sunk in it, and
    /// another in that.
    fn sunk(&self, face: &Frame, mesh: &mut MeshBuffer, (from, to): (f32, f32), panel: (f32, f32)) {
        let (margin, more, deep) = PANEL;
        let within = |by: f32| {
            let half = self.half - margin - by;
            [
                (-half, panel.0 + by),
                (half, panel.0 + by),
                (half, panel.1 - by),
                (-half, panel.1 - by),
            ]
        };
        let edge = self.half;
        let rings = [
            [(-edge, from), (edge, from), (edge, to), (-edge, to)],
            within(0.0),
            within(more),
        ];
        let mut out = self.half;
        for pair in rings.windows(2) {
            for at in 0..4 {
                let next = (at + 1) % 4;
                let ring = [pair[0][at], pair[0][next], pair[1][next], pair[1][at]];
                face.upright(mesh, 1.0, out, &ring, BRICK);
                let ((x0, y0), (x1, y1)) = (pair[1][at], pair[1][next]);
                let step = [
                    face.at(x0, y0, out),
                    face.at(x1, y1, out),
                    face.at(x1, y1, out - deep),
                    face.at(x0, y0, out - deep),
                ];
                let middle = face.at(0.0, f32::midpoint(panel.0, panel.1), out);
                let inwards = middle - step[0].midpoint(step[1]);
                Frame::panel(mesh, step, inwards, face.z, shade(BRICK, 0.8));
            }
            out -= deep;
        }
        face.upright(mesh, 1.0, out, &rings[2], BRICK);
    }

    /// The spire: brick that goes up in a curve, and the stone on its top.
    fn spire(&self, parts: &mut Parts) {
        let (wide, top) = self.survey.tip;
        let foot = self.tower.levels()[2];
        let stone = &mut parts.stone;
        let cap = 0.66;
        let neck = wide * 0.5 - 0.2;
        let bed = Bed::level(&self.frame, top - cap);
        let ring = [(neck, neck), (-neck, neck), (-neck, -neck), (neck, -neck)];
        moulding(stone, &bed, &ring, &cyma((0.2, cap)), true, STONE);
        self.course(stone, neck, 0.0, (top - 0.02, top), STONE);
        let (low, high) = (foot, top - cap);
        let start = self.half - 0.4;
        // A quarter of an ellipse, hollow: steep at the top, flat at the foot.
        let profile: Vec<(f32, f32)> = (0..=10_u8)
            .map(|index| {
                let (sin, cos) = sin_cos(TAU * 0.25 * f32::from(index) / 10.0);
                (
                    start + (neck - start) * sin,
                    low + (high - low) * (1.0 - cos),
                )
            })
            .collect();
        let spokes: Vec<Vec2> = around(self.tower.towards(), 4, TAU / 8.0)
            .iter()
            .map(|spoke| *spoke * core::f32::consts::SQRT_2)
            .collect();
        sweep(
            &mut parts.brick,
            self.tower.centre(),
            &spokes,
            &profile,
            Shading::Flat,
            shade(BRICK, 0.8),
        );
    }

    /// The iron: a scroll at each corner of the cornice, and on the spire
    /// four that carry the small bell under the vane and the cross.
    fn iron(&self, parts: &mut Parts) {
        let (wide, tip) = self.survey.tip;
        let [_, _, belfry, top] = self.tower.levels();
        let rise = top - tip;
        let hang = (tip + rise * 0.36, rise * 0.24);
        Self::bell(&mut parts.bronze, self.tower.centre(), hang);
        self.brackets(&mut parts.iron);
        let iron = &mut parts.iron;
        for turn in 0..4_u8 {
            let (sin, cos) = sin_cos(TAU * (f32::from(turn) + 0.5) / 4.0);
            let out = self.frame.x * cos + self.frame.z * sin;
            let corner = |reach: f32, height: f32| {
                self.frame.at(0.0, height, 0.0) + out * reach * core::f32::consts::SQRT_2
            };
            // From the corner of the stone in to the post, in an S.
            let path = [
                corner(wide * 0.5, tip + rise * 0.16),
                corner(wide * 0.44, tip + 0.03),
                corner(wide * 0.3, tip + rise * 0.1),
                corner(wide * 0.24, tip + rise * 0.24),
                corner(wide * 0.1, tip + rise * 0.3),
                corner(0.0, tip + rise * 0.42),
            ];
            for pair in path.windows(2) {
                bar(iron, pair[0], pair[1], (0.028, 0.028), 5, DARK);
            }
            let scroll = [
                corner(self.half - 0.1, belfry),
                corner(self.half - 0.32, belfry + 0.35),
                corner(self.half - 0.12, belfry + 0.65),
                corner(self.half + 0.02, belfry + 0.95),
                corner(self.half - 0.14, belfry + 1.1),
                corner(self.half - 0.24, belfry + 0.95),
            ];
            for pair in scroll.windows(2) {
                bar(iron, pair[0], pair[1], (0.026, 0.026), 5, DARK);
            }
        }
        let axis = |height: f32| self.frame.at(0.0, height, 0.0);
        bar(iron, axis(tip), axis(top), (0.035, 0.02), 6, DARK);
        let arm = self.frame.x * rise * 0.09;
        let cross = axis(top - rise * 0.09);
        bar(iron, cross - arm, cross + arm, (0.02, 0.02), 5, DARK);
        // The gilt ball, and the vane, a small flag of metal seen from both sides.
        let ball = axis(tip + rise * 0.65);
        iron.blob(ball, Vec3::splat(0.09), 1.0, [0.5, 0.4, 0.16, 1.0], 0.7);
        let (low, high) = (top - rise * 0.3, top - rise * 0.22);
        let fly = self.frame.x * rise * 0.18;
        for side in [1.0, -1.0] {
            let flag = [
                axis(low),
                axis(low) + fly,
                axis(high) + fly * 0.9,
                axis(high),
            ];
            Frame::panel(
                iron,
                flag,
                self.frame.z * side,
                self.frame.x,
                [0.16, 0.3, 0.24, 1.0],
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use rimini_domain::city::ElementId;
    use rimini_domain::clock_tower::ClockTowerSpec;

    use super::*;

    #[test]
    fn a_measured_tower_has_its_arches_open_and_every_part_at_its_height() {
        let survey = TowerSurvey {
            arch: 2.5,
            apart: 3.33,
            springing: 3.7,
            thick: 0.55,
            plinth: 1.36,
            parapet: 7.4,
            pedestal: (4.3, 7.96),
            brick: 8.4,
            belt: 13.2,
            dials: vec![(10.7, 1.3), (15.5, 1.3)],
            bells: (1.4, 21.3),
            tip: (1.9, 27.0),
        };
        let tower = ClockTower::new(ClockTowerSpec {
            id: ElementId(1),
            name: None,
            centre: Vec2::ZERO,
            side: 4.2,
            towards: -Vec2::Y,
            base: 6.26,
            porch: 9.9,
            shaft: 12.35,
            belfry: 4.95,
            spire: 7.4,
            dials: 2,
            survey: Some(survey),
        })
        .expect("a tower");
        let mut chunk = Chunk::default();
        surveyed(&tower, tower.survey().expect("measured"), &mut chunk);
        let points: Vec<[f32; 3]> = chunk
            .surfaces()
            .flat_map(|(_, mesh)| mesh.positions.clone())
            .collect();
        let top = points.iter().map(|p| p[1]).fold(0.0, f32::max);
        assert!((top - 30.96).abs() < 0.1, "{top}");
        // Nobody walks into anything under the arches.
        let in_the_way = points
            .iter()
            .any(|p| (p[0].abs() - 3.33).abs() < 1.0 && p[1] < 3.0 && p[2].abs() < 2.4);
        assert!(!in_the_way);
        assert!(
            chunk.triangle_count() < 16_000,
            "{}",
            chunk.triangle_count()
        );
    }
}
