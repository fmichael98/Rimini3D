//! Looking straight ahead at what is drawn: from a place outside a face,
//! level, at several heights one over the other. A sheet shows on one side
//! only, so what counts is a triangle that turns its face to who looks.

use std::collections::HashMap;

use glam::Vec2;
use rimini_domain::matter::Matter;

use super::{Drawn, cell_of};
use crate::mesh::World;

/// No more looks one over the other than this.
pub(super) const MOST: usize = 60;

/// Some looks from one place, one over the other.
#[derive(Debug, Clone, Copy)]
pub(super) struct Gaze {
    /// Where one looks from, on the plan.
    pub(super) from: Vec2,
    /// Which way (a unit vector).
    pub(super) ahead: Vec2,
    /// How far one looks, in metres.
    pub(super) reach: f32,
    /// How high the lowest look is, and how far apart they are.
    pub(super) low: f32,
    /// See [`Self::low`].
    pub(super) every: f32,
    /// Which of them are taken, one bit each from the lowest.
    pub(super) asked: u64,
    /// Which of them met something.
    pub(super) seen: u64,
}

impl Gaze {
    /// How high one of its looks is.
    pub(super) fn height(&self, place: usize) -> f32 {
        self.low + place as f32 * self.every
    }

    /// The looks that were taken and met nothing, from the lowest.
    pub(super) fn open(&self) -> impl Iterator<Item = usize> + use<> {
        let open = self.asked & !self.seen;
        (0..MOST).filter(move |place| open & (1 << place) != 0)
    }

    /// Lets a triangle be seen, if it shows its face.
    fn meet(&mut self, drawn: &Drawn) {
        if self.sees_the_face_of(drawn) {
            self.seen |= self.crossed(drawn, |_, _| ());
        }
    }

    /// Whether a triangle turns its face to who looks.
    fn sees_the_face_of(&self, drawn: &Drawn) -> bool {
        let [a, b, c] = drawn.corners;
        let normal = (b - a).cross(c - a);
        Vec2::new(normal.x, -normal.z).dot(self.ahead) < -1e-6
    }

    /// The looks a triangle stands in the way of, whichever way it turns, one
    /// bit each; `at` is told of every one, and how far away it is met.
    fn crossed(&self, drawn: &Drawn, mut at: impl FnMut(usize, f32)) -> u64 {
        // The triangle as it stands before who looks: aside and up, and how far.
        let flat = drawn.corners.map(|corner| {
            let on = Vec2::new(corner.x, -corner.z) - self.from;
            let aside = self.ahead.perp_dot(on);
            (Vec2::new(aside, corner.y), on.dot(self.ahead))
        });
        let aside = flat.map(|(point, _)| point.x);
        if aside.iter().all(|x| *x > 1e-3) || aside.iter().all(|x| *x < -1e-3) {
            return 0;
        }
        let up = flat.map(|(point, _)| point.y);
        let (lowest, highest) = (up[0].min(up[1]).min(up[2]), up[0].max(up[1]).max(up[2]));
        let (one, two) = (flat[1].0 - flat[0].0, flat[2].0 - flat[0].0);
        let whole = one.perp_dot(two);
        if whole.abs() < 1e-9 {
            return 0;
        }
        let first = ((lowest - self.low) / self.every).ceil().max(0.0) as usize;
        let mut met = 0;
        for place in first..MOST {
            let height = self.height(place);
            if height > highest {
                break;
            }
            let point = Vec2::new(0.0, height) - flat[0].0;
            let (u, v) = (point.perp_dot(two) / whole, one.perp_dot(point) / whole);
            if u < -1e-3 || v < -1e-3 || u + v > 1.001 {
                continue;
            }
            let far = flat[0].1 + (flat[1].1 - flat[0].1) * u + (flat[2].1 - flat[0].1) * v;
            if (0.0..=self.reach).contains(&far) {
                met |= 1 << place;
                at(place, far);
            }
        }
        met
    }
}

/// Which looks start inside something solid, one bit each: the first thing
/// they come to, looking on, shows them its back.
pub(super) fn from_within(world: &World, looks: &[Gaze]) -> Vec<u64> {
    let mut nearest = vec![[(f32::INFINITY, false); MOST]; looks.len()];
    let cells = cells_of(looks);
    super::rests::each(world, |drawn| {
        each_near(&cells, drawn, |index| {
            if let (Some(look), Some(nearest)) = (looks.get(index), nearest.get_mut(index)) {
                let back = !look.sees_the_face_of(drawn);
                look.crossed(drawn, |place, far| {
                    if far < nearest[place].0 {
                        nearest[place] = (far, back);
                    }
                });
            }
        });
    });
    let bits = |of: [(f32, bool); MOST]| {
        let within = (0..MOST).filter(|place| of[*place].1);
        within.fold(0, |bits, place| bits | 1 << place)
    };
    nearest.into_iter().map(bits).collect()
}

/// The looks that pass through each cell of the plan.
type Cells = HashMap<(i32, i32), Vec<u32>>;

fn cells_of(looks: &[Gaze]) -> Cells {
    let mut cells = Cells::new();
    for (index, look) in looks.iter().enumerate() {
        let to = look.from + look.ahead * look.reach;
        let (low, high) = (cell_of(look.from.min(to)), cell_of(look.from.max(to)));
        for x in low.0..=high.0 {
            for y in low.1..=high.1 {
                cells.entry((x, y)).or_default().push(index as u32);
            }
        }
    }
    cells
}

/// Tells of every look a triangle may stand in the way of (of some more than
/// once: a large triangle lies in many cells).
fn each_near(cells: &Cells, drawn: &Drawn, mut with: impl FnMut(usize)) {
    let plan = drawn.plan();
    let low = cell_of(plan[0].min(plan[1]).min(plan[2]));
    let high = cell_of(plan[0].max(plan[1]).max(plan[2]));
    for x in low.0..=high.0 {
        for y in low.1..=high.1 {
            for index in cells.get(&(x, y)).into_iter().flatten() {
                with(*index as usize);
            }
        }
    }
}

/// Whether something lies as flat as ground does, or is made of leaves: what
/// one sees over, looking straight ahead, or through. A ledge of masonry is
/// neither, however little it slopes.
fn is_looked_past(drawn: &Drawn) -> bool {
    let ground = !matches!(
        drawn.matter,
        Matter::Brick | Matter::Stone | Matter::Marble | Matter::Plaster
    );
    drawn.matter == Matter::Foliage || (ground && drawn.up.abs() > 0.97)
}

/// Takes every look at the world. One pass over its triangles.
pub(super) fn take(world: &World, looks: &mut [Gaze]) {
    let cells = cells_of(looks);
    super::rests::each(world, |drawn| {
        if is_looked_past(drawn) {
            return;
        }
        each_near(&cells, drawn, |index| {
            if let Some(look) = looks.get_mut(index) {
                look.meet(drawn);
            }
        });
    });
}
