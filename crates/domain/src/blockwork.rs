//! A Roman arch that lost the wall around it and stands alone: nothing but
//! its blocks, each with the shape and the shade somebody read on a
//! photograph. Porta Montanara at Rimini is one: a double ring of
//! voussoirs on two piers whose courses end in steps.
//!
//! Everything is told as one sees it from outside the town: across from
//! the axis of the opening (to the right is positive) and up from the
//! ground at the foot of the piers, in metres.

use glam::Vec2;

use crate::city::{Arch, ElementError, ElementId};
use crate::floor::Reach;
use crate::gate::Body;
use crate::shape::Polygon;

/// The fewest and the most blocks a face is made of.
pub const BLOCKS: (usize, usize) = (12, 200);
/// The most stones on the ground at the feet of the piers.
pub const MOST_GUARDS: usize = 8;
/// The most slabs of a street in a gate, how far from its middle one may
/// lie, and how much it may rise for each metre.
pub const MOST_SLABS: usize = 40;
const FARTHEST_SLAB: f32 = 8.0;
const STEEPEST_SLAB: f32 = 0.08;
/// The smallest and the largest face of a block, in square metres.
const FACE: (f32, f32) = (0.004, 2.5);
/// How far into the opening the corner of a worn block may come.
const INTO: f32 = 0.12;
/// Two courses that end this close to each other end together.
const SAME_END: f32 = 0.2;

/// One block of a face: what is seen of it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Block {
    /// Its four corners, counter-clockwise as one sees them from outside.
    pub corners: [Vec2; 4],
    /// How light the stone is towards each corner, against the average of
    /// the gate: half is a dark crust, one and a half is clean stone.
    pub tones: [f32; 4],
    /// How warm it is against the average: more is redder, less is greyer.
    pub warm: f32,
}

impl Block {
    /// The middle of its face.
    pub fn middle(&self) -> Vec2 {
        self.corners.iter().sum::<Vec2>() / 4.0
    }

    /// Whether a point of the face is on it.
    pub fn covers(&self, point: Vec2) -> bool {
        self.sides()
            .all(|(from, to)| (to - from).perp_dot(point - from) >= 0.0)
    }

    /// Its four sides, each from one corner to the next.
    pub fn sides(&self) -> impl Iterator<Item = (Vec2, Vec2)> + '_ {
        (0..4).map(|side| (self.corners[side], self.corners[(side + 1) % 4]))
    }

    /// Twice the area of its face, positive when its corners turn
    /// counter-clockwise.
    fn turning(&self) -> f32 {
        self.sides().map(|(from, to)| from.perp_dot(to)).sum()
    }

    /// The same block with its corners counter-clockwise, if it is a block:
    /// four corners that never turn back.
    fn checked(mut self) -> Option<Self> {
        let finite = self.corners.iter().all(|corner| corner.is_finite())
            && self.tones.iter().all(|tone| (0.1..=2.5).contains(tone))
            && (0.4..=2.0).contains(&self.warm);
        if !finite {
            return None;
        }
        if self.turning() < 0.0 {
            self.corners.reverse();
            self.tones.reverse();
        }
        let convex = (0..4).all(|at| {
            let [a, b, c] = [0, 1, 2].map(|step| self.corners[(at + step) % 4]);
            (b - a).perp_dot(c - b) > 0.0
        });
        (convex && (FACE.0..=FACE.1).contains(&(self.turning() * 0.5))).then_some(self)
    }
}

/// A rough stone on the ground at the foot of a pier: what kept the wheels
/// off the corners.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Guard {
    /// Its left and right edge.
    pub across: (f32, f32),
    /// Where it begins and ends through the gate, from the middle of its
    /// thickness towards the outside.
    pub out: (f32, f32),
    /// How high it is.
    pub height: f32,
}

/// A great slab of the Roman street that goes through the gate: a stone of
/// its own, with its outline, a hand over the ground, never quite level.
#[derive(Debug, Clone, PartialEq)]
pub struct Slab {
    /// Its corners: across the gate, and from the middle of its thickness
    /// towards the outside.
    pub outline: Vec<Vec2>,
    /// How high its top is in the middle, from the ground under it.
    pub height: f32,
    /// How much its top rises for each metre across and outwards.
    pub tilt: Vec2,
    /// How light and how warm it is, as a [`Block`].
    pub tone: f32,
    /// See `tone`.
    pub warm: f32,
}

