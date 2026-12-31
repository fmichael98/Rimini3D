//! A church built as it was measured (`rimini_domain::church`): the hall
//! with many sides, clad in slabs of pale stone, its cornice and its copper
//! roof; the round window; the lantern of glass on its platform
//! ([`lantern`]); the porch with its bronze doors and the two wings
//! ([`porch`]).
//!
//! Heights are above the ground at the foot of the front. The frame has `x`
//! along the front, to the right of who looks at it, and `z` towards him.

mod lantern;
mod porch;

use glam::{Vec2, Vec3};
use rimini_domain::church::{Church, ChurchSpec};
use rimini_domain::math::{TAU, sin_cos, to_world};
use rimini_domain::matter::Matter;
use rimini_domain::rng::DetRng;

use crate::arcade::moulding::{Bed, sweep as moulding};
use crate::mesh::{Chunk, MeshBuffer, Surface, Tint, shade, tint};
use crate::monuments::{Frame, facing};
use crate::turned::bar;

type Span = (f32, f32);

/// Bronze that has gone dark, with a breath of green.
const BRONZE: Tint = [0.03, 0.042, 0.038, 1.0];
/// Copper that the rain does not wash: the lantern, the edges of the roofs.
const DARK_COPPER: Tint = [0.07, 0.165, 0.15, 1.0];
/// What is behind the panes.
const NIGHT: Tint = [0.016, 0.018, 0.024, 1.0];
/// The bars between the panes.
const CREAM: Tint = [0.58, 0.52, 0.33, 1.0];
const IRON: Tint = [0.015, 0.016, 0.018, 1.0];
/// The slabs the walls are clad in: how wide, how high.
const SLAB: (f32, f32) = (1.35, 0.52);
/// The flat strip at every corner: how wide, how far out.
const STRIP: (f32, f32) = (0.32, 0.05);
/// The cornice of the hall: how far out, how high; and the gutter on it.
const CORNICE: (f32, f32) = (0.45, 0.42);
const GUTTER: (f32, f32) = (0.6, 0.14);
/// The profile of the cornice: how far out, how high, as parts of it.
const CYMA: [Span; 7] = [
    (0.0, 0.0),
    (0.18, 0.0),
    (0.24, 0.3),
    (0.6, 0.62),
    (0.92, 0.74),
    (1.0, 1.0),
    (0.0, 1.0),
];

/// What the church is made of, each for its material.
#[derive(Default)]
struct Parts {
    stone: MeshBuffer,
    copper: MeshBuffer,
    bronze: MeshBuffer,
    iron: MeshBuffer,
    glass: MeshBuffer,
    /// Painted things: the bars of the windows, the tiles of the picture.
    paint: MeshBuffer,
}

/// The church, where it stands, and its colours.
struct Site<'a> {
    church: &'a Church,
    measures: &'a ChurchSpec,
    frame: Frame,
    stone: Tint,
    copper: Tint,
    seed: u64,
}

/// Builds the church into its chunk.
pub(crate) fn build(church: &Church, seed: u64, chunk: &mut Chunk) {
    let measures = church.measures();
    let site = Site {
        church,
        measures,
        frame: Frame {
            origin: to_world(measures.foot, 0.0),
            x: to_world(church.along(), 0.0),
            z: to_world(measures.towards, 0.0),
        },
        stone: tint(measures.stone),
        copper: tint(measures.copper),
        seed,
    };
    let mut parts = Parts::default();
    site.hall(&mut parts);
    site.rose(&mut parts);
    site.shield(&mut parts);
    site.roof(&mut parts);
    site.lantern(&mut parts);
    site.porch(&mut parts);
    site.wings(&mut parts);
    for (surface, matter, mesh) in [
        (Surface::Marble, Matter::Stone, parts.stone),
        (Surface::Plaster, Matter::Bronze, parts.copper),
        (Surface::Plaster, Matter::Bronze, parts.bronze),
        (Surface::Metal, Matter::Iron, parts.iron),
        (Surface::Plaster, Matter::Glass, parts.glass),
        (Surface::Plaster, Matter::Iron, parts.paint),
    ] {
        chunk.made_of(surface, matter).append(&mesh);
    }
}

