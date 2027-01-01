//! The letters of the signs: one sheet with every letter a sign may need, in
//! each of our fonts, painted in code from their outlines.
//!
//! A sign is not a picture: it is a row of small squares, one for each
//! letter, each cut from this sheet and tinted with the colour of the sign
//! (`docs/adr/0031`). So the sheet does not grow with the signs of the town,
//! any wording can be written, and a letter as high as a hand is still sharp
//! from three metres. The sheet is white: only how opaque each point is
//! tells a letter from nothing.
//!
//! The fonts are free (Lato and Cardo, under the Open Font License) and are
//! built into the program: the same letters everywhere, to the last point.

mod ink;
mod truetype;

use std::collections::BTreeMap;
use std::sync::OnceLock;

use crate::Texture;
use truetype::{Font, Outline, Point};

/// Every character that can be written.
pub const CHARACTERS: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789\
     ÀÁÂÄÇÈÉÊËÌÍÎÏÑÒÓÔÖÙÚÛÜàáâäçèéêëìíîïñòóôöùúûüß\
     .,:;!?¡¿'’‘\"“”«»()[]/|\\-–—_+*=&@#%°ªº•·…€$©®";

/// A font.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Face {
    /// Without serifs.
    Plain,
    /// Without serifs, bold.
    Bold,
    /// With serifs.
    Serif,
}

impl Face {
    /// Every one, in the order they are laid on the sheet.
    pub const ALL: [Self; 3] = [Self::Plain, Self::Bold, Self::Serif];

    fn file(self) -> &'static [u8] {
        match self {
            Self::Plain => include_bytes!("../../../assets/fonts/Lato-Regular.ttf"),
            Self::Bold => include_bytes!("../../../assets/fonts/Lato-Bold.ttf"),
            Self::Serif => include_bytes!("../../../assets/fonts/Cardo-Regular.ttf"),
        }
    }
}

/// Points along the side of the sheet the letters are laid out for: any
/// other size is the same sheet, finer or coarser.
const SIDE: f32 = 2048.0;
/// Empty points left around each letter, on each side: the smaller copies of
/// the sheet mix neighbours together.
const AROUND: f32 = 8.0;
/// How many of them are cut out with the letter, for its soft edge.
const EDGE: f32 = 2.0;
/// The largest an em can be on the sheet, in points: where the search for
/// one that fits begins.
const LARGEST: u8 = 200;

/// Where a letter is on the sheet, and on the line it is written on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cut {
    /// Left, foot, right and top of the piece cut out, in ems from where the
    /// letter begins on its line.
    pub ink: [f32; 4],
    /// The same four sides on the sheet: left, foot, right, top, from its
    /// upper left corner.
    pub frame: [f32; 4],
}

/// Heights a letter is looked at to see how near its neighbours may come.
const BANDS: usize = 24;
/// The lowest and the highest of them, in ems.
const BAND_RANGE: (f32, f32) = (-0.25, 1.0);
/// The air between two upright strokes side by side, in ems: letters that
/// stand farther apart than this at every height (an A and a V) are moved
/// together.
const USUAL_AIR: f32 = 0.17;
/// How much of the rest of the air is taken away, and at most, in ems.
const TAKEN_AWAY: (f32, f32) = (0.7, 0.11);

/// How far a letter goes to one side, height by height.
type Side = [Option<f32>; BANDS];

/// A letter of the sheet.
#[derive(Debug, Clone, PartialEq)]
struct Letter {
    advance: f32,
    cut: Option<Cut>,
    left: Side,
    right: Side,
}

/// A line of text as it comes naturally from the pen.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Row {
    /// The letters one can see: where each begins, in ems, and its cut.
    pub letters: Vec<(f32, Cut)>,
    /// Where the ink of the first begins and where that of the last ends.
    pub span: (f32, f32),
}

/// The sheet: which letter is where.
#[derive(Debug, Clone, PartialEq)]
pub struct Sheet {
    letters: BTreeMap<(Face, char), Letter>,
    /// How many points of a sheet of [`SIDE`] an em is.
    em: f32,
    capitals: [f32; Face::ALL.len()],
}

