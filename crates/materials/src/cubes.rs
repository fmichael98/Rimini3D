//! Porphyry cubes laid in arcs (*ad archi contrastanti*), one by one, as a
//! paver lays them.
//!
//! A formula that says which cube a point is in is tempted to draw the
//! joints where they are easy to compute: straight down the picture. On the
//! flank of an arc, which runs at thirty-odd degrees, a cube between two such
//! joints is not a cube, it is a lozenge twice as long as it is wide. Here
//! the cubes are laid first, row by row, each square to its row, and the
//! picture is then painted by asking which of them a point falls on.
//!
//! What a hand does and a compass does not: no two cubes are as large, the
//! rows waver, the arcs are not all as wide, a joint is now tight and now as
//! wide as a finger, and a cube never sits quite straight. The rows of an
//! arc are the same arc one step further on, so they close up on its flanks:
//! there the paver takes smaller cubes, which is why porphyry is sold by the
//! two sizes it lies between (8/10).

use std::sync::LazyLock;

use crate::noise::{hash, value};

/// The arcs as they lie on the ground, in millimetres: measured in piazza
/// Cavour. The chord is the mean of four measures between 1.5 and 1.75 m
/// (three photographs whose viewpoint was worked out, and the stripes the
/// files of arcs draw on the picture from the air); the rows are 9.4 cm
/// apart, as cubes of the 8/10 format lie. The rise is read less well,
/// between a seventh and a third of the chord. Where each number comes from
/// is written beside the data (`data/osm/pavimentazioni.json`).
pub(crate) mod arc {
    /// Arcs across the picture and rows down it.
    pub const ARCS: usize = 4;
    pub const ROWS: usize = 68;
    /// The chord of an arc: from one cusp to the next.
    pub const CHORD: f32 = 1600.0;
    /// The side of the picture.
    pub const SIDE: f32 = CHORD * ARCS as f32;
    /// From a row to the next, down the picture: a cube of the crown and its joint.
    pub const PITCH: f32 = SIDE / ROWS as f32;
    /// The rise of an arc as a share of its chord, if it ran on to a sharp
    /// cusp: where it turns round it loses a sixth of it.
    pub const RISE: f32 = 0.22;
}

/// The hand of the paver: how far things stray, in millimetres.
mod hand {
    /// How much wider or narrower than the others an arc is.
    pub const CHORD: f32 = 90.0;
    /// How much more or less than the others it rises, as a part of its rise.
    pub const RISE: f32 = 0.16;
    /// How far a stretch of paving is shifted, and over what length: the
    /// arcs are not arcs of a circle, their cusps are not in a line.
    pub const DRIFT: (f32, i32) = (22.0, 8);
    /// How far a row strays from the one before it, and over what length.
    pub const WAVER: (f32, i32) = (3.0, 24);
    /// How far each corner of a cube is from where it should be.
    pub const CORNER: f32 = 3.3;
    /// Half a joint: the tightest, and how much wider it can be.
    pub const JOINT: (f32, f32) = (2.4, 3.4);
    /// The part of a chord in which a row turns round at a cusp.
    pub const CUSP: f32 = 0.12;
}

/// One cube of the picture.
pub(crate) struct Cube {
    /// Its middle, in millimetres.
    middle: [f32; 2],
    /// Its corners from the middle, in the order they are met going round.
    corners: [[f32; 2]; 4],
    /// How far its stone keeps from each of its sides (half a joint): the
    /// side that starts at the corner of the same number.
    joints: [f32; 4],
    /// Four numbers of its own.
    pub id: [f32; 4],
    /// The row it is in, counted down the picture.
    pub row: usize,
}

/// Where a point falls: the cube it is on (or nearest to).
pub(crate) struct Place<'a> {
    pub cube: &'a Cube,
    /// Millimetres from the edge of the stone: more than zero on it, less in
    /// the joint.
    pub inside: f32,
    /// From the middle of the cube, in millimetres.
    pub off: [f32; 2],
}

/// The side of the squares the cubes are filed under: a cube and a bit.
const FILES: usize = 60;

/// The whole picture, cube by cube.
pub(crate) struct Paving {
    cubes: Vec<Cube>,
    files: Vec<Vec<u16>>,
}

/// The paving in arcs: laid once, the same on every machine and every time.
pub(crate) static ARCS: LazyLock<Paving> = LazyLock::new(Paving::laid);

