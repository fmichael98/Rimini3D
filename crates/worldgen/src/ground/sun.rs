//! A sun drawn into a square, slab by slab, and the ring around it, voussoir
//! by voussoir: a single thing, with nothing in it that comes back.
//!
//! How it is cut was read on the joints of the sun of piazza Tre Martiri, on
//! a photograph laid flat (2026, within a hand): a round slab in the middle,
//! four quarters of a ring around it, then a slab to every half flame. Every
//! flame has a joint down its middle line and others across it, that are
//! arcs of circles round the middle of the sun, a metre from one another
//! and the same for all the flames.

use glam::Vec2;
use rimini_domain::math::{TAU, sin_cos};
use rimini_domain::rng::DetRng;

use super::blocks::Block;

/// How far out the round slab in the middle and the four quarters around it
/// reach, as parts of the disc.
const ROUNDS: (f32, f32) = (0.305, 0.69);
/// Where the joints across a flame are: 0 at the valleys between the
/// flames, 1 at the tips.
const JOINTS: [f32; 5] = [0.184, 0.355, 0.525, 0.697, 0.865];
/// How many of those joints one half of a flame does without (a share of 1).
const MISSING: f32 = 0.12;
/// The outline of a flame, from where it meets the next to its tip: how far
/// out, on the same terms, and how far its two edges are to the left and to
/// the right of its middle line, in degrees, for a sun of twelve. Traced on
/// the same photograph: the mean of two flames, within a hand.
const FLAME: [(f32, f32, f32); 23] = [
    (0.0, -14.0, 16.0),
    (0.05, -10.9, 14.9),
    (0.10, -8.2, 12.6),
    (0.15, -6.3, 10.7),
    (0.20, -4.4, 9.6),
    (0.25, -3.7, 9.8),
    (0.30, -3.7, 10.4),
    (0.35, -4.1, 10.6),
    (0.40, -4.9, 9.9),
    (0.45, -6.2, 8.8),
    (0.50, -7.4, 7.2),
    (0.55, -7.8, 5.3),
    (0.60, -7.5, 3.8),
    (0.65, -6.9, 2.8),
    (0.70, -5.6, 2.6),
    (0.75, -4.1, 3.0),
    (0.80, -3.0, 3.3),
    (0.85, -2.6, 3.1),
    (0.90, -2.3, 2.7),
    (0.955, -1.9, 1.8),
    (0.985, -1.4, 1.3),
    (0.995, -0.85, 0.8),
    (1.0, 0.0, 0.0),
];
/// How far apart the corners of its outline are, on the same terms, and
/// where they are at the tip, which is blunt and round.
const STEP: f32 = 0.04;
const TIP: [f32; 4] = [0.955, 0.975, 0.988, 0.996];
/// How long the straight stretches of an arc are at most, in metres, and how
/// much of the circle each goes round, in radians: the round slab in the
/// middle is small, and people stand on it.
const STRAIGHT: (f32, f32) = (0.42, 0.105);
/// How long a voussoir of a ring is, in metres: five degrees of the ring of
/// piazza Tre Martiri, ten joints in a row.
const VOUSSOIR: f32 = 0.785;
/// The slabs within this distance of the middle line of the way that goes
/// over the sun, in metres, are polished by feet.
const TRODDEN: f32 = 2.3;

/// A sun on the plan.
#[derive(Debug, Clone, Copy)]
pub(super) struct Sun {
    pub centre: Vec2,
    /// How far out the valleys between the flames are, and the tips.
    pub disc: f32,
    pub tips: f32,
    pub rays: u16,
    /// Unit direction of one flame, and of the way that goes over it.
    pub towards: Vec2,
}

impl Sun {
    /// The place at a distance from the middle, so many radians
    /// counter-clockwise of the first flame.
    fn at(&self, out: f32, turn: f32) -> Vec2 {
        self.centre + turned(self.towards, turn) * out
    }

    /// The middle lines of the flames (even) and the valleys between them
    /// (odd), counter-clockwise, in radians.
    fn turn(&self, number: u16) -> f32 {
        let share = 12.0 / f32::from(self.rays);
        let valley = if number % 2 == 1 {
            -(FLAME[0].1 * share).to_radians()
        } else {
            0.0
        };
        TAU * f32::from(number / 2) / f32::from(self.rays) + valley
    }

    /// An arc, counter-clockwise, with both its ends.
    fn arc(&self, out: f32, from: f32, to: f32) -> Vec<Vec2> {
        let round = (to - from).abs();
        let stretches = ((round * out / STRAIGHT.0).max(round / STRAIGHT.1).ceil() as u16).max(1);
        (0..=stretches)
            .map(|index| {
                let part = f32::from(index) / f32::from(stretches);
                self.at(out, from + (to - from) * part)
            })
            .collect()
    }

