//! Old masonry as it is today (`rimini_domain::old_wall`): every brick is
//! one, with its length, its colour and how far it stands out, laid course by
//! course inside the outline of its wall, so that a broken top ends brick by
//! brick; the pebbles of a core laid bare are one by one too; the stones of
//! an arch have the outline somebody drew on a photograph.
//!
//! Nothing here is a picture repeated: a wall like this is the only one in
//! town, and one looks at it from a step away.

mod bricks;
mod rubble;
mod stones;

use glam::{Vec2, Vec3};
use rimini_domain::math::to_world;
use rimini_domain::matter::Matter;
use rimini_domain::old_wall::{
    Dressing, Mass, OldWall, Sample, Shade, Side, Span, StoneKind, across, without,
};
use rimini_domain::rng::DetRng;

use crate::plan::{Region, grown};

use crate::mesh::{Chunk, MeshBuffer, Surface, Tint};
use crate::patina::noise::noise;
use crate::shrubs::wild;

/// A course of bricks with its joint, in metres: counted on a photograph of
/// Porta Galliana (and the same on the walls of the castle and the arch).
const COURSE: f32 = 0.071;
/// How near a stone or another body must be to a face to cover it.
const AGAINST: f32 = 0.04;
/// How far behind a stone the mortar beside it goes on, and how far under a
/// broken body the bricks behind it do: an outline is never what a course is.
const UNDER_IT: (f32, f32) = (0.07, 0.05);
/// How much darker a part of a face is for each metre it lies back.
const RECESS: f32 = 2.8;
/// How near the place of a colour one has to be for it to count whole.
const NEAR: f32 = 0.55;

/// The colour of something so many times as light and as warm.
fn toned(tint: Tint, shade: Shade) -> Tint {
    let warm = shade.warm.sqrt();
    let part = [tint[0] * warm, tint[1], tint[2] / warm].map(|part| part * shade.light);
    // More than all the light there is: lowered whole, or a red turns pink.
    let over = part.into_iter().fold(1.0, f32::max);
    let [red, green, blue] = part.map(|part| part / over);
    [red, green, blue, tint[3]]
}

/// Two shades one over the other.
fn over(one: Shade, other: Shade) -> Shade {
    Shade {
        light: one.light * other.light,
        warm: one.warm * other.warm,
    }
}

/// Whether a body is a core that lost its faces: its outline is as it broke.
fn broken(mass: &Mass) -> bool {
    [mass.front, mass.back]
        .iter()
        .all(|dressing| *dressing != Dressing::Bricks)
        && mass.edges == Dressing::Rough
}

/// Something against a face: nothing of the face is seen behind it.
struct Cover {
    outline: Vec<Vec2>,
    kind: Covering,
}

/// What covers a face, by how its outline is to be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Covering {
    /// A dressed stone: mortar around it, and a little behind it.
    Stone,
    /// A body laid by courses, or plastered: as it was drawn.
    Laid,
    /// A core that broke: what is behind it begins inside its edge.
    Broken,
}

impl Cover {
    /// What it hides of a course, seen by its bricks or by their `mortar`.
    fn across(&self, y: f32, mortar: bool) -> Vec<Span> {
        let inside = match self.kind {
            Covering::Laid => return across(&self.outline, y),
            Covering::Stone if !mortar => return across(&self.outline, y),
            Covering::Stone => (across(&self.outline, y), UNDER_IT.0),
            Covering::Broken => {
                let [low, high] = [-0.6, 0.6].map(|part| across(&self.outline, y + part * COURSE));
                (without(&low, &without(&low, &high)), UNDER_IT.1)
            }
        };
        let (spans, by) = inside;
        let spans = spans.into_iter().map(|(from, to)| (from + by, to - by));
        spans.filter(|(from, to)| to - from > 0.01).collect()
    }

    /// The same on the face as a whole, for what is not laid by courses.
    fn regions(&self) -> Vec<Region> {
        let whole = vec![self.outline.iter().map(Vec2::to_array).collect()];
        match self.kind {
            Covering::Laid => vec![whole],
            Covering::Stone => grown(&[whole], -UNDER_IT.0 * 0.5),
            Covering::Broken => grown(&[whole], -UNDER_IT.1),
        }
    }
}

/// One face of a body: the plane it is in, seen from the side it looks to.
struct Face<'a> {
    wall: &'a OldWall,
    mass: &'a Mass,
    side: Side,
    /// Where its plane is, out of the front of the wall.
    plane: f32,
    seed: u64,
}

/// A stretch of a course: from where to where, how far out it stands.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Run {
    span: Span,
    by: f32,
}