/// One side of a plan with many: where it starts and ends, and the frame of
/// its wall, with `x` from its left end and `z` out of it.
struct Side {
    long: f32,
    frame: Frame,
}

impl Site<'_> {
    /// The sides of the hall. The last one is the front.
    fn sides(&self) -> Vec<Side> {
        self.sides_of(&self.measures.walls)
    }

    /// The sides of a plan whose corners go from left to right around the back.
    fn sides_of(&self, corners: &[Span]) -> Vec<Side> {
        (0..corners.len())
            .map(|at| {
                let from = self.frame.at(corners[at].0, 0.0, corners[at].1);
                let next = corners[(at + 1) % corners.len()];
                let to = self.frame.at(next.0, 0.0, next.1);
                // Who looks at it from outside has its end on his left.
                let along = (from - to).normalize_or(self.frame.x);
                Side {
                    long: from.distance(to),
                    frame: Frame {
                        origin: to,
                        x: along,
                        z: along.cross(Vec3::Y),
                    },
                }
            })
            .collect()
    }

    /// A plan `out` metres outside the walls.
    fn grown(&self, out: f32) -> Vec<Span> {
        let corners = &self.measures.walls;
        let count = corners.len();
        let point = |at: usize| Vec2::from(corners[at % count]);
        (0..count)
            .map(|at| {
                let (before, here, after) = (point(at + count - 1), point(at), point(at + 1));
                // The hall is on the left of who goes round: out is right.
                let right = |way: Vec2| Vec2::new(way.y, -way.x);
                let a = right((here - before).normalize_or(Vec2::X));
                let b = right((after - here).normalize_or(Vec2::X));
                let moved = here + (a + b) / (1.0 + a.dot(b)) * out;
                (moved.x, moved.y)
            })
            .collect()
    }

    /// The walls of the hall: slabs of stone, each of its own tone, a strip
    /// up every corner, the frieze and the cornice.
    fn hall(&self, parts: &mut Parts) {
        let heights = &self.measures.heights;
        let stone = &mut parts.stone;
        let mut rng = DetRng::new(self.seed);
        let sides = self.sides();
        for (index, side) in sides.iter().enumerate() {
            let hole = (index + 1 == sides.len()).then(|| self.window_in(side));
            self.slabs(stone, side, (0.0, heights.frieze), hole, &mut rng);
            let over = [
                (0.0, heights.frieze),
                (side.long, heights.frieze),
                (side.long, heights.eaves),
                (0.0, heights.eaves),
            ];
            side.frame
                .upright(stone, 1.0, 0.0, &over, shade(self.stone, 0.96));
            self.strips(stone, side);
            // Two small consoles under the cornice of every side.
            for part in [0.33, 0.67] {
                let x = side.long * part;
                let high = (heights.eaves - 0.75, heights.eaves - 0.3);
                self.block(
                    stone,
                    &side.frame,
                    ((x - 0.09, x + 0.09), high, (-0.02, 0.24)),
                );
            }
        }
        let bed = Bed::level(&self.frame, heights.frieze - 0.06);
        let ledge = [(0.0, 0.0), (0.07, 0.02), (0.07, 0.1), (0.0, 0.12)];
        self.around(stone, &bed, 0.0, &ledge, self.stone);
        let bed = Bed::level(&self.frame, heights.eaves - CORNICE.1);
        let profile = CYMA.map(|(out, up)| (out * CORNICE.0, up * CORNICE.1));
        self.around(stone, &bed, 0.0, &profile, shade(self.stone, 0.92));
        let gutter = [
            (0.0, 0.0),
            (GUTTER.0 - 0.1, 0.0),
            (GUTTER.0, GUTTER.1 * 0.4),
            (GUTTER.0, GUTTER.1),
            (0.0, GUTTER.1),
        ];
        let bed = Bed::level(&self.frame, heights.eaves);
        let dark = shade(DARK_COPPER, 0.7);
        self.around(&mut parts.copper, &bed, 0.0, &gutter, dark);
    }

    /// A moulding all around the hall, `out` metres outside its walls.
    fn around(&self, mesh: &mut MeshBuffer, bed: &Bed, out: f32, profile: &[Span], tint: Tint) {
        moulding(mesh, bed, &self.grown(out), profile, true, tint);
    }

    /// A box on a wall: across it, up, out of it.
    fn block(&self, mesh: &mut MeshBuffer, frame: &Frame, size: (Span, Span, Span)) {
        boxed(mesh, frame, size, self.stone);
    }

    /// The square the round window is cut out of, on the wall of the front.
    fn window_in(&self, side: &Side) -> (Span, Span) {
        let rose = &self.measures.rose;
        let x = rose.at.0 - self.church.front().0;
        // The wall of a side starts at its left end, like the front does.
        debug_assert!(side.long > x);
        let reach = rose.rim + 0.02;
        (
            (x - reach, x + reach),
            (rose.at.1 - reach, rose.at.1 + reach),
        )
    }

    /// Slabs of stone from end to end of a wall, laid like bricks.
    fn slabs(
        &self,
        mesh: &mut MeshBuffer,
        side: &Side,
        (low, high): Span,
        hole: Option<(Span, Span)>,
        rng: &mut DetRng,
    ) {
        let rows = ((high - low) / SLAB.1).round().max(1.0);
        let step = (high - low) / rows;
        let mut row = 0.0;
        let mut odd = false;
        while row < rows {
            let y = (low + step * row, low + step * (row + 1.0));
            let mut x = if odd { -SLAB.0 * 0.5 } else { 0.0 };
            while x < side.long - 0.01 {
                let across = (x.max(0.0), (x + SLAB.0).min(side.long));
                x += SLAB.0;
                let tone = rng.range(0.93, 1.03);
                let warm = rng.range(0.97, 1.0);
                let tint = shade(self.stone, tone);
                let tint = [tint[0], tint[1], tint[2] * warm, tint[3]];
                for (x, y) in outside(across, y, hole) {
                    let face = [(x.0, y.0), (x.1, y.0), (x.1, y.1), (x.0, y.1)];
                    side.frame.upright(mesh, 1.0, 0.0, &face, tint);
                }
            }
            row += 1.0;
            odd = !odd;
        }
    }

    /// The flat strips at the two ends of a side.
    fn strips(&self, mesh: &mut MeshBuffer, side: &Side) {
        let (wide, out) = STRIP;
        let top = self.measures.heights.frieze;
        for x in [
            (-out * 0.4, wide),
            (side.long - wide, side.long + out * 0.4),
        ] {
            // Its face and its two sides: what is inside the wall nobody sees.
            let face = [(x.0, 0.0), (x.1, 0.0), (x.1, top), (x.0, top)];
            side.frame.upright(mesh, 1.0, out, &face, self.stone);
            for (at, hand) in [(x.0, -1.0), (x.1, 1.0)] {
                let corners = [(0.0, 0.0), (0.0, out), (top, out), (top, 0.0)]
                    .map(|(high, z)| side.frame.at(at, high, z));
                let toward = side.frame.x * hand;
                Frame::panel(mesh, corners, toward, side.frame.z, self.stone);
            }
        }
    }

    /// The round window: a ring of stone hollowed towards the glass, twelve
    /// rays, an eight-sided ring and a square set on its corner.
    fn rose(&self, parts: &mut Parts) {
        const STEPS: u8 = 32;
        let rose = &self.measures.rose;
        let deep = 0.32;
        let on = |turn: f32, reach: f32, z: f32| {
            let (sin, cos) = sin_cos(turn);
            self.frame
                .at(rose.at.0 + reach * cos, rose.at.1 + reach * sin, z)
        };
        let centre = self.frame.at(rose.at.0, rose.at.1, -deep);
        let reach = rose.rim + 0.02;
        for step in 0..STEPS {
            let turns = [step, step + 1].map(|at| TAU * f32::from(at) / f32::from(STEPS));
            let [a, b] = turns;
            // From the square the slabs leave to the edge of the ring.
            let square = |turn: f32| {
                let (sin, cos) = sin_cos(turn);
                on(turn, reach / sin.abs().max(cos.abs()), 0.0)
            };
            let flat = [
                on(a, rose.rim, 0.0),
                on(b, rose.rim, 0.0),
                square(b),
                square(a),
            ];
            let z = self.frame.z;
            Frame::panel(&mut parts.stone, flat, z, self.frame.x, self.stone);
            for (outer, inner) in [
                ((rose.rim, 0.0), (rose.rim, 0.03)),
                ((rose.rim, 0.03), (rose.rim - 0.06, 0.03)),
                ((rose.rim - 0.06, 0.03), (rose.glass, -deep)),
            ] {
                let ring = [
                    on(a, outer.0, outer.1),
                    on(b, outer.0, outer.1),
                    on(b, inner.0, inner.1),
                    on(a, inner.0, inner.1),
                ];
                let out = (ring[0] - centre) * if outer.0 > inner.0 { 0.0 } else { 1.0 };
                let toward = out + self.frame.z * 0.5 + (centre - ring[0]) * 0.2;
                let tone = 0.94 + 0.05 * f32::from(step % 3);
                Frame::panel(
                    &mut parts.stone,
                    ring,
                    toward,
                    self.frame.z,
                    shade(self.stone, tone),
                );
            }
            let pane = [
                centre,
                on(a, rose.glass + 0.02, -deep),
                on(b, rose.glass + 0.02, -deep),
            ];
            facing(&mut parts.glass, pane, z, self.frame.x, 1.0, NIGHT);
        }
        let z = -deep + 0.05;
        let mut line = |from: Vec3, to: Vec3, thick: f32| {
            bar(&mut parts.paint, from, to, (thick, thick), 4, CREAM);
        };
        let ring = rose.glass * 0.5;
        for ray in 0..16_u8 {
            let turn = TAU * f32::from(ray) / 16.0;
            // The upright and the level one are double, and go to the middle.
            let main = ray % 4 == 0;
            let from = if main { rose.glass * 0.22 } else { ring };
            let shift = if main { 0.045 } else { 0.0 };
            let (sin, cos) = sin_cos(turn);
            let across = (Vec3::Y * cos - self.frame.x * sin) * shift;
            let (a, b) = (on(turn, from, z), on(turn, rose.glass, z));
            line(a + across, b + across, 0.022);
            if main {
                line(a - across, b - across, 0.022);
            }
        }
        for corner in 0..8_u8 {
            let turns = [corner, corner + 1].map(|at| TAU * (f32::from(at) + 0.5) / 8.0);
            line(on(turns[0], ring, z), on(turns[1], ring, z), 0.022);
        }
        for reach in [rose.glass * 0.26, rose.glass * 0.14] {
            for corner in 0..4_u8 {
                let turns = [corner, corner + 1].map(|at| TAU * f32::from(at) / 4.0);
                line(on(turns[0], reach, z), on(turns[1], reach, z), 0.022);
            }
        }
        for hand in [1.0_f32, 3.0, 5.0, 7.0] {
            let turn = TAU * hand / 8.0;
            line(on(turn, rose.glass * 0.18, z), on(turn, ring, z), 0.018);
        }
    }

    /// Under the window an empty shield of white marble, and over it a crown
    /// and two ribbons of black iron: no arms and no words on it.
    fn shield(&self, parts: &mut Parts) {
        let rose = &self.measures.rose;
        let x = rose.at.0 - 0.1;
        let top = rose.at.1 - rose.rim - 0.75;
        let at = self.frame.at(x, 0.0, 0.0);
        let outline = |part: f32| {
            [
                (-0.3 * part, top - 1.8 * (0.5 + 0.5 * part)),
                (0.3 * part, top - 1.8 * (0.5 + 0.5 * part)),
                (0.54 * part, top - 0.5),
                (0.47 * part, top - 0.05 - 0.04 / part),
                (-0.47 * part, top - 0.05 - 0.04 / part),
                (-0.54 * part, top - 0.5),
            ]
        };
        let ways = (self.frame.x, self.frame.z);
        let pale = [0.93, 0.92, 0.89, 1.0];
        let white = &mut parts.stone;
        crate::turned::plate(white, at, ways, &outline(1.0), 0.2, pale);
        let near = at + self.frame.z * 0.2;
        crate::turned::plate(white, near, ways, &outline(0.84), 0.05, pale);
        let point = |across: f32, up: f32| self.frame.at(x + across, top + up, 0.22);
        let iron = &mut parts.iron;
        let mut line = |path: &[Span], thick: f32| {
            for pair in path.windows(2) {
                let (a, b) = (point(pair[0].0, pair[0].1), point(pair[1].0, pair[1].1));
                bar(iron, a, b, (thick, thick), 5, IRON);
            }
        };
        // The crown: a band in the shape of a boat, with five points.
        line(
            &[(-0.46, 0.66), (-0.2, 0.56), (0.2, 0.56), (0.46, 0.66)],
            0.05,
        );
        line(
            &[(-0.52, 0.78), (-0.2, 0.68), (0.2, 0.68), (0.52, 0.78)],
            0.05,
        );
        for tooth in -2..=2_i8 {
            let across = f32::from(tooth) * 0.24;
            let foot = 0.68 + across.abs() * 0.18;
            line(&[(across, foot), (across * 1.06, foot + 0.18)], 0.045);
        }
        for hand in [-1.0_f32, 1.0] {
            let ribbon = [
                (0.02, 0.52),
                (0.3, 0.46),
                (0.62, 0.48),
                (0.7, 0.36),
                (0.45, 0.2),
                (0.55, 0.02),
                (0.72, -0.1),
                (0.6, -0.3),
                (0.66, -0.5),
            ]
            .map(|(across, up)| (across * hand, up));
            line(&ribbon, 0.04);
            line(&[(0.02 * hand, 0.5), (0.18 * hand, 0.0)], 0.04);
        }
    }

    /// The roof of the hall: a slope of copper over every side, up to the
    /// platform of the lantern, with ribs on the edges and seams between.
    fn roof(&self, parts: &mut Parts) {
        let heights = &self.measures.heights;
        let low = self.grown(GUTTER.0 - 0.04);
        let eave = heights.eaves + GUTTER.1 - 0.02;
        let lantern = &self.measures.lantern;
        let count = low.len();
        // Over every corner of the hall the slope ends on the ring around
        // the platform, in the direction that corner is seen from it.
        let reach = lantern.platform + 0.12;
        let high = |(x, z): Span| {
            let way =
                (Vec2::new(x, z) - Vec2::from(lantern.at)).normalize_or(Vec2::Y) * reach * 1.04;
            self.frame
                .at(lantern.at.0 + way.x, heights.roof, lantern.at.1 + way.y)
        };
        let foot = |(x, z): Span| self.frame.at(x, eave, z);
        for at in 0..count {
            let (a, b) = (low[at], low[(at + 1) % count]);
            let slope = [foot(a), foot(b), high(b), high(a)];
            let toward = Vec3::Y;
            let tone = 0.96 + 0.05 * f32::from((at % 3) as u8);
            crate::turned::face(&mut parts.copper, &slope, toward, shade(self.copper, tone));
            let rib = shade(self.copper, 0.72);
            let lift = Vec3::Y * 0.02;
            bar(
                &mut parts.copper,
                slope[0] + lift,
                slope[3] + lift,
                (0.05, 0.05),
                5,
                rib,
            );
            for part in [0.33, 0.67] {
                let (from, to) = (slope[0].lerp(slope[1], part), slope[3].lerp(slope[2], part));
                bar(
                    &mut parts.copper,
                    from + lift,
                    to + lift,
                    (0.02, 0.02),
                    4,
                    rib,
                );
            }
        }
    }
}