impl Slab {
    /// The middle of its outline.
    pub fn middle(&self) -> Vec2 {
        self.outline.iter().sum::<Vec2>() / self.outline.len().max(1) as f32
    }

    /// Whether it is a slab: an outline on the ground near the gate, low,
    /// and nearly level.
    fn is_sound(&self) -> bool {
        let near = |corner: &Vec2| corner.is_finite() && corner.length() < FARTHEST_SLAB;
        (3..=32).contains(&self.outline.len())
            && self.outline.iter().all(near)
            && Polygon::plan(self.outline.iter().copied()).is_ok()
            && (0.01..=0.3).contains(&self.height)
            && self.tilt.length() <= STEEPEST_SLAB
            && (0.1..=2.5).contains(&self.tone)
            && (0.4..=2.0).contains(&self.warm)
    }
}

/// What is known of the blocks before it is checked.
#[derive(Debug, Clone, PartialEq)]
pub struct BlockworkSpec {
    /// The face that looks out of town.
    pub outer: Vec<Block>,
    /// The face that looks into town, told from outside like the other.
    pub inner: Vec<Block>,
    /// The stones at the feet of the piers.
    pub guards: Vec<Guard>,
    /// The slabs of the Roman street in it.
    pub slabs: Vec<Slab>,
}

/// An arch block by block: every block is one, none is in the opening or
/// on top of another, and each pier reaches the ground.
#[derive(Debug, Clone, PartialEq)]
pub struct Blockwork {
    outer: Vec<Block>,
    inner: Vec<Block>,
    guards: Vec<Guard>,
    slabs: Vec<Slab>,
    springing: f32,
    radius: f32,
}

impl Blockwork {
    /// Checks the blocks against the arch they make.
    pub fn new(id: ElementId, spec: &BlockworkSpec, body: Body) -> Result<Self, ElementError> {
        let problem = |problem| Err(ElementError::Monument { id, problem });
        let radius = body.opening_width * 0.5;
        let springing = body.opening_height - radius;
        let mut faces = Vec::with_capacity(2);
        for face in [&spec.outer, &spec.inner] {
            if !(BLOCKS.0..=BLOCKS.1).contains(&face.len()) {
                return problem("a face of a gate is made of 12 to 200 blocks");
            }
            let Some(blocks) = face
                .iter()
                .map(|block| block.checked())
                .collect::<Option<Vec<Block>>>()
            else {
                return problem("a block has four corners, in order, and a shade");
            };
            let half = body.width * 0.5 + 0.05;
            let within = |corner: &Vec2| {
                corner.x.abs() <= half && (-0.05..=body.height + 0.05).contains(&corner.y)
            };
            if !blocks.iter().flat_map(|b| &b.corners).all(within) {
                return problem("the blocks are as wide and as high as the gate at most");
            }
            let open = |corner: &Vec2| {
                let from_axis = Vec2::new(corner.x, (corner.y - springing).max(0.0)).length();
                from_axis < radius - INTO
            };
            if blocks.iter().flat_map(|b| &b.corners).any(open) {
                return problem("no block stands in the opening");
            }
            let covered = blocks.iter().enumerate().any(|(at, block)| {
                let middle = block.middle();
                blocks
                    .iter()
                    .enumerate()
                    .any(|(other, block)| other != at && block.covers(middle))
            });
            if covered {
                return problem("no block lies on another");
            }
            for side in [-1.0, 1.0] {
                let stands = |b: &Block| {
                    b.middle().x * side > radius && b.corners.iter().any(|c| c.y < 0.05)
                };
                if !blocks.iter().any(stands) {
                    return problem("each pier stands on the ground");
                }
            }
            faces.push(blocks);
        }
        let near = |guard: &Guard| {
            guard.across.0 < guard.across.1
                && guard.out.0 < guard.out.1
                && guard.across.0.abs().max(guard.across.1.abs()) <= body.width * 0.5 + 1.0
                && guard.out.0.abs().max(guard.out.1.abs()) <= body.depth * 0.5 + 1.0
                && (0.05..=1.2).contains(&guard.height)
        };
        if spec.guards.len() > MOST_GUARDS || !spec.guards.iter().all(near) {
            return problem("the stones at its feet are low, and near it");
        }
        if spec.slabs.len() > MOST_SLABS || !spec.slabs.iter().all(Slab::is_sound) {
            return problem("a slab of its street lies low and nearly level, near it");
        }
        let (Some(inner), Some(outer)) = (faces.pop(), faces.pop()) else {
            return problem("a gate has two faces");
        };
        Ok(Self {
            outer,
            inner,
            guards: spec.guards.clone(),
            slabs: spec.slabs.clone(),
            springing,
            radius,
        })
    }

