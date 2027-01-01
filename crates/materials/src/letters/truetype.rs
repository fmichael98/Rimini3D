//! Reads the outlines of the letters out of a TrueType file: just the tables
//! a sheet of letters needs (which glyph a character has, how wide it is, the
//! curves of its edge), no hints, no kerning. The fonts are ours and never
//! change; one that is not whole gives fewer letters, never a crash.

/// A point of the plane of a letter, in ems: right, and up from the line the
/// letters stand on.
pub(super) type Point = [f32; 2];

/// The straight pieces a curve is drawn with: at a tenth of a metre high a
/// letter is then true to a few hundredths of a millimetre.
const PIECES: u8 = 8;
/// How deep a letter may be made of other letters (an accent on a vowel is
/// one step).
const DEEPEST: u8 = 4;

/// The outline of a letter and how far it moves the hand on.
#[derive(Debug, Clone, PartialEq, Default)]
pub(super) struct Outline {
    /// Closed rings, their last point joined to the first.
    pub rings: Vec<Vec<Point>>,
    /// How far the next letter begins from where this one does, in ems.
    pub advance: f32,
}

/// A font file, with the places of its tables.
#[derive(Debug, Clone, Copy)]
pub(super) struct Font<'a> {
    bytes: &'a [u8],
    glyphs: usize,
    places: usize,
    widths: usize,
    characters: usize,
    /// How many letters have a width of their own; the others share the last.
    with_width: usize,
    /// How many units an em is.
    em: f32,
    /// Whether the places of the letters are written long.
    long: bool,
}

/// A point of an outline as the file has it: on the curve, or pulling it.
#[derive(Debug, Clone, Copy)]
struct Knot {
    at: Point,
    on: bool,
}

/// How a letter is placed in the letter it is a part of.
#[derive(Debug, Clone, Copy)]
struct Placed {
    /// Its axes: right, then up.
    axes: [Point; 2],
    shift: Point,
}

impl Placed {
    const AS_IT_IS: Self = Self {
        axes: [[1.0, 0.0], [0.0, 1.0]],
        shift: [0.0, 0.0],
    };

    fn put(&self, [x, y]: Point) -> Point {
        [0, 1].map(|side| self.axes[0][side] * x + self.axes[1][side] * y + self.shift[side])
    }

    /// This placement of something already placed by `inner`.
    fn after(&self, inner: &Self) -> Self {
        let axis =
            |[x, y]: Point| [0, 1].map(|side| self.axes[0][side] * x + self.axes[1][side] * y);
        Self {
            axes: inner.axes.map(axis),
            shift: self.put(inner.shift),
        }
    }
}

fn halfway(a: Point, b: Point) -> Point {
    [0, 1].map(|side| f32::midpoint(a[side], b[side]))
}

impl<'a> Font<'a> {
    /// Finds the tables of a font; nothing if one is missing.
    pub(super) fn read(bytes: &'a [u8]) -> Option<Self> {
        let head = table(bytes, *b"head")?;
        let font = Self {
            bytes,
            glyphs: table(bytes, *b"glyf")?,
            places: table(bytes, *b"loca")?,
            widths: table(bytes, *b"hmtx")?,
            characters: characters(bytes, table(bytes, *b"cmap")?)?,
            with_width: usize::from(half(bytes, table(bytes, *b"hhea")? + 34)?),
            em: f32::from(half(bytes, head + 18)?),
            long: half(bytes, head + 50)? != 0,
        };
        (font.em > 0.0 && font.with_width > 0).then_some(font)
    }

