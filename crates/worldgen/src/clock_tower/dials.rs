//! The two dials: the clock with its strokes and its sun, and under it the
//! calendar with its ring of terracotta and the moon.

use super::{
    DARK, Frame, MeshBuffer, PANEL, Parts, RED, STONE, TAU, Tint, VERDIGRIS, Vec3, Work, bar,
    facing, shade, sin_cos,
};

/// How far out of the face the rim of a dial stands, and what is in it.
const RIM: (f32, f32) = (0.16, 0.05);
/// Straight pieces a ring is made of.
const STEPS: u8 = 40;
/// Where a dial stands on the panel it hangs on.
const SUNK: f32 = PANEL.2 * 2.0;

impl Work<'_> {
    /// The dials: stone with a raised rim. No figures: strokes, thicker where
    /// a number has more of them.
    pub(super) fn dials(&self, parts: &mut Parts) {
        let calendar = self.survey.dials.len() > 1;
        for (index, &(height, radius)) in self.survey.dials.iter().enumerate() {
            let at = self.frame.at(0.0, height, self.half - SUNK);
            let mesh = &mut parts.carved;
            // The rim is a round moulding.
            for (outer, inner, proud) in [
                (1.0, 0.975, RIM.0 * 0.8),
                (0.975, 0.9, RIM.0),
                (0.9, 0.87, RIM.0 * 0.7),
            ] {
                self.ring(mesh, at, (radius * outer, radius * inner), proud, STONE);
            }
            self.ring(mesh, at, (radius * 0.87, 0.0), RIM.1, shade(STONE, 0.98));
            if calendar && index == 0 {
                self.calendar(parts, at, radius);
            } else {
                self.clock(parts, at, radius);
            }
        }
    }

    /// The hours: strokes that point to the middle, and a dark sun with a
    /// green boss that carries the hands.
    fn clock(&self, parts: &mut Parts, at: Vec3, radius: f32) {
        for hour in 0..12_u8 {
            let turn = TAU * f32::from(hour) / 12.0;
            // As many strokes as leave the rhythm of the old numbers.
            let strokes: &[f32] = match hour % 3 {
                0 => &[-0.09, 0.0, 0.09],
                1 => &[-0.045, 0.045],
                _ => &[0.0],
            };
            for shift in strokes {
                let along = (radius * 0.6, radius * 0.84);
                self.stroke(&mut parts.iron, at, (turn, *shift), along, 0.018);
            }
            // The small flowers between the hours, too far up to be read.
            let between = turn + TAU / 24.0;
            let along = (radius * 0.63, radius * 0.75);
            let pale = shade(STONE, 0.6);
            self.stroke_in(&mut parts.carved, at, (between, 0.0), along, 0.03, pale);
        }
        for ray in 0..12_u8 {
            let turn = TAU * (f32::from(ray) + 0.5) / 12.0;
            self.stroke(
                &mut parts.iron,
                at,
                (turn, 0.0),
                (0.12, radius * 0.31),
                0.035,
            );
        }
        self.stroke(
            &mut parts.iron,
            at,
            (2.45, 0.0),
            (0.1, radius * 0.48),
            0.045,
        );
        self.stroke(&mut parts.iron, at, (0.12, 0.0), (0.1, radius * 0.72), 0.02);
        let boss = at + self.frame.z * 0.14;
        parts
            .bronze
            .blob(boss, Vec3::splat(radius * 0.1), 1.0, VERDIGRIS, 0.8);
    }

    /// The calendar: rings of pale stone around one of terracotta, four dark
    /// balls, the half moon and one hand.
    fn calendar(&self, parts: &mut Parts, at: Vec3, radius: f32) {
        let mesh = &mut parts.carved;
        let red = (radius * 0.69, radius * 0.485);
        self.ring(mesh, at, red, RIM.1 + 0.02, RED);
        // The figures of the ring are bumps in the terracotta here.
        for bump in 0..24_u8 {
            let turn = TAU * (f32::from(bump) + 0.3) / 24.0;
            let (sin, cos) = sin_cos(turn);
            let way = self.frame.x * cos + Vec3::Y * sin;
            let reach = radius * (0.58 + 0.03 * f32::from(bump % 3) - 0.03);
            let lump = at + way * reach + self.frame.z * (RIM.1 + 0.02);
            let tone = shade(RED, 0.82 + 0.12 * f32::from(bump % 4));
            mesh.quad_mapped(
                [
                    lump - way * 0.06,
                    lump + self.frame.x * 0.05 + self.frame.z * 0.02,
                    lump + way * 0.06,
                    lump - self.frame.x * 0.05 + self.frame.z * 0.02,
                ],
                self.frame.x,
                -Vec3::Y,
                1.0,
                tone,
            );
        }
        for quarter in 0..4_u8 {
            let (sin, cos) = sin_cos(TAU * f32::from(quarter) / 4.0);
            let way = self.frame.x * cos + Vec3::Y * sin;
            let ball = at + way * radius * 0.385 + self.frame.z * (RIM.1 + 0.02);
            parts.iron.blob(ball, Vec3::splat(0.055), 1.0, DARK, 0.8);
        }
        // The night above, the two halves of the day below: a half disc with
        // two bites taken out of its foot.
        let night = |step: u8| {
            let (sin, cos) = sin_cos(TAU * 0.5 * f32::from(step) / 12.0);
            let bite = (sin_cos(TAU * f32::from(step) / 12.0).0).abs();
            let out = self.frame.z * (RIM.1 + 0.015);
            let edge = at + out + (self.frame.x * cos + Vec3::Y * sin) * radius * 0.26;
            let foot = at + out + self.frame.x * cos * radius * 0.26;
            (edge, foot + Vec3::Y * bite * radius * 0.1)
        };
        for step in 0..12_u8 {
            let ((a, b), (c, d)) = (night(step), night(step + 1));
            Frame::panel(
                &mut parts.iron,
                [a, c, d, b],
                self.frame.z,
                self.frame.x,
                DARK,
            );
        }
        self.stroke_in(
            &mut parts.bronze,
            at + self.frame.z * 0.05,
            (4.35, 0.0),
            (0.0, radius * 0.75),
            0.022,
            VERDIGRIS,
        );
    }

    /// A dark stroke on a dial: where it points, how far to the side of the
    /// middle, from where to where, how wide.
    fn stroke(
        &self,
        mesh: &mut MeshBuffer,
        at: Vec3,
        turn: (f32, f32),
        along: (f32, f32),
        half: f32,
    ) {
        self.stroke_in(mesh, at, turn, along, half, DARK);
    }

    fn stroke_in(
        &self,
        mesh: &mut MeshBuffer,
        at: Vec3,
        (turn, shift): (f32, f32),
        (from, to): (f32, f32),
        half: f32,
        tint: Tint,
    ) {
        let (sin, cos) = sin_cos(turn);
        let way = self.frame.x * cos + Vec3::Y * sin;
        let across = Vec3::Y * cos - self.frame.x * sin;
        let foot = at + across * shift + self.frame.z * (RIM.1 + 0.015);
        let corners = [
            foot + way * from - across * half,
            foot + way * from + across * half,
            foot + way * to + across * half * 0.7,
            foot + way * to - across * half * 0.7,
        ];
        Frame::panel(mesh, corners, self.frame.z, self.frame.x, tint);
    }

    /// A ring (a disc, if it has no inside) `proud` metres out of the panel,
    /// with its edge.
    fn ring(
        &self,
        mesh: &mut MeshBuffer,
        at: Vec3,
        (outer, inner): (f32, f32),
        proud: f32,
        tint: Tint,
    ) {
        let (x, z) = (self.frame.x, self.frame.z);
        let way = |step: u8| {
            let (sin, cos) = sin_cos(TAU * f32::from(step) / f32::from(STEPS));
            x * cos + Vec3::Y * sin
        };
        for step in 0..STEPS {
            let (a, b) = (way(step), way(step + 1));
            let lift = at + z * proud;
            let near = [lift + a * inner, lift + a * outer, lift + b * outer];
            facing(mesh, near, z, x, 1.0, tint);
            if inner > 0.0 {
                let far = [lift + a * inner, lift + b * outer, lift + b * inner];
                facing(mesh, far, z, x, 1.0, tint);
            }
            let rim = [
                at + a * outer,
                at + b * outer,
                lift + b * outer,
                lift + a * outer,
            ];
            Frame::panel(mesh, rim, a + b, z, shade(tint, 0.9));
            if inner > 0.0 {
                let within = [
                    at + a * inner,
                    at + b * inner,
                    lift + b * inner,
                    lift + a * inner,
                ];
                Frame::panel(mesh, within, -(a + b), z, shade(tint, 0.85));
            }
        }
    }

    /// The irons beside the dials: a bar from the wall down to each side.
    pub(super) fn brackets(&self, mesh: &mut MeshBuffer) {
        for &(height, radius) in &self.survey.dials {
            for hand in [-1.0, 1.0] {
                let top = self
                    .frame
                    .at(hand * radius * 0.9, height + radius * 0.95, self.half);
                let foot = self
                    .frame
                    .at(hand * radius, height + radius * 0.62, self.half);
                bar(
                    mesh,
                    top,
                    foot + self.frame.z * 0.05,
                    (0.018, 0.018),
                    4,
                    DARK,
                );
            }
        }
    }
}
