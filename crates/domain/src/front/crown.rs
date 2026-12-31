//! What crowns a front and what is set in its wall: the cornice under the
//! roof, or a parapet with merlons that hides it; rows of stones that
//! stand out of the brick.

/// The fewest and the most merlons along a front.
pub const MERLONS: (u8, u8) = (2, 80);
/// The thinnest and the thickest parapet.
pub const PARAPET: (f32, f32) = (0.2, 1.5);
/// The tallest merlon, from the parapet to its tips.
pub const TALLEST_MERLON: f32 = 4.0;
/// The most rows of stones on a front, and the most stones in a row.
pub const MOST_STONES: (usize, u8) = (8, 120);

/// The cornice under the roof: heights above the floor of the portico.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Eaves {
    /// Where the cornice starts.
    pub foot: f32,
    /// How far it reaches out of the wall.
    pub reach: f32,
}

/// The top of a merlon.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Merlon {
    /// Flat (the Guelph merlon).
    Square,
    /// Cut in a V between two tips (the Ghibelline merlon, a swallowtail).
    Swallowtail {
        /// How deep the cut is, from the tips.
        notch: f32,
    },
}

/// A parapet with merlons in place of the cornice: the roof is behind it.
/// Heights above the floor of the portico.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Battlements {
    /// How many merlons stand along the front, one at each end.
    pub merlons: u8,
    /// The top of the parapet, between two merlons.
    pub sill: f32,
    /// The top of the merlons.
    pub top: f32,
    /// How wide a merlon is.
    pub width: f32,
    /// How its top is cut.
    pub shape: Merlon,
    /// How thick parapet and merlons are.
    pub thick: f32,
    /// The cornice of dentils under the parapet: where it starts and ends.
    pub dentils: Option<(f32, f32)>,
}

impl Battlements {
    /// The distance from the middle of a merlon to the middle of the next
    /// along a wall `length` long, with a merlon flush with each end.
    pub fn pitch(&self, length: f32) -> f32 {
        (length - self.width) / f32::from(self.merlons.max(2) - 1)
    }

    /// The same merlons on another wall of the building, `length` long: as
    /// near the pitch they have on the front (`front` long) as a whole
    /// number of them allows, one flush with each end. None on a wall too
    /// short for two.
    pub fn along(&self, front: f32, length: f32) -> Option<Self> {
        let pitch = self.pitch(front);
        if length < self.width * 2.0 + 0.3 || pitch <= self.width {
            return None;
        }
        let gaps = ((length - self.width) / pitch).round().clamp(1.0, 250.0);
        // No tighter than merlons with a hand between them.
        let most = ((length - self.width) / (self.width + 0.1))
            .floor()
            .max(1.0);
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a whole number from 1 to 250, clamped just above"
        )]
        let merlons = gaps.min(most) as u8 + 1;
        Some(Self { merlons, ..*self })
    }

    /// Whether they fit a front `length` long whose openings end at
    /// `highest`. One merlon alone is a `crest`: it is as wide as the front,
    /// which is for the measures of the high merlon to say.
    pub(crate) fn fit(&self, length: f32, highest: f32, crest: bool) -> bool {
        let cut = match self.shape {
            Merlon::Square => true,
            Merlon::Swallowtail { notch } => notch > 0.0 && notch < self.top - self.sill,
        };
        let dentils = |(from, to): (f32, f32)| from >= highest && to > from && to <= self.sill;
        let alone = crest && self.merlons == 1;
        (alone || (MERLONS.0..=MERLONS.1).contains(&self.merlons))
            && self.sill >= highest
            && self.top >= self.sill + 0.3
            && self.top <= self.sill + TALLEST_MERLON
            && self.width >= 0.3
            // Between two merlons there is a gap one can look through.
            && (alone || self.pitch(length) >= self.width + 0.2)
            && cut
            && (PARAPET.0..=PARAPET.1).contains(&self.thick)
            && self.dentils.is_none_or(dentils)
    }
}

/// What ends a front at the top.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Crown {
    /// The cornice under the eaves of the building, which nobody measured.
    #[default]
    Unmeasured,
    /// A cornice somebody measured.
    Cornice(Eaves),
    /// A parapet with merlons.
    Battlements(Battlements),
}

/// A row of stones set in the wall at equal distances, standing out of
/// it: blocks, or the corbels that once carried something.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StoneRow {
    /// Where the stones start, above the floor of the portico.
    pub foot: f32,
    /// How many they are.
    pub count: u8,
    /// How wide each is, how high, how far out of the wall.
    pub width: f32,
    /// How high each is.
    pub height: f32,
    /// How far each stands out of the wall.
    pub reach: f32,
    /// The middle of the first, as a distance along the front from its left end.
    pub first: f32,
    /// The distance from the middle of one to the middle of the next.
    pub pitch: f32,
}