    /// Which letter of the file a character is; nothing if the font does not
    /// have it. The table (format 4) is a list of runs of characters.
    fn number_of(&self, character: char) -> Option<usize> {
        let wanted = u16::try_from(u32::from(character)).ok()?;
        let at = self.characters;
        let runs = usize::from(half(self.bytes, at + 6)?) / 2;
        let (ends, starts) = (at + 14, at + 16 + runs * 2);
        let (shifts, offsets) = (starts + runs * 2, starts + runs * 4);
        let run = (0..runs)
            .find(|run| half(self.bytes, ends + run * 2).is_some_and(|end| end >= wanted))?;
        let start = half(self.bytes, starts + run * 2)?;
        let step = wanted.checked_sub(start)?;
        let shift = half(self.bytes, shifts + run * 2)?;
        let offset = half(self.bytes, offsets + run * 2)?;
        let number = if offset == 0 {
            wanted.wrapping_add(shift)
        } else {
            let place = offsets + run * 2 + usize::from(offset) + usize::from(step) * 2;
            match half(self.bytes, place)? {
                0 => 0,
                number => number.wrapping_add(shift),
            }
        };
        (number != 0).then_some(usize::from(number))
    }

    /// The outline of a character; nothing if the font does not have it.
    pub(super) fn outline(&self, character: char) -> Option<Outline> {
        let number = self.number_of(character)?;
        let own = number.min(self.with_width - 1);
        let advance = f32::from(half(self.bytes, self.widths + own * 4)?) / self.em;
        let mut rings = Vec::new();
        self.draw(number, &Placed::AS_IT_IS, DEEPEST, &mut rings)?;
        Some(Outline { rings, advance })
    }

    /// Adds the rings of a letter of the file, placed; nothing if it cannot
    /// be read.
    fn draw(
        &self,
        number: usize,
        placed: &Placed,
        deep: u8,
        rings: &mut Vec<Vec<Point>>,
    ) -> Option<()> {
        let place = |number: usize| -> Option<usize> {
            if self.long {
                usize::try_from(whole(self.bytes, self.places + number * 4)?).ok()
            } else {
                Some(usize::from(half(self.bytes, self.places + number * 2)?) * 2)
            }
        };
        let (from, to) = (place(number)?, place(number + 1)?);
        // A space has no outline.
        if to <= from {
            return Some(());
        }
        let at = self.glyphs + from;
        match usize::try_from(signed(self.bytes, at)?) {
            Ok(count) => self.simple(at + 10, count, placed, rings),
            Err(_) => self.composite(at + 10, placed, deep.checked_sub(1)?, rings),
        }
    }

    /// A letter made of other letters: an accent on a vowel.
    fn composite(
        &self,
        mut at: usize,
        placed: &Placed,
        deep: u8,
        rings: &mut Vec<Vec<Point>>,
    ) -> Option<()> {
        const WORDS: u16 = 0x1;
        const A_SHIFT: u16 = 0x2;
        const ONE_SCALE: u16 = 0x8;
        const MORE: u16 = 0x20;
        const TWO_SCALES: u16 = 0x40;
        const FOUR_SCALES: u16 = 0x80;
        loop {
            let (flags, number) = (half(self.bytes, at)?, half(self.bytes, at + 2)?);
            at += 4;
            let shift = if flags & WORDS != 0 {
                let both = [signed(self.bytes, at)?, signed(self.bytes, at + 2)?];
                at += 4;
                both.map(f32::from)
            } else {
                let byte = |at: usize| self.bytes.get(at).map(|byte| byte.cast_signed());
                let both = [byte(at)?, byte(at + 1)?];
                at += 2;
                both.map(f32::from)
            };
            // A part pinned to a point of another is not in our fonts.
            if flags & A_SHIFT == 0 {
                return None;
            }
            let mut axes = Placed::AS_IT_IS.axes;
            let mut scale = || {
                let read = signed(self.bytes, at).map(|value| f32::from(value) / 16384.0);
                at += 2;
                read
            };
            if flags & ONE_SCALE != 0 {
                axes[0][0] = scale()?;
                axes[1][1] = axes[0][0];
            } else if flags & TWO_SCALES != 0 {
                (axes[0][0], axes[1][1]) = (scale()?, scale()?);
            } else if flags & FOUR_SCALES != 0 {
                axes = [[scale()?, scale()?], [scale()?, scale()?]];
            }
            let part = Placed {
                axes,
                shift: shift.map(|units| units / self.em),
            };
            self.draw(usize::from(number), &placed.after(&part), deep, rings)?;
            if flags & MORE == 0 {
                return Some(());
            }
        }
    }

