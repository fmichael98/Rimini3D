//! What a medieval town hall has that the measures of arches, windows and
//! merlons do not say: one merlon in the middle that is wider and higher
//! than the others, a parapet that climbs with the roof on the two walls
//! beside the front, a cornice of little arches on corbels, iron grates
//! that close the arches of the ground floor, the holes the scaffolding of
//! its builders left. The Palazzo del Podestà in piazza Cavour has them all.

use super::{ArcadeFront, Battlements, FrontError, Portal};
use crate::city::Colour;

/// The highest a gabled parapet climbs above the one of the front.
pub const HIGHEST_GABLE: f32 = 8.0;
/// The most rows of putlog holes on a wall.
pub const MOST_PUTLOG_ROWS: usize = 12;

/// The merlon in the middle of a front that is wider and higher than the others.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HighMerlon {
    /// How wide it is.
    pub width: f32,
    /// Where it ends, above the floor of the portico.
    pub top: f32,
}

/// A cornice of little round arches on corbels: heights above the floor
/// of the portico.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Archetti {
    /// Where the corbels start.
    pub from: f32,
    /// Where the cornice ends, at the top.
    pub to: f32,
    /// The distance from one corbel to the next.
    pub pitch: f32,
}

/// Grates of iron over glass that close the arches of a portico.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grate {
    /// How high the low wall they stand on is, above the floor.
    pub sill: f32,
    /// The arch whose grate is a gate, down to the floor: counted from 0
    /// from the left end of the front.
    pub gate: Option<u8>,
    /// The ornament in the middle of each.
    pub rosette: Option<Rosette>,
}

/// A square of wrought iron leaves and scrolls that takes the place of some
/// meshes of a grate, on the axis of the arch.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rosette {
    /// How high its middle is, above the floor.
    pub at: f32,
    /// How wide and how high it is.
    pub side: f32,
}

impl Grate {
    /// Where the grate of an arch starts, above the floor.
    pub fn sill_of(&self, arch: u8) -> f32 {
        if self.gate == Some(arch) {
            0.0
        } else {
            self.sill
        }
    }
}

/// The holes builders left in a wall where their scaffolding went in: rows
/// of them at equal distances, but where a window is.
#[derive(Debug, Clone, PartialEq)]
pub struct Putlogs {
    /// The middle of the first, along the front from its left end.
    pub first: f32,
    /// The distance from one to the next.
    pub pitch: f32,
    /// How high each row is, above the floor of the portico.
    pub rows: Vec<f32>,
}

impl Putlogs {
    /// The middles of the holes of a row along a wall `length` long.
    pub fn middles(&self, length: f32) -> impl Iterator<Item = f32> + '_ {
        core::iter::successors(Some(self.first), |at| Some(at + self.pitch))
            .take_while(move |at| *at <= length - 0.2)
    }
}

/// What a medieval front has besides its arches, windows and merlons.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Gothic {
    /// The merlon in the middle, when it is not like the others.
    pub high_merlon: Option<HighMerlon>,
    /// How much the parapet of the two walls beside the front climbs, from
    /// each end to the middle, over the roof whose gables they are: they
    /// have merlons, but no cornice.
    pub gable: Option<f32>,
    /// The cornice of little arches under the top of the front and of the
    /// walls that end like it.
    pub archetti: Option<Archetti>,
    /// The grates that close the arches.
    pub grate: Option<Grate>,
    /// The holes of the scaffolding.
    pub putlogs: Option<Putlogs>,
    /// The brick the bands around the arches are of, when they are not of stone.
    pub brick_bands: Option<Colour>,
    /// The colour of the caps of the merlons, when they are not of the
    /// stone of the front.
    pub caps: Option<Colour>,
    /// Whether the stones the arches spring from are carved with leaves.
    pub carved: bool,
    /// What dresses its doorway, on a front of one arch.
    pub portal: Option<Portal>,
}

/// Where a merlon stands along a wall, and how high it rises.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MerlonPlace {
    /// Where it starts, as a distance along the wall from its left end.
    pub from: f32,
    /// Where it ends.
    pub to: f32,
    /// The top of the parapet on its left and on its right.
    pub sill: (f32, f32),
    /// Its top, above the floor of the portico.
    pub top: f32,
    /// Whether it is the one in the middle, wider and higher.
    pub high: bool,
}