    /// The blocks of the face that looks out of town.
    pub fn outer(&self) -> &[Block] {
        &self.outer
    }

    /// The blocks of the face that looks into town, told from outside.
    pub fn inner(&self) -> &[Block] {
        &self.inner
    }

    /// The stones at the feet of the piers.
    pub fn guards(&self) -> &[Guard] {
        &self.guards
    }

    /// The slabs of the Roman street that goes through it.
    pub fn slabs(&self) -> &[Slab] {
        &self.slabs
    }

    /// Where a place told from the middle of the gate, across it and towards
    /// the outside, is on the plan.
    pub fn place(arch: &Arch, at: Vec2) -> Vec2 {
        arch.centre() + arch.across() * at.x - arch.through() * at.y
    }

    /// What carries whoever walks on the slabs: the plan of each, its middle
    /// and how high it is from the ground there.
    pub(crate) fn treads(&self, arch: &Arch) -> Vec<(Vec<Vec2>, Vec2, f32)> {
        let slabs = self.slabs.iter();
        slabs
            .map(|slab| {
                let outline = slab.outline.iter();
                let plan = outline.map(|corner| Self::place(arch, *corner)).collect();
                (plan, Self::place(arch, slab.middle()), slab.height)
            })
            .collect()
    }

    /// Where the arch springs.
    pub fn springing(&self) -> f32 {
        self.springing
    }

    /// Whether a side of a block is towards the opening: the jambs and the
    /// inside of the arch, where the rain does not wash.
    pub fn faces_the_opening(&self, (from, to): (Vec2, Vec2)) -> bool {
        let middle = from.midpoint(to);
        let above = (middle.y - self.springing).max(0.0);
        (Vec2::new(middle.x, above).length() - self.radius).abs() < 0.1
    }

    /// The steps of a pier, from the ground up: how far from the axis its
    /// courses reach, and between which heights.
    pub fn steps(&self, on_the_right: bool) -> Vec<(f32, f32, f32)> {
        let side = if on_the_right { 1.0 } else { -1.0 };
        // How far each course reaches: at the height of the middle of each
        // block, the farthest corner of the blocks that are there.
        let mut courses: Vec<(f32, f32)> = self
            .outer
            .iter()
            .chain(&self.inner)
            .filter(|block| block.middle().x * side > self.radius)
            .map(|block| {
                let top = block.corners.iter().map(|c| c.y).fold(0.0, f32::max);
                let far = block.corners.iter().map(|c| c.x * side).fold(0.0, f32::max);
                (far, top)
            })
            .collect();
        // The farther a block, the lower the step it stands on: walking in
        // from the end, a step begins where a block rises over all before.
        courses.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut steps: Vec<(f32, f32, f32)> = Vec::new();
        for (far, top) in courses {
            match steps.last_mut() {
                None => steps.push((far, 0.0, top)),
                Some(last) if top <= last.2 => {}
                Some(last) if last.0 - far < SAME_END => last.2 = top,
                Some(last) => {
                    let foot = last.2;
                    steps.push((far, foot, top));
                }
            }
        }
        steps
    }