    /// A letter with an outline of its own, of `count` rings.
    fn simple(
        &self,
        at: usize,
        count: usize,
        placed: &Placed,
        rings: &mut Vec<Vec<Point>>,
    ) -> Option<()> {
        let ends: Vec<usize> = (0..count)
            .map(|ring| half(self.bytes, at + ring * 2).map(usize::from))
            .collect::<Option<_>>()?;
        let points = ends.last()? + 1;
        let hints = usize::from(half(self.bytes, at + count * 2)?);
        let mut at = at + count * 2 + 2 + hints;
        let mut flags: Vec<u8> = Vec::with_capacity(points);
        while flags.len() < points {
            const AGAIN: u8 = 8;
            let flag = *self.bytes.get(at)?;
            at += 1;
            flags.push(flag);
            if flag & AGAIN != 0 {
                let times = usize::from(*self.bytes.get(at)?);
                at += 1;
                flags.extend(core::iter::repeat_n(flag, times));
            }
        }
        flags.truncate(points);
        let across = self.steps(&mut at, &flags, (0x02, 0x10))?;
        let up = self.steps(&mut at, &flags, (0x04, 0x20))?;
        let knots: Vec<Knot> = (flags.iter().zip(across.iter().zip(&up)))
            .map(|(flag, (x, y))| Knot {
                at: placed.put([x / self.em, y / self.em]),
                on: flag & 1 != 0,
            })
            .collect();
        let mut first = 0;
        for end in ends {
            rings.push(bent(knots.get(first..=end)?));
            first = end + 1;
        }
        Some(())
    }

    /// The coordinates of the points along one side, each written as a step
    /// from the one before; `bits` say of each whether the step is a byte,
    /// and then which way it goes, or else whether there is none.
    fn steps(&self, at: &mut usize, flags: &[u8], bits: (u8, u8)) -> Option<Vec<f32>> {
        let mut here = 0_i32;
        let mut all = Vec::with_capacity(flags.len());
        for flag in flags {
            if flag & bits.0 != 0 {
                let step = i32::from(*self.bytes.get(*at)?);
                *at += 1;
                here += if flag & bits.1 != 0 { step } else { -step };
            } else if flag & bits.1 == 0 {
                here += i32::from(signed(self.bytes, *at)?);
                *at += 2;
            }
            all.push(here as f32);
        }
        Some(all)
    }
}

/// A ring of knots as a ring of short straight pieces. Between two knots
/// that pull there is a point on the curve, half way.
fn bent(knots: &[Knot]) -> Vec<Point> {
    let mut full: Vec<Knot> = Vec::with_capacity(knots.len() * 2);
    let mut before = knots.last();
    for knot in knots {
        if let Some(last) = before.filter(|last| !last.on && !knot.on) {
            full.push(Knot {
                at: halfway(last.at, knot.at),
                on: true,
            });
        }
        full.push(*knot);
        before = Some(knot);
    }
    let Some(first) = full.iter().position(|knot| knot.on) else {
        return Vec::new();
    };
    full.rotate_left(first);
    let mut ring = Vec::new();
    for (index, knot) in full.iter().enumerate() {
        if knot.on {
            ring.push(knot.at);
            continue;
        }
        // On both sides of a knot that pulls there is one on the curve.
        let (start, end) = (full[index - 1].at, full[(index + 1) % full.len()].at);
        for piece in 1..PIECES {
            let t = f32::from(piece) / f32::from(PIECES);
            let s = 1.0 - t;
            ring.push(
                [0, 1].map(|side| {
                    s * s * start[side] + 2.0 * s * t * knot.at[side] + t * t * end[side]
                }),
            );
        }
    }
    ring
}

fn half(bytes: &[u8], at: usize) -> Option<u16> {
    bytes
        .get(at..)?
        .first_chunk()
        .map(|two| u16::from_be_bytes(*two))
}

