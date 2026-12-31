//! A flank of the marble: arches on deep piers over the plinth, a garland
//! over each pier, a sunk slab on it, and behind them, in the shade, the
//! wall of the brick church with its small pointed window. On the right one
//! a chest of stone stands in every arch.

use glam::Vec3;
use rimini_domain::basilica::Round;
use rimini_domain::city::Colour;
use rimini_domain::math::{TAU, sin_cos};
use rimini_materials::{Carving, Stain};

use super::kit::{
    arch, band, boxed, bricks, edge, edges, endless, flat, marble, oblong, old_bricks, plate, ring,
    upright,
};
use super::portal::round_headed;
use super::stones::Mason;
use super::wreath::Wreath;
use super::{IRON, NIGHT, Parts, Site, Span};
use crate::arcade::moulding::ears;
use crate::mesh::{MeshBuffer, Tint, shade, tint};
use crate::monuments::{Frame, facing};
use crate::turned::bar;

/// The courses of the piers, over the plinth.
const LOW: [f32; 8] = [3.08, 3.7, 4.28, 4.92, 5.5, 6.12, 6.7, 7.3];
/// Those over the imposts.
const HIGH: [f32; 8] = [8.42, 8.95, 9.44, 9.95, 10.43, 10.94, 11.42, 11.93];
/// The band around an arch of the flanks.
const BAND: [Span; 9] = [
    (0.0, -0.2),
    (0.0, 0.03),
    (0.3, 0.03),
    (0.3, 0.06),
    (0.62, 0.06),
    (0.7, 0.09),
    (0.94, 0.11),
    (1.0, 0.11),
    (1.0, 0.0),
];
/// The slab on a pier: half how wide, from where to where. The first pier
/// has a wider one.
const SLAB: (f32, Span) = (0.56, (4.75, 6.3));
/// How far under the entablature the space behind the piers is closed.
const CLOSED: f32 = 0.12;
/// The window one sees behind the arches of each flank, the left one first:
/// how far from the front its middle is, half its width, its sill, where it
/// starts to turn, its tip.
const WINDOWS: [(f32, f32, Span, f32); 2] = [
    (18.4, 0.75, (5.35, 6.4), 7.15),
    (15.54, 0.6, (3.45, 4.95), 5.8),
];
/// How much wider the splay of paler bricks around the left one is.
const SPLAY: f32 = 0.67;
/// How high the marble of the right flank is whole, and how much shorter it
/// is for every metre over that.
const WHOLE: f32 = 7.6;
const SHORTER: f32 = 0.73;
/// Plaster on the old wall behind the arches: ochre, paler where it is
/// newer, and the grime of the corners.
const OCHRE: [f32; 3] = [0.36, 0.235, 0.12];
const STRAW: [f32; 3] = [0.46, 0.35, 0.22];
const DUSK: [f32; 3] = [0.09, 0.062, 0.042];
/// Plaster in the shade: the lid of the space behind the piers.
const PLASTER: Colour = Colour([176, 148, 108]);

