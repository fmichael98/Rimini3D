//! A small temple on a regular plan: as many equal sides as its builders
//! chose, a column at every corner, a dome on top. The Tempietto di
//! Sant'Antonio in piazza Tre Martiri is one, with eight sides.

use glam::Vec2;

use crate::city::{Colour, ElementError, ElementId};
use crate::math::{TAU, sin_cos};
use crate::shape::Polygon;

/// The fewest and the most sides: a square chapel, an almost round one.
pub const SIDES: (u8, u8) = (4, 16);
/// The smallest and the largest radius (from the middle to a corner), in metres.
pub const RADIUS: (f32, f32) = (1.0, 15.0);
/// The lowest walls one still walks into, in metres.
pub const LOWEST_WALLS: f32 = 2.0;
/// One of the two steps around it: how deep and how high, in metres.
pub const STEP: (f32, f32) = (0.32, 0.16);
/// How thick a column is (its radius), as a share of the radius of the plan.
pub const COLUMN: f32 = 0.075;

/// What is known of a temple before it is checked.
#[derive(Debug, Clone, PartialEq)]
pub struct TempleSpec {
    /// Id in the source.
    pub id: ElementId,
    /// What it is called.
    pub name: Option<String>,
    /// The middle of its plan.
    pub centre: Vec2,
    /// How many sides.
    pub sides: u8,
    /// From the middle to a corner, in metres.
    pub radius: f32,
    /// Where the side with the door looks.
    pub towards: Vec2,
    /// From the ground to the cornice, in metres.
    pub walls: f32,
    /// From the cornice to the top of the dome, in metres.
    pub dome: f32,
    /// The colour of the walls.
    pub wall_colour: Colour,
    /// The colour of the dome.
    pub dome_colour: Colour,
    /// What is over the cornice, where somebody measured it.
    pub survey: Option<TempleSurvey>,
}

/// What somebody measured over the cornice of a temple: how high above the
/// ground each part ends, in metres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TempleSurvey {
    /// The drum the dome stands on.
    pub drum: f32,
    /// The dome, where the lantern stands on it.
    pub dome: f32,
    /// The lantern, up to its cornice.
    pub lantern: f32,
    /// The small dome of the lantern.
    pub cap: f32,
    /// What is on top of it.
    pub tip: f32,
    /// The gable with the bell over the door.
    pub gable: f32,
    /// How thick its columns are: the radius, in metres.
    pub column: f32,
}

impl TempleSurvey {
    /// Whether each part ends over the one it stands on, from the cornice up.
    fn climbs_from(&self, walls: f32) -> bool {
        let parts = [
            walls,
            self.drum,
            self.dome,
            self.lantern,
            self.cap,
            self.tip,
        ];
        parts.windows(2).all(|pair| pair[1] > pair[0] + 0.05)
            && self.gable > self.drum + 0.4
            && self.gable < self.tip
            && self.tip < walls * 4.0
            && (0.05..0.4).contains(&self.column)
    }
}

/// A small temple on a regular plan, with a dome.
#[derive(Debug, Clone, PartialEq)]
pub struct Temple {
    spec: TempleSpec,
    outline: Polygon,
}

impl Temple {
    /// Checks the measures: sides and radius within reason, walls one can
    /// walk into, a dome that rises but is no spire.
    pub fn new(mut spec: TempleSpec) -> Result<Self, ElementError> {
        let id = spec.id;
        let problem = |problem| Err(ElementError::Monument { id, problem });
        let measures = [spec.radius, spec.walls, spec.dome];
        if !spec.centre.is_finite() || measures.iter().any(|measure| !measure.is_finite()) {
            return problem("every measure must be a number");
        }
        let Some(towards) = spec.towards.try_normalize() else {
            return problem("the side of the door looks nowhere");
        };
        spec.towards = towards;
        if !(SIDES.0..=SIDES.1).contains(&spec.sides) {
            return problem("a temple has between 4 and 16 sides");
        }
        if !(RADIUS.0..=RADIUS.1).contains(&spec.radius) {
            return problem("the plan is too small or too large for a temple");
        }
        if spec.walls < LOWEST_WALLS || spec.dome <= 0.0 || spec.dome > spec.radius * 2.0 {
            return problem("the walls are too low or the dome is no dome");
        }
        if spec
            .survey
            .is_some_and(|survey| !survey.climbs_from(spec.walls))
        {
            return problem("a part of the temple ends under the one it stands on");
        }
        // The middle of a side looks where the door does: the corners are
        // half a side to each hand of it.
        let step = TAU / f32::from(spec.sides);
        let corners = (0..spec.sides).map(|corner| {
            let (sin, cos) = sin_cos(step * (f32::from(corner) + 0.5));
            let out = Vec2::new(
                towards.x * cos - towards.y * sin,
                towards.x * sin + towards.y * cos,
            );
            spec.centre + out * spec.radius
        });
        let Ok(outline) = Polygon::new(corners) else {
            return problem("the plan is no outline");
        };
        Ok(Self { spec, outline })
    }

    /// Id in the source.
    pub fn id(&self) -> ElementId {
        self.spec.id
    }

    /// What it is called.
    pub fn name(&self) -> Option<&str> {
        self.spec.name.as_deref()
    }

    /// The middle of its plan.
    pub fn centre(&self) -> Vec2 {
        self.spec.centre
    }

    /// How many sides.
    pub fn sides(&self) -> u8 {
        self.spec.sides
    }