impl<'a> Face<'a> {
    fn new(wall: &'a OldWall, mass: &'a Mass, side: Side, seed: u64) -> Self {
        let plane = match side {
            Side::Front => mass.depth.0,
            Side::Back => mass.depth.1,
        };
        Self {
            wall,
            mass,
            side,
            plane,
            seed,
        }
    }

    /// One for a face that looks to the front, minus one for the other.
    fn sign(&self) -> f32 {
        match self.side {
            Side::Front => 1.0,
            Side::Back => -1.0,
        }
    }

    /// A point of the face, so far out of its plane.
    fn at(&self, x: f32, y: f32, out: f32) -> Vec3 {
        to_world(self.wall.place(x, self.plane + self.sign() * out), y)
    }

    fn normal(&self) -> Vec3 {
        to_world(self.wall.towards(), 0.0) * self.sign()
    }

    /// The direction along the wall, to the right of who looks at the face.
    fn right(&self) -> Vec3 {
        to_world(self.wall.along(), 0.0) * self.sign()
    }

    /// Three corners told as if one looked at the front, as this face has
    /// them.
    fn wound(&self, [a, b, c]: [usize; 3]) -> [usize; 3] {
        match self.side {
            Side::Front => [a, b, c],
            Side::Back => [a, c, b],
        }
    }

    /// The colour of the bricks at a place: darker where the face lies back,
    /// for less of the sky is seen from there.
    fn shade(&self, x: f32, y: f32) -> Shade {
        let read = self.wall.samples().iter();
        let read = read.filter(|sample| sample.side == self.side);
        self.lit(
            x,
            y,
            over(self.mass.shade, blended(read, Vec2::new(x, y), self.seed)),
        )
    }

    /// The colour of what is no brick: nobody read those places for it.
    fn plain(&self, x: f32, y: f32) -> Shade {
        self.lit(
            x,
            y,
            over(
                self.mass.shade,
                blended([].iter(), Vec2::new(x, y), self.seed),
            ),
        )
    }

    /// A colour in the light of its place.
    fn lit(&self, x: f32, y: f32, seen: Shade) -> Shade {
        let back = (self.relief(x, y) * RECESS).clamp(-0.45, 0.0);
        Shade {
            light: seen.light * (1.0 + back),
            ..seen
        }
    }

    /// The outlines of the stones and of the bodies that cover it.
    fn covers(&self) -> Vec<Cover> {
        let just_out = self.plane + self.sign() * AGAINST;
        let just_in = self.plane - self.sign() * AGAINST;
        let holds = |(front, back): (f32, f32), out: f32| back < out && out < front;
        let wall = self.wall;
        let stones = wall.stones().iter();
        let stones = stones.filter(move |stone| holds(stone.depth, just_in));
        let bodies = wall
            .masses()
            .iter()
            .filter(move |body| !std::ptr::eq(*body, self.mass) && holds(body.depth, just_out));
        let stones = stones.map(|stone| Cover {
            outline: stone.outline.clone(),
            kind: Covering::Stone,
        });
        let bodies = bodies.map(|body| {
            let (outline, kind) = if broken(body) {
                (rubble::ragged(&body.outline), Covering::Broken)
            } else {
                (body.outline.clone(), Covering::Laid)
            };
            Cover { outline, kind }
        });
        stones.chain(bodies).collect()
    }

    /// The holes one sees in it: as wide as they are, as high as the courses
    /// they take.
    fn holes(&self) -> Vec<Pit> {
        let wall = self.wall;
        let holes = wall.holes().iter();
        holes
            .filter(|hole| hole.side == self.side || hole.deep.is_none())
            .map(|hole| {
                let points = hole.outline.iter();
                let (low, high) = points.fold(
                    (Vec2::splat(f32::INFINITY), Vec2::splat(f32::NEG_INFINITY)),
                    |(low, high), point| (low.min(*point), high.max(*point)),
                );
                let foot = (low.y / COURSE).round() * COURSE;
                let courses = ((high.y - low.y) / COURSE).round().max(1.0);
                Pit {
                    across: (low.x, high.x),
                    up: (foot, foot + courses * COURSE),
                    deep: hole.deep,
                }
            })
            .filter(|pit| {
                let (x, y) = pit.middle();
                let within = |(from, to): &Span| (*from..=*to).contains(&x);
                across(&self.mass.outline, y).iter().any(within)
            })
            .collect()
    }

    /// How far out the face stands at a place.
    fn relief(&self, x: f32, y: f32) -> f32 {
        let reliefs = self.wall.reliefs().iter().rev();
        let found = reliefs
            .filter(|relief| relief.side == self.side)
            .find(|relief| {
                let spans = across(&relief.outline, y);
                spans.iter().any(|(from, to)| (*from..*to).contains(&x))
            });
        found.map_or(0.0, |relief| relief.by)
    }

