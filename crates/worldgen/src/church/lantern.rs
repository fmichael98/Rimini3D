//! The lantern on the roof: a platform clad in dark copper with its railing,
//! eight sides of glass between posts of copper, a roof like a tent, the
//! ball and the cross.

use super::{
    BRONZE, CREAM, DARK_COPPER, IRON, MeshBuffer, Parts, Site, TAU, Tint, Vec2, Vec3, bar, shade,
    sin_cos,
};

/// The panes: grey, one sees the sky through the far side.
const PANE: Tint = [0.075, 0.085, 0.09, 1.0];
/// How much of an edge the copper post at every corner takes.
const POST: f32 = 0.24;
/// The railing: how high, how many rails.
const RAILING: (f32, u8) = (1.1, 4);

/// A ring of eight corners around the axis of the lantern: how far out its
/// sides are, how high it is.
type Ring = (f32, f32);

impl Site<'_> {
    /// The corners of a ring, square to the front.
    fn ring(&self, (reach, high): Ring) -> [Vec3; 8] {
        let at = self.measures.lantern.at;
        let far = reach / sin_cos(TAU / 16.0).1;
        [0_u8, 1, 2, 3, 4, 5, 6, 7].map(|corner| {
            let (sin, cos) = sin_cos(TAU * (f32::from(corner) + 0.5) / 8.0);
            self.frame.at(at.0 + far * cos, high, at.1 + far * sin)
        })
    }

    /// The faces between rings one over the other.
    fn stack(&self, mesh: &mut MeshBuffer, rings: &[Ring], tint: Tint) {
        let axis = self.measures.lantern.at;
        for pair in rings.windows(2) {
            let (low, high) = (self.ring(pair[0]), self.ring(pair[1]));
            for side in 0..8 {
                let next = (side + 1) % 8;
                let face = [low[side], low[next], high[next], high[side]];
                let centre = self.frame.at(axis.0, 0.0, axis.1);
                let out = (low[side] + low[next]) * 0.5 - centre;
                let out = Vec3::new(out.x, 0.0, out.z).normalize_or(Vec3::X);
                // Out of the slope between the two rings.
                let (rise, run) = (pair[1].1 - pair[0].1, pair[0].0 - pair[1].0);
                let toward = out * rise + Vec3::Y * run;
                crate::turned::face(mesh, &face, toward, tint);
            }
        }
    }

    pub(super) fn lantern(&self, parts: &mut Parts) {
        let heights = &self.measures.heights;
        let lantern = &self.measures.lantern;
        let (glass, platform) = (lantern.glass, lantern.platform);
        let dark = DARK_COPPER;
        self.stack(
            &mut parts.copper,
            &[
                (platform + 0.14, heights.roof - 0.3),
                (platform, heights.floor - 0.12),
                (platform + 0.06, heights.floor - 0.1),
                (platform + 0.06, heights.floor),
                (glass - 0.1, heights.floor + 0.02),
            ],
            dark,
        );
        self.panes(parts, dark);
        // The band over the panes, and the roof hollow like a tent.
        let rise = heights.tip - heights.crown;
        self.stack(
            &mut parts.copper,
            &[
                (glass - 0.05, heights.glass),
                (glass + 0.1, heights.glass),
                (glass + 0.16, heights.crown - 0.08),
                (glass + 0.22, heights.crown - 0.06),
                (glass + 0.22, heights.crown),
            ],
            dark,
        );
        self.stack(
            &mut parts.copper,
            &[
                (glass + 0.2, heights.crown),
                (glass * 0.72, heights.crown + rise * 0.3),
                (glass * 0.36, heights.crown + rise * 0.6),
                (glass * 0.14, heights.crown + rise * 0.84),
                (0.02, heights.tip),
            ],
            self.copper,
        );
        self.railing(&mut parts.paint);
        self.cross(parts);
    }

    /// The eight sides of glass: posts at the corners, two upright bars and a
    /// level one on every side.
    fn panes(&self, parts: &mut Parts, dark: Tint) {
        let heights = &self.measures.heights;
        let glass = self.measures.lantern.glass;
        let (low, high) = (heights.floor, heights.glass + 0.05);
        self.stack(&mut parts.glass, &[(glass, low), (glass, high)], PANE);
        let (foot, head) = (
            self.ring((glass + 0.03, low)),
            self.ring((glass + 0.03, high)),
        );
        let axis = self.measures.lantern.at;
        let centre = self.frame.at(axis.0, 0.0, axis.1);
        for side in 0..8 {
            let next = (side + 1) % 8;
            let long = foot[side].distance(foot[next]);
            let out = (foot[side] + foot[next]) * 0.5 - centre;
            let out = Vec3::new(out.x, 0.0, out.z).normalize_or(Vec3::X);
            for (near, far) in [(0.0, POST), (long - POST, long)] {
                let at = |ring: &[Vec3; 8], along: f32| ring[side].lerp(ring[next], along / long);
                let post = [
                    at(&foot, near),
                    at(&foot, far),
                    at(&head, far),
                    at(&head, near),
                ];
                crate::turned::face(&mut parts.copper, &post, out, shade(dark, 1.15));
            }
            for part in [0.4, 0.6] {
                let line = (
                    foot[side].lerp(foot[next], part),
                    head[side].lerp(head[next], part),
                );
                bar(&mut parts.paint, line.0, line.1, (0.03, 0.03), 4, CREAM);
            }
            let up = Vec3::Y * (high - low) * 0.34;
            let line = (foot[side] + up, foot[next] + up);
            bar(&mut parts.paint, line.0, line.1, (0.02, 0.02), 4, CREAM);
        }
    }

    /// The white railing around the platform.
    fn railing(&self, mesh: &mut MeshBuffer) {
        let (high, rails) = RAILING;
        let floor = self.measures.heights.floor;
        let reach = self.measures.lantern.platform;
        let white: Tint = [0.78, 0.8, 0.8, 1.0];
        for rail in 0..rails {
            let up = floor + 0.1 + (high - 0.1) * f32::from(rail) / f32::from(rails - 1);
            let ring = self.ring((reach, up));
            for side in 0..8 {
                bar(
                    mesh,
                    ring[side],
                    ring[(side + 1) % 8],
                    (0.018, 0.018),
                    4,
                    white,
                );
            }
        }
        let (foot, head) = (self.ring((reach, floor)), self.ring((reach, floor + high)));
        for corner in 0..8 {
            bar(mesh, foot[corner], head[corner], (0.022, 0.022), 4, white);
        }
    }

    /// The ball, the vane and the cross on the tip.
    fn cross(&self, parts: &mut Parts) {
        let heights = &self.measures.heights;
        let axis = self.measures.lantern.at;
        let at = |up: f32| self.frame.at(axis.0, up, axis.1);
        let (tip, top) = (heights.tip, heights.cross);
        let rust: Tint = [0.05, 0.022, 0.013, 1.0];
        bar(
            &mut parts.iron,
            at(tip - 0.1),
            at(top),
            (0.04, 0.025),
            6,
            rust,
        );
        let ball = at(tip + (top - tip) * 0.2);
        parts
            .bronze
            .blob(ball, Vec3::splat(0.16), 1.0, shade(BRONZE, 0.7), 0.7);
        let arm = self.frame.x * 0.4;
        let cross = at(top - (top - tip) * 0.16);
        bar(
            &mut parts.iron,
            cross - arm,
            cross + arm,
            (0.03, 0.03),
            5,
            rust,
        );
        // The vane, a small flag seen from both sides.
        let way = self.frame.x * Vec2::splat(0.7).x + self.frame.z * 0.7;
        let (low, high) = (at(tip + (top - tip) * 0.36), at(tip + (top - tip) * 0.43));
        let across = way.cross(Vec3::Y);
        for side in [1.0, -1.0] {
            let flag = [low, low + way * 0.4, high + way * 0.36, high];
            crate::turned::face(&mut parts.iron, &flag, across * side, IRON);
        }
    }
}