/// The box around the rings of a letter: left, foot, right, top.
fn around(rings: &[Vec<Point>]) -> Option<[f32; 4]> {
    let mut points = rings.iter().flatten();
    let [x, y] = *points.next()?;
    Some(
        points.fold([x, y, x, y], |[left, foot, right, top], [x, y]| {
            [left.min(*x), foot.min(*y), right.max(*x), top.max(*y)]
        }),
    )
}

/// How far to the left and to the right a letter goes at each height.
fn sides(rings: &[Vec<Point>]) -> (Side, Side) {
    let (mut left, mut right) = ([None; BANDS], [None; BANDS]);
    let (low, high) = BAND_RANGE;
    for ring in rings {
        for (index, from) in ring.iter().enumerate() {
            let to = ring[(index + 1) % ring.len()];
            let steps = 1 + ((to[1] - from[1]).abs() * 40.0) as u32;
            for step in 0..=steps {
                let part = step as f32 / steps as f32;
                let [x, y] = [0, 1].map(|side| from[side] + (to[side] - from[side]) * part);
                let band = (y - low) / (high - low) * BANDS as f32;
                let Some(at) = (band >= 0.0)
                    .then_some(band as usize)
                    .filter(|at| *at < BANDS)
                else {
                    continue;
                };
                left[at] = Some(left[at].map_or(x, |least: f32| least.min(x)));
                right[at] = Some(right[at].map_or(x, |most: f32| most.max(x)));
            }
        }
    }
    (left, right)
}

/// The upper left corners of boxes laid in rows on a sheet of [`SIDE`], the
/// highest first; nothing if they do not all fit.
fn laid(boxes: &[(f32, f32)]) -> Option<Vec<(f32, f32)>> {
    let mut order: Vec<usize> = (0..boxes.len()).collect();
    order.sort_by(|a, b| boxes[*b].1.total_cmp(&boxes[*a].1).then(a.cmp(b)));
    let mut corners = vec![(0.0, 0.0); boxes.len()];
    let (mut x, mut y, mut row) = (0.0_f32, 0.0_f32, 0.0_f32);
    for index in order {
        let (wide, high) = boxes[index];
        if x + wide > SIDE {
            (x, y, row) = (0.0, y + row, 0.0);
        }
        if x + wide > SIDE || y + high > SIDE {
            return None;
        }
        corners[index] = (x, y);
        x += wide;
        row = row.max(high);
    }
    Some(corners)
}

/// The outlines of all the letters, in the order of the sheet.
fn outlines() -> Vec<((Face, char), Outline)> {
    Face::ALL
        .into_iter()
        .filter_map(|face| Font::read(face.file()).map(|font| (face, font)))
        .flat_map(|(face, font)| {
            CHARACTERS
                .chars()
                .chain([' '])
                .filter_map(move |letter| Some(((face, letter), font.outline(letter)?)))
        })
        .collect()
}

impl Sheet {
    /// Lays out the sheet, with the letters as large as they fit.
    fn of(outlines: &[((Face, char), Outline)]) -> Self {
        let inks: Vec<Option<[f32; 4]>> = (outlines.iter())
            .map(|(_, outline)| around(&outline.rings))
            .collect();
        let boxes = |em: f32| -> Vec<(f32, f32)> {
            let side = |from: f32, to: f32| ((to - from) * em).ceil() + 2.0 * AROUND;
            inks.iter()
                .map(|ink| {
                    ink.map_or((0.0, 0.0), |[left, foot, right, top]| {
                        (side(left, right), side(foot, top))
                    })
                })
                .collect()
        };
        let (em, corners) = (1..=LARGEST)
            .rev()
            .find_map(|em| Some((f32::from(em), laid(&boxes(f32::from(em)))?)))
            .unwrap_or_default();
        let letters = (outlines.iter().zip(&inks).zip(&corners))
            .map(|(((key, outline), ink), (x, y))| {
                let (left, right) = sides(&outline.rings);
                let cut = ink.map(|[from, foot, to, top]| {
                    // The ink begins `AROUND` points inside its box.
                    let (u, v) = (x + AROUND - from * em, y + AROUND + top * em);
                    let edge = EDGE / em;
                    let ink = [from - edge, foot - edge, to + edge, top + edge];
                    let frame = [
                        (u + ink[0] * em) / SIDE,
                        (v - ink[1] * em) / SIDE,
                        (u + ink[2] * em) / SIDE,
                        (v - ink[3] * em) / SIDE,
                    ];
                    Cut { ink, frame }
                });
                let letter = Letter {
                    advance: outline.advance,
                    cut,
                    left,
                    right,
                };
                (*key, letter)
            })
            .collect();
        let capital = |face: Face| {
            let found = outlines.iter().zip(&inks);
            let mut tall = found.filter(|((key, _), _)| *key == (face, 'H'));
            tall.find_map(|(_, ink)| ink.map(|ink| ink[3]))
                .unwrap_or(0.7)
        };
        Self {
            letters,
            em,
            capitals: Face::ALL.map(capital),
        }
    }