/// A box in a frame: `x`, `y` and `z` from where to where.
fn boxed(mesh: &mut MeshBuffer, frame: &Frame, (x, y, z): (Span, Span, Span), tint: Tint) {
    let base = frame.at(f32::midpoint(x.0, x.1), y.0, f32::midpoint(z.0, z.1));
    let size = Vec3::new(x.1 - x.0, y.1 - y.0, z.1 - z.0);
    mesh.slab(base, frame.x, size, Surface::Marble.tile_metres(), tint);
}

/// What is left of a rectangle outside a hole.
fn outside(x: Span, y: Span, hole: Option<(Span, Span)>) -> Vec<(Span, Span)> {
    let Some((across, up)) = hole else {
        return vec![(x, y)];
    };
    let within = (x.0.max(across.0), x.1.min(across.1));
    let level = (y.0.max(up.0), y.1.min(up.1));
    if within.0 >= within.1 || level.0 >= level.1 {
        return vec![(x, y)];
    }
    [
        ((x.0, within.0), y),
        ((within.1, x.1), y),
        (within, (y.0, level.0)),
        (within, (level.1, y.1)),
    ]
    .into_iter()
    .filter(|(x, y)| x.1 - x.0 > 1e-3 && y.1 - y.0 > 1e-3)
    .collect()
}