    /// What of the gate stops a body: the plans of its piers, step by step,
    /// and of the stones at their feet, each between two heights.
    pub(crate) fn solids(&self, arch: &Arch) -> Vec<(Vec<Vec2>, Option<Reach>)> {
        let at =
            |across: f32, out: f32| arch.centre() + arch.across() * across - arch.through() * out;
        let plan =
            |(a, b): (f32, f32), (c, d): (f32, f32)| vec![at(a, c), at(b, c), at(b, d), at(a, d)];
        let deep = arch.depth() * 0.5;
        let mut solids = Vec::new();
        for on_the_right in [false, true] {
            let side = if on_the_right { 1.0 } else { -1.0 };
            for (far, foot, top) in self.steps(on_the_right) {
                let reach = if foot > 0.0 {
                    Reach::between(foot, top)
                } else {
                    Some(Reach::from_the_ground(top))
                };
                let across = (self.radius * side, far * side);
                solids.push((plan(across, (-deep, deep)), reach));
            }
        }
        for guard in &self.guards {
            let reach = Some(Reach::from_the_ground(guard.height));
            solids.push((plan(guard.across, guard.out), reach));
        }
        solids
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;

    fn body() -> Body {
        Body {
            width: 8.4,
            depth: 2.15,
            height: 5.7,
            opening_width: 3.45,
            opening_height: 4.7,
        }
    }

    fn built(spec: &BlockworkSpec) -> Result<Blockwork, ElementError> {
        Blockwork::new(ElementId(1), spec, body())
    }

    #[test]
    fn a_gate_of_blocks_keeps_every_block_with_its_corners_in_order() {
        let gate = built(&fixtures::bare_gate()).expect("a gate");
        assert_eq!(gate.outer().len(), fixtures::bare_gate().outer.len());
        for block in gate.outer().iter().chain(gate.inner()) {
            assert!(block.turning() > 0.0 && block.covers(block.middle()));
        }
        assert!((gate.springing() - 2.975).abs() < 1e-4);
        // The side of a jamb looks into the opening, the end of a pier does not.
        let jamb = (Vec2::new(1.725, 0.5), Vec2::new(1.725, 1.0));
        let end = (Vec2::new(4.2, 0.5), Vec2::new(4.2, 1.0));
        assert!(gate.faces_the_opening(jamb) && !gate.faces_the_opening(end));
    }

    #[test]
    fn a_pier_goes_down_in_steps_towards_its_end() {
        let gate = built(&fixtures::bare_gate()).expect("a gate");
        for right in [false, true] {
            let steps = gate.steps(right);
            assert!(steps.len() >= 2, "{steps:?}");
            assert!(steps[0].1.abs() < 1e-6, "it begins on the ground");
            for pair in steps.windows(2) {
                assert!(
                    pair[1].0 < pair[0].0 - 0.19,
                    "each step is nearer: {steps:?}"
                );
                assert!((pair[1].1 - pair[0].2).abs() < 1e-6, "one on the other");
            }
        }
        // The pier on the right is the longer one.
        assert!(gate.steps(true)[0].0 > gate.steps(false)[0].0);
    }

    #[test]
    fn blocks_that_make_no_gate_are_refused() {
        let good = fixtures::bare_gate();
        let broken: [fn(&mut BlockworkSpec); 9] = [
            |spec| spec.outer.truncate(5),
            |spec| spec.outer[0].tones[1] = f32::NAN,
            |spec| spec.inner[0].corners.swap(0, 1),
            |spec| spec.outer[3].corners[0].x = 20.0,
            |spec| spec.inner[2] = spec.inner[1],
            |spec| {
                for corner in &mut spec.outer[0].corners {
                    corner.x *= 0.2;
                }
            },
            |spec| spec.guards[0].height = 9.0,
            |spec| spec.slabs[0].height = 0.9,
            |spec| spec.slabs[0].outline.truncate(2),
        ];
        for (at, broken) in broken.iter().enumerate() {
            let mut spec = good.clone();
            broken(&mut spec);
            assert!(built(&spec).is_err(), "number {at}");
        }
        // A pier that hangs in the air is no pier.
        let mut spec = good;
        spec.outer.retain(|block| block.middle().y > 0.5);
        assert!(built(&spec).is_err());
    }
}
