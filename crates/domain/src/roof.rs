//! The roof of a building as somebody measured it from above.
//!
//! A map says, at most, the shape of a roof ([`RoofShape`]). A survey from
//! the air says more: which way the ridge runs, how steep the slopes are,
//! whether the ridge sits in the middle. A [`RoofSurvey`] holds that, checked:
//! a direction that exists, a pitch a roof can have, a ridge that is on its
//! roof.

use glam::Vec2;

use crate::city::RoofShape;
use crate::shape::Polygon;

/// No slope that was measured is flatter than this (metres up per metre
/// along): flatter, it is a terrace.
pub const FLATTEST: f32 = 0.05;
/// No roof is steeper than this: steeper, it is a wall or a spire.
pub const STEEPEST: f32 = 1.5;
/// How far from the middle of its roof a ridge may sit, as a share of half
/// the width: further out the roof is one slope, and is told as such.
pub const FURTHEST_RIDGE: f32 = 0.7;

/// How a roof lies, as it was measured.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RoofForm {
    /// A terrace.
    Level,
    /// One slope.
    Lean {
        /// The way it comes down, on the plan.
        down: Vec2,
        /// Metres up per metre along.
        pitch: f32,
    },
    /// Two slopes on the sides of a ridge.
    Ridged {
        /// The way the ridge runs, on the plan (either way).
        ridge: Vec2,
        /// Where the ridge sits across the roof: 0 in the middle, 1 on the
        /// edge to the left of who looks along `ridge`, -1 on the other.
        offset: f32,
        /// Metres up per metre along, the same on both sides.
        pitch: f32,
    },
    /// A slope rising from every side.
    Hipped {
        /// Metres up per metre along.
        pitch: f32,
    },
}

/// Why a measure is not a roof.
#[derive(Debug, Clone, Copy, PartialEq, thiserror::Error)]
pub enum RoofError {
    /// The pitch is not a number, or no roof has it.
    #[error("a pitch of {0} is not that of a roof")]
    Pitch(f32),
    /// The direction is not one.
    #[error("the roof runs in no direction")]
    Direction,
    /// The ridge is told off its roof.
    #[error("a ridge {0} of the way to the edge is not on its roof")]
    Ridge(f32),
}

/// A roof somebody measured: its form, with measures a roof can have.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoofSurvey(RoofForm);

impl RoofSurvey {
    /// Checks the measures; directions come back one metre long.
    pub fn new(form: RoofForm) -> Result<Self, RoofError> {
        let steep = |pitch: f32| {
            if pitch.is_finite() && (FLATTEST..=STEEPEST).contains(&pitch) {
                Ok(pitch)
            } else {
                Err(RoofError::Pitch(pitch))
            }
        };
        let unit = |direction: Vec2| {
            direction
                .is_finite()
                .then(|| direction.try_normalize())
                .flatten()
                .ok_or(RoofError::Direction)
        };
        Ok(Self(match form {
            RoofForm::Level => RoofForm::Level,
            RoofForm::Lean { down, pitch } => RoofForm::Lean {
                down: unit(down)?,
                pitch: steep(pitch)?,
            },
            RoofForm::Ridged {
                ridge,
                offset,
                pitch,
            } => {
                if !offset.is_finite() || offset.abs() > FURTHEST_RIDGE {
                    return Err(RoofError::Ridge(offset));
                }
                RoofForm::Ridged {
                    ridge: unit(ridge)?,
                    offset,
                    pitch: steep(pitch)?,
                }
            }
            RoofForm::Hipped { pitch } => RoofForm::Hipped {
                pitch: steep(pitch)?,
            },
        }))
    }

    /// How the roof lies.
    pub fn form(&self) -> RoofForm {
        self.0
    }

    /// The shape a map would call it.
    pub fn shape(&self) -> RoofShape {
        match self.0 {
            RoofForm::Level => RoofShape::Flat,
            RoofForm::Lean { .. } => RoofShape::Lean,
            RoofForm::Ridged { .. } => RoofShape::Gabled,
            RoofForm::Hipped { .. } => RoofShape::Hipped,
        }
    }