    /// From the middle to a corner, in metres.
    pub fn radius(&self) -> f32 {
        self.spec.radius
    }

    /// Unit direction the side with the door looks in.
    pub fn towards(&self) -> Vec2 {
        self.spec.towards
    }

    /// From the ground to the cornice, in metres.
    pub fn walls(&self) -> f32 {
        self.spec.walls
    }

    /// From the cornice to the top of the dome, in metres.
    pub fn dome(&self) -> f32 {
        self.spec.dome
    }

    /// The colour of the walls.
    pub fn wall_colour(&self) -> Colour {
        self.spec.wall_colour
    }

    /// The colour of the dome.
    pub fn dome_colour(&self) -> Colour {
        self.spec.dome_colour
    }

    /// What is over the cornice, where somebody measured it.
    pub fn survey(&self) -> Option<&TempleSurvey> {
        self.spec.survey.as_ref()
    }

    /// The corners of its plan, `scale` times as far from the middle.
    pub fn ring(&self, scale: f32) -> Vec<Vec2> {
        let centre = self.centre();
        self.outline
            .points()
            .iter()
            .map(|corner| centre + (*corner - centre) * scale)
            .collect()
    }

    /// The steps around it from the ground up: the plan of each and how
    /// high it is. The last is the floor its walls stand on.
    pub fn steps(&self) -> [(Vec<Vec2>, f32); 2] {
        let out = |metres: f32| 1.0 + metres / self.radius();
        [
            (self.ring(out(2.0 * STEP.0)), STEP.1),
            (self.ring(out(STEP.0)), 2.0 * STEP.1),
        ]
    }

    /// How far its walls stand back from the corners of its plan, where the
    /// columns are, as a scale of the plan.
    pub fn wall(&self) -> f32 {
        match &self.spec.survey {
            Some(survey) => 1.0 - 3.3 * survey.column / self.radius(),
            None => 1.0 - 1.4 * COLUMN,
        }
    }

    /// Its columns, one at each corner: how far out their middles are, as a
    /// scale of the plan, and how thick they are (the radius, in metres).
    pub fn column(&self) -> (f32, f32) {
        match &self.spec.survey {
            Some(survey) => (1.0 - survey.column / self.radius(), survey.column),
            None => (1.0 - COLUMN, self.radius() * COLUMN),
        }
    }

    /// Its plan: the corners, counter-clockwise; the first side after the
    /// last corner is the one with the door.
    pub fn outline(&self) -> &Polygon {
        &self.outline
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_measured_over_the_cornice_climbs() {
        let survey = TempleSurvey {
            drum: 4.5,
            dome: 6.2,
            lantern: 7.2,
            cap: 7.8,
            tip: 8.2,
            gable: 5.7,
            column: 0.12,
        };
        assert!(survey.climbs_from(4.1));
        assert!(!survey.climbs_from(4.6));
        assert!(!TempleSurvey { cap: 7.0, ..survey }.climbs_from(4.1));
        assert!(
            !TempleSurvey {
                gable: 4.6,
                ..survey
            }
            .climbs_from(4.1)
        );
        assert!(
            !TempleSurvey {
                tip: f32::NAN,
                ..survey
            }
            .climbs_from(4.1)
        );
    }

    fn spec() -> TempleSpec {
        TempleSpec {
            id: ElementId(7),
            name: Some("Tempietto".to_owned()),
            centre: Vec2::new(10.0, -4.0),
            sides: 8,
            radius: 2.3,
            towards: Vec2::new(0.0, -3.0),
            walls: 4.0,
            dome: 1.6,
            wall_colour: Colour::WHITE,
            dome_colour: Colour([120, 150, 135]),
            survey: None,
        }
    }

    #[test]
    fn a_temple_has_equal_sides_and_one_of_them_looks_where_the_door_does() {
        let temple = Temple::new(spec()).expect("a temple");
        assert_eq!(temple.towards(), -Vec2::Y);
        let corners = temple.outline().points();
        assert_eq!(corners.len(), 8);
        for (index, corner) in corners.iter().enumerate() {
            assert!((corner.distance(temple.centre()) - 2.3).abs() < 1e-4);
            let next = corners[(index + 1) % 8];
            // The side of an octagon of that radius.
            assert!((corner.distance(next) - 1.7603).abs() < 1e-3);
        }
        // The side between the last corner and the first faces south.
        let door = corners[7].midpoint(corners[0]) - temple.centre();
        assert!(door.normalize().distance(-Vec2::Y) < 1e-4, "{door}");
        assert!(temple.outline().contains(temple.centre()));
    }

    #[test]
    fn measures_that_make_no_temple_are_refused() {
        let refused = |change: &dyn Fn(&mut TempleSpec)| {
            let mut spec = spec();
            change(&mut spec);
            matches!(Temple::new(spec), Err(ElementError::Monument { .. }))
        };
        assert!(refused(&|spec| spec.sides = 3));
        assert!(refused(&|spec| spec.sides = 40));
        assert!(refused(&|spec| spec.radius = 0.2));
        assert!(refused(&|spec| spec.radius = 90.0));
        assert!(refused(&|spec| spec.walls = 1.0));
        assert!(refused(&|spec| spec.dome = 0.0));
        assert!(refused(&|spec| spec.dome = 30.0));
        assert!(refused(&|spec| spec.towards = Vec2::ZERO));
        assert!(refused(&|spec| spec.centre = Vec2::new(f32::NAN, 0.0)));
    }
}
