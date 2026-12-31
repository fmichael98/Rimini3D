//! The walls of a palace that are not its front on the arcade. Nobody
//! measures them one by one: either they are plain, as those of any
//! building, or they are *like the front* above its arcade: the same wall,
//! the same string course and the same crown going round the building, and
//! rows of windows at an even pitch.

/// The most rows of windows on a side.
pub const MOST_SIDE_ROWS: usize = 8;
/// How far from a corner of the building the first window of a row keeps,
/// in metres.
pub const FROM_THE_CORNER: f32 = 1.2;

/// A row of windows on the sides: all alike, at an even pitch. Heights
/// above the floor of the portico, as on the front.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SideRow {
    /// The sill.
    pub sill: f32,
    /// The top of the opening (the crown of its arch, if it is round).
    pub lintel: f32,
    /// How wide each window is.
    pub width: f32,
    /// The distance from the middle of one to the middle of the next.
    pub pitch: f32,
    /// Whether the opening ends in a half circle.
    pub round: bool,
}

impl SideRow {
    /// The middle of every window along a wall `length` long: as many as
    /// stand at the pitch clear of the two corners, centred on the wall.
    pub fn middles(&self, length: f32) -> Vec<f32> {
        let room = length - 2.0 * FROM_THE_CORNER - self.width;
        if room < 0.0 || self.pitch <= 0.0 {
            return Vec::new();
        }
        let more = (room / self.pitch).floor().min(200.0);
        let first = (length - more * self.pitch) * 0.5;
        let mut middles = Vec::new();
        let mut at = first;
        while at < length - FROM_THE_CORNER - self.width * 0.5 + 1e-3 {
            middles.push(at);
            at += self.pitch;
        }
        middles
    }

    /// Whether it is a row of windows, between the heights `low` and `high`.
    pub(crate) fn fits(&self, (low, high): (f32, f32)) -> bool {
        let tall = self.lintel - self.sill;
        self.sill >= low
            && self.lintel <= high
            && (0.3..=6.0).contains(&self.width)
            && tall >= 0.3
            && (!self.round || tall > self.width * 0.5)
            && self.pitch >= self.width + 0.3
    }
}

/// How the walls that are not the front are made.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum Sides {
    /// Nobody looked: plain walls, as those of any building.
    #[default]
    Unmeasured,
    /// Like the front above its arcade, with these rows of windows from
    /// the lowest up.
    Like(Vec<SideRow>),
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row() -> SideRow {
        SideRow {
            sill: 10.0,
            lintel: 12.0,
            width: 1.0,
            pitch: 4.0,
            round: true,
        }
    }

    #[test]
    fn windows_stand_at_their_pitch_centred_and_clear_of_the_corners() {
        // 17 m: room for four windows 4 m apart, 2.5 m from each corner.
        let middles = row().middles(17.0);
        assert_eq!(middles, vec![2.5, 6.5, 10.5, 14.5]);
        // A wall too short for one window has none; just long enough, one in the middle.
        assert_eq!(row().middles(3.0).len(), 0);
        assert_eq!(row().middles(3.6), vec![1.8]);
    }

    #[test]
    fn a_row_is_refused_when_it_is_no_row_of_windows() {
        assert!(row().fits((0.3, 20.0)));
        assert!(!row().fits((0.3, 11.0)), "above the wall");
        assert!(!row().fits((10.5, 20.0)), "below what it stands on");
        let close = SideRow {
            pitch: 1.1,
            ..row()
        };
        assert!(!close.fits((0.3, 20.0)), "one window into the next");
        let squat = SideRow {
            lintel: 10.4,
            ..row()
        };
        assert!(!squat.fits((0.3, 20.0)), "a round head needs its height");
    }
}
