//! How a text sits on a sign: how high and how wide its letters are, where
//! each begins.
//!
//! What somebody measured on the wall is kept: a line told so high and so
//! wide is so high and so wide, with our letters nearer or farther apart and
//! a little narrower or broader than they come from the pen. What nobody
//! measured fits the sign.

use glam::Vec2;
use rimini_domain::sign::{Hand, Line, Reading, Sign};
use rimini_materials::letters::{Cut, Face, Row, sheet};

/// How much of the height of a board one line of capitals takes, and how
/// much several lines take with the air between them.
const OF_THE_BOARD: (f32, f32) = (0.56, 0.72);
/// How much of its width a text takes at most.
const ACROSS_THE_BOARD: f32 = 0.88;
/// The air between two lines, in heights of the capitals.
const BETWEEN: f32 = 0.6;
/// How far apart, and how near, letters may be moved before they are made
/// broader or narrower, in heights of the capitals.
const SPREAD: (f32, f32) = (-0.04, 0.3);
/// A text too wide for its board is made smaller down to this share of the
/// height it would have, and from there on narrower.
const SMALLER: f32 = 0.65;
/// How much a slanted letter leans, metres to the right for each metre up.
const LEAN: f32 = 0.2;
/// Between two letters one under the other, in heights of the capitals.
const UNDER: f32 = 0.24;

/// A letter where it is on the face of its sign.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Placed {
    /// Its corners, right of the middle of the sign and up from its foot, in
    /// metres: lower left, lower right, upper right, upper left as one reads.
    pub corners: [Vec2; 4],
    /// Their places on the sheet.
    pub sheet: [Vec2; 4],
}

/// The font a line is written in.
pub(super) fn face(hand: Hand) -> Face {
    match hand {
        Hand::Plain => Face::Plain,
        Hand::Bold => Face::Bold,
        Hand::Serif => Face::Serif,
    }
}

/// The room a text has: how wide and how high, along the way it is read.
#[derive(Debug, Clone, Copy)]
struct Room {
    wide: f32,
    high: f32,
    /// Whether it is on a board, with some air around.
    framed: bool,
}

/// A line as it is to be written: where its letters stand, how large an em is
/// along it and up, how much farther apart its letters are, how it leans.
struct Set {
    row: Row,
    left: f32,
    foot: f32,
    em: Vec2,
    apart: f32,
    lean: f32,
}

/// The height of the capitals of every line that takes its turn.
fn heights(lines: &[&Line], room: Room) -> Vec<f32> {
    let count = lines.len() as f32;
    let share = match (room.framed, lines.len()) {
        (false, _) => 1.0,
        (true, 1) => OF_THE_BOARD.0,
        (true, _) => OF_THE_BOARD.1,
    };
    let letters = room.high * share / (1.0 + BETWEEN * (count - 1.0) / count.max(1.0));
    let told: f32 = lines.iter().filter_map(|line| line.high()).sum();
    let open = lines.iter().filter(|line| line.high().is_none()).count();
    let each = ((letters - told) / open.max(1) as f32).max(room.high * 0.08);
    lines
        .iter()
        .map(|line| line.high().unwrap_or(each))
        .collect()
}

/// Makes a line as high and as wide as it has to be; `middle` is where its
/// middle comes, and it stands on `foot`.
fn set(line: &Line, high: f32, room: Room, (middle, foot): (f32, f32), alone: bool) -> Set {
    let face = face(line.hand());
    let row = sheet().row(face, line.text());
    let gaps = row.letters.len().saturating_sub(1).max(1) as f32;
    let mut high = high;
    let mut em = high / sheet().capitals(face);
    let natural = (row.span.1 - row.span.0) * em;
    let most = if room.framed {
        room.wide * ACROSS_THE_BOARD
    } else {
        room.wide
    };
    // Letters alone on a wall are as wide as somebody saw them.
    let told = line
        .wide()
        .or_else(|| (!room.framed && alone).then_some(room.wide));
    let target = told.unwrap_or_else(|| {
        if natural > most && line.high().is_none() {
            let smaller = (most / natural).max(SMALLER);
            high *= smaller;
            em *= smaller;
        }
        ((row.span.1 - row.span.0) * em).min(most)
    });
    let natural = ((row.span.1 - row.span.0) * em).max(1e-4);
    let apart = ((target - natural) / gaps).clamp(SPREAD.0 * high, SPREAD.1 * high);
    let broader = ((target - apart * gaps) / natural).max(0.2);
    Set {
        left: middle - target * 0.5 - row.span.0 * em * broader,
        foot,
        em: Vec2::new(em * broader, em),
        apart,
        lean: if line.is_slanted() { LEAN } else { 0.0 },
        row,
    }
}

