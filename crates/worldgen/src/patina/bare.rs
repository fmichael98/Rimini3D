//! Plaster fallen from the wall: patches of bare bricks with a ragged edge
//! in the shade of the coat that still holds. No film can do it, for the
//! bricks lie in their courses across the whole patch: it is drawn in
//! bricks, a hair off the plaster, cut to the wall like the films.

use core::f32::consts::TAU;

use glam::{Vec2, Vec3};
use rimini_domain::matter::Matter;
use rimini_domain::rng::DetRng;
use rimini_materials::Stain;

use super::side::{Point, Side, cut};
use super::{Brush, FAINT, Films, LIFTED};
use crate::mesh::{Surface, Tint, shade};

/// The wall is shared out in pieces this wide and this high, in metres; in
/// each there is a patch or there is none.
const PIECE: (f32, f32) = (2.3, 1.7);
/// Where it fell from a band lower than a piece (between two string
/// courses), the pieces are as high as the band, and no narrower than this.
const NARROW: f32 = 1.1;
/// How far past its band such a patch may go, in metres.
const PAST: f32 = 0.05;
/// The smallest and the largest patch: half its width, in metres.
const RADII: (f32, f32) = (0.22, 1.05);
/// How many corners the edge of a patch has.
const CORNERS: usize = 22;
/// A patch is lower than it is wide.
const FLATTER: f32 = 0.75;
/// How wide the shade along the edge is, in metres.
const RIM: f32 = 0.035;
/// The dust in that shade.
const SHADE: Tint = [0.05, 0.042, 0.034, 1.0];

/// A patch: its middle and its edge.
struct Patch {
    middle: Vec2,
    edge: Vec<Vec2>,
}

impl Patch {
    /// A patch about a point, `radius` wide to each side: a rounded thing
    /// with bays, every corner a little in or out.
    fn new(middle: Vec2, radius: f32, dice: &mut DetRng) -> Self {
        let turns = [dice.unit() * TAU, dice.unit() * TAU, dice.unit() * TAU];
        let edge = (0..CORNERS)
            .map(|corner| {
                let angle = corner as f32 / CORNERS as f32 * TAU;
                let bays = 0.24 * (2.0 * angle + turns[0]).sin()
                    + 0.18 * (3.0 * angle + turns[1]).sin()
                    + 0.1 * (5.0 * angle + turns[2]).sin();
                let far = radius * (0.76 + bays + dice.range(-0.09, 0.09)).max(0.2);
                let (up, right) = angle.sin_cos();
                middle + Vec2::new(right, up * FLATTER) * far
            })
            .collect();
        Self { middle, edge }
    }

    /// The edge corner after corner, each with the next.
    fn pairs(&self) -> impl Iterator<Item = (Vec2, Vec2)> {
        let next = self.edge.iter().cycle().skip(1);
        self.edge.iter().copied().zip(next.copied())
    }
}

/// What is left of a face inside a convex outline, counter-clockwise.
fn inside(points: &[Point], outline: &[Vec2]) -> Vec<Point> {
    let mut left = points.to_vec();
    for (at, from) in outline.iter().enumerate() {
        let way = outline[(at + 1) % outline.len()] - *from;
        let Some(way) = way.try_normalize() else {
            continue;
        };
        left = cut(&left, &|point| {
            way.perp_dot(Vec2::new(point.s, point.y) - *from)
        });
    }
    left
}

impl Films {
    /// Lays the bricks bare in patches on what is plastered of a side.
    pub(super) fn lay_bare(
        &mut self,
        side: &Side,
        brush: &Brush,
        ground: &dyn Fn(f32, f32) -> f32,
        within: &dyn Fn(Vec3) -> bool,
    ) {
        let much = brush.mark.strength();
        let (low, high) = brush.mark.heights();
        let narrow = high - low < PIECE.1;
        let (wide, tall) = if narrow {
            let tall = (high - low).max(PAST);
            ((PIECE.0 * tall / PIECE.1).max(NARROW), tall)
        } else {
            PIECE
        };
        let plaster = |flat: &&super::Flat| flat.piece == (Surface::Plaster, Matter::Plaster);
        for flat in side.flats.iter().filter(plaster) {
            let base = ground(f32::midpoint(flat.s.0, flat.s.1), flat.out);
            // A band has a row of patches of its own, and keeps them.
            let foot = if narrow { base + low } else { 0.0 };
            let wall = if narrow {
                let above = cut(&flat.points, &|point| point.y - foot + PAST);
                cut(&above, &|point| foot + tall + PAST - point.y)
            } else {
                flat.points.clone()
            };
            let out = (flat.out * 4.0).round() as i32;
            let pieces = |(from, to): (f32, f32), size: f32| {
                // The patch of a piece may reach into the next.
                (from / size).floor() as i32 - 1..=(to / size).floor() as i32 + 1
            };
            for row in pieces((flat.y.0 - foot, flat.y.1 - foot), tall) {
                for column in pieces(flat.s, wide) {
                    let seed = (self.chance(5, (row, column)) * 1e6) as u64;
                    let mut dice = DetRng::new(self.seed ^ seed ^ u64::from(out.cast_unsigned()));
                    if dice.unit() > much {
                        continue;
                    }
                    let middle = Vec2::new(
                        (column as f32 + dice.range(0.2, 0.8)) * wide,
                        foot + (row as f32 + dice.range(0.2, 0.8)) * tall,
                    );
                    let size = dice.unit() * (0.35 + 0.65 * much);
                    let radius = RADII.0 + (RADII.1 - RADII.0) * size * size.sqrt();
                    let at = side.at(
                        &Point {
                            s: middle.x,
                            y: middle.y,
                            out: flat.out,
                            uv: Vec2::ZERO,
                        },
                        0.0,
                    );
                    let patch = Patch::new(middle, radius, &mut dice);
                    if (low..high).contains(&(middle.y - base)) && within(at) {
                        self.patch(side, &wall, &patch, brush);
                    }
                }
            }
        }
    }