impl Site<'_> {
    /// How far from the front the marble of a flank goes at a height. On the
    /// right one it was left as the masons stood on it: whole up to under the
    /// arches, then course by course shorter up to the cornice.
    pub(super) fn stops(&self, hand: f32, height: f32) -> f32 {
        let missing = if hand > 0.0 {
            (height - WHOLE) * SHORTER
        } else {
            0.0
        };
        self.measures.shell.deep - missing.max(0.0)
    }

    /// A flank: the right one (`hand` = 1) or the left one (-1).
    pub(super) fn side(&self, hand: f32, parts: &mut Parts) {
        let half = self.measures.shell.half;
        let wall = self.flank(hand, half);
        let openings: Vec<Span> = self.church.openings().collect();
        // Along the frame of the flank, from the smaller to the larger.
        let along = |a: f32, b: f32| ((a * hand).min(b * hand), (a * hand).max(b * hand));
        self.piers(&mut parts.marble, &wall, hand, &openings);
        self.over(parts, &wall, hand, &openings);
        self.flank_imposts(&mut parts.marble, hand, &openings);
        let (band_wide, springing) = self.measures.flank.arch;
        let mut rng = self.chance(if hand > 0.0 { 0x91 } else { 0x92 });
        for (at, &(from, to)) in openings.iter().enumerate() {
            let axis = f32::midpoint(from, to) * hand;
            let radius = (to - from) * 0.5;
            let profile = BAND.map(|(across, out)| (across * band_wide, out));
            let foot = (axis, radius, springing, self.measures.heights.impost);
            band(&mut parts.marble, &wall, foot, &profile, 16, &mut |_| {
                shade(self.stone, rng.range(0.92, 1.02))
            });
            self.vault(&mut parts.marble, &wall, foot);
            if hand > 0.0 {
                self.chest(parts, &wall, axis, at);
            }
        }
        self.behind(parts, hand, along(0.0, self.measures.shell.deep));
        if hand > 0.0 {
            self.unfinished_end(parts);
        } else {
            self.ragged(parts, hand);
        }
        self.gutter(parts, hand);
    }

    /// The piers: their face in blocks, the two sides that go into the
    /// arches, the sunk slab.
    fn piers(&self, mesh: &mut MeshBuffer, wall: &Frame, hand: f32, openings: &[Span]) {
        let heights = &self.measures.heights;
        let deep = self.measures.flank.pier;
        let end = self.measures.shell.deep;
        let mut mason = Mason {
            frame: wall,
            z: 0.0,
            stone: self.stone,
            rng: self.chance(if hand > 0.0 { 0x81 } else { 0x82 }),
        };
        let mut levels = vec![heights.plinth];
        levels.extend(LOW);
        levels.push(heights.impost);
        let mut start = 0.0;
        let stops = openings.iter().copied().chain([(end, end)]);
        for (at, (from, to)) in stops.enumerate() {
            let across = (
                (start * hand).min(from * hand),
                (start * hand).max(from * hand),
            );
            let long = across.1 - across.0;
            let lengths = if long > 2.5 { (0.9, 1.9) } else { (1.0, 2.6) };
            mason.courses(mesh, across, &levels, lengths, &[]);
            // The two piers at the ends have a slab twice as wide.
            let last = from >= end;
            let wide = if at == 0 || last {
                SLAB.0 * 2.2
            } else {
                SLAB.0
            };
            self.sunk(
                mesh,
                wall,
                f32::midpoint(across.0, across.1),
                wide.min(long * 0.36),
            );
            for (edge_at, way) in [(start, -1.0), (from, 1.0)] {
                if edge_at <= 0.0 || edge_at >= end {
                    continue;
                }
                // The side of a pier, seen from inside the arch.
                let looks = way * hand;
                for up in levels.windows(2) {
                    let x = edge_at * hand;
                    let line = if looks < 0.0 {
                        ((x, up[1]), (x, up[0]))
                    } else {
                        ((x, up[0]), (x, up[1]))
                    };
                    let mut tone = mason.tone();
                    tone[2] *= 0.96;
                    edge(
                        mesh,
                        wall,
                        line,
                        (-deep, 0.0),
                        1.0,
                        (marble(), shade(tone, 0.94)),
                    );
                }
            }
            start = to;
        }
    }

    /// The slab on a pier: its frame is flush, its face a finger further in
    /// and grey.
    fn sunk(&self, mesh: &mut MeshBuffer, wall: &Frame, x: f32, half: f32) {
        let outer = oblong(
            (x - half - 0.05, x + half + 0.05),
            (SLAB.1.0 - 0.05, SLAB.1.1 + 0.05),
        );
        let inner = oblong((x - half, x + half), SLAB.1);
        ring(
            mesh,
            wall,
            (&outer, &inner),
            (0.002, 0.03),
            shade(self.stone, 0.98),
        );
        edges(
            mesh,
            wall,
            &inner,
            (0.006, 0.03),
            -1.0,
            (marble(), shade(self.stone, 0.5)),
        );
        upright(mesh, wall, &inner, 0.006, marble(), shade(self.stone, 0.76));
    }

    /// The wall over the piers and around the arches, and the garlands.
    fn over(&self, parts: &mut Parts, wall: &Frame, hand: f32, openings: &[Span]) {
        let (mesh, carving) = (&mut parts.marble, &mut parts.carving);
        let heights = &self.measures.heights;
        let (band_wide, springing) = self.measures.flank.arch;
        let mut mason = Mason {
            frame: wall,
            z: 0.0,
            stone: self.stone,
            rng: self.chance(if hand > 0.0 { 0x83 } else { 0x84 }),
        };
        let mut holes: Vec<Round> = openings
            .iter()
            .map(|&(from, to)| Round {
                axis: f32::midpoint(from, to) * hand,
                radius: f32::midpoint(to - from, band_wide),
                band: 0.0,
                springing,
            })
            .collect();
        holes.sort_by(|a, b| a.axis.total_cmp(&b.axis));
        let mut levels = vec![heights.impost];
        levels.extend(HIGH);
        levels.push(heights.entablature[0] + 0.02);
        for up in levels.windows(2) {
            let end = self.stops(hand, f32::midpoint(up[0], up[1])) * hand;
            let across = (end.min(0.0), end.max(0.0));
            mason.courses(mesh, across, up, (0.8, 1.9), &holes);
        }
        for pair in openings.windows(2) {
            let wreath = Wreath {
                at: (f32::midpoint(pair[0].1, pair[1].0) * hand, 11.2),
                radii: (0.3, 0.6),
                proud: 0.07,
                piece: Carving::Laurel,
                slab: Some([1.0; 4]),
            };
            wreath.carve(carving, wall, &mut mason.rng, self.stone);
        }
    }

    /// The mouldings on the piers, that go round each of them. That of the
    /// first pier comes from the front, round the corner.
    fn flank_imposts(&self, mesh: &mut MeshBuffer, hand: f32, openings: &[Span]) {
        let shell = &self.measures.shell;
        let top = self.measures.heights.impost;
        let deep = self.measures.flank.pier - 0.02;
        let (outer, inner) = (shell.half * hand, (shell.half - deep) * hand);
        let mut start: Option<f32> = None;
        let stops = openings.iter().copied().chain([(shell.deep, shell.deep)]);
        for (from, to) in stops {
            let mut path: Vec<Span> = match start {
                // From the front: a stretch of its wall, then the corner.
                None => {
                    let near = self.measures.front.columns[if hand > 0.0 { 3 } else { 0 }];
                    vec![(near + 0.7 * hand, 0.0), (outer, 0.0)]
                }
                Some(z) => vec![(inner, -z), (outer, -z)],
            };
            // On the last pier it was carved for a stretch only.
            let last = from >= shell.deep && hand > 0.0;
            let stop = if last {
                start.unwrap_or(from) + 0.85
            } else {
                from
            };
            path.push((outer, -stop));
            if from < shell.deep {
                path.push((inner, -from));
            }
            // What is out of the path is on the right of who walks it: up
            // the right flank, down the left one.
            if hand > 0.0 {
                path.reverse();
            }
            self.impost(mesh, &path, top);
            start = Some(to);
        }
    }

    /// The inside of an arch, over its piers.
    fn vault(
        &self,
        mesh: &mut MeshBuffer,
        wall: &Frame,
        (axis, radius, springing, impost): (f32, f32, f32, f32),
    ) {
        let deep = self.measures.flank.pier;
        let mut rng = self.chance(u64::from(axis.to_bits()));
        for pair in arch(axis, radius, springing, impost, 14).windows(2) {
            let tone = shade(self.stone, rng.range(0.74, 0.86));
            let warm = [tone[0], tone[1] * 0.97, tone[2] * 0.9, 1.0];
            edge(
                mesh,
                wall,
                (pair[0], pair[1]),
                (-deep, 0.0),
                1.0,
                (marble(), warm),
            );
        }
    }

    /// The wall of the brick church behind the arches, the floor and the lid
    /// of the space between.
    fn behind(&self, parts: &mut Parts, hand: f32, along: Span) {
        let shell = &self.measures.shell;
        let plinth = self.measures.heights.plinth;
        let top = self.measures.heights.entablature[0] - CLOSED;
        let gap = shell.half - self.measures.old.half;
        let wall = self.flank(hand, self.measures.old.half);
        let brick = self.brick_as([1.4, 1.5, 1.42]);
        let (past, half, (sill, springing), tip) = WINDOWS[usize::from(hand > 0.0)];
        let axis = past * hand;
        let over = tip + 1.4;
        let open = (axis - half - 0.75, axis + half + 0.75);
        let mesh = &mut parts.old;
        for (x, y) in [
            ((along.0, open.0), (plinth, top)),
            ((open.1, along.1), (plinth, top)),
            (open, (plinth, sill)),
            (open, (over, top)),
        ] {
            upright(mesh, &wall, &oblong(x, y), 0.0, old_bricks(), brick);
        }
        pointed(
            parts,
            &wall,
            &Opening {
                axis,
                half,
                sill,
                springing,
                tip,
                around: open,
                top: over,
                old: true,
            },
            brick,
        );
        if hand < 0.0 {
            let rim = |half: f32, foot: f32| round_headed(axis, half, (foot, springing), 10);
            let (rim, hole) = (rim(half + SPLAY, sill - 0.3), rim(half, sill));
            let pale = self.brick_as([1.5, 1.7, 1.75]);
            ring(&mut parts.brick, &wall, (&rim, &hole), (0.016, 0.004), pale);
        }
        let line = |z: f32, y: f32| {
            [
                (along.0, z),
                (along.1, z),
                (along.1, z - gap),
                (along.0, z - gap),
            ]
            .map(|(x, z)| wall.at(x, y, z + gap))
        };
        let floor = line(0.0, plinth);
        flat(
            &mut parts.marble,
            &floor,
            (Vec3::Y, wall.x),
            marble(),
            shade(self.stone, 0.55),
        );
        let lid = line(0.0, top);
        flat(
            &mut parts.plaster,
            &lid,
            (-Vec3::Y, wall.x),
            3.0,
            shade(tint(PLASTER), 0.35),
        );
        self.old_plaster(parts, &wall, hand, (along, (plinth, top)), (open, over));
    }

    /// What is left of the plaster on the wall behind the arches: most of it
    /// on the right, little on the left. Pieces of any shape, stained; none
    /// over the window.
    fn old_plaster(
        &self,
        parts: &mut Parts,
        wall: &Frame,
        hand: f32,
        (x, y): (Span, Span),
        (open, over): (Span, f32),
    ) {
        let mut rng = self.chance(if hand > 0.0 { 0xA1 } else { 0xA2 });
        let pieces: u8 = if hand > 0.0 { 46 } else { 11 };
        for piece in 0..pieces {
            let reach = (rng.range(0.7, 2.6), rng.range(0.6, 2.0));
            let middle = (
                rng.range(x.0 + 0.5, x.1 - 0.5),
                rng.range(y.0 + 0.4, y.1 - 0.6),
            );
            let beside = middle.0 + reach.0 * 1.1 < open.0 || middle.0 - reach.0 * 1.1 > open.1;
            if !beside && middle.1 - reach.1 * 1.1 < over {
                continue;
            }
            let outline: Vec<Span> = (0..17_u8)
                .map(|step| {
                    let (sin, cos) = sin_cos(TAU * f32::from(step) / 17.0);
                    let wild = rng.range(0.62, 1.08);
                    let place = middle.0 + reach.0 * wild * cos;
                    let up = middle.1 + reach.1 * wild * sin;
                    (place.clamp(x.0, x.1), up.clamp(y.0, y.1))
                })
                .collect();
            let base = if piece % 4 == 0 { STRAW } else { OCHRE };
            let tone = shade([base[0], base[1], base[2], 1.0], rng.range(0.82, 1.12));
            let deep = 0.008 + 0.0004 * f32::from(piece);
            for corners in ears(&outline) {
                let corners = corners.map(|i| wall.at(outline[i].0, outline[i].1, deep));
                facing(&mut parts.plaster, corners, wall.z, wall.x, 3.0, tone);
            }
        }
        // Grime over all of it, on the two sides of the window.
        for part in [(x.0, open.0), (open.1, x.1)] {
            for (up, stain, colour, strong) in [
                ((y.0, y.0 + 3.6), Stain::Blotches, DUSK, 0.5),
                ((y.0 + 3.2, y.1), Stain::Blotches, DUSK, 0.5),
                ((y.1 - 3.0, y.1), Stain::Runs, DUSK, 0.45),
                ((y.0, y.0 + 1.6), Stain::Damp, DUSK, 0.5),
            ] {
                let told = (stain, part, up, 0.032, colour, strong);
                super::weather::film(&mut parts.films, wall, rng.range(0.0, 6.0), &told);
            }
        }
    }

    /// The far end of the marble: its last blocks stop where they were left,
    /// one longer and one shorter, against the brick.
    fn ragged(&self, parts: &mut Parts, hand: f32) {
        let shell = &self.measures.shell;
        let heights = &self.measures.heights;
        let deep = -shell.deep;
        let (a, b) = (self.measures.old.half * hand, shell.half * hand);
        let across = (a.min(b), a.max(b));
        let back = [
            self.frame.at(across.0, heights.plinth, deep),
            self.frame.at(across.1, heights.plinth, deep),
            self.frame.at(across.1, heights.roof.0, deep),
            self.frame.at(across.0, heights.roof.0, deep),
        ];
        flat(
            &mut parts.brick,
            &back,
            (-self.frame.z, self.frame.x),
            bricks(),
            shade(self.brick, 0.95),
        );
        // Teeth of stone against that brick, on the flank.
        let wall = self.flank(hand, shell.half);
        let mut mason = Mason {
            frame: &wall,
            z: 0.03,
            stone: self.stone,
            rng: self.chance(if hand > 0.0 { 0xB1 } else { 0xB2 }),
        };
        let mut y = heights.plinth;
        let mut long = true;
        while y < heights.entablature[0] - 0.5 {
            let next = y + mason.rng.range(0.42, 0.66);
            let reach = if long {
                mason.rng.range(0.25, 0.5)
            } else {
                mason.rng.range(0.04, 0.16)
            };
            long = !long;
            let x = (shell.deep * hand, (shell.deep - reach) * hand);
            // A block of brick where the stone is short.
            if reach < 0.2 {
                let bare = (
                    x.0.min((shell.deep - 0.45) * hand),
                    x.0.max((shell.deep - 0.45) * hand),
                );
                boxed(
                    &mut parts.brick,
                    &wall,
                    (bare, (y, next), (-0.05, 0.02)),
                    bricks(),
                    self.brick,
                );
            }
            y = next;
        }
    }

    /// A chest of stone on its plinth under a lid like a roof with a horn at
    /// each corner, like those of the poets and the scholars buried there: on it
    /// lines of strokes that say nothing.
    fn chest(&self, parts: &mut Parts, wall: &Frame, axis: f32, at: usize) {
        let mesh = &mut parts.marble;
        let low = self.measures.heights.plinth;
        let mut rng = self.chance(0xC4E5 ^ at as u64);
        let tone = shade(self.stone, rng.range(0.84, 0.96));
        let half = rng.range(0.92, 1.12);
        let z = (-1.08, -0.18);
        // Foot, body and rim, each with its little steps.
        for (grow, y) in [
            (0.08, (0.0, 0.09)),
            (0.05, (0.09, 0.13)),
            (0.02, (0.13, 0.18)),
            (0.0, (0.18, 0.68)),
            (0.025, (0.68, 0.72)),
            (0.055, (0.72, 0.76)),
            (0.085, (0.76, 0.82)),
        ] {
            let x = (axis - half - grow, axis + half + grow);
            let y = (low + y.0, low + y.1);
            boxed(mesh, wall, (x, y, (z.0 - grow, z.1 + grow)), marble(), tone);
            let ledge = [
                wall.at(x.0, y.1, z.0 - grow),
                wall.at(x.1, y.1, z.0 - grow),
                wall.at(x.1, y.1, z.1 + grow),
                wall.at(x.0, y.1, z.1 + grow),
            ];
            flat(mesh, &ledge, (Vec3::Y, wall.x), marble(), shade(tone, 0.82));
        }
        let tablet = (
            (axis - half + 0.1, axis + half - 0.1),
            (low + 0.24, low + 0.62),
        );
        let frame = oblong(tablet.0, tablet.1);
        plate(mesh, wall, &frame, (z.1, z.1 + 0.012), marble(), tone);
        // Three lines of small strokes on it.
        for line in 0..3_u8 {
            let high = (tablet.1.1 - tablet.1.0) / 3.4;
            let y = tablet.1.1 - high * (f32::from(line) * 1.08 + 1.12);
            let x = (tablet.0.0 + 0.05, tablet.0.1 - 0.05);
            let from = rng.unit() * 0.5;
            let corners = oblong(x, (y, y + high)).map(|(x, y)| wall.at(x, y, z.1 + 0.014));
            let wide = (x.1 - x.0) / high * 0.06;
            let piece = Carving::Strokes(line);
            endless(
                &mut parts.carving,
                corners,
                piece,
                (from, from + wide),
                tone,
            );
        }
        // The lid: two slopes along the chest.
        let (eave, ridge) = (low + 0.82, low + 1.1);
        let middle = f32::midpoint(z.0, z.1);
        for (near, way) in [(z.1 + 0.085, 1.0), (z.0 - 0.085, -1.0)] {
            let slope = [
                wall.at(axis - half - 0.06, eave + 0.02, near),
                wall.at(axis + half + 0.06, eave + 0.02, near),
                wall.at(axis + half + 0.06, ridge, middle),
                wall.at(axis - half - 0.06, ridge, middle),
            ];
            let toward = Vec3::Y + wall.z * way;
            flat(mesh, &slope, (toward, wall.x), marble(), shade(tone, 0.9));
        }
        for hand in [-1.0_f32, 1.0] {
            let x = axis + hand * (half + 0.065);
            let end = [
                wall.at(x, eave, z.0 - 0.085),
                wall.at(x, eave, z.1 + 0.085),
                wall.at(x, ridge, middle),
            ];
            let dim = shade(tone, 0.95);
            flat(mesh, &end, (wall.x * hand, wall.z), marble(), dim);
            // A horn at each corner of the lid, rounded towards the middle.
            let edge_at = axis + hand * (half + 0.085);
            let side = |by: f32, up: f32| (edge_at - hand * by, eave + up);
            let mut horn = vec![
                side(0.0, 0.0),
                side(0.0, 0.21),
                side(0.06, 0.21),
                side(0.14, 0.15),
                side(0.2, 0.05),
                side(0.2, 0.0),
            ];
            if hand < 0.0 {
                horn.reverse();
            }
            for z in [(z.1 - 0.12, z.1 + 0.09), (z.0 - 0.09, z.0 + 0.12)] {
                plate(mesh, wall, &horn, z, marble(), shade(tone, 1.02));
            }
        }
    }
}