/// A letter with its line beginning at `pen`, standing at `foot`.
fn placed(cut: &Cut, (pen, foot): (f32, f32), em: Vec2, lean: f32) -> Placed {
    let [left, low, right, top] = cut.ink;
    let [u0, v0, u1, v1] = cut.frame;
    let at = |x: f32, y: f32| Vec2::new(pen + x * em.x + y * em.y * lean, foot + y * em.y);
    Placed {
        corners: [at(left, low), at(right, low), at(right, top), at(left, top)],
        sheet: [
            Vec2::new(u0, v0),
            Vec2::new(u1, v0),
            Vec2::new(u1, v1),
            Vec2::new(u0, v1),
        ],
    }
}

impl Set {
    fn letters(&self) -> Vec<Placed> {
        (self.row.letters.iter().enumerate())
            .map(|(index, (pen, cut))| {
                let pen = self.left + pen * self.em.x + self.apart * index as f32;
                placed(cut, (pen, self.foot), self.em, self.lean)
            })
            .collect()
    }
}

/// The letters of a line one under the other, the first at the top.
fn stacked(line: &Line, room: Room) -> Vec<Placed> {
    let face = face(line.hand());
    let sheet = sheet();
    let count = line.text().chars().count() as f32;
    let share = if room.framed { 0.88 } else { 1.0 };
    let mut high = room.high * share / (count + UNDER * (count - 1.0));
    let widest = |high: f32| {
        let em = high / sheet.capitals(face);
        let rows = line
            .text()
            .chars()
            .map(|letter| sheet.row(face, letter.encode_utf8(&mut [0; 4])));
        rows.map(|row| (row.span.1 - row.span.0) * em)
            .fold(0.0, f32::max)
    };
    let too_wide = widest(high) / (room.wide * if room.framed { 0.76 } else { 1.0 });
    if too_wide > 1.0 {
        high /= too_wide;
    }
    if let Some(told) = line.high() {
        high = told;
    }
    let em = high / sheet.capitals(face);
    let step = high * (1.0 + UNDER);
    let all = step * (count - 1.0) + high;
    let first = f32::midpoint(room.high, all) - high;
    (line.text().chars().enumerate())
        .flat_map(|(index, letter)| {
            let row = sheet.row(face, letter.encode_utf8(&mut [0; 4]));
            let foot = first - step * index as f32;
            let left = -f32::midpoint(row.span.0, row.span.1) * em;
            let letters = row.letters.into_iter();
            letters
                .map(move |(pen, cut)| placed(&cut, (left + pen * em, foot), Vec2::splat(em), 0.0))
        })
        .collect()
}

/// The letters of every line of a sign, on its face: how far right of its
/// middle, how high above its foot.
pub(super) fn letters(sign: &Sign) -> Vec<(&Line, Vec<Placed>)> {
    let (foot, top) = sign.heights();
    let (wide, high) = (sign.width(), top - foot);
    let framed = sign.board().is_some();
    match sign.reading() {
        Reading::Across => across(sign, Room { wide, high, framed }),
        Reading::Up => {
            // Written on a sign as wide as this one is high, then turned.
            let room = Room {
                wide: high,
                high: wide,
                framed,
            };
            let turn = |at: Vec2| Vec2::new(wide * 0.5 - at.y, at.x + high * 0.5);
            let mut lines = across(sign, room);
            for letter in lines.iter_mut().flat_map(|(_, letters)| letters) {
                letter.corners = letter.corners.map(turn);
            }
            lines
        }
        Reading::Down => {
            let columns = sign.lines().len().max(1) as f32;
            let room = Room {
                wide: wide / columns,
                high,
                framed,
            };
            (sign.lines().iter().enumerate())
                .map(|(index, line)| {
                    let middle = (index as f32 + 0.5) * room.wide - wide * 0.5;
                    let mut letters = stacked(line, room);
                    for letter in &mut letters {
                        letter.corners = letter.corners.map(|at| at + Vec2::X * middle);
                    }
                    (line, letters)
                })
                .collect()
        }
    }
}