/// A number between -1 and 1 that belongs to a stone or a row.
fn stray(x: i32, y: i32, seed: u32) -> f32 {
    hash(x, y, seed) * 2.0 - 1.0
}

/// A smooth number between -1 and 1 for a place of the picture, which waves
/// `times` times across it.
fn wave(at: [f32; 2], times: i32, seed: u32) -> f32 {
    let scale = times as f32 / arc::SIDE;
    value(at[0] * scale, at[1] * scale, (times, times), seed) * 2.0 - 1.0
}

/// The line every row follows: how far above its cusps it is and how steep,
/// sampled along the picture.
struct Line {
    above: Vec<f32>,
    slope: Vec<f32>,
}

impl Line {
    /// One sample every this many millimetres.
    const STEP: f32 = 2.0;

    fn drawn() -> Self {
        let count = (arc::SIDE / Self::STEP) as usize;
        // The cusps: the arcs are not all as wide.
        let cusps: Vec<f32> = (0..=arc::ARCS)
            .map(|cusp| {
                let nudge = stray((cusp % arc::ARCS) as i32, 0, 301) * hand::CHORD * 0.5;
                cusp as f32 * arc::CHORD + nudge
            })
            .collect();
        let chords = |at: f32| {
            let found = cusps
                .windows(2)
                .find(|pair| at < pair[1])
                .map_or((cusps[0], cusps[1]), |pair| (pair[0], pair[1]));
            // Before the first cusp is the end of the last arc.
            if at < cusps[0] {
                let last = arc::ARCS;
                (cusps[last - 1] - arc::SIDE, cusps[0])
            } else {
                found
            }
        };
        // The radius of an arc in chords, from its rise.
        let radius = (0.25 + arc::RISE * arc::RISE) / (2.0 * arc::RISE);
        let steepest = 0.5 / (radius * radius - 0.25).sqrt();
        let mut slope: Vec<f32> = (0..count)
            .map(|sample| {
                let at = (sample as f32 + 0.5) * Self::STEP;
                let (from, to) = chords(at);
                // From the middle of the arc, in chords.
                let part = (at - from) / (to - from) - 0.5;
                let round = part / (radius * radius - part * part).max(1e-3).sqrt();
                // Laid by eye, one arc is fuller than the next.
                let arc = (f32::midpoint(from, to) / arc::CHORD).floor() as i32;
                let full = 1.0 + hand::RISE * stray(arc.rem_euclid(arc::ARCS as i32), 1, 302);
                // Near a cusp the row turns round, within a cube or two.
                let turn = ((0.5 - part.abs()) / hand::CUSP).min(1.0);
                -full
                    * round.clamp(-steepest, steepest)
                    * (turn * std::f32::consts::FRAC_PI_2).sin()
            })
            .collect();
        // Rounding must not leave a step where the picture meets itself.
        let mean = slope.iter().sum::<f32>() / count as f32;
        for value in &mut slope {
            *value -= mean;
        }
        let mut height = 0.0;
        let above = slope
            .iter()
            .map(|rise| {
                height += rise * Self::STEP;
                height
            })
            .collect();
        Self { above, slope }
    }

    fn sample(of: &[f32], x: f32) -> f32 {
        let at = (x / Self::STEP - 0.5).rem_euclid(of.len() as f32);
        let low = at.floor();
        let (this, next) = (low as usize % of.len(), (low as usize + 1) % of.len());
        of[this] + (of[next] - of[this]) * (at - low)
    }

    /// How far above the cusps the row is.
    fn above(&self, x: f32) -> f32 {
        Self::sample(&self.above, x)
    }

    /// The cosine of the angle it runs at: how much closer than at the crown
    /// two rows are here.
    fn closeness(&self, x: f32) -> f32 {
        let slope = Self::sample(&self.slope, x);
        1.0 / (1.0 + slope * slope).sqrt()
    }

    /// The way across the row (downwards, unit). At a cusp, where the row
    /// turns, the cubes turn a little at a time: they look at the row a
    /// cube to each side.
    fn across(&self, x: f32) -> [f32; 2] {
        let slope = [-90.0, -45.0, 0.0, 45.0, 90.0]
            .iter()
            .map(|away| Self::sample(&self.slope, x + away))
            .sum::<f32>()
            / 5.0;
        let length = (1.0 + slope * slope).sqrt();
        [slope / length, 1.0 / length]
    }
}