/// A pointed window in a wall of brick.
pub(super) struct Opening {
    pub(super) axis: f32,
    pub(super) half: f32,
    pub(super) sill: f32,
    pub(super) springing: f32,
    pub(super) tip: f32,
    /// The piece of wall it is cut out of, and how high that goes.
    pub(super) around: Span,
    pub(super) top: f32,
    /// Whether that wall is of the bricks of before the marble.
    pub(super) old: bool,
}

impl Opening {
    /// Each side of the head is an arc with its centre on the other side:
    /// its radius.
    fn radius(&self) -> f32 {
        let rise = self.tip - self.springing;
        (self.half * self.half + rise * rise) / (2.0 * self.half)
    }

    /// Half how wide it is at a height.
    fn wide_at(&self, y: f32) -> f32 {
        let (radius, up) = (self.radius(), (y - self.springing).max(0.0));
        (radius * radius - up * up).max(0.0).sqrt() - (radius - self.half)
    }

    /// How high it is so far from its axis.
    fn high_at(&self, x: f32) -> f32 {
        let radius = self.radius();
        let out = x.abs() + radius - self.half;
        self.springing + (radius * radius - out * out).max(0.0).sqrt()
    }
}

/// The wall around it, its reveal, its grating.
pub(super) fn pointed(parts: &mut Parts, wall: &Frame, opening: &Opening, brick: Tint) {
    let Opening {
        axis,
        half,
        sill,
        springing,
        tip,
        around,
        top,
        old,
    } = *opening;
    let (mesh, tile) = if old {
        (&mut parts.old, old_bricks())
    } else {
        (&mut parts.brick, bricks())
    };
    let side = |hand: f32| -> Vec<Span> {
        (0..=6_u8)
            .map(|step| {
                let y = springing + (tip - springing) * f32::from(step) / 6.0;
                (axis + hand * opening.wide_at(y), y)
            })
            .collect()
    };
    for hand in [-1.0_f32, 1.0] {
        let limit = if hand < 0.0 { around.0 } else { around.1 };
        let mut line = vec![(axis + hand * half, sill)];
        line.extend(side(hand));
        for pair in line.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let corners = [(limit, a.1), a, b, (limit, b.1)].map(|(x, y)| wall.at(x, y, 0.0));
            flat(mesh, &corners, (wall.z, wall.x), tile, brick);
            let out = wall.x * -hand * (b.1 - a.1) - Vec3::Y * (b.0 - a.0).abs();
            let reveal = [
                wall.at(a.0, a.1, 0.0),
                wall.at(b.0, b.1, 0.0),
                wall.at(b.0, b.1, -0.35),
                wall.at(a.0, a.1, -0.35),
            ];
            flat(mesh, &reveal, (out, wall.z), tile, shade(brick, 1.1));
        }
    }
    let over = [
        (around.0, tip),
        (around.1, tip),
        (around.1, top),
        (around.0, top),
    ];
    upright(mesh, wall, &over, 0.0, tile, brick);
    let sill_ = [
        (axis - half, 0.0),
        (axis + half, 0.0),
        (axis + half, -0.35),
        (axis - half, -0.35),
    ]
    .map(|(x, z)| wall.at(x, sill, z));
    flat(mesh, &sill_, (Vec3::Y, wall.x), tile, shade(brick, 0.9));
    let glass = oblong((axis - half, axis + half), (sill, tip));
    let pane = if old {
        NIGHT
    } else {
        [0.05, 0.055, 0.064, 1.0]
    };
    upright(&mut parts.glass, wall, &glass, -0.34, marble(), pane);
    grating(&mut parts.iron, wall, opening);
}

/// The bars before a window, none longer than the window is there.
fn grating(mesh: &mut MeshBuffer, wall: &Frame, opening: &Opening) {
    let Opening {
        axis,
        half,
        sill,
        tip,
        old,
        ..
    } = *opening;
    // Iron before the old window, the leads of the panes in the new one.
    let (deep, thin, tint, rows) = if old {
        (-0.18, 0.012, IRON, 9_u8)
    } else {
        (-0.31, 0.009, [0.24, 0.24, 0.23, 1.0], 14)
    };
    for step in 1..6_u8 {
        let x = half * (f32::from(step) / 3.0 - 1.0);
        let ends = [sill, opening.high_at(x)].map(|y| wall.at(axis + x, y, deep));
        bar(mesh, ends[0], ends[1], (thin, thin), 4, tint);
    }
    for step in 1..rows {
        let y = sill + (tip - sill) * f32::from(step) / f32::from(rows);
        let reach = opening.wide_at(y);
        let ends = [-reach, reach].map(|x| wall.at(axis + x, y, deep));
        bar(mesh, ends[0], ends[1], (thin, thin), 4, tint);
    }
}