/// The lines of a sign read across, from the top down.
fn across(sign: &Sign, room: Room) -> Vec<(&Line, Vec<Placed>)> {
    let in_turn: Vec<&Line> = sign
        .lines()
        .iter()
        .filter(|line| line.at().is_none())
        .collect();
    let highs = heights(&in_turn, room);
    let sum: f32 = highs.iter().sum();
    let gaps = in_turn.len().saturating_sub(1).max(1) as f32;
    let air = if room.framed {
        BETWEEN * sum / highs.len().max(1) as f32
    } else {
        ((room.high - sum) / gaps).max(0.0)
    };
    // The whole block in the middle of the sign.
    let block = sum + air * in_turn.len().saturating_sub(1) as f32;
    let mut top = f32::midpoint(room.high, block);
    let mut turns = in_turn.iter().zip(&highs);
    sign.lines()
        .iter()
        .map(|line| {
            let alone = sign.lines().len() == 1;
            let set = if let Some(at) = line.at() {
                let high = line.high().unwrap_or(room.high * 0.3);
                set(line, high, room, (at.x, at.y), alone)
            } else {
                let high = turns.next().map_or(room.high, |(_, high)| *high);
                top -= high;
                let set = set(line, high, room, (0.0, top), alone);
                top -= air;
                set
            };
            (line, set.letters())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use rimini_domain::sign::WRITABLE;
    use rimini_domain::sign::fixtures::{line, over_a_door};

    use super::*;

    /// The box around some letters: lower left and upper right.
    fn around(letters: &[Placed]) -> (Vec2, Vec2) {
        let corners = letters.iter().flat_map(|letter| letter.corners);
        corners.fold(
            (Vec2::splat(f32::INFINITY), Vec2::splat(f32::NEG_INFINITY)),
            |(low, high), at| (low.min(at), high.max(at)),
        )
    }

    #[test]
    fn every_character_of_the_town_is_in_every_font() {
        for hand in [Hand::Plain, Hand::Bold, Hand::Serif] {
            for letter in WRITABLE.chars().chain([' ']) {
                assert!(sheet().has(face(hand), letter), "{letter:?} in {hand:?}");
            }
        }
    }

    #[test]
    fn a_text_fits_its_board_and_sits_in_the_middle_of_it() {
        for text in [
            "BAR",
            "Abbigliamento - Biancheria da casa per tutta la famiglia",
        ] {
            let sign = Sign::new(over_a_door(text)).expect("a sign");
            let lines = letters(&sign);
            let (low, high) = around(&lines[0].1);
            assert!(
                low.x > -1.5 && high.x < 1.5 && low.y > 0.0 && high.y < 0.5,
                "{low} {high}"
            );
            assert!((low.x + high.x).abs() < 0.06, "{low} {high}");
            assert_eq!(lines[0].1.len(), text.replace(' ', "").chars().count());
        }
        // Two lines: the first over the second.
        let mut spec = over_a_door("FORNO");
        spec.lines.push(line("dal 1925"));
        let sign = Sign::new(spec).expect("a sign");
        let lines = letters(&sign);
        let ((low, _), (_, high)) = (around(&lines[0].1), around(&lines[1].1));
        assert!(low.y > high.y - 0.05 && low.y > 0.2, "{low} {high}");
    }

    #[test]
    fn a_line_somebody_measured_is_as_high_and_as_wide_as_he_said() {
        for (high, wide) in [(0.2, 2.2), (0.3, 0.7), (0.1, 0.5)] {
            let mut spec = over_a_door("HAREM");
            spec.lines[0].high = Some(high);
            spec.lines[0].wide = Some(wide);
            let sign = Sign::new(spec).expect("a sign");
            let (low, top) = around(&letters(&sign)[0].1);
            // The soft edge of the letters is cut out with them.
            assert!(
                (top.x - low.x - wide).abs() < 0.05 * wide + 0.01,
                "{low} {top}"
            );
            assert!((top.y - low.y - high).abs() < 0.09 * high, "{low} {top}");
        }
        // Letters alone fill the place they were seen in.
        let mut spec = over_a_door("BANCA");
        spec.board = None;
        let sign = Sign::new(spec).expect("a sign");
        let (low, top) = around(&letters(&sign)[0].1);
        assert!((top.x - low.x - 3.0).abs() < 0.06 && (top.y - low.y - 0.5).abs() < 0.05);
    }

    #[test]
    fn a_flag_is_read_from_the_top_down_or_from_the_foot_up() {
        let read = |reading: Reading| {
            let mut spec = over_a_door("BAR");
            (spec.heights, spec.width, spec.reading) = ((3.0, 5.0), 0.5, reading);
            let sign = Sign::new(spec).expect("a sign");
            let lines = letters(&sign);
            let middles = lines[0]
                .1
                .iter()
                .map(|letter| letter.corners.iter().sum::<Vec2>() / 4.0);
            (around(&lines[0].1), middles.collect::<Vec<_>>())
        };
        for reading in [Reading::Down, Reading::Up] {
            let ((low, high), middles) = read(reading);
            assert!(low.x > -0.25 && high.x < 0.25 && low.y > 0.0 && high.y < 2.0);
            let falls = middles[0].y > middles[2].y;
            assert_eq!(falls, reading == Reading::Down, "{middles:?}");
        }
    }
}