impl Paving {
    fn laid() -> Self {
        let line = Line::drawn();
        let mut cubes = Vec::with_capacity(arc::ROWS * arc::ROWS * 11 / 10);
        // The joints of the row above, to keep the next ones off them.
        let mut before: Vec<f32> = Vec::new();
        for row in 0..arc::ROWS {
            let joints = Self::joints_of(&line, row, &before);
            cubes.extend(Self::row(&line, row, &joints));
            before = joints;
        }
        let mut files = vec![Vec::new(); FILES * FILES];
        let file = arc::SIDE / FILES as f32;
        for (index, cube) in cubes.iter().enumerate() {
            let reach = |axis: usize, sign: f32| {
                cube.corners
                    .iter()
                    .map(|corner| corner[axis] * sign)
                    .fold(0.0, f32::max)
                    * sign
            };
            let range = |axis: usize| {
                let low = ((cube.middle[axis] + reach(axis, -1.0)) / file).floor() as i32;
                let high = ((cube.middle[axis] + reach(axis, 1.0)) / file).floor() as i32;
                (low - 1)..=(high + 1)
            };
            for down in range(1) {
                for right in range(0) {
                    let wrap = |value: i32| value.rem_euclid(FILES as i32) as usize;
                    files[wrap(down) * FILES + wrap(right)].push(index as u16);
                }
            }
        }
        Self { cubes, files }
    }

    /// Where the joints of a row are along the picture: cube after cube as
    /// long as the row is high there, none quite as long as the next, and
    /// none just under a joint of the row before if it can be helped.
    fn joints_of(line: &Line, row: usize, before: &[f32]) -> Vec<f32> {
        let row = row as i32;
        let start = hash(row, 1, 311) * arc::PITCH;
        let mut at = 0.0;
        let mut joints = Vec::with_capacity(arc::ROWS * 2);
        while at < arc::SIDE {
            joints.push(at);
            let stone = joints.len() as i32;
            let odd = hash(stone, row, 312);
            // Now and then a longer one, or a small one to make up.
            let length = 1.0
                + 0.065 * stray(stone, row, 313)
                + if odd < 0.04 {
                    0.15
                } else if odd > 0.96 {
                    -0.15
                } else {
                    0.0
                };
            let close = line.closeness(at + start);
            at += arc::PITCH * close * length * close;
        }
        // The last one ends where the first begins.
        let fit = arc::SIDE / at;
        let mut joints: Vec<f32> = joints.iter().map(|joint| joint * fit + start).collect();
        let count = joints.len();
        for index in 0..count {
            let joint = joints[index];
            let close = line.closeness(joint);
            let cube = arc::PITCH * close * close;
            // Where it comes to the row above, whose joints come down to it.
            let lean = line.across(joint)[0] * arc::PITCH * close * 0.5;
            let nearest = before
                .iter()
                .map(|other| {
                    let away = (joint - lean) - (other + lean);
                    away - (away / arc::SIDE).round() * arc::SIDE
                })
                .min_by(|a, b| a.abs().total_cmp(&b.abs()));
            let Some(away) = nearest.filter(|away| away.abs() < 0.2 * cube) else {
                continue;
            };
            // Moved off it, but not so far that a cube is left a sliver.
            let room = |other: f32| {
                let apart = (other - joint).abs();
                (apart.min(arc::SIDE - apart) - 0.88 * cube).max(0.0)
            };
            let next = if away > 0.0 {
                index + 1
            } else {
                index + count - 1
            } % count;
            let step = (0.2 * cube - away.abs()).min(room(joints[next]));
            joints[index] += step.copysign(away);
        }
        joints
    }