    /// The stretches of the course at a height, each as far out as it is: of
    /// its bricks, or of the mortar behind them.
    fn runs(&self, y: f32, (covers, mortar): (&[Cover], bool), pits: &[Pit]) -> Vec<Run> {
        let solid = body_at(self.wall, self.mass, y);
        let taken: Vec<Span> = covers
            .iter()
            .flat_map(|cover| cover.across(y, mortar))
            .chain(pits.iter().filter(|pit| pit.is_at(y)).map(|pit| pit.across))
            .collect();
        let mut runs = Vec::new();
        let steps: Vec<f32> = self
            .wall
            .reliefs()
            .iter()
            .filter(|relief| relief.side == self.side)
            .flat_map(|relief| across(&relief.outline, y))
            .flat_map(|(from, to)| [from, to])
            .collect();
        for (from, to) in without(&solid, &taken) {
            let mut cuts = vec![from, to];
            cuts.extend(steps.iter().filter(|cut| (from..to).contains(*cut)));
            cuts.sort_by(f32::total_cmp);
            cuts.dedup();
            runs.extend(cuts.windows(2).map(|pair| Run {
                span: (pair[0], pair[1]),
                by: self.relief(pair[0].midpoint(pair[1]), y),
            }));
        }
        runs
    }

    /// A flat piece of the face, or of something that stands on it: corners
    /// told counter-clockwise as if one looked at the front.
    fn quad(
        &self,
        mesh: &mut MeshBuffer,
        corners: [Vec3; 4],
        (tile, from): (f32, Vec2),
        tint: Tint,
    ) {
        let corners = match self.side {
            Side::Front => corners,
            Side::Back => [corners[1], corners[0], corners[3], corners[2]],
        };
        let along = corners[1] - corners[0];
        let up = corners[3] - corners[0];
        let (long, high) = (along.length(), up.length());
        let uvs = [(0.0, 0.0), (long, 0.0), (long, -high), (0.0, -high)];
        let uvs = uvs.map(|(u, v)| Vec2::new(u, v) / tile + from);
        mesh.quad(corners, uvs, tint);
    }
}

/// A hole as it is drawn: a box as wide as told, a few courses high.
#[derive(Debug, Clone, Copy)]
struct Pit {
    across: Span,
    up: Span,
    deep: Option<f32>,
}

impl Pit {
    fn middle(&self) -> (f32, f32) {
        (
            self.across.0.midpoint(self.across.1),
            self.up.0.midpoint(self.up.1),
        )
    }

    fn is_at(&self, y: f32) -> bool {
        (self.up.0..self.up.1).contains(&y)
    }
}

/// The stretches of a body at a height, without what is cut through it.
fn body_at(wall: &OldWall, mass: &Mass, y: f32) -> Vec<Span> {
    let openings = wall.openings().iter();
    let open: Vec<Span> = openings.flat_map(|outline| across(outline, y)).collect();
    without(&across(&mass.outline, y), &open)
}

/// The colour between the places where somebody read one.
fn blended<'s>(samples: impl Iterator<Item = &'s Sample>, at: Vec2, seed: u64) -> Shade {
    // Far from all of them a wall is as it is.
    let (mut light, mut warm, mut all) = (0.02, 0.02, 0.02);
    for sample in samples {
        let far = sample.at.distance_squared(at) / (NEAR * NEAR);
        let counts = 1.0 / (0.1 + far * far);
        light += sample.shade.light * counts;
        warm += sample.shade.warm * counts;
        all += counts;
    }
    let uneven = noise(seed, Vec3::new(at.x, at.y, 0.0), 0.6) - 0.5;
    Shade {
        light: light / all * (1.0 + 0.16 * uneven),
        warm: warm / all,
    }
}

/// The meshes an old wall is made of.
#[derive(Default)]
struct Heap {
    brick: MeshBuffer,
    mortar: MeshBuffer,
    stone: MeshBuffer,
    plaster: MeshBuffer,
    /// The bricks of a picture.
    far: MeshBuffer,
}