    /// How high the capitals of a font are, in ems.
    pub fn capitals(&self, face: Face) -> f32 {
        let place = Face::ALL.iter().position(|known| *known == face);
        place.map_or(0.7, |place| self.capitals[place])
    }

    /// Whether a character can be written.
    pub fn has(&self, face: Face, letter: char) -> bool {
        self.letters.contains_key(&(face, letter))
    }

    /// How much nearer than its width says a letter comes to the one before.
    fn drawn_near(before: &Letter, after: &Letter) -> f32 {
        // The bands beside count too: a corner is as near as a side.
        let widest = |side: &Side, at: usize, more: fn(f32, f32) -> f32| {
            let near = &side[at.saturating_sub(1)..(at + 2).min(BANDS)];
            near.iter().flatten().copied().reduce(more)
        };
        let air = (0..BANDS)
            .filter_map(|at| {
                let right = widest(&before.right, at, f32::max)?;
                let left = widest(&after.left, at, f32::min)?;
                Some(before.advance - right + left)
            })
            .reduce(f32::min);
        air.map_or(0.0, |air| {
            ((air - USUAL_AIR) * TAKEN_AWAY.0).clamp(0.0, TAKEN_AWAY.1)
        })
    }

    /// A line of text as it comes from the pen, from left to right. A
    /// character the font does not have is left out.
    pub fn row(&self, face: Face, text: &str) -> Row {
        let mut row = Row::default();
        let (mut pen, mut before) = (0.0_f32, None::<&Letter>);
        let mut span: Option<(f32, f32)> = None;
        for letter in text
            .chars()
            .filter_map(|letter| self.letters.get(&(face, letter)))
        {
            if let Some(before) = before {
                pen -= Self::drawn_near(before, letter);
            }
            if let Some(cut) = letter.cut {
                let edge = EDGE / self.em;
                let ink = (pen + cut.ink[0] + edge, pen + cut.ink[2] - edge);
                span = Some(span.map_or(ink, |(from, to)| (from.min(ink.0), to.max(ink.1))));
                row.letters.push((pen, cut));
            }
            pen += letter.advance;
            before = Some(letter);
        }
        row.span = span.unwrap_or_default();
        row
    }
}

/// The sheet of our fonts.
pub fn sheet() -> &'static Sheet {
    static SHEET: OnceLock<Sheet> = OnceLock::new();
    SHEET.get_or_init(|| Sheet::of(&outlines()))
}

/// How rough a painted letter is.
const ROUGHNESS: u8 = 140;