    /// One patch, as far as a face of the wall goes under it.
    fn patch(&mut self, side: &Side, wall: &[Point], patch: &Patch, brush: &Brush) {
        let tile = Surface::PaleBrick.tile_metres();
        let grown = |corner: Vec2| corner + (corner - patch.middle).normalize_or_zero() * RIM;
        for (from, to) in patch.pairs() {
            let bare = inside(wall, &[patch.middle, from, to]);
            if bare.len() > 2 {
                let corners: Vec<Vec3> = bare.iter().map(|point| side.at(point, LIFTED)).collect();
                let uvs: Vec<Vec2> = bare
                    .iter()
                    .map(|point| Vec2::new(point.s, -point.y) / tile)
                    .collect();
                // Under the edge above the bricks are in its shade.
                let tints: Vec<Tint> = bare
                    .iter()
                    .map(|point| {
                        let up = (point.y - patch.middle.y).max(0.0);
                        shade(brush.tint, 1.0 - 0.25 * (up / RADII.1).min(1.0))
                    })
                    .collect();
                self.bricks.fan(&corners, &uvs, &tints);
            }
            let rim = inside(wall, &[from, grown(from), grown(to), to]);
            let dark = Brush {
                mark: brush.mark,
                tint: SHADE,
                strip: Stain::Crust,
            };
            // The coat that still holds above shades more than that below.
            let shade_there = if from.y + to.y > 2.0 * patch.middle.y {
                0.8
            } else {
                0.35
            };
            let near = |point: &Point| {
                let off = Vec2::new(point.s, point.y);
                let edge = (to - from).normalize_or_zero();
                1.0 - (edge.perp_dot(off - from).abs() / RIM).min(1.0)
            };
            self.lay(
                side,
                Matter::Plaster,
                &rim,
                &dark,
                &|point| dark.sheet(point.s, 0.1),
                &|point| (shade_there * near(point)).max(FAINT),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_patch_goes_round_its_middle_and_is_always_the_same() {
        let patch = |seed| Patch::new(Vec2::new(3.0, 2.0), 0.8, &mut DetRng::new(seed));
        for seed in 0..40 {
            let patch = patch(seed);
            assert_eq!(patch.edge.len(), CORNERS);
            for (from, to) in patch.pairs() {
                // Counter-clockwise, corner after corner: its triangles never
                // lie on each other.
                assert!((from - patch.middle).perp_dot(to - patch.middle) > 0.0);
                assert!((0.05..1.2).contains(&from.distance(patch.middle)));
            }
        }
        assert_eq!(patch(3).edge, patch(3).edge);
        assert_ne!(patch(3).edge, patch(4).edge);
    }

    #[test]
    fn what_is_cut_out_of_a_face_is_inside_the_outline() {
        let point = |s, y| Point {
            s,
            y,
            out: 0.0,
            uv: Vec2::ZERO,
        };
        let wall = [
            point(0.0, 0.0),
            point(4.0, 0.0),
            point(4.0, 4.0),
            point(0.0, 4.0),
        ];
        let outline = [
            Vec2::new(3.0, 3.0),
            Vec2::new(5.0, 3.0),
            Vec2::new(5.0, 5.0),
        ];
        let left = inside(&wall, &outline);
        assert!(left.len() >= 3);
        let at_most =
            |point: &Point| (2.999..=4.001).contains(&point.s) && point.y <= point.s + 1e-3;
        assert!(left.iter().all(at_most));
        assert!(inside(&wall, &outline.map(|corner| corner + Vec2::X * 5.0)).len() < 3);
    }
}