    /// The cubes of a row between its joints.
    fn row<'a>(
        line: &'a Line,
        row: usize,
        joints: &'a [f32],
    ) -> impl Iterator<Item = Cube> + use<'a> {
        // Where a place of the row is once the hand has strayed: across the
        // row by `part` of its height, from the middle of it.
        let placed = move |x: f32, part: f32, stone: i32, corner: i32| -> [f32; 2] {
            let across = line.across(x);
            let close = line.closeness(x);
            let deep = arc::PITCH * close * part;
            // A small cube has no room to sit as crooked as a large one.
            let crooked = hand::CORNER * close;
            let row_at = (row as f32 + 0.5) * arc::PITCH - line.above(x);
            let own = (row as i32) * 4 + corner;
            let on_the_spot = [
                x + across[0] * deep + stray(stone, own, 321) * crooked,
                row_at + across[1] * deep + stray(stone, own, 322) * crooked,
            ];
            let (drift, slow) = hand::DRIFT;
            let (waver, quick) = hand::WAVER;
            [
                on_the_spot[0] + wave(on_the_spot, slow, 323) * drift,
                on_the_spot[1]
                    + wave(on_the_spot, slow, 324) * drift
                    + wave(on_the_spot, quick, 325) * waver,
            ]
        };
        joints.iter().enumerate().map(move |(index, &from)| {
            let to = joints
                .get(index + 1)
                .copied()
                .unwrap_or(joints[0] + arc::SIDE);
            let stone = index as i32;
            // Above the row, from left to right, then below it and back.
            let corners = [
                placed(from, -0.5, stone, 0),
                placed(to, -0.5, stone, 1),
                placed(to, 0.5, stone, 2),
                placed(from, 0.5, stone, 3),
            ];
            let middle = [0, 1].map(|axis| corners.iter().map(|c| c[axis]).sum::<f32>() * 0.25);
            let own = (row as i32) * 4;
            Cube {
                middle,
                corners: corners.map(|corner| [corner[0] - middle[0], corner[1] - middle[1]]),
                joints: [0, 1, 2, 3].map(|side| {
                    let (least, more) = hand::JOINT;
                    least + more * hash(stone, own + side, 331)
                }),
                id: [0, 1, 2, 3].map(|number| hash(stone, own + number, 341)),
                row,
            }
        })
    }

    /// The cube a point of the picture falls on, or the nearest: `at` in
    /// millimetres, on this picture or on any of its repetitions.
    pub fn at(&self, at: [f32; 2]) -> Option<Place<'_>> {
        let file = |value: f32| {
            ((value.rem_euclid(arc::SIDE) / arc::SIDE * FILES as f32) as usize).min(FILES - 1)
        };
        self.files[file(at[1]) * FILES + file(at[0])]
            .iter()
            .map(|index| {
                let cube = &self.cubes[usize::from(*index)];
                let off = [0, 1].map(|axis| {
                    let away = at[axis] - cube.middle[axis];
                    away - (away / arc::SIDE).round() * arc::SIDE
                });
                Place {
                    inside: cube.inside(off),
                    cube,
                    off,
                }
            })
            .max_by(|a, b| a.inside.total_cmp(&b.inside))
    }
}

