//! The brick church inside the marble, where one sees it: its roof, its
//! plain walls beyond the marble, the two low wings and the apse at its
//! end, rebuilt in brick with wide pilasters and blind windows.

use glam::Vec3;

use super::kit::{arch, boxed, bricks, edges, flat, marble, oblong, oval, plate, ring, upright};
use super::{LEAD, NIGHT, Parts, Site, Span, TILES};
use crate::arcade::moulding::{Bed, ears, sweep};
use crate::mesh::{MeshBuffer, Surface, Tint, shade};
use crate::monuments::{Frame, facing};

/// How far the walls go down where the street falls.
const ROOT: f32 = -1.4;
/// The bricks of the end, laid anew after the war: paler and yellower.
const NEW: [f32; 3] = [1.4, 1.72, 2.0];
/// The cornice of bricks under the low roofs: how far out, how high.
const CORNICE: [Span; 8] = [
    (0.0, -0.62),
    (0.03, -0.62),
    (0.03, -0.5),
    (0.1, -0.42),
    (0.1, -0.26),
    (0.2, -0.16),
    (0.3, -0.06),
    (0.3, 0.0),
];
/// How far the low roofs reach.
const EAVES: f32 = 0.42;

/// An opening of the end walls.
enum Window {
    /// A round one: its middle and its radius.
    Round(Span, f32),
    /// One with a round head, narrow and tall.
    Tall(f32, f32, Span),
    /// One with a flat head and a grating.
    Square(Span, Span),
}