    /// Where the roof runs over an outline: see [`Run`]. Nothing for a
    /// terrace and for a roof that rises from every side.
    pub fn run_over(&self, outline: &Polygon) -> Option<Run> {
        match self.0 {
            RoofForm::Level | RoofForm::Hipped { .. } => None,
            RoofForm::Lean { down, pitch } => {
                // The top is the edge the roof comes down from: a ridge
                // with nothing beyond it.
                let ridge = Vec2::new(-down.y, down.x);
                Some(Run::over(outline, ridge, 1.0, pitch))
            }
            RoofForm::Ridged {
                ridge,
                offset,
                pitch,
            } => Some(Run::over(outline, ridge, offset, pitch)),
        }
    }

    /// How much the roof rises over an outline, from its lowest eaves to its
    /// top, in metres.
    pub fn rise_over(&self, outline: &Polygon) -> f32 {
        match self.0 {
            RoofForm::Level => 0.0,
            // Slopes that rise alike from every side meet about as far in as
            // the outline is narrow.
            RoofForm::Hipped { pitch } => pitch * outline.oriented_box().half_width,
            RoofForm::Lean { .. } | RoofForm::Ridged { .. } => self
                .run_over(outline)
                .map_or(0.0, |run| run.pitch * run.longer),
        }
    }
}

/// A ridge laid over an outline: where it is and how far the slopes run
/// down from it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Run {
    /// The way the ridge runs, one metre long.
    pub ridge: Vec2,
    /// Square to the ridge, towards its left.
    pub across: Vec2,
    /// Where the ridge is, measured along `across`.
    pub at: f32,
    /// How far the longer slope runs, on the plan, in metres: the lowest
    /// eaves are this far from the ridge.
    pub longer: f32,
    /// How far the other slope runs; nothing for a roof of one slope.
    pub shorter: f32,
    /// Metres up per metre along.
    pub pitch: f32,
}

impl Run {
    /// A ridge along `ridge` (one metre long) over an outline, `offset` of
    /// the way from the middle to the edge on its left: 0 the middle, 1 that
    /// edge (one slope, coming down towards the right).
    pub fn over(outline: &Polygon, ridge: Vec2, offset: f32, pitch: f32) -> Self {
        let across = Vec2::new(-ridge.y, ridge.x);
        let (low, high) = outline
            .points()
            .iter()
            .map(|point| point.dot(across))
            .fold((f32::INFINITY, f32::NEG_INFINITY), |(low, high), at| {
                (low.min(at), high.max(at))
            });
        let at = f32::midpoint(low, high) + offset * (high - low) * 0.5;
        let (left, right) = (high - at, at - low);
        Self {
            ridge,
            across,
            at,
            longer: left.max(right),
            shorter: left.min(right),
            pitch,
        }
    }