#[cfg(test)]
mod tests {
    use rimini_domain::church::example;

    use super::*;

    fn built() -> (Church, Chunk) {
        let church = Church::new(example()).expect("a church");
        let mut chunk = Chunk::default();
        build(&church, 7, &mut chunk);
        (church, chunk)
    }

    #[test]
    fn it_goes_from_the_ground_to_the_cross_and_costs_little() {
        let (_, chunk) = built();
        let heights: Vec<f32> = chunk
            .surfaces()
            .flat_map(|(_, mesh)| mesh.positions.iter().map(|point| point[1]))
            .collect();
        let top = heights.iter().copied().fold(0.0, f32::max);
        let low = heights.iter().copied().fold(1.0, f32::min);
        assert!((top - 36.2).abs() < 0.1 && low > -0.01, "{low} {top}");
        let count = chunk.triangle_count();
        assert!((2_000..18_000).contains(&count), "{count}");
    }

    #[test]
    fn its_walls_look_out_and_the_window_is_open_in_the_front() {
        let (church, chunk) = built();
        let centre = church.at((0.0, -7.9));
        let mut seen = 0;
        for (_, mesh) in chunk.surfaces() {
            for corners in mesh.indices.chunks(3) {
                let point = |at: u32| Vec3::from_array(mesh.positions[at as usize]);
                let [a, b, c] = [corners[0], corners[1], corners[2]].map(point);
                let middle = (a + b + c) / 3.0;
                let normal = (b - a).cross(c - b).normalize_or(Vec3::Y);
                let from = Vec2::new(middle.x, -middle.z) - centre;
                // The big slabs of the hall, above wings and porch.
                let wall = normal.y.abs() < 0.01 && (8.0..19.0).contains(&middle.y);
                let far = from.length() > 6.5;
                // Not the sides of the strips at the corners, a hand deep.
                let across = |one: Vec3, other: Vec3| (one - other).with_y(0.0).length();
                let far = far && across(a, b).max(across(b, c)) > 0.2;
                if wall && far && (b - a).cross(c - b).length() > 0.5 {
                    seen += 1;
                    let out = Vec2::new(normal.x, -normal.z).dot(from.normalize());
                    assert!(out > 0.7, "{middle} {normal}");
                }
            }
        }
        assert!(seen > 300, "{seen}");
        // Nothing of the wall stands before the glass of the window.
        let measures = church.measures();
        let eye = to_world(
            church.at((measures.rose.at.0 + 0.7, 0.0)),
            measures.rose.at.1 + 0.3,
        );
        let before = chunk.surfaces().any(|(_, mesh)| {
            mesh.positions.iter().any(|point| {
                let point = Vec3::from_array(*point);
                point.distance(eye) < 0.15
            })
        });
        assert!(!before);
    }

    #[test]
    fn a_hole_leaves_what_is_around_it() {
        let whole = |pieces: &[(Span, Span)]| -> f32 {
            pieces.iter().map(|(x, y)| (x.1 - x.0) * (y.1 - y.0)).sum()
        };
        let hole = Some(((1.0, 3.0), (1.0, 3.0)));
        assert_eq!(outside((4.0, 5.0), (0.0, 1.0), hole).len(), 1);
        assert!((whole(&outside((0.0, 4.0), (0.0, 4.0), hole)) - 12.0).abs() < 1e-5);
        assert_eq!(outside((1.5, 2.0), (1.5, 2.0), hole), []);
    }
}
