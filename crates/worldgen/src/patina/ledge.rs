//! Where water drips from: the lower edges of whatever stands out of a wall.
//!
//! Nobody lists the sills, the string courses, the hoods and the cornices of
//! a building: they are read from its faces. A face whose lower edge is
//! level, and under which there is nothing, is the front of a ledge.

use super::side::Side;

/// An edge is level when its ends are within this of each other, in metres.
const LEVEL: f32 = 0.02;
/// A ledge lower than this over the ground is a step, not a ledge.
const OVER_THE_GROUND: f32 = 0.35;
/// The shortest ledge, in metres.
const SHORTEST: f32 = 0.25;
/// How far below an edge one looks for something that carries on.
const BELOW: f32 = 0.03;
/// Edges that meet within this are one, in metres.
const TOGETHER: f32 = 0.03;

/// The lower edge of something that stands out.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Ledge {
    /// From where to where it goes.
    pub s: (f32, f32),
    /// How high it is.
    pub y: f32,
    /// How far out.
    pub out: f32,
    /// How far over the ground.
    pub over: f32,
}

/// The ledges of a side; `ground` is the height of the ground under a point
/// of it.
pub(super) fn of(side: &Side, ground: &dyn Fn(f32, f32) -> f32) -> Vec<Ledge> {
    let mut found: Vec<Ledge> = Vec::new();
    for flat in &side.flats {
        if flat.y.1 - flat.y.0 < LEVEL {
            continue;
        }
        let low: Vec<f32> = (flat.points.iter())
            .filter(|point| point.y < flat.y.0 + LEVEL)
            .map(|point| point.s)
            .collect();
        let from = low.iter().copied().fold(f32::INFINITY, f32::min);
        let to = low.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        if low.len() < 2 || to - from < 2.0 * LEVEL {
            continue;
        }
        let (middle, y) = (f32::midpoint(from, to), flat.y.0);
        let over = y - ground(middle, flat.out);
        let carried_on = || {
            side.flats.iter().any(|other| {
                other.out > flat.out - 0.015
                    && other.y.0 < y - BELOW
                    && other.y.1 > y - BELOW
                    && other.covers(middle, y - BELOW)
            })
        };
        if over < OVER_THE_GROUND || carried_on() {
            continue;
        }
        found.push(Ledge {
            s: (from, to),
            y,
            out: flat.out,
            over,
        });
    }
    joined(found)
}

/// The same ledges with the pieces that follow each other made one.
fn joined(mut pieces: Vec<Ledge>) -> Vec<Ledge> {
    pieces.sort_by(|a, b| {
        let key = |ledge: &Ledge| ((ledge.out * 100.0).round(), (ledge.y * 50.0).round());
        let ((out, y), (other_out, other_y)) = (key(a), key(b));
        out.total_cmp(&other_out)
            .then(y.total_cmp(&other_y))
            .then(a.s.0.total_cmp(&b.s.0))
    });
    let mut whole: Vec<Ledge> = Vec::new();
    for piece in pieces {
        match whole.last_mut() {
            Some(last)
                if (last.out - piece.out).abs() < TOGETHER * 0.5
                    && (last.y - piece.y).abs() < LEVEL
                    && piece.s.0 < last.s.1 + TOGETHER =>
            {
                last.s.1 = last.s.1.max(piece.s.1);
                last.y = last.y.min(piece.y);
            }
            _ => whole.push(piece),
        }
    }
    whole.retain(|ledge| ledge.s.1 - ledge.s.0 >= SHORTEST);
    // From the highest: the water of one stops at the next.
    whole.sort_by(|a, b| b.y.total_cmp(&a.y).then(a.s.0.total_cmp(&b.s.0)));
    whole
}