    /// How high above the lowest eaves the roof is over a point of the plan.
    pub fn above_eaves(&self, point: Vec2) -> f32 {
        self.pitch * (self.longer - (point.dot(self.across) - self.at).abs())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn house() -> Polygon {
        // 20 m along east, 10 m deep.
        Polygon::new([
            Vec2::new(0.0, 0.0),
            Vec2::new(20.0, 0.0),
            Vec2::new(20.0, 10.0),
            Vec2::new(0.0, 10.0),
        ])
        .expect("a rectangle")
    }

    #[test]
    fn measures_no_roof_has_are_refused() {
        for pitch in [0.0, 0.01, 2.0, f32::NAN, -0.3] {
            assert!(matches!(
                RoofSurvey::new(RoofForm::Hipped { pitch }),
                Err(RoofError::Pitch(_))
            ));
        }
        for direction in [Vec2::ZERO, Vec2::new(f32::NAN, 1.0)] {
            assert_eq!(
                RoofSurvey::new(RoofForm::Lean {
                    down: direction,
                    pitch: 0.3
                }),
                Err(RoofError::Direction)
            );
        }
        // A ridge on the very edge is one slope: it must be told so.
        assert!(matches!(
            RoofSurvey::new(RoofForm::Ridged {
                ridge: Vec2::X,
                offset: 0.9,
                pitch: 0.3
            }),
            Err(RoofError::Ridge(_))
        ));
    }

    #[test]
    fn directions_come_back_one_metre_long() {
        let survey = RoofSurvey::new(RoofForm::Ridged {
            ridge: Vec2::new(30.0, 0.0),
            offset: 0.0,
            pitch: 0.3,
        })
        .expect("a roof");
        assert_eq!(
            survey.form(),
            RoofForm::Ridged {
                ridge: Vec2::X,
                offset: 0.0,
                pitch: 0.3
            }
        );
        assert_eq!(survey.shape(), RoofShape::Gabled);
    }

    #[test]
    fn a_ridge_in_the_middle_rises_over_half_the_depth() {
        let survey = RoofSurvey::new(RoofForm::Ridged {
            ridge: Vec2::X,
            offset: 0.0,
            pitch: 0.4,
        })
        .expect("a roof");
        // Half of 10 m, at 0.4.
        assert!((survey.rise_over(&house()) - 2.0).abs() < 1e-4);
        let run = survey.run_over(&house()).expect("a ridge");
        assert!((run.at - 5.0).abs() < 1e-4);
        assert!((run.above_eaves(Vec2::new(3.0, 5.0)) - 2.0).abs() < 1e-4);
        assert!(run.above_eaves(Vec2::new(3.0, 0.0)).abs() < 1e-4);
        // Along the other axis the same pitch has twice the run.
        let turned = RoofSurvey::new(RoofForm::Ridged {
            ridge: Vec2::Y,
            offset: 0.0,
            pitch: 0.4,
        })
        .expect("a roof");
        assert!((turned.rise_over(&house()) - 4.0).abs() < 1e-4);
    }

    #[test]
    fn a_ridge_off_the_middle_has_a_longer_slope_and_a_shorter_one() {
        let survey = RoofSurvey::new(RoofForm::Ridged {
            ridge: Vec2::X,
            offset: 0.4,
            pitch: 0.3,
        })
        .expect("a roof");
        let run = survey.run_over(&house()).expect("a ridge");
        // Towards the left of who looks east: north.
        assert!((run.at - 7.0).abs() < 1e-4);
        assert!((run.longer - 7.0).abs() < 1e-4 && (run.shorter - 3.0).abs() < 1e-4);
        // The north eaves are higher than the south ones.
        assert!((run.above_eaves(Vec2::new(1.0, 10.0)) - 0.3 * 4.0).abs() < 1e-4);
        assert!(run.above_eaves(Vec2::new(1.0, 0.0)).abs() < 1e-4);
    }

    #[test]
    fn one_slope_rises_over_the_whole_depth_and_comes_down_where_told() {
        let survey = RoofSurvey::new(RoofForm::Lean {
            down: Vec2::new(0.0, -2.0),
            pitch: 0.2,
        })
        .expect("a roof");
        assert_eq!(survey.shape(), RoofShape::Lean);
        assert!((survey.rise_over(&house()) - 2.0).abs() < 1e-4);
        let run = survey.run_over(&house()).expect("a slope");
        // Down towards south: high along the north wall, low along the south one.
        assert!((run.above_eaves(Vec2::new(4.0, 10.0)) - 2.0).abs() < 1e-4);
        assert!(run.above_eaves(Vec2::new(4.0, 0.0)).abs() < 1e-4);
        assert!(run.shorter.abs() < 1e-4);
    }

    #[test]
    fn a_terrace_does_not_rise_and_a_hip_rises_over_the_narrow_side() {
        let level = RoofSurvey::new(RoofForm::Level).expect("a terrace");
        assert_eq!(level.shape(), RoofShape::Flat);
        assert!(level.rise_over(&house()).abs() < 1e-6 && level.run_over(&house()).is_none());
        let hipped = RoofSurvey::new(RoofForm::Hipped { pitch: 0.3 }).expect("a roof");
        assert!((hipped.rise_over(&house()) - 1.5).abs() < 1e-4);
    }
}
