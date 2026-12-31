//! The five round steps of pale stone before the side door, each of a few
//! long pieces no two alike, worn and dirty; and the low plinth of the wall
//! beside them.

use glam::Vec3;
use rimini_domain::basilica::{SIDE_DOOR, SIDE_STEPS};

use super::kit::{boxed, flat, marble};
use super::{Parts, Site, Span};
use crate::mesh::{Tint, shade};
use crate::monuments::facing;

/// How far down the lowest step goes, where the street falls.
const ROOT: f32 = -1.2;
/// How many straight pieces a step is drawn with; the floors one walks on
/// have as many.
const PIECES: u8 = 9;
/// How many stones each is of, the lowest first.
const STONES: [u8; 5] = [5, 4, 5, 3, 3];
/// The plinth: how high, and how far out of the wall.
const PLINTH: Span = (0.24, 0.05);

impl Site<'_> {
    /// All of them, and the plinth from there to the end of the wall.
    pub(super) fn landing(&self, parts: &mut Parts) {
        let mut rng = self.chance(0x5DE9);
        let corner = (self.measures.old.half, -self.measures.shell.deep);
        let wall = |at: f32, end: Span| (corner.0, corner.1 + (end.1 - corner.1) * at);
        let mut inner: Option<Vec<Span>> = None;
        let mut below = SIDE_STEPS.map(|(_, high)| high);
        below.rotate_right(1);
        below[0] = ROOT;
        for (at, (reach, high)) in SIDE_STEPS.into_iter().enumerate().rev() {
            let edge = self.church.side_edge(reach, PIECES);
            let last = edge.last().copied().unwrap_or(corner);
            // What is behind: the step above, or the wall.
            let behind = inner.take().unwrap_or_else(|| {
                (0..=PIECES)
                    .map(|step| wall(f32::from(step) / f32::from(PIECES), last))
                    .collect()
            });
            let stones = STONES[at];
            let shift = rng.range(0.0, 1.0);
            let stone = |piece: usize| {
                (piece as f32 / f32::from(PIECES) * f32::from(stones) + shift).floor() as i32
            };
            let mut tone = self.worn(&mut rng);
            for piece in 0..usize::from(PIECES) {
                if piece > 0 && stone(piece) != stone(piece - 1) {
                    tone = self.worn(&mut rng);
                }
                let (a, b) = (edge[piece], edge[piece + 1]);
                let place = |(x, z): Span, y: f32| self.frame.at(x, y, z);
                let top = [
                    place(a, high),
                    place(b, high),
                    place(behind[piece + 1], high),
                    place(behind[piece], high),
                ];
                let mesh = &mut parts.marble;
                for three in [[top[0], top[1], top[2]], [top[0], top[2], top[3]]] {
                    facing(mesh, three, Vec3::Y, self.frame.x, marble(), tone);
                }
                // The front of it: the edge rounded by the feet, grime
                // under it and in the corner.
                let middle = (corner.0, corner.1 - SIDE_DOOR);
                let away = self.frame.x * (a.0 + b.0 - middle.0 * 2.0)
                    + self.frame.z * (a.1 + b.1 - middle.1 * 2.0);
                let along = place(b, 0.0) - place(a, 0.0);
                let lip = high - 0.035;
                for (low, up, light) in [
                    (lip, high, 1.03),
                    (below[at] + 0.05, lip, 0.86),
                    (below[at] - 0.02, below[at] + 0.05, 0.6),
                ] {
                    let face = [place(a, low), place(b, low), place(b, up), place(a, up)];
                    flat(mesh, &face, (away, along), marble(), shade(tone, light));
                }
            }
            inner = Some(edge);
        }
        self.low_plinth(parts);
    }

    /// The shade of a stone of the steps: greyer than the walls, some rosy.
    fn worn(&self, rng: &mut rimini_domain::rng::DetRng) -> Tint {
        let light = rng.range(0.7, 0.88);
        let warm = rng.range(0.9, 1.0);
        let [r, g, b, a] = shade(self.stone, light);
        [r, g * (0.93 + 0.05 * warm), b * warm, a]
    }

    /// The band of white stone at the foot of the brick wall.
    fn low_plinth(&self, parts: &mut Parts) {
        let wall = self.flank(1.0, self.measures.old.half);
        let from = self.measures.shell.deep + 2.05;
        let mut rng = self.chance(0x5DEA);
        let mut x = from;
        let end = self.measures.old.high;
        while x < end - 0.1 {
            let next = (x + rng.range(1.1, 1.9)).min(end);
            let tone = shade(self.stone, rng.range(0.84, 0.98));
            let piece = ((x, next - 0.006), (ROOT, PLINTH.0), (0.0, PLINTH.1));
            boxed(&mut parts.marble, &wall, piece, marble(), tone);
            x = next;
        }
    }
}