impl Site<'_> {
    /// All of it.
    pub(super) fn old_church(&self, parts: &mut Parts) {
        self.high_roof(parts);
        self.high_walls(parts);
        self.wings(parts);
        self.apse(parts);
    }

    pub(super) fn new_brick(&self) -> Tint {
        [
            self.brick[0] * NEW[0],
            self.brick[1] * NEW[1],
            self.brick[2] * NEW[2],
            1.0,
        ]
    }

    /// How high the high roof is at a distance from its ridge: a little
    /// steeper over the nave than over what is beside it.
    fn roof_at(&self, x: f32) -> f32 {
        let (eaves, ridge) = self.measures.heights.roof;
        let half = self.measures.shell.half + super::entablature::REACH;
        let (knee, down) = (half * 0.5, (ridge - eaves) * 0.6);
        let x = x.abs();
        if x < knee {
            ridge - down * x / knee
        } else {
            ridge - down - (ridge - eaves - down) * (x - knee) / (half - knee)
        }
    }

    /// The two slopes of tiles from behind the front to the end of the nave.
    fn high_roof(&self, parts: &mut Parts) {
        let tile = Surface::RoofTiles.tile_metres();
        let shell = &self.measures.shell;
        let old = &self.measures.old;
        let edge = shell.half + super::entablature::REACH + 0.06;
        let knee = f32::midpoint(shell.half, super::entablature::REACH);
        let (front, gable) = (-0.6, -self.measures.unfinished.gable.0 - 0.3);
        for hand in [-1.0_f32, 1.0] {
            let at = |x: f32, z: f32| self.frame.at(x * hand, self.roof_at(x), z);
            // Over the marble the roof is wide, beyond it as wide as the
            // brick church.
            let narrow = old.half + EAVES;
            for (from, to, near, far) in [
                (0.0, knee, gable, -old.high),
                (knee, narrow, front, -old.high),
                (narrow, edge, front, -shell.deep - 0.1),
            ] {
                let corners = [at(from, near), at(to, near), at(to, far), at(from, far)];
                // Three shades: a roof is never all of one age.
                let tone = shade(TILES, if from == 0.0 { 1.0 } else { 0.94 });
                flat(
                    &mut parts.tiles,
                    &corners,
                    (Vec3::Y, self.frame.z),
                    tile,
                    tone,
                );
            }
            // Its two edges, and the timber one sees under them.
            for (x, near, far) in [
                (edge, front, -shell.deep - 0.1),
                (narrow, -shell.deep - 0.1, -old.high),
            ] {
                let y = self.roof_at(x);
                let low = [
                    self.frame.at(x * hand, y - 0.12, near),
                    self.frame.at(x * hand, y - 0.12, far),
                    self.frame.at(x * hand, y, far),
                    self.frame.at(x * hand, y, near),
                ];
                flat(
                    &mut parts.tiles,
                    &low,
                    (self.frame.x * hand, self.frame.z),
                    tile,
                    shade(TILES, 0.6),
                );
            }
            // The lines of tiles over the walls of the nave.
            let ridge = [
                at(knee - 0.1, gable),
                at(knee + 0.1, gable),
                at(knee + 0.1, -old.high),
                at(knee - 0.1, -old.high),
            ]
            .map(|p| p + Vec3::Y * 0.05);
            flat(
                &mut parts.tiles,
                &ridge,
                (Vec3::Y, self.frame.z),
                tile,
                shade(TILES, 0.5),
            );
        }
        let top = self.measures.heights.roof.1;
        for (hand, tone) in [(-1.0_f32, 0.72), (1.0, 0.64)] {
            let cap = [(0.0, 0.09), (0.16 * hand, 0.0)];
            let corners = [
                self.frame.at(cap[0].0, top + cap[0].1, gable),
                self.frame.at(cap[1].0, top + cap[1].1 - 0.04, gable),
                self.frame.at(cap[1].0, top + cap[1].1 - 0.04, -old.high),
                self.frame.at(cap[0].0, top + cap[0].1, -old.high),
            ];
            flat(
                &mut parts.tiles,
                &corners,
                (Vec3::Y, self.frame.z),
                tile,
                shade(TILES, tone),
            );
        }
    }

    /// The walls of the brick church from the end of the marble to that of
    /// the high roof, and the gable over the low roofs.
    fn high_walls(&self, parts: &mut Parts) {
        let (shell, old) = (&self.measures.shell, &self.measures.old);
        for hand in [-1.0_f32, 1.0] {
            let wall = self.flank(hand, old.half);
            let x = along(hand, shell.deep, old.high);
            let top = self.roof_at(old.half + EAVES) - 0.06;
            if hand > 0.0 {
                self.right_side(parts, top);
            } else {
                let tone = shade(self.brick, 0.98);
                let face = oblong(x, (ROOT, top));
                upright(&mut parts.brick, &wall, &face, 0.0, bricks(), tone);
            }
            for (from, to) in [(top - 0.3, top - 0.18), (top - 0.18, top - 0.02)] {
                let out = if from < top - 0.2 { 0.1 } else { 0.2 };
                boxed(
                    &mut parts.brick,
                    &wall,
                    (x, (from, to), (0.0, out)),
                    bricks(),
                    shade(self.brick, 0.84),
                );
            }
            if hand < 0.0 {
                for window in [
                    Window::Tall(shell.deep + 6.4, 0.5, (6.6, 10.6)),
                    Window::Square((shell.deep + 10.2, shell.deep + 11.2), (2.0, 3.6)),
                ] {
                    self.window(parts, &wall, hand, &window);
                }
            }
        }
        // The end of the nave over the low roofs.
        let outline = [
            (-old.half, self.measures.heights.low[0]),
            (old.half, self.measures.heights.low[0]),
            (old.half, self.roof_at(old.half)),
            (0.0, self.measures.heights.roof.1),
            (-old.half, self.roof_at(old.half)),
        ];
        let corners = outline.map(|(x, y)| self.frame.at(x, y, -old.high));
        flat(
            &mut parts.brick,
            &corners,
            (-self.frame.z, self.frame.x),
            bricks(),
            self.new_brick(),
        );
    }

    /// The two low wings beside the apse: a side each, an end each, their
    /// roofs, and the roof between them.
    fn wings(&self, parts: &mut Parts) {
        let old = &self.measures.old;
        let [low, apse, ridge] = self.measures.heights.low;
        let brick = self.new_brick();
        for hand in [-1.0_f32, 1.0] {
            let side = self.flank(hand, old.half);
            let x = along(hand, old.high, old.deep);
            upright(
                &mut parts.brick,
                &side,
                &oblong(x, (ROOT, low)),
                0.0,
                bricks(),
                brick,
            );
            let middle = f32::midpoint(old.high, old.deep);
            blind_arch(parts, &side, middle * hand, 2.0, brick);
            for window in [
                Window::Round((middle, 8.0), 0.42),
                Window::Square((middle - 0.5, middle + 0.5), (1.9, 3.9)),
            ] {
                self.window(parts, &side, hand, &window);
            }
            // The end, that looks away from the front.
            let end = Frame {
                origin: self.frame.at(0.0, 0.0, -old.deep),
                x: -self.frame.x,
                z: -self.frame.z,
            };
            let x = along(-hand, old.apse, old.half);
            upright(
                &mut parts.brick,
                &end,
                &oblong(x, (ROOT, low)),
                0.0,
                bricks(),
                brick,
            );
            let middle = f32::midpoint(old.apse, old.half);
            blind_arch(parts, &end, -middle * hand, 1.75, brick);
            let windows = if hand > 0.0 {
                [
                    Window::Round((middle, 8.0), 0.45),
                    Window::Square((middle - 0.55, middle + 0.55), (2.2, 4.4)),
                ]
            } else {
                [
                    Window::Tall(middle, 0.42, (6.4, 8.3)),
                    Window::Square((middle - 0.55, middle + 0.55), (2.2, 4.4)),
                ]
            };
            for window in windows {
                self.window(parts, &end, -hand, &window);
            }
        }
        let mut path = vec![
            (old.half, -old.high),
            (old.half, -old.deep),
            (old.apse, -old.deep),
        ];
        path.reverse();
        let mirrored: Vec<Span> = path.iter().rev().map(|&(x, z)| (-x, z)).collect();
        for path in [path, mirrored] {
            self.brick_cornice(&mut parts.brick, &path, low, brick);
        }
        self.low_roofs(parts, (low, apse, ridge));
    }

    fn brick_cornice(&self, mesh: &mut MeshBuffer, path: &[Span], top: f32, brick: Tint) {
        sweep(
            mesh,
            &Bed::level(&self.frame, top),
            path,
            &CORNICE,
            false,
            shade(brick, 0.82),
        );
    }

    /// The roofs over the wings and over what is between them.
    fn low_roofs(&self, parts: &mut Parts, (low, apse, ridge): (f32, f32, f32)) {
        let old = &self.measures.old;
        let tile = Surface::RoofTiles.tile_metres();
        let (near, far) = (-old.high, -old.deep);
        let edge = old.half + EAVES;
        let inner = old.apse;
        let high = low + 1.5;
        for hand in [-1.0_f32, 1.0] {
            let at = |x: f32, y: f32, z: f32| self.frame.at(x * hand, y, z);
            let faces = [
                // A wing: down to its side, and down to its end.
                vec![
                    at(inner, high, near),
                    at(edge, low, near),
                    at(edge, low, far - EAVES),
                    at(inner, high, far + 2.6),
                ],
                vec![
                    at(inner, high, far + 2.6),
                    at(edge, low, far - EAVES),
                    at(inner, low, far - EAVES),
                ],
                // Half the roof between the wings.
                vec![
                    at(0.0, ridge, near),
                    at(inner + 0.3, apse, near),
                    at(inner + 0.3, apse, far),
                    at(0.0, ridge, far),
                ],
            ];
            for (piece, face) in faces.iter().enumerate() {
                let tone = shade(TILES, [1.0, 0.92, 1.06][piece]);
                flat(&mut parts.tiles, face, (Vec3::Y, self.frame.z), tile, tone);
            }
            let wall = [
                at(inner, low, near),
                at(inner, low, far),
                at(inner, apse, far),
                at(inner, apse, near),
            ];
            flat(
                &mut parts.brick,
                &wall,
                (self.frame.x * hand, self.frame.z),
                bricks(),
                self.new_brick(),
            );
            let gutter = [
                at(edge, low - 0.1, near),
                at(edge, low - 0.1, far - EAVES),
                at(edge, low + 0.03, far - EAVES),
                at(edge, low + 0.03, near),
            ];
            flat(
                &mut parts.lead,
                &gutter,
                (self.frame.x * hand, self.frame.z),
                marble(),
                LEAD,
            );
            let end = [
                at(inner, low - 0.1, far - EAVES),
                at(edge, low - 0.1, far - EAVES),
                at(edge, low + 0.03, far - EAVES),
                at(inner, low + 0.03, far - EAVES),
            ];
            flat(
                &mut parts.lead,
                &end,
                (-self.frame.z, self.frame.x),
                marble(),
                LEAD,
            );
        }
    }

    /// The apse: wide pilasters around it with sunk fields between, a blind
    /// window at the top of each and a real one lower down, its cornice and
    /// its half cone of tiles.
    fn apse(&self, parts: &mut Parts) {
        let old = &self.measures.old;
        let [_, top, _] = self.measures.heights.low;
        let brick = self.new_brick();
        let ring: Vec<Span> = self.church.apse(old.apse).collect();
        let proud: Vec<Span> = self.church.apse(old.apse + 0.16).collect();
        for at in 1..ring.len() {
            // Two pieces of wall, then a pilaster.
            let pilaster = at % 3 == 1;
            let (a, b) = if pilaster {
                (proud[at - 1], proud[at])
            } else {
                (ring[at - 1], ring[at])
            };
            let face = self.between(a, b);
            let long = Vec3::distance(face.at(0.0, 0.0, 0.0), self.frame.at(a.0, 0.0, a.1));
            let across = (-long, long);
            upright(
                &mut parts.brick,
                &face,
                &oblong(across, (ROOT, top - 0.6)),
                0.0,
                bricks(),
                brick,
            );
            if !pilaster {
                // The field is closed above by a flat band.
                boxed(
                    &mut parts.brick,
                    &face,
                    (across, (top - 1.6, top - 0.6), (0.0, 0.16)),
                    bricks(),
                    brick,
                );
                if at % 3 == 2 {
                    let blind = ((long - 0.62, long + 0.62), (top - 3.3, top - 2.3));
                    let hole = oblong((blind.0.0.max(-long), long), blind.1);
                    edges(
                        &mut parts.brick,
                        &face,
                        &hole,
                        (0.0, 0.012),
                        1.0,
                        (bricks(), shade(brick, 0.6)),
                    );
                    upright(
                        &mut parts.brick,
                        &face,
                        &hole,
                        0.012,
                        bricks(),
                        shade(brick, 0.72),
                    );
                }
                if at == 5 || at == 11 {
                    self.window(
                        parts,
                        &face,
                        1.0,
                        &Window::Square((-0.42, 0.42), (4.6, 7.4)),
                    );
                }
            }
            for (from, to) in [(ring[at - 1], proud[at - 1]), (ring[at], proud[at])] {
                let edge = [
                    self.frame.at(from.0, ROOT, from.1),
                    self.frame.at(to.0, ROOT, to.1),
                    self.frame.at(to.0, top - 0.6, to.1),
                    self.frame.at(from.0, top - 0.6, from.1),
                ];
                // Seen from the sunk side of the pilaster only.
                if pilaster {
                    let other = self.frame.at(
                        ring[at - 1].0 + ring[at].0,
                        0.0,
                        ring[at - 1].1 + ring[at].1,
                    ) * 0.5;
                    let away = edge[0] - Vec3::new(other.x, edge[0].y, other.z);
                    flat(
                        &mut parts.brick,
                        &edge,
                        (away, self.frame.z),
                        bricks(),
                        shade(brick, 0.7),
                    );
                }
            }
        }
        self.apse_roof(parts, &ring);
    }

    /// The cornice of the apse and its half cone of tiles.
    fn apse_roof(&self, parts: &mut Parts, ring: &[Span]) {
        let old = &self.measures.old;
        let [_, top, ridge] = self.measures.heights.low;
        let brick = self.new_brick();
        let mut path = vec![(old.apse, -old.deep + 0.3)];
        path.extend(ring.iter().copied());
        path.push((-old.apse, -old.deep + 0.3));
        path.reverse();
        self.brick_cornice(&mut parts.brick, &path, top, brick);
        let band = [(0.0, -0.82), (0.17, -0.82), (0.17, -0.62), (0.0, -0.6)];
        sweep(
            &mut parts.marble,
            &Bed::level(&self.frame, top),
            &path,
            &band,
            false,
            shade(self.stone, 0.95),
        );
        let tile = Surface::RoofTiles.tile_metres();
        let eaves: Vec<Span> = self.church.apse(old.apse + EAVES).collect();
        let tip = self.frame.at(0.0, ridge, -old.deep);
        for at in 1..eaves.len() {
            let low = [eaves[at - 1], eaves[at]].map(|(x, z)| self.frame.at(x, top, z));
            let middle = (low[0] + low[1]) * 0.5 - tip;
            let along_ = Vec3::new(-middle.z, 0.0, middle.x).normalize_or(self.frame.x);
            let tone = shade(TILES, 1.04 + 0.05 * f32::from((at % 3) as u8));
            flat(
                &mut parts.tiles,
                &[low[0], low[1], tip],
                (Vec3::Y, along_),
                tile,
                tone,
            );
            let rim = [
                low[0] - Vec3::Y * 0.12,
                low[1] - Vec3::Y * 0.12,
                low[1],
                low[0],
            ];
            flat(&mut parts.lead, &rim, (middle, along_), marble(), LEAD);
        }
    }

    /// The frame of a piece of wall between two points of the plan, seen
    /// from outside the church, with its origin half way.
    fn between(&self, a: Span, b: Span) -> Frame {
        let (from, to) = (self.frame.at(a.0, 0.0, a.1), self.frame.at(b.0, 0.0, b.1));
        // Around the apse the church is on the right of who goes from its
        // right end to its left one.
        let x = (to - from).normalize_or(self.frame.x) * -1.0;
        let z = x.cross(Vec3::Y);
        let middle = (from + to) * 0.5;
        let away = middle - self.frame.at(0.0, 0.0, -self.measures.old.deep + 0.5);
        if z.dot(away) > 0.0 {
            Frame {
                origin: middle,
                x,
                z,
            }
        } else {
            Frame {
                origin: middle,
                x: -x,
                z: -z,
            }
        }
    }

    /// A window, its place told as a distance from the front along the wall.
    fn window(&self, parts: &mut Parts, wall: &Frame, hand: f32, window: &Window) {
        let brick = shade(self.brick, 0.62);
        let deep = 0.012;
        match *window {
            Window::Round((x, y), reach) => {
                let (rim, hole) = (
                    oval((x * hand, y), (reach + 0.14, reach + 0.14), 18),
                    oval((x * hand, y), (reach, reach), 18),
                );
                ring(
                    &mut parts.brick,
                    wall,
                    (&rim, &hole),
                    (0.05, deep),
                    shade(self.brick, 0.95),
                );
                upright(&mut parts.glass, wall, &hole, deep, marble(), NIGHT);
            }
            Window::Tall(x, half, (sill, head)) => {
                let outline = super::portal::round_headed(x * hand, half, (sill, head - half), 10);
                let rim = super::portal::round_headed(
                    x * hand,
                    half + 0.14,
                    (sill - 0.05, head - half),
                    10,
                );
                ring(
                    &mut parts.brick,
                    wall,
                    (&rim, &outline),
                    (0.05, deep),
                    brick,
                );
                for [a, b, c] in ears(&outline) {
                    let corners = [a, b, c].map(|i| wall.at(outline[i].0, outline[i].1, deep));
                    facing(&mut parts.glass, corners, wall.z, wall.x, marble(), NIGHT);
                }
            }
            Window::Square((from, to), up) => {
                let x = along(hand, from, to);
                let hole = oblong(x, up);
                let rim = oblong((x.0 - 0.12, x.1 + 0.12), (up.0 - 0.1, up.1 + 0.2));
                ring(&mut parts.brick, wall, (&rim, &hole), (0.05, deep), brick);
                upright(&mut parts.glass, wall, &hole, deep, marble(), NIGHT);
                grate(parts, wall, x, up);
            }
        }
    }
}