impl Battlements {
    /// Where every merlon stands along a wall `length` long: one flush with
    /// each end, the others at equal distances. With a `high` merlon in
    /// the middle the others stand in two rows, one on each side of it,
    /// as far from it as from one another.
    pub fn places(&self, length: f32, high: Option<HighMerlon>) -> Vec<MerlonPlace> {
        let plain = |from: f32| MerlonPlace {
            from,
            to: from + self.width,
            sill: (self.sill, self.sill),
            top: self.top,
            high: false,
        };
        let Some(high) = high.filter(|_| self.merlons % 2 == 1) else {
            let pitch = self.pitch(length);
            return (0..self.merlons)
                .map(|merlon| plain(f32::from(merlon) * pitch))
                .collect();
        };
        let middle = MerlonPlace {
            from: f32::midpoint(length, -high.width),
            to: f32::midpoint(length, high.width),
            top: high.top,
            high: true,
            ..plain(0.0)
        };
        let beside = self.merlons / 2;
        if beside == 0 {
            return vec![middle];
        }
        let pitch = (length - high.width) / f32::from(2 * beside);
        let left = (0..beside).map(|merlon| plain(f32::from(merlon) * pitch));
        let right = (0..beside)
            .rev()
            .map(|merlon| plain(length - self.width - f32::from(merlon) * pitch));
        left.chain(core::iter::once(middle)).chain(right).collect()
    }

    /// Where every merlon stands along a gabled wall `length` long, whose
    /// parapet climbs by `rise` from each end to the middle: each as much
    /// over the parapet at its own middle as those of the front.
    pub fn climbing(&self, length: f32, rise: f32) -> Vec<MerlonPlace> {
        let mut places = self.places(length, None);
        for place in &mut places {
            let up = |at: f32| gable_at(length, rise, at);
            place.top += up(f32::midpoint(place.from, place.to));
            place.sill = (self.sill + up(place.from), self.sill + up(place.to));
        }
        places
    }
}

/// How much higher than at its ends the top of a gabled wall `length` long
/// is at a distance `at` along it, when it climbs by `rise` to the middle.
pub fn gable_at(length: f32, rise: f32, at: f32) -> f32 {
    let half = (length * 0.5).max(0.01);
    rise * (1.0 - (at - half).abs() / half).clamp(0.0, 1.0)
}