impl StoneRow {
    /// The middle of every stone, as a distance along the front from its left end.
    pub fn middles(&self) -> impl Iterator<Item = f32> + '_ {
        (0..self.count).map(|stone| self.first + f32::from(stone) * self.pitch)
    }

    /// The same stones on another wall of the building, `length` long: at
    /// the same pitch, centred. None on a wall too short for one.
    pub fn along(&self, length: f32) -> Option<Self> {
        let room = length - self.width - 0.4;
        if room < 0.0 || self.pitch <= 0.0 {
            return None;
        }
        let more = (room / self.pitch).floor().clamp(0.0, 250.0);
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a whole number from 0 to 250, clamped just above"
        )]
        let count = more as u8 + 1;
        Some(Self {
            count,
            first: (length - more * self.pitch) * 0.5,
            ..*self
        })
    }

    /// From where to where the row runs along the front.
    pub fn span(&self) -> (f32, f32) {
        let last = self.first + f32::from(self.count.max(1) - 1) * self.pitch;
        (self.first - self.width * 0.5, last + self.width * 0.5)
    }

    /// Whether the row is made of stones one can set in a wall `length`
    /// long, between the heights `low` and `high`.
    pub(crate) fn fits(&self, length: f32, (low, high): (f32, f32)) -> bool {
        let (from, to) = self.span();
        (1..=MOST_STONES.1).contains(&self.count)
            && (0.05..=2.0).contains(&self.width)
            && (0.05..=2.0).contains(&self.height)
            && (0.01..=1.0).contains(&self.reach)
            && self.pitch >= self.width
            && from >= 0.0
            && to <= length
            && self.foot >= low
            && self.foot + self.height <= high
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The merlons of the Arengo, on the 39 m the map gives its front.
    fn arengo() -> Battlements {
        Battlements {
            merlons: 17,
            sill: 20.9,
            top: 22.42,
            width: 1.43,
            shape: Merlon::Swallowtail { notch: 0.45 },
            thick: 0.45,
            dentils: Some((20.05, 20.34)),
        }
    }

    #[test]
    fn merlons_stand_at_equal_distances_with_one_flush_at_each_end() {
        let merlons = arengo();
        assert!(merlons.fit(39.0, 15.3, false));
        // Sixteen gaps between seventeen merlons.
        assert!((merlons.pitch(39.0) - 2.348).abs() < 1e-3);
    }

    #[test]
    fn merlons_and_stones_go_round_the_building_at_the_pitch_of_the_front() {
        let merlons = arengo();
        // A flank of 16.9 m: seven gaps of 2.21 m are nearest to the 2.35 m of the front.
        let flank = merlons.along(39.0, 16.9).expect("merlons on the flank");
        assert_eq!(flank.merlons, 8);
        assert!((flank.pitch(16.9) - 2.21).abs() < 0.01);
        assert_eq!((flank.sill, flank.top, flank.width), (20.9, 22.42, 1.43));
        // A wall as long as the front has the same merlons; a stub has none.
        assert_eq!(merlons.along(39.0, 39.0), Some(merlons));
        assert_eq!(merlons.along(39.0, 2.0), None);
        // Stones keep their pitch and are centred on the wall.
        let row = StoneRow {
            foot: 17.7,
            count: 13,
            width: 0.46,
            height: 0.33,
            reach: 0.25,
            first: 2.8,
            pitch: 2.79,
        };
        let flank = row.along(16.9).expect("stones on the flank");
        assert_eq!(flank.count, 6);
        let (from, to) = flank.span();
        assert!((from - (16.9 - to)).abs() < 1e-4 && from > 0.2);
        assert!((flank.pitch - 2.79).abs() < 1e-6);
        assert_eq!(row.along(0.5), None);
    }

    #[test]
    fn battlements_that_could_not_be_built_do_not_fit() {
        let refused = |change: &dyn Fn(&mut Battlements)| {
            let mut merlons = arengo();
            change(&mut merlons);
            !merlons.fit(39.0, 15.3, false)
        };
        assert!(refused(&|m| m.merlons = 1));
        // Too many to leave a gap between them.
        assert!(refused(&|m| m.merlons = 27));
        // A parapet among the windows, merlons lower than it, or towers.
        assert!(refused(&|m| m.sill = 14.0));
        assert!(refused(&|m| m.top = 20.9));
        assert!(refused(&|m| m.top = 30.0));
        // A cut deeper than the merlon, a parapet a brick thick.
        assert!(refused(&|m| m.shape = Merlon::Swallowtail { notch: 2.0 }));
        assert!(refused(&|m| m.thick = 0.05));
        assert!(refused(&|m| m.width = f32::NAN));
        // Dentils above the parapet, or among the windows.
        assert!(refused(&|m| m.dentils = Some((20.8, 21.2))));
        assert!(refused(&|m| m.dentils = Some((14.0, 14.3))));
        assert!(!refused(&|m| m.shape = Merlon::Square));
    }

    #[test]
    fn a_row_of_stones_runs_inside_the_wall_it_is_set_in() {
        // The thirteen white stones of the Arengo.
        let row = StoneRow {
            foot: 17.53,
            count: 13,
            width: 0.46,
            height: 0.33,
            reach: 0.04,
            first: 2.8,
            pitch: 2.79,
        };
        assert!(row.fits(39.0, (10.37, 20.9)));
        let middles: Vec<f32> = row.middles().collect();
        assert_eq!(middles.len(), 13);
        assert!((middles[12] - 36.28).abs() < 1e-3);
        let (from, to) = row.span();
        assert!((from - 2.57).abs() < 1e-3 && (to - 36.51).abs() < 1e-3);
        // Past the end of the wall, over its top, stones that overlap, none at all.
        assert!(!row.fits(36.0, (10.37, 20.9)));
        assert!(!row.fits(39.0, (10.37, 17.7)));
        assert!(!StoneRow { pitch: 0.3, ..row }.fits(39.0, (10.37, 20.9)));
        assert!(!StoneRow { count: 0, ..row }.fits(39.0, (10.37, 20.9)));
        assert!(!StoneRow { reach: 3.0, ..row }.fits(39.0, (10.37, 20.9)));
    }
}
