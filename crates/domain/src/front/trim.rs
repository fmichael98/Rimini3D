//! What a stair built against a wall ([`Flight`](super::Flight)) has besides
//! its steps and its parapet: a beast of stone on the pier at its foot,
//! slabs of stone let into the faces of the landing where it turns the
//! corner, and the arch that carries its upper flight, under which there is
//! air.
//!
//! Heights are above the floor of the portico, like those of the stair.

use super::climb::{COPING, PARAPET};

/// The lowest and the highest beast on the pier of a stair, in metres.
pub const BEAST: (f32, f32) = (0.3, 2.0);
/// The least stone between the arch under a flight and its steps.
pub const LEAST_CROWN: f32 = 0.15;

/// See the module.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Trim {
    /// How tall the beast on the pier at the foot is, its plinth apart.
    pub beast: Option<f32>,
    /// The slab in the face of the landing that looks where the front looks.
    pub before: Option<Tablet>,
    /// The slab in the one that looks where the wall of the stair looks.
    pub beside: Option<Tablet>,
    /// The arch under the upper flight.
    pub arch: Option<UnderArch>,
}

/// A slab of stone let into a face of the landing at the corner: nobody
/// says here what is written on it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tablet {
    /// From where to where, away from the corner of the building.
    pub along: (f32, f32),
    /// From how high to how high.
    pub heights: (f32, f32),
}

/// A flat arch through the wall that carries a flight: a piece of a circle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UnderArch {
    /// From where to where along the wall it is open.
    pub from: f32,
    /// See [`UnderArch::from`].
    pub to: f32,
    /// How high its highest point is.
    pub crown: f32,
    /// Where along the wall that point would be.
    pub at: f32,
    /// The radius of its circle.
    pub radius: f32,
}

impl UnderArch {
    /// How high it is open at a place along the wall; nothing beside it.
    pub fn open_at(&self, x: f32) -> Option<f32> {
        if !(self.from..=self.to).contains(&x) {
            return None;
        }
        let aside = x - self.at;
        let up = self.radius * self.radius - aside * aside;
        (up >= 0.0).then(|| self.crown - self.radius + up.sqrt())
    }

    /// The same arch measured from a place `by` metres further along.
    #[must_use]
    pub fn from_further(self, by: f32) -> Self {
        Self {
            from: self.from - by,
            to: self.to - by,
            at: self.at - by,
            ..self
        }
    }
}

impl Trim {
    /// Whether all of it is on a stair whose landing at the corner is
    /// `landing` (how far it goes along the front, along the wall, how high
    /// it is; none without a corner), and whose steps are as high as
    /// `steps` says at a place along the wall. The ground is `drop` below
    /// the floor of the portico.
    pub(super) fn fits(
        &self,
        landing: Option<(f32, f32, f32)>,
        drop: f32,
        steps: &dyn Fn(f32) -> Option<f32>,
    ) -> bool {
        let beast = self
            .beast
            .is_none_or(|high| (BEAST.0..=BEAST.1).contains(&high));
        let hangs = |tablet: Option<Tablet>, wide: Option<f32>, top: f32| {
            tablet.is_none_or(|Tablet { along, heights }| {
                wide.is_some_and(|wide| {
                    along.0 >= 0.0
                        && along.1 > along.0 + 0.1
                        && along.1 <= wide
                        && heights.0 >= -drop
                        && heights.1 > heights.0 + 0.1
                        && heights.1 <= top
                })
            })
        };
        let top = landing.map_or(0.0, |landing| landing.2) + PARAPET.0 - COPING.0;
        let arch = self.arch.is_none_or(|arch| {
            let looks = [0.0, 0.25, 0.5, 0.75, 1.0];
            arch.to > arch.from + 0.5
                && arch.crown.is_finite()
                && arch.at.is_finite()
                && (0.3..=60.0).contains(&arch.radius)
                && looks.iter().all(|share| {
                    let x = arch.from + (arch.to - arch.from) * share;
                    let (open, step) = (arch.open_at(x), steps(x));
                    open.zip(step)
                        .is_some_and(|(open, step)| open > -drop && open + LEAST_CROWN <= step)
                })
        });
        beast
            && hangs(self.before, landing.map(|landing| landing.1), top)
            && hangs(self.beside, landing.map(|landing| landing.0), top)
            && arch
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ARCH: UnderArch = UnderArch {
        from: 2.0,
        to: 8.4,
        crown: 3.58,
        at: 7.8,
        radius: 6.8,
    };

    #[test]
    fn an_arch_is_open_between_its_ends_as_high_as_its_circle() {
        assert!((ARCH.open_at(7.8).expect("open") - 3.58).abs() < 1e-5);
        let low = ARCH.open_at(3.4).expect("open");
        assert!((low - 1.96).abs() < 0.03, "{low}");
        assert_eq!(ARCH.open_at(1.9), None);
        assert_eq!(ARCH.open_at(8.5), None);
        let moved = ARCH.from_further(2.0);
        assert_eq!(moved.open_at(1.4), ARCH.open_at(3.4));
        assert_eq!(moved.open_at(6.5), None);
    }

    #[test]
    fn what_does_not_hold_on_its_stair_is_refused() {
        let landing = Some((2.8, 3.1, 1.5));
        let steps = |x: f32| Some(1.5 + 0.48 * x);
        let tablet = Tablet {
            along: (0.1, 2.05),
            heights: (0.95, 2.17),
        };
        let all = Trim {
            beast: Some(0.9),
            before: Some(tablet),
            beside: Some(tablet),
            arch: Some(ARCH),
        };
        assert!(all.fits(landing, 1.0, &steps));
        assert!(Trim::default().fits(None, 0.0, &|_| None));
        let refused = |trim: Trim| !trim.fits(landing, 1.0, &steps);
        assert!(refused(Trim {
            beast: Some(4.0),
            ..all
        }));
        let wide = Tablet {
            along: (0.1, 3.0),
            ..tablet
        };
        assert!(refused(Trim {
            beside: Some(wide),
            ..all
        }));
        let high = Tablet {
            heights: (1.0, 2.6),
            ..tablet
        };
        assert!(refused(Trim {
            before: Some(high),
            ..all
        }));
        // An arch that comes out of the steps, or that goes underground.
        let through = UnderArch { crown: 5.5, ..ARCH };
        assert!(refused(Trim {
            arch: Some(through),
            ..all
        }));
        let sunk = UnderArch { crown: 0.0, ..ARCH };
        assert!(refused(Trim {
            arch: Some(sunk),
            ..all
        }));
        // Slabs hang on the landing at the corner: without it, nowhere.
        assert!(!all.fits(None, 1.0, &steps));
    }
}