    /// The same from one of the turns to another, with a corner at each.
    fn arcs(&self, out: f32, from: u16, to: u16) -> Vec<Vec2> {
        (from..to)
            .flat_map(|number| self.arc(out, self.turn(number), self.turn(number + 1)))
            .collect()
    }

    /// Part of a ring between two of the turns.
    fn part(&self, (within, out): (f32, f32), from: u16, to: u16) -> Block {
        let mut outline = self.arcs(out, from, to);
        outline.extend(self.arcs(within, from, to).into_iter().rev());
        self.block(outline)
    }

    /// A slab of the sun: its bed points outwards.
    fn block(&self, outline: Vec<Vec2>) -> Block {
        let middle = outline.iter().sum::<Vec2>() / outline.len().max(1) as f32 - self.centre;
        Block {
            outline,
            grain: middle.try_normalize().unwrap_or(self.towards),
            worn: middle.perp_dot(self.towards).abs() < TRODDEN || middle.length() < self.disc,
        }
    }

    /// Everything it is made of.
    pub(super) fn blocks(&self) -> Vec<Block> {
        let turns = self.rays * 2;
        let (first, second) = (self.disc * ROUNDS.0, self.disc * ROUNDS.1);
        let mut blocks = vec![Block {
            outline: self.arcs(first, 0, turns),
            grain: self.towards,
            worn: true,
        }];
        // The quarters meet on the middle line of a flame.
        let quarter = |number: u16| number * self.rays / 4 * 2;
        blocks.extend(
            (0..4).map(|number| self.part((first, second), quarter(number), quarter(number + 1))),
        );
        blocks.extend((0..turns).map(|number| self.part((second, self.disc), number, number + 1)));
        let seed = u64::from(self.centre.x.to_bits()) ^ (u64::from(self.centre.y.to_bits()) << 32);
        let mut rng = DetRng::new(seed ^ 0x53_4F_4C_45);
        for ray in 0..self.rays {
            for left in [true, false] {
                let mut within = 0.0;
                for joint in JOINTS {
                    // Two in a row are never missing: `within` is a joint.
                    if within > 0.0 && joint < JOINTS[4] && rng.unit() < MISSING {
                        continue;
                    }
                    blocks.push(self.half(ray, left, (within, joint)));
                    within = joint;
                }
                blocks.push(self.half(ray, left, (within, 1.0)));
            }
        }
        blocks
    }

    /// A slab of one half of a flame, between two joints across it.
    fn half(&self, ray: u16, left: bool, (within, out): (f32, f32)) -> Block {
        let share = 12.0 / f32::from(self.rays);
        let middle = self.turn(ray * 2);
        let distance = |reach: f32| self.disc + (self.tips - self.disc) * reach;
        let edge = |reach: f32| {
            let (to_the_left, to_the_right) = edges(reach);
            let degrees = if left { to_the_left } else { to_the_right };
            middle - (degrees * share).to_radians()
        };
        let mut contour = vec![within];
        let first = (within / STEP).floor() as u16 + 1;
        contour.extend(
            (first..)
                .map(|step| f32::from(step) * STEP)
                .take_while(|reach| *reach < TIP[0].min(out) - 0.3 * STEP)
                .filter(|reach| *reach > within + 0.3 * STEP),
        );
        contour.extend(TIP.into_iter().filter(|reach| *reach < out));
        contour.push(out);
        let contour = contour
            .into_iter()
            .map(|reach| self.at(distance(reach), edge(reach)));
        let arc = |reach: f32| {
            let (one, other) = if left {
                (middle, edge(reach))
            } else {
                (edge(reach), middle)
            };
            self.arc(distance(reach), one, other)
        };
        // Counter-clockwise: out along the right side, back along the left.
        let mut outline = Vec::new();
        if left {
            outline.extend(arc(out));
            outline.extend(contour.rev());
        } else {
            outline.extend(contour);
            outline.extend(arc(out));
        }
        outline.extend(arc(within).into_iter().rev());
        self.block(outline)
    }
}

/// A direction turned counter-clockwise by some radians.
fn turned(direction: Vec2, turn: f32) -> Vec2 {
    let (sin, cos) = sin_cos(turn);
    direction * cos + direction.perp() * sin
}

/// How far the two edges of a flame are from its middle line at a reach, in
/// degrees: a smooth line through what was traced.
fn edges(reach: f32) -> (f32, f32) {
    let last = FLAME.len() - 1;
    let after = FLAME
        .partition_point(|(traced, ..)| *traced <= reach)
        .clamp(1, last);
    let (from, to) = (FLAME[after - 1], FLAME[after]);
    let (before, beyond) = (FLAME[after.saturating_sub(2)], FLAME[(after + 1).min(last)]);
    let long = to.0 - from.0;
    let part = ((reach - from.0) / long).clamp(0.0, 1.0);
    let through = |of: fn((f32, f32, f32)) -> f32| {
        let leaving = (of(to) - of(before)) / (to.0 - before.0) * long;
        let arriving = (of(beyond) - of(from)) / (beyond.0 - from.0) * long;
        let (square, cube) = (part * part, part * part * part);
        of(from) * (2.0 * cube - 3.0 * square + 1.0)
            + leaving * (cube - 2.0 * square + part)
            + of(to) * (3.0 * square - 2.0 * cube)
            + arriving * (cube - square)
    };
    (through(|(_, left, _)| left), through(|(.., right)| right))
}