impl Cube {
    /// How far a point (from the middle) is inside the stone, whose corners
    /// are rounded.
    fn inside(&self, off: [f32; 2]) -> f32 {
        /// The radius of a worn corner.
        const WORN: f32 = 11.0;
        // The two sides it is nearest to.
        let (mut least, mut second) = (f32::MAX, f32::MAX);
        for side in 0..4 {
            let (from, to) = (self.corners[side], self.corners[(side + 1) % 4]);
            let along = [to[0] - from[0], to[1] - from[1]];
            let length = (along[0] * along[0] + along[1] * along[1]).sqrt().max(1.0);
            let from_side = (along[0] * (off[1] - from[1]) - along[1] * (off[0] - from[0]))
                / length
                - self.joints[side];
            if from_side < least {
                second = least;
                least = from_side;
            } else if from_side < second {
                second = from_side;
            }
        }
        if second < WORN {
            let (a, b) = (WORN - least, WORN - second);
            WORN - (a * a + b * b).sqrt()
        } else {
            least
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The joints of every row, along the picture.
    fn rows() -> Vec<Vec<&'static Cube>> {
        let mut rows: Vec<Vec<&Cube>> = (0..arc::ROWS).map(|_| Vec::new()).collect();
        for cube in &ARCS.cubes {
            rows[cube.row].push(cube);
        }
        rows
    }

    /// How far apart two places are along one side of the picture, the
    /// short way round.
    fn apart(a: f32, b: f32) -> f32 {
        let away = (a - b).rem_euclid(arc::SIDE);
        away.min(arc::SIDE - away)
    }

    #[test]
    fn a_row_rises_from_each_cusp_to_a_crown_and_comes_back() {
        let line = Line::drawn();
        let samples: Vec<f32> = (0..arc::SIDE as usize)
            .map(|x| line.above(x as f32))
            .collect();
        let turns = |crown: bool| -> Vec<usize> {
            (0..samples.len())
                .filter(|&x| {
                    (1..200).all(|away| {
                        let beside = [x + away, x + samples.len() - away]
                            .map(|other| samples[other % samples.len()]);
                        beside.iter().all(|other| {
                            if crown {
                                samples[x] > *other - 1e-3
                            } else {
                                samples[x] < *other + 1e-3
                            }
                        })
                    })
                })
                .collect()
        };
        let (crowns, cusps) = (turns(true), turns(false));
        let few = |found: &[usize]| {
            let mut found = found.to_vec();
            found.dedup_by(|a, b| a.abs_diff(*b) < 60);
            found
        };
        let (crowns, cusps) = (few(&crowns), few(&cusps));
        assert_eq!((crowns.len(), cusps.len()), (arc::ARCS, arc::ARCS));
        // As full as the photographs show them, one more and one less...
        let rises: Vec<f32> = crowns
            .iter()
            .zip(&cusps)
            .map(|(crown, cusp)| (samples[*crown] - samples[*cusp]) / arc::CHORD)
            .collect();
        assert!(
            rises.iter().all(|rise| (0.14..0.26).contains(rise)),
            "{rises:?}"
        );
        // ...and no two arcs quite as wide.
        let mut wide: Vec<f32> = cusps
            .windows(2)
            .map(|pair| (pair[1] - pair[0]) as f32)
            .collect();
        wide.sort_unstable_by(f32::total_cmp);
        let strays = |wide: &f32| (wide - arc::CHORD).abs() <= hand::CHORD + 4.0;
        assert!(wide.iter().all(strays), "{wide:?}");
        assert!(wide[wide.len() - 1] - wide[0] > 5.0, "{wide:?}");
    }

    #[test]
    fn cubes_fill_the_picture_once_and_go_on_in_the_next() {
        // As much stone and joint as there is picture: no hole, no overlap.
        let area: f32 = ARCS
            .cubes
            .iter()
            .map(|cube| {
                (0..4)
                    .map(|side| {
                        let (a, b) = (cube.corners[side], cube.corners[(side + 1) % 4]);
                        (a[0] * b[1] - a[1] * b[0]) * 0.5
                    })
                    .sum::<f32>()
            })
            .sum();
        let share = area / (arc::SIDE * arc::SIDE);
        assert!((share - 1.0).abs() < 0.01, "{share}");
        // Wherever one looks there is a stone, or a joint no wider than two
        // fingers beside one; and the same one picture further on.
        let mut deepest = 0.0_f32;
        for step in 0..20_000 {
            let at = [hash(step, 0, 1), hash(step, 1, 1)].map(|part| part * arc::SIDE);
            let here = ARCS.at(at).expect("a cube");
            let there = ARCS
                .at([at[0] - arc::SIDE, at[1] + 2.0 * arc::SIDE])
                .expect("a cube");
            assert!((here.inside - there.inside).abs() < 0.1);
            deepest = deepest.min(here.inside);
        }
        assert!(deepest > -30.0, "a hole of {deepest} mm");
    }

    #[test]
    fn no_two_cubes_are_alike_and_hardly_a_joint_runs_on_into_the_next_row() {
        let rows = rows();
        let mut in_line = 0;
        let mut counted = 0;
        for (index, row) in rows.iter().enumerate() {
            let next = &rows[(index + 1) % arc::ROWS];
            for cube in row {
                counted += 1;
                // Its lower left corner against the upper left ones below.
                let foot = cube.middle[0] + cube.corners[3][0];
                let level = cube.middle[1] + cube.corners[3][1];
                in_line += usize::from(next.iter().any(|below| {
                    apart(below.middle[0] + below.corners[0][0], foot) < 6.0
                        && apart(below.middle[1] + below.corners[0][1], level) < 30.0
                }));
            }
        }
        assert!(
            in_line * 10 < counted,
            "{in_line} joints of {counted} run on"
        );
        let mut sizes: Vec<f32> = ARCS
            .cubes
            .iter()
            .map(|cube| cube.corners[1][0] - cube.corners[0][0])
            .collect();
        sizes.sort_unstable_by(f32::total_cmp);
        let (small, large) = (sizes[sizes.len() / 10], sizes[sizes.len() * 9 / 10]);
        assert!(large > small * 1.25, "{small} to {large} mm");
    }
}
