//! The loggia at the foot of the tower and what stands on it: piers with
//! their pilasters, arches, the entablature that comes out over every
//! pilaster, the block of stone under the brick with its shield, the
//! balustrades with their two figures.

use super::{
    Bed, Frame, MeshBuffer, Parts, STONE, VERDIGRIS, Vec3, Work, block, curve, cyma, intrados,
    moulding, shade,
};
use rimini_domain::math::{TAU, sin_cos};
use rimini_domain::rng::DetRng;

/// The pilasters: how wide, how far out.
const PILASTER: (f32, f32) = (0.6, 0.09);
/// The band of stone around an arch: how wide, how far out.
const BAND: (f32, f32) = (0.15, 0.035);
/// How deep the blind arch is.
const SUNK: f32 = 0.14;
/// The entablature, down from the top: the cornice (how far out, how high)
/// and where the moulding over the architrave is.
const CORNICE: (f32, f32) = (0.4, 0.34);
const ARCHITRAVE: (f32, f32) = (0.1, 0.62);
/// The capitals: how far out, how high.
const CAPITAL: (f32, f32) = (0.09, 0.16);
/// The low wall under the balusters, the rail over them, how thick both are
/// and how far apart the balusters.
const LOW: f32 = 0.4;
const RAIL: f32 = 0.17;
const THICK: f32 = 0.24;
const APART: f32 = 0.31;
/// The blocks of the wall: how wide, how high; and how much darker or paler
/// than the others one may be.
const BLOCK: (f32, f32) = (0.95, 0.42);
const TONES: (f32, f32) = (0.84, 1.02);