/// The voussoirs of a ring, counter-clockwise, the first joint in a
/// direction (that of a flame of the sun inside it); `shows` says which of
/// them there are, by the direction from the centre.
pub(super) fn voussoirs(
    centre: Vec2,
    (radius, width): (f32, f32),
    first: Vec2,
    shows: &dyn Fn(Vec2) -> bool,
) -> Vec<Block> {
    let count = ((TAU * radius / VOUSSOIR + 0.5) as u16).max(8);
    // Each is straight in two stretches.
    let ways: Vec<Vec2> = (0..count * 2)
        .map(|index| turned(first, TAU * f32::from(index) / f32::from(count * 2)))
        .collect();
    let way = |index: u16| ways[usize::from(index % (count * 2))];
    let (within, out) = (radius - width * 0.5, radius + width * 0.5);
    (0..count)
        .map(|index| [0, 1, 2].map(|part| way(index * 2 + part)))
        .filter(|[_, middle, _]| shows(*middle))
        .map(|ways| Block {
            outline: ways
                .iter()
                .map(|way| centre + *way * out)
                .chain(ways.iter().rev().map(|way| centre + *way * within))
                .collect(),
            grain: ways[1],
            worn: false,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::{area, union};

    fn sun() -> Sun {
        Sun {
            centre: Vec2::new(3.0, -2.0),
            disc: 2.6,
            tips: 8.58,
            rays: 12,
            towards: Vec2::new(0.6, 0.8),
        }
    }

    #[test]
    fn the_slabs_of_a_sun_fill_it_without_lying_on_one_another() {
        let blocks = sun().blocks();
        // The round one, the quarters, two to a flame around them, and five
        // or six to each half of a flame.
        assert!((150..=174).contains(&blocks.len()), "{}", blocks.len());
        let regions: Vec<_> = blocks.iter().map(Block::region).collect();
        let one_by_one: f32 = regions
            .iter()
            .map(|region| area(std::slice::from_ref(region)))
            .sum();
        let whole = union(&regions);
        assert!((one_by_one - area(&whole)).abs() < 0.02, "{one_by_one}");
        // In one piece, and between its slabs not even a hair of nothing:
        // where three corners meet, less than a grain of sand.
        assert_eq!(whole.len(), 1);
        let filled: Vec<_> = whole.iter().map(|piece| vec![piece[0].clone()]).collect();
        let holes = area(&filled) - area(&whole);
        assert!(holes < 1e-4, "{holes} square metres of nothing");
        for block in &blocks {
            let doubled: f32 = (0..block.outline.len())
                .map(|at| {
                    let next = block.outline[(at + 1) % block.outline.len()];
                    (block.outline[at] - sun().centre).perp_dot(next - sun().centre)
                })
                .sum();
            assert!(doubled > 0.02, "{block:?}");
            // None larger than what a cart carries.
            assert!(doubled * 0.5 < 2.2, "{doubled}");
        }
    }

    #[test]
    fn the_joints_across_the_flames_are_on_the_same_circles() {
        let sun = sun();
        let blocks = sun.blocks();
        for joint in JOINTS {
            let out = sun.disc + (sun.tips - sun.disc) * joint;
            let on_it = blocks
                .iter()
                .filter(|block| {
                    let at = |corner: &&Vec2| (corner.distance(sun.centre) - out).abs() < 1e-3;
                    block.outline.iter().filter(at).count() >= 2
                })
                .count();
            // A slab on either side, in nearly every half of the twelve.
            assert!(on_it >= 34, "{joint}: {on_it}");
        }
    }

    #[test]
    fn a_ring_is_of_voussoirs_all_as_long_and_only_where_it_shows() {
        let centre = Vec2::new(1.0, 2.0);
        let ring = voussoirs(centre, (9.0, 0.38), Vec2::X, &|_| true);
        assert_eq!(ring.len(), 72);
        let regions: Vec<_> = ring.iter().map(Block::region).collect();
        let whole = area(&union(&regions));
        assert!((whole - TAU * 9.0 * 0.38).abs() < 0.05, "{whole}");
        let half = voussoirs(centre, (9.0, 0.38), Vec2::X, &|way| way.y > 0.0);
        assert_eq!(half.len(), 36);
    }
}