/// Two distances along a wall, in the order its frame wants them.
fn along(hand: f32, from: f32, to: f32) -> Span {
    ((from * hand).min(to * hand), (from * hand).max(to * hand))
}

/// A wide round arch in low relief, with a plain field in it.
fn blind_arch(parts: &mut Parts, wall: &Frame, x: f32, half: f32, brick: Tint) {
    let (springing, foot) = (8.0, 0.4);
    let line = arch(x, half, springing, foot, 14);
    let inner = arch(x, half - 0.42, springing, foot, 14);
    for at in 1..line.len() {
        let piece = [inner[at - 1], inner[at], line[at], line[at - 1]];
        let mut piece = piece.to_vec();
        if super::portal::area(&piece) < 0.0 {
            piece.reverse();
        }
        plate(
            &mut parts.brick,
            wall,
            &piece,
            (0.0, 0.07),
            bricks(),
            shade(brick, if at % 2 == 0 { 1.04 } else { 0.96 }),
        );
    }
}

/// Bars before a window.
fn grate(parts: &mut Parts, wall: &Frame, x: Span, y: Span) {
    let count = ((x.1 - x.0) / 0.17).round().max(2.0);
    let mut at = 1.0;
    while at < count {
        let along = x.0 + (x.1 - x.0) * at / count;
        crate::turned::bar(
            &mut parts.iron,
            wall.at(along, y.0, 0.03),
            wall.at(along, y.1, 0.03),
            (0.01, 0.01),
            4,
            super::IRON,
        );
        at += 1.0;
    }
    for part in [0.2, 0.4, 0.6, 0.8] {
        let high = y.0 + (y.1 - y.0) * part;
        crate::turned::bar(
            &mut parts.iron,
            wall.at(x.0, high, 0.03),
            wall.at(x.1, high, 0.03),
            (0.01, 0.01),
            4,
            super::IRON,
        );
    }
}