impl Work<'_> {
    /// The middles of the pilasters across the front, and how wide each is.
    fn pilasters(&self) -> [(f32, f32); 4] {
        let survey = self.survey;
        let half = self.tower.porch() * 0.5;
        let core = survey.core();
        // The wall between an arch and the end of the loggia may be narrower
        // than a pilaster.
        let end = (half - survey.apart - survey.arch * 0.5).min(PILASTER.0) - 0.06;
        let blind = self.blind();
        let middle = f32::midpoint(core, blind + BAND.0);
        let wide = PILASTER.0.min(core - blind - BAND.0 - 0.06);
        [
            (-half + end * 0.5, end),
            (-middle, wide),
            (middle, wide),
            (half - end * 0.5, end),
        ]
    }

    /// Half the blind arch: as wide as the two open ones.
    fn blind(&self) -> f32 {
        (self.survey.arch * 0.5).min(self.survey.core() - PILASTER.0)
    }

    /// The path of a moulding along the front, that comes out over every
    /// pilaster: walked with the open air on its right.
    fn broken(&self, out: f32) -> Vec<(f32, f32)> {
        let (half, front) = (self.tower.porch() * 0.5, self.half);
        let back = front - self.survey.thick;
        let mut path = vec![(half, back)];
        let mut pilasters = self.pilasters();
        pilasters.reverse();
        for (index, (at, wide)) in pilasters.into_iter().enumerate() {
            let (left, right) = (at - wide * 0.5, at + wide * 0.5);
            if index > 0 {
                path.extend([(right, front), (right, front + out)]);
            } else {
                path.push((half, front + out));
            }
            if index < 3 {
                path.extend([(left, front + out), (left, front)]);
            } else {
                path.push((-half, front + out));
            }
        }
        path.push((-half, back));
        path
    }

    /// The front wall of the loggia: two arches one walks through and a
    /// blind one for the memorial between them.
    pub(super) fn loggia(&self, parts: &mut Parts) {
        let (survey, frame) = (self.survey, &self.frame);
        let base = self.tower.levels()[0];
        let (half, clear) = (self.tower.porch() * 0.5, survey.arch * 0.5);
        let (front, back) = (self.half, self.half - survey.thick);
        let arches =
            [-survey.apart, survey.apart].map(|at| curve(at, clear, survey.springing, clear));
        let core = survey.core();
        let stone = &mut parts.stone;
        let walls = [(-half, -survey.apart - clear), (survey.apart + clear, half)];
        let mut rng = DetRng::new(self.tower.id().0);
        let crown = survey.springing + clear;
        // Behind, where nobody looks, one flat face; before, block by block.
        for (from, to) in walls {
            let wall = [(from, 0.0), (to, 0.0), (to, crown), (from, crown)];
            frame.upright(stone, -1.0, back, &wall, STONE);
            self.laid(stone, (from, to), (0.0, crown), front, &mut rng);
        }
        for pair in arches.iter().flat_map(|arch| arch.windows(2)) {
            let ((x0, y0), (x1, y1)) = (pair[0], pair[1]);
            let over = [(x0, y0), (x1, y1), (x1, crown), (x0, crown)];
            frame.upright(stone, -1.0, back, &over, STONE);
            let tone = shade(STONE, rng.range(TONES.0, TONES.1));
            frame.upright(stone, 1.0, front, &over, tone);
        }
        let over = [(-half, crown), (half, crown), (half, base), (-half, base)];
        frame.upright(stone, -1.0, back, &over, STONE);
        self.laid(stone, (-half, half), (crown, base), front, &mut rng);
        for end in [-half, half] {
            let corners = [
                frame.at(end, 0.0, back),
                frame.at(end, 0.0, front),
                frame.at(end, base, front),
                frame.at(end, base, back),
            ];
            Frame::panel(stone, corners, frame.x * end, frame.z, STONE);
        }
        // The thickness of the wall seen through each arch.
        let within = Frame {
            origin: frame.at(0.0, 0.0, f32::midpoint(front, back)),
            x: frame.x,
            z: frame.z,
        };
        for (arch, at) in arches.iter().zip([-survey.apart, survey.apart]) {
            let deep = survey.thick * 0.5;
            intrados(&within, stone, arch, 0.0, deep, shade(STONE, 0.92));
            self.band(stone, at, clear);
        }
        self.memorial(parts, core, crown, &mut rng);
        // The foot of the tower behind the front, plastered.
        let foot = ((-core, core), (0.0, base), (-self.half, back + 0.02));
        block(frame, &mut parts.plaster, foot, [0.6, 0.47, 0.26, 1.0]);
        self.order(&mut parts.stone, base, core);
    }

    /// A stretch of wall laid in courses of stone, no two blocks alike.
    fn laid(
        &self,
        stone: &mut MeshBuffer,
        across: (f32, f32),
        up: (f32, f32),
        z: f32,
        rng: &mut DetRng,
    ) {
        let rows = ((up.1 - up.0) / BLOCK.1).round().max(1.0);
        let step = (up.1 - up.0) / rows;
        let mut row = 0.0;
        while row < rows {
            let y = (up.0 + step * row, up.0 + step * (row + 1.0));
            let mut x = across.0;
            while x < across.1 - 1e-3 {
                let long = BLOCK.0 * rng.range(0.6, 1.4);
                // No sliver at the end of a course.
                let end = if across.1 - x - long < 0.25 {
                    across.1
                } else {
                    x + long
                };
                let face = [(x, y.0), (end, y.0), (end, y.1), (x, y.1)];
                let tone = shade(STONE, rng.range(TONES.0, TONES.1));
                self.frame.upright(stone, 1.0, z, &face, tone);
                x = end;
            }
            row += 1.0;
        }
    }

    /// The band of stone around an arch.
    fn band(&self, stone: &mut MeshBuffer, at: f32, clear: f32) {
        let (wide, out) = BAND;
        let springing = self.survey.springing;
        let (inner, outer) = (
            curve(at, clear, springing, clear),
            curve(at, clear + wide, springing, clear + wide),
        );
        let front = self.half;
        for (a, b) in inner.windows(2).zip(outer.windows(2)) {
            let face = [a[0], a[1], b[1], b[0]];
            self.frame.upright(stone, 1.0, front + out, &face, STONE);
            for (pair, way) in [(a, -1.0), (b, 1.0)] {
                let edge = [
                    self.frame.at(pair[0].0, pair[0].1, front),
                    self.frame.at(pair[1].0, pair[1].1, front),
                    self.frame.at(pair[1].0, pair[1].1, front + out),
                    self.frame.at(pair[0].0, pair[0].1, front + out),
                ];
                let from = self.frame.at(at, springing - 0.01, front);
                let outwards = (edge[0].midpoint(edge[1]) - from) * way;
                Frame::panel(stone, edge, outwards, self.frame.z, shade(STONE, 0.94));
            }
        }
    }

    /// The front between the two open arches: a blind one as wide as they
    /// are, with the slab of the memorial (nobody's names on it) and its star.
    fn memorial(&self, parts: &mut Parts, core: f32, top: f32, rng: &mut DetRng) {
        let (survey, frame, front) = (self.survey, &self.frame, self.half);
        let clear = self.blind();
        let blind = curve(0.0, clear, survey.springing, clear);
        let stone = &mut parts.stone;
        for (from, to) in [(-core, -clear), (clear, core)] {
            self.laid(stone, (from, to), (0.0, top), front, rng);
        }
        for pair in blind.windows(2) {
            let ((x0, y0), (x1, y1)) = (pair[0], pair[1]);
            let over = [(x0, y0), (x1, y1), (x1, top), (x0, top)];
            let tone = shade(STONE, rng.range(TONES.0, TONES.1));
            frame.upright(stone, 1.0, front, &over, tone);
            let within = [(x0, survey.plinth), (x1, survey.plinth), (x1, y1), (x0, y0)];
            frame.upright(stone, 1.0, front - SUNK, &within, shade(STONE, 0.9));
        }
        let foot = [
            (-clear, 0.0),
            (clear, 0.0),
            (clear, survey.plinth),
            (-clear, survey.plinth),
        ];
        frame.upright(stone, 1.0, front, &foot, STONE);
        let sunk = Frame {
            origin: frame.at(0.0, 0.0, front - SUNK * 0.5),
            x: frame.x,
            z: frame.z,
        };
        let tone = shade(STONE, 0.88);
        intrados(&sunk, stone, &blind, survey.plinth, SUNK * 0.5, tone);
        self.band(stone, 0.0, clear);
        // The slab, with its two upper corners cut.
        let (wide, low) = (clear * 0.78, survey.plinth + 0.12);
        let (shoulder, top) = (survey.springing - 0.32, survey.springing - 0.05);
        let outline = [
            (-wide, low),
            (wide, low),
            (wide, shoulder),
            (wide * 0.68, top),
            (-wide * 0.68, top),
            (-wide, shoulder),
        ];
        // Marble with a breath of pink, on the greyer stone.
        let pale = [0.95, 0.9, 0.88, 1.0];
        let middle = frame.at(0.0, 0.0, front - SUNK);
        let ways = (frame.x, frame.z);
        crate::turned::plate(&mut parts.carved, middle, ways, &outline, 0.05, pale);
        let star = frame.at(0.0, survey.springing + clear * 0.7, front - SUNK);
        self.star(&mut parts.bronze, star, 0.2);
    }

    /// A star with five points, a ridge down the middle of each.
    fn star(&self, mesh: &mut MeshBuffer, at: Vec3, reach: f32) {
        let point = |tenth: u8| {
            let (sin, cos) = sin_cos(TAU * (0.25 + f32::from(tenth) / 10.0));
            let far = if tenth.is_multiple_of(2) {
                reach
            } else {
                reach * 0.42
            };
            at + (self.frame.x * cos + Vec3::Y * sin) * far
        };
        for tenth in 0..10_u8 {
            let ear = [
                at + self.frame.z * 0.06,
                point(tenth),
                point((tenth + 1) % 10),
            ];
            let (z, x) = (self.frame.z, self.frame.x);
            super::facing(mesh, ear, z, x, 1.0, shade(VERDIGRIS, 0.7));
        }
    }

    /// What stands out of the front of the loggia: the pilasters on their
    /// pedestals, the mouldings the arches spring from, the entablature.
    fn order(&self, stone: &mut MeshBuffer, base: f32, core: f32) {
        let (survey, frame, front) = (self.survey, &self.frame, self.half);
        let half = self.tower.porch() * 0.5;
        let back = front - survey.thick;
        let out = PILASTER.1;
        let plinth = survey.plinth;
        let architrave = base - ARCHITRAVE.1;
        let capital = architrave - 0.32;
        for (at, wide) in self.pilasters() {
            let across = |more: f32| (at - wide * 0.5 - more, at + wide * 0.5 + more);
            let into = front - 0.02;
            block(
                frame,
                stone,
                (
                    across(0.06),
                    (0.0, plinth - 0.1),
                    (into, front + out + 0.06),
                ),
                STONE,
            );
            block(
                frame,
                stone,
                (across(0.1), (0.0, 0.2), (into, front + out + 0.11)),
                STONE,
            );
            // The base of the pilaster, in two steps, and its shaft.
            for (more, up) in [
                (0.05, (plinth, plinth + 0.13)),
                (0.025, (plinth + 0.13, plinth + 0.2)),
            ] {
                let step = (across(more), up, (into, front + out + more));
                block(frame, stone, step, STONE);
            }
            let shaft = (across(0.0), (plinth, architrave), (into, front + out));
            block(frame, stone, shaft, STONE);
            let path = [
                (at + wide * 0.5, into),
                (at + wide * 0.5, front + out),
                (at - wide * 0.5, front + out),
                (at - wide * 0.5, into),
            ];
            let bed = Bed::level(frame, capital - CAPITAL.1);
            moulding(stone, &bed, &path, &cyma(CAPITAL), false, STONE);
            // The entablature comes out over it.
            let over = (
                across(0.0),
                (architrave, base - CORNICE.1),
                (into, front + out),
            );
            block(frame, stone, over, STONE);
        }
        self.imposts(stone, core, back);
        let run = |out: f32, (reach, high): (f32, f32), top: f32, stone: &mut MeshBuffer| {
            let bed = Bed::level(frame, top - high);
            let path = self.broken(out);
            moulding(stone, &bed, &path, &cyma((reach, high)), false, STONE);
        };
        run(out, (ARCHITRAVE.0, 0.11), architrave + 0.11, stone);
        run(out, CORNICE, base, stone);
        // What one sees of the top of the cornice from the balustrade.
        let lid = ((-half, half), (base - 0.02, base), (back, front + out));
        block(frame, stone, lid, STONE);
    }

    /// The moulding of the plinth and the one the arches spring from: they
    /// go round every pier into the arches.
    fn imposts(&self, stone: &mut MeshBuffer, core: f32, back: f32) {
        let (survey, frame) = (self.survey, &self.frame);
        let half = self.tower.porch() * 0.5;
        let front = self.half;
        let blind = self.blind();
        let open = survey.apart + survey.arch * 0.5;
        for (top, reach, high) in [
            (survey.springing, 0.09, 0.22),
            (survey.plinth, PILASTER.1 + 0.12, 0.13),
        ] {
            let bed = Bed::level(frame, top - high);
            let mut paths = vec![
                vec![(half, back), (half, front), (open, front), (open, back)],
                vec![(-open, back), (-open, front), (-half, front), (-half, back)],
            ];
            if top > survey.plinth {
                // Not across the memorial.
                let deep = front - SUNK;
                paths.push(vec![
                    (core, back),
                    (core, front),
                    (blind, front),
                    (blind, deep),
                ]);
                paths.push(vec![
                    (-blind, deep),
                    (-blind, front),
                    (-core, front),
                    (-core, back),
                ]);
            } else {
                paths.push(vec![
                    (core, back),
                    (core, front),
                    (-core, front),
                    (-core, back),
                ]);
            }
            for path in paths {
                moulding(stone, &bed, &path, &cyma((reach, high)), false, STONE);
            }
        }
    }

    /// Over the loggia: the block of stone under the brick with an empty
    /// shield between two piers, and a balustrade to each side of it.
    pub(super) fn terrace(&self, parts: &mut Parts) {
        let (survey, frame) = (self.survey, &self.frame);
        let base = self.tower.levels()[0];
        let (wide, top) = (survey.pedestal.0 * 0.5, survey.pedestal.1);
        let front = self.half;
        let stone = &mut parts.stone;
        let around = self.half - 0.06;
        self.course(stone, around, 0.0, (base, top), STONE);
        self.course(stone, self.half, 0.03, (top, survey.brick), STONE);
        // Two piers and the panels between them, under one moulding.
        let pier = wide * 0.37;
        let out = 0.14;
        let into = front - 0.5;
        for hand in [-1.0_f32, 1.0] {
            let (a, b) = (hand * wide, hand * (wide - pier));
            let x = (a.min(b), a.max(b));
            block(frame, stone, (x, (base, top), (into, front + out)), STONE);
            let foot = (x.0 - 0.03, x.1 + 0.03);
            block(
                frame,
                stone,
                (foot, (base, base + 0.12), (into, front + out + 0.03)),
                STONE,
            );
            let (c, d) = (hand * (wide - pier - 0.12), hand * 0.55);
            let sunk = ((c.min(d), c.max(d)), (base + 0.42, top - 0.3));
            let panel = (sunk.0, sunk.1, (front - 0.08, front - 0.03));
            block(frame, stone, panel, shade(STONE, 0.95));
        }
        let (inside, side) = (wide - pier, wide);
        let path = [
            (side, into),
            (side, front + out),
            (inside, front + out),
            (inside, front - 0.06),
            (-inside, front - 0.06),
            (-inside, front + out),
            (-side, front + out),
            (-side, into),
        ];
        let bed = Bed::level(frame, top - 0.18);
        moulding(stone, &bed, &path, &cyma((0.13, 0.18)), false, STONE);
        self.shield(parts, (base, survey.brick));
        self.balustrades(&mut parts.stone, base, wide);
        self.figures(&mut parts.carved, survey.parapet);
    }

    /// An empty shield under a crown, in a frame of scrolls: whose arms they
    /// are is not ours to draw.
    fn shield(&self, parts: &mut Parts, (base, top): (f32, f32)) {
        let front = self.half;
        let foot = (
            (-0.3, 0.3),
            (base, base + 0.42),
            (front - 0.1, front + 0.16),
        );
        block(&self.frame, &mut parts.stone, foot, STONE);
        let (low, high) = (base + 0.42, top - 0.06);
        let (middle, tall) = (f32::midpoint(low, high), (high - low) * 0.5);
        let ways = (self.frame.x, self.frame.z);
        let half = [
            (0.0, -1.0),
            (0.2, -0.93),
            (0.3, -0.7),
            (0.4, -0.55),
            (0.46, -0.3),
            (0.4, -0.05),
            (0.47, 0.2),
            (0.5, 0.42),
            (0.42, 0.62),
            (0.34, 0.8),
            (0.0, 0.86),
        ];
        let outline = |part: f32| -> Vec<(f32, f32)> {
            let right = half.iter().map(|&(x, y)| (x * part, y * tall * part));
            let left = half[1..10]
                .iter()
                .rev()
                .map(|&(x, y)| (-x * part, y * tall * part));
            right.chain(left).collect()
        };
        let carved = &mut parts.carved;
        let at = self.frame.at(0.0, middle, front - 0.05);
        // Its edge winds in and out: cut into triangles from the middle.
        for (part, from, to) in [(1.0, 0.0, 0.2), (0.76, 0.2, 0.27), (0.5, 0.27, 0.32)] {
            let ring = outline(part);
            let point = |(x, y): (f32, f32), z: f32| at + ways.0 * x + Vec3::Y * y + ways.1 * z;
            for index in 0..ring.len() {
                let (a, b) = (ring[index], ring[(index + 1) % ring.len()]);
                let ear = [at + ways.1 * to, point(a, to), point(b, to)];
                super::facing(carved, ear, ways.1, ways.0, 1.0, STONE);
                let edge = [point(a, from), point(b, from), point(b, to), point(a, to)];
                let out = edge[0].midpoint(edge[1]) - at - ways.1 * from;
                Frame::panel(carved, edge, out, ways.1, shade(STONE, 0.84));
            }
        }
        // The crown, and the scrolls at the sides.
        for step in -3..=3_i8 {
            let x = f32::from(step) * 0.105;
            let up = middle + tall * 0.94 - x * x * 0.5;
            let lump = self.frame.at(x, up, front + 0.1);
            carved.blob(lump, Vec3::new(0.06, 0.09, 0.07), 1.0, STONE, 0.75);
        }
        for (x, y) in [(0.46, 0.42), (0.42, -0.3), (0.3, -0.7)] {
            for hand in [-1.0, 1.0] {
                let lump = self.frame.at(hand * x, middle + y * tall, front + 0.12);
                carved.blob(lump, Vec3::splat(0.075), 1.0, STONE, 0.75);
            }
        }
    }

    /// The low walls of the terrace with their balusters.
    fn balustrades(&self, stone: &mut MeshBuffer, base: f32, wide: f32) {
        let half = self.tower.porch() * 0.5;
        let top = self.survey.parapet;
        let z = (self.half - THICK + 0.06, self.half + 0.06);
        let low = base + LOW.min((top - base) * 0.4);
        for (from, to) in [(-half, -wide), (wide, half)] {
            block(&self.frame, stone, ((from, to), (base, low), z), STONE);
            let rail = ((from, to), (top - RAIL, top), (z.0 - 0.03, z.1 + 0.05));
            block(&self.frame, stone, rail, STONE);
            let count = ((to - from) / APART).round().max(1.0);
            let step = (to - from) / count;
            let mut index = 0.0;
            while index < count {
                let x = from + step * (index + 0.5);
                let at = |up: f32| self.frame.at(x, up, f32::midpoint(z.0, z.1));
                let tile = 1.0;
                let (foot, head) = (low + 0.08, top - RAIL - 0.08);
                let waist = foot + (head - foot) * 0.4;
                for (from, to) in [(low, foot), (head, top - RAIL)] {
                    let reach = 0.085;
                    let (x, z) = ((x - reach, x + reach), f32::midpoint(z.0, z.1));
                    let plinth = (x, (from, to), (z - reach, z + reach));
                    block(&self.frame, stone, plinth, STONE);
                }
                stone.post(at(foot), (0.05, 0.088), waist - foot, 8, tile, STONE);
                stone.post(at(waist), (0.088, 0.05), head - waist, 8, tile, STONE);
                index += 1.0;
            }
        }
    }

    /// A child with a vase towards each end of the balustrade: two lumps of
    /// stone, nobody's work.
    fn figures(&self, carved: &mut MeshBuffer, rail: f32) {
        let half = self.tower.porch() * 0.5;
        for hand in [-1.0_f32, 1.0] {
            let x = hand * (half - 0.72);
            let at = |across: f32, up: f32| {
                self.frame
                    .at(x + across * hand, rail + up, self.half - 0.03)
            };
            let foot = (
                (x - 0.24, x + 0.24),
                (rail, rail + 0.05),
                (self.half - 0.15, self.half + 0.09),
            );
            block(&self.frame, carved, foot, STONE);
            for (across, up, radii) in [
                (0.1, 0.22, Vec3::new(0.09, 0.19, 0.09)),
                (0.09, 0.45, Vec3::splat(0.085)),
                (0.0, 0.33, Vec3::new(0.12, 0.045, 0.06)),
            ] {
                carved.blob(at(across, up), radii, 1.0, STONE, 0.7);
            }
            let vase = at(-0.12, 0.05);
            let ring = super::around(super::Vec2::X, 8, 0.0);
            let profile = [
                (0.07, 0.0),
                (0.03, 0.1),
                (0.08, 0.28),
                (0.06, 0.4),
                (0.11, 0.45),
                (0.0, 0.43),
            ]
            .map(|(out, up)| (out, vase.y + up));
            let centre = super::Vec2::new(vase.x, -vase.z);
            super::sweep(
                carved,
                centre,
                &ring,
                &profile,
                super::Shading::Round,
                STONE,
            );
        }
    }
}