fn signed(bytes: &[u8], at: usize) -> Option<i16> {
    half(bytes, at).map(u16::cast_signed)
}

fn whole(bytes: &[u8], at: usize) -> Option<u32> {
    bytes
        .get(at..)?
        .first_chunk()
        .map(|four| u32::from_be_bytes(*four))
}

/// Where a table of the file begins.
fn table(bytes: &[u8], name: [u8; 4]) -> Option<usize> {
    let count = usize::from(half(bytes, 4)?);
    (0..count)
        .map(|index| 12 + index * 16)
        .find(|at| bytes.get(*at..at + 4) == Some(&name))
        .and_then(|at| usize::try_from(whole(bytes, at + 8)?).ok())
}

/// Where the list of the characters of Unicode begins, in its usual form.
fn characters(bytes: &[u8], at: usize) -> Option<usize> {
    let count = usize::from(half(bytes, at + 2)?);
    (0..count).find_map(|index| {
        let entry = at + 4 + index * 8;
        let place = at + usize::try_from(whole(bytes, entry + 4)?).ok()?;
        let unicode = matches!(
            (half(bytes, entry)?, half(bytes, entry + 2)?),
            (3, 1) | (0, _)
        );
        (unicode && half(bytes, place)? == 4).then_some(place)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const LATO: &[u8] = include_bytes!("../../../../assets/fonts/Lato-Regular.ttf");

    /// The area a ring goes round, counted positive on one side.
    fn area(ring: &[Point]) -> f32 {
        (0..ring.len())
            .map(|index| {
                let (a, b) = (ring[index], ring[(index + 1) % ring.len()]);
                (a[0] * b[1] - b[0] * a[1]) * 0.5
            })
            .sum()
    }

    #[test]
    fn a_letter_has_the_rings_and_the_size_of_its_shape() {
        let font = Font::read(LATO).expect("a font");
        // One ring, two rings (a hole), three.
        for (character, rings) in [('I', 1), ('O', 2), ('B', 3), ('i', 2)] {
            let outline = font.outline(character).expect("a letter");
            assert_eq!(outline.rings.len(), rings, "{character}");
        }
        let straight = font.outline('I').expect("an I");
        let top = straight.rings[0].iter().map(|at| at[1]).fold(0.0, f32::max);
        let foot = straight.rings[0].iter().map(|at| at[1]).fold(1.0, f32::min);
        assert!(
            (top - 1433.0 / 2000.0).abs() < 1e-3 && foot.abs() < 1e-3,
            "{foot} {top}"
        );
        // An O is a hoop: its hole goes round the other way.
        let round = font.outline('O').expect("an O");
        let [a, b] = [0, 1].map(|ring| area(&round.rings[ring]));
        assert!(a * b < 0.0 && a.abs().max(b.abs()) > 0.4, "{a} {b}");
        let space = font.outline(' ').expect("a space");
        assert_eq!(space.rings, Vec::<Vec<Point>>::new());
        assert!(font.outline(' ').expect("a space").advance > 0.1);
    }

    #[test]
    fn an_accent_stands_over_its_vowel() {
        let font = Font::read(LATO).expect("a font");
        let height = |character: char| {
            let outline = font.outline(character).expect("a letter");
            let points = outline.rings.into_iter().flatten();
            points.map(|at| at[1]).fold(0.0, f32::max)
        };
        assert!(height('È') > height('E') + 0.1);
        assert!(height('ò') > height('o') + 0.1);
    }

    #[test]
    fn a_font_cut_short_and_a_letter_it_has_not_are_nothing_and_no_crash() {
        assert!(Font::read(&LATO[..200]).is_none());
        assert!(Font::read(b"not a font at all").is_none());
        let font = Font::read(LATO).expect("a font");
        assert!(font.outline('\u{4e2d}').is_none());
        // The tables are there, the letters are not.
        let half = &LATO[..LATO.len() / 4];
        if let Some(font) = Font::read(half) {
            for character in 'A'..='z' {
                let _ = font.outline(character);
            }
        }
    }
}