/// Paints the sheet, `size` points a side.
pub(crate) fn paint(size: u32) -> Texture {
    let side = size as usize;
    let mut opacity = vec![0_u8; side * side];
    let scale = size as f32 / SIDE;
    let sheet = sheet();
    let em = sheet.em * scale;
    for (key, outline) in outlines() {
        let Some(cut) = sheet.letters.get(&key).and_then(|letter| letter.cut) else {
            continue;
        };
        // The squares the letter falls on, and where its line begins in them.
        let [left, foot, right, top] = cut.frame.map(|part| part * size as f32);
        let (x0, y0) = (
            left.floor().max(0.0) as usize,
            top.floor().max(0.0) as usize,
        );
        let (x1, y1) = (
            (right.ceil() as usize).min(side),
            (foot.ceil() as usize).min(side),
        );
        let (wide, high) = (x1 - x0, y1 - y0);
        let begins = left - x0 as f32 - cut.ink[0] * em;
        let stands = y1 as f32 - foot - cut.ink[1] * em;
        let picture = ink::filled(&outline.rings, em, (begins, stands), (wide, high));
        for (row, line) in picture.chunks_exact(wide.max(1)).enumerate() {
            let from = (y0 + row) * side + x0;
            for (point, ink) in opacity[from..from + wide].iter_mut().zip(line) {
                *point = (*point).max((ink.clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
            }
        }
    }
    let plain = |pixel: [u8; 4]| pixel.repeat(side * side);
    Texture {
        size,
        tile_metres: crate::Surface::Lettering.tile_metres(),
        albedo: opacity
            .iter()
            .flat_map(|ink| [255, 255, 255, *ink])
            .collect(),
        normal: plain([128, 128, 255, 255]),
        orm: plain([255, ROUGHNESS, 0, 255]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_character_is_on_the_sheet_in_every_font_apart_from_the_others() {
        let sheet = sheet();
        let mut frames: Vec<[f32; 4]> = Vec::new();
        for face in Face::ALL {
            for letter in CHARACTERS.chars() {
                let found = sheet.letters.get(&(face, letter));
                let cut = found.and_then(|letter| letter.cut);
                frames.push(
                    cut.unwrap_or_else(|| panic!("no {letter} in {face:?}"))
                        .frame,
                );
            }
            assert!(sheet.has(face, ' ') && !sheet.has(face, '\u{4e2d}'));
            assert!((0.6..0.8).contains(&sheet.capitals(face)));
        }
        // Between two letters there are at least a dozen points.
        let air = 12.0 / SIDE;
        for (index, [left, foot, right, top]) in frames.iter().enumerate() {
            assert!(*left >= 0.0 && *top >= 0.0 && *right <= 1.0 && *foot <= 1.0);
            assert!(left < right && top < foot);
            for [l, f, r, t] in &frames[index + 1..] {
                let apart = [l - right, left - r, t - foot, top - f];
                let most = apart.into_iter().fold(f32::NEG_INFINITY, f32::max);
                assert!(most >= air - 1e-4, "{most}");
            }
        }
        // A capital a hand high is painted in enough points for who stands
        // three metres away.
        assert!(sheet.em * sheet.capitals(Face::Bold) > 75.0, "{}", sheet.em);
    }

    #[test]
    fn the_sheet_is_the_same_letters_finer_or_coarser() {
        let (large, small) = (paint(512), paint(256));
        assert_eq!(large, paint(512));
        let ink = |texture: &Texture| {
            let points = texture.albedo.as_chunks::<4>().0;
            points.iter().map(|point| f32::from(point[3])).sum::<f32>() / points.len() as f32
        };
        assert!((ink(&large) / ink(&small) - 1.0).abs() < 0.02);
        assert!((15.0..90.0).contains(&ink(&large)), "{}", ink(&large));
        assert!(
            large
                .albedo
                .as_chunks::<4>()
                .0
                .iter()
                .all(|point| point[..3] == [255; 3])
        );
    }

    #[test]
    fn letters_follow_each_other_and_those_that_lean_apart_come_nearer() {
        let sheet = sheet();
        let wide = |text: &str| {
            let row = sheet.row(Face::Bold, text);
            row.span.1 - row.span.0
        };
        assert_eq!(sheet.row(Face::Bold, "BAR").letters.len(), 3);
        // A space moves the hand and shows nothing.
        assert_eq!(sheet.row(Face::Bold, "A B").letters.len(), 2);
        assert!(wide("A B") > wide("AB") + 0.1);
        let apart = wide("A") + wide("V");
        assert!(wide("AV") < apart, "{} and {apart}", wide("AV"));
        // Upright strokes keep their air.
        let bold = |letter: char| sheet.letters[&(Face::Bold, letter)].advance;
        let row = sheet.row(Face::Bold, "HIH");
        assert!((row.letters[2].0 - bold('H') - bold('I')).abs() < 0.03);
        // What cannot be written is not there.
        assert_eq!(sheet.row(Face::Serif, "\u{4e2d}").letters, []);
    }
}