/// Builds an old wall, its level at nought.
pub(crate) fn old_wall(wall: &OldWall, chunk: &mut Chunk) {
    let mut heap = Heap::default();
    let mut rng = DetRng::new(wall.id().0 ^ 0x4F4C_4457);
    for mass in wall.masses() {
        for (side, dressing) in [(Side::Front, mass.front), (Side::Back, mass.back)] {
            let seed = u64::from(rng.next_u32());
            let face = Face::new(wall, mass, side, seed);
            match dressing {
                Dressing::Bricks => bricks::face(&face, &mut rng, &mut heap),
                Dressing::Pebbles | Dressing::Rough | Dressing::Coursed | Dressing::Plaster => {
                    rubble::face(&face, dressing, &mut rng, &mut heap);
                }
                Dressing::Far => bricks::far(&face, &mut heap.far),
                Dressing::Hidden => {}
            }
        }
        bricks::edges(wall, mass, &mut rng, &mut heap);
        if broken(mass) {
            let [front, back] =
                [Side::Front, Side::Back].map(|side| Face::new(wall, mass, side, wall.id().0));
            rubble::edges(&front, &back, &mut rng, &mut heap);
        }
    }
    for stone in wall.stones() {
        match stone.kind {
            StoneKind::Sandstone => stones::stone(wall, stone, &mut rng, &mut heap.stone),
            StoneKind::Brick => bricks::on_its_own(wall, stone, &mut rng, &mut heap.brick),
        }
    }
    for tuft in wall.tufts() {
        let at = to_world(wall.place(tuft.at.x, tuft.out), tuft.at.y);
        let seed = u64::from(rng.next_u32());
        wild(at, tuft.size, tuft.colour, seed, chunk);
    }
    stones::joints(wall, &mut heap.mortar);
    for (surface, matter, mesh) in [
        (Surface::Worn, Matter::Brick, &heap.brick),
        (Surface::Worn, Matter::Brick, &heap.mortar),
        (Surface::Worn, Matter::Stone, &heap.stone),
        (Surface::Plaster, Matter::Plaster, &heap.plaster),
        (Surface::OldBrick, Matter::Brick, &heap.far),
    ] {
        if mesh.triangle_count() > 0 {
            chunk.made_of(surface, matter).append(mesh);
        }
    }
}

#[cfg(test)]
mod tests {
    use rimini_domain::old_wall::fixtures::old_gate;

    use super::*;

    fn built() -> Chunk {
        let wall = OldWall::new(old_gate(Vec2::new(4.0, 7.0), 2.0)).expect("a wall");
        let mut chunk = Chunk::default();
        old_wall(&wall, &mut chunk);
        chunk
    }

    #[test]
    fn it_is_always_the_same_and_costs_what_its_bricks_cost() {
        let (one, other) = (built(), built());
        assert_eq!(one, other);
        let triangles = one.triangle_count();
        assert!((4_000..20_000).contains(&triangles), "{triangles}");
    }

    #[test]
    fn nothing_hangs_in_the_arch_or_over_the_broken_top() {
        let chunk = built();
        for (_, mesh) in chunk.surfaces() {
            for point in &mesh.positions {
                let (x, y) = (point[0] - 4.0, point[1]);
                let under = x.abs() < 0.93 && y < 1.75;
                let over = x.abs() < 0.5 && y > 3.5;
                assert!(!under && !over, "{x} {y}");
                assert!(x.abs() < 3.05 && (-0.45..4.1).contains(&y), "{x} {y}");
            }
        }
    }

    #[test]
    fn every_triangle_looks_the_way_its_light_does() {
        for (_, mesh) in built().surfaces() {
            for corner in mesh.indices.chunks(3) {
                let point = |at: usize| Vec3::from_array(mesh.positions[corner[at] as usize]);
                let normal = (point(1) - point(0)).cross(point(2) - point(0));
                let stored = Vec3::from_array(mesh.normals[corner[0] as usize]);
                assert!(
                    normal.length() < 1e-7 || normal.normalize().dot(stored) > 0.0,
                    "{normal} {stored}"
                );
            }
        }
    }

    #[test]
    fn no_two_bricks_are_the_same_and_the_low_ones_are_paler() {
        let chunk = built();
        let bricks = chunk
            .pieces()
            .find(|(surface, matter, _)| (*surface, *matter) == (Surface::Worn, Matter::Brick))
            .expect("bricks")
            .2;
        let light = |low: bool| {
            let points = bricks.positions.iter().zip(&bricks.colours);
            let here = points.filter(|(at, _)| at[0] < 2.5 && (at[1] < 0.7) == low && at[2] > -7.2);
            let (sum, count) = here.fold((0.0, 0.0_f32), |(sum, count), (_, tint)| {
                (sum + tint[1], count + 1.0)
            });
            sum / count.max(1.0)
        };
        assert!(
            light(true) > light(false) * 1.2,
            "{} {}",
            light(true),
            light(false)
        );
        let mut tints: Vec<u32> = bricks
            .colours
            .iter()
            .map(|tint| tint[0].to_bits())
            .collect();
        tints.sort_unstable();
        tints.dedup();
        assert!(tints.len() > 400, "{}", tints.len());
    }
}