impl Gothic {
    /// Checks all of it against the front it is on: `top` is where its
    /// wall ends, `highest` where its highest opening does.
    pub(super) fn fits(
        &self,
        front: &ArcadeFront,
        top: f32,
        highest: f32,
    ) -> Result<(), FrontError> {
        let length = front.length();
        let merlons = front.battlements();
        let high_fits = |high: HighMerlon| {
            merlons.is_some_and(|merlons| {
                let beside = f32::from(merlons.merlons - 1);
                let room = if merlons.merlons == 1 {
                    // Nothing but the one in the middle, as wide as the front.
                    high.width <= length + 0.01
                } else {
                    // Between two merlons there is still a gap to look through.
                    high.width <= length * 0.5
                        && (length - high.width) / beside >= merlons.width + 0.2
                };
                merlons.merlons % 2 == 1
                    && high.width >= merlons.width.min(length)
                    && (merlons.top..=merlons.top + 4.0).contains(&high.top)
                    && room
            })
        };
        let arches_fit = |arches: Archetti| {
            arches.from >= highest
                && arches.to >= arches.from + 0.2
                && arches.to <= top
                && (0.15..=2.0).contains(&arches.pitch)
        };
        let rosette_fits = |rosette: Rosette| {
            let half = rosette.side * 0.5;
            (0.2..=2.0).contains(&rosette.side)
                && rosette.at - half >= 0.0
                && rosette.at + half <= front.crown()
                && half < front.radius()
        };
        let portal_fits = |portal: Portal| {
            let arch = (
                front.springing(),
                front.crown(),
                front.archivolt().unwrap_or(0.0),
            );
            !front.is_walled()
                && front.bays() == 1
                && portal.fits((length, front.radius()), arch, (front.cornice(), top))
        };
        let grate_fits = |grate: Grate| {
            !front.is_walled()
                && grate.rosette.is_none_or(rosette_fits)
                && (0.0..=front.springing() - 0.5).contains(&grate.sill)
                && grate.gate.is_none_or(|arch| arch < front.bays())
        };
        let gable_fits = |rise: f32| merlons.is_some() && (0.0..=HIGHEST_GABLE).contains(&rise);
        let holes_fit = |holes: &Putlogs| {
            (0.2..=length).contains(&holes.first)
                && (0.5..=20.0).contains(&holes.pitch)
                && holes.rows.len() <= MOST_PUTLOG_ROWS
                && holes.rows.iter().all(|row| (0.3..=top - 0.3).contains(row))
        };
        if self.high_merlon.is_none_or(high_fits)
            && self.archetti.is_none_or(arches_fit)
            && self.grate.is_none_or(grate_fits)
            && self.gable.is_none_or(gable_fits)
            && self.putlogs.as_ref().is_none_or(holes_fit)
            && self.portal.is_none_or(portal_fits)
        {
            Ok(())
        } else {
            Err(FrontError::Gothic)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::front::Merlon;

    /// The merlons of the Podestà on the 25.1 m of its front.
    fn podesta() -> Battlements {
        Battlements {
            merlons: 13,
            sill: 16.4,
            top: 17.95,
            width: 0.93,
            shape: Merlon::Swallowtail { notch: 0.5 },
            thick: 0.5,
            dentils: None,
        }
    }

    #[test]
    fn a_high_merlon_stands_in_the_middle_between_two_rows_of_the_others() {
        let high = HighMerlon {
            width: 2.75,
            top: 19.05,
        };
        let places = podesta().places(25.14, Some(high));
        assert_eq!(places.len(), 13);
        // Six on each side at 1.87 m from one another, as on the photograph.
        let pitch = places[1].from - places[0].from;
        assert!((pitch - 1.866).abs() < 1e-3, "{pitch}");
        assert!(places[0].from.abs() < 1e-6 && (places[12].to - 25.14).abs() < 1e-4);
        let middle = places[6];
        assert!(middle.high && (middle.to - middle.from - 2.75).abs() < 1e-4);
        assert!((f32::midpoint(middle.from, middle.to) - 12.57).abs() < 1e-4);
        assert!((middle.top - 19.05).abs() < 1e-6 && (places[5].top - 17.95).abs() < 1e-6);
        // The gap before it is the gap between any two.
        let gap = places[1].from - places[0].to;
        assert!((middle.from - places[5].to - gap).abs() < 1e-3);
        assert!((places[7].from - middle.to - gap).abs() < 1e-3);
        // Without it, thirteen merlons alike at equal distances.
        let alike = podesta().places(25.14, None);
        assert_eq!(alike.len(), 13);
        assert!(alike.iter().all(|place| !place.high));
        assert!((alike[1].from - alike[0].from - podesta().pitch(25.14)).abs() < 1e-5);
        // An even number of merlons has no middle one: they stay alike.
        let even = Battlements {
            merlons: 12,
            ..podesta()
        };
        let places = even.places(25.14, Some(high));
        assert!(places.iter().all(|place| !place.high));
        // One alone is the whole crest of a narrow wing.
        let alone = Battlements {
            merlons: 1,
            ..podesta()
        };
        let crest = HighMerlon { width: 2.6, ..high };
        let places = alone.places(2.69, Some(crest));
        assert!(places.len() == 1 && places[0].high);
        assert!((places[0].from - 0.045).abs() < 1e-4);
    }

    #[test]
    fn merlons_climb_a_gable_and_come_down_again() {
        let flank = podesta()
            .along(25.14, 16.88)
            .expect("merlons fit the flank");
        assert_eq!(flank.merlons, 9);
        let places = flank.climbing(16.88, 2.7);
        // The one in the middle is the highest, the two at the ends as high
        // as those of the front but for what the parapet climbs under them.
        let tops: Vec<f32> = places.iter().map(|place| place.top).collect();
        assert!((tops[4] - (17.95 + 2.7)).abs() < 1e-3, "{tops:?}");
        assert!((tops[0] - 17.95).abs() < 0.2 && (tops[8] - tops[0]).abs() < 1e-3);
        assert!(tops[..5].windows(2).all(|pair| pair[1] > pair[0] + 0.5));
        assert!(tops[4..].windows(2).all(|pair| pair[1] < pair[0] - 0.5));
        // Between two of them the parapet goes on from one to the next.
        assert!(places.iter().all(|place| place.top > place.sill.0 + 1.0));
        assert!((places[0].sill.0 - 16.4).abs() < 1e-6);
    }

    #[test]
    fn putlog_holes_go_on_at_their_pitch_to_the_end_of_the_wall() {
        let holes = Putlogs {
            first: 0.5,
            pitch: 2.01,
            rows: vec![7.25],
        };
        let middles: Vec<f32> = holes.middles(25.14).collect();
        assert_eq!(middles.len(), 13);
        assert!((middles[12] - 24.62).abs() < 1e-3);
        assert_eq!(holes.middles(0.6).count(), 0);
    }
}
