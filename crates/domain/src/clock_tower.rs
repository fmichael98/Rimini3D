//! A clock tower on a square plan: a base of dressed stone, a shaft of
//! brick with its dials on the side that looks at the square, a cell for
//! the bells, a small spire. The Torre dell'Orologio of piazza Tre Martiri
//! is one.

mod look;
mod survey;

use glam::Vec2;

use crate::city::{ElementError, ElementId};
use crate::shape::Polygon;

pub use look::BellTowerLook;
pub use survey::TowerSurvey;

/// The stone cornice at the end of every part: how far out, how high.
pub const CORNICE: (f32, f32) = (0.18, 0.35);
/// The narrowest and the widest side, in metres.
pub const SIDE: (f32, f32) = (2.0, 20.0);
/// How many times wider than the tower its base can be.
pub const WIDEST_PORCH: f32 = 4.0;
/// The two arches of a loggia: how far from the middle of the face each
/// opens (a part of the width of the base), how wide it is (a part of that
/// width, and no more than this part of the side of the tower), and how
/// many sides wide the base must be to have them.
pub const BAYS: (f32, f32, f32, f32) = (0.33, 0.22, 0.62, 1.8);
/// The most dials one face carries, one above the other.
pub const MOST_DIALS: u8 = 2;

/// What is known of a clock tower before it is checked. Heights are parts,
/// one on top of the other: base, shaft, belfry, spire.
#[derive(Debug, Clone, PartialEq)]
pub struct ClockTowerSpec {
    /// Id in the source.
    pub id: ElementId,
    /// What it is called.
    pub name: Option<String>,
    /// The middle of its plan.
    pub centre: Vec2,
    /// The side of its square plan, in metres.
    pub side: f32,
    /// Where the face with the dials looks.
    pub towards: Vec2,
    /// How high the stone base is (nothing, if the brick starts at the ground).
    pub base: f32,
    /// How wide the stone base is along the face with the dials: a loggia
    /// wider than the tower (as wide as the tower, if less).
    pub porch: f32,
    /// How high the brick shaft is, from the base to the cornice under the bells.
    pub shaft: f32,
    /// How high the cell of the bells is.
    pub belfry: f32,
    /// How high the spire on top is.
    pub spire: f32,
    /// How many dials the face carries.
    pub dials: u8,
    /// Its parts, where somebody measured them one by one.
    pub survey: Option<TowerSurvey>,
}

/// A clock tower on a square plan.
#[derive(Debug, Clone, PartialEq)]
pub struct ClockTower {
    spec: ClockTowerSpec,
    look: Option<BellTowerLook>,
    outline: Polygon,
    foot: Polygon,
}

impl ClockTower {
    /// Checks the measures: a side within reason, a shaft that has room for
    /// its dials, no part that goes down.
    pub fn new(mut spec: ClockTowerSpec) -> Result<Self, ElementError> {
        let id = spec.id;
        let problem = |problem| Err(ElementError::Monument { id, problem });
        let parts = [spec.base, spec.shaft, spec.belfry, spec.spire];
        if !spec.centre.is_finite()
            || !spec.porch.is_finite()
            || !spec.side.is_finite()
            || parts.iter().any(|part| !part.is_finite())
        {
            return problem("every measure must be a number");
        }
        let Some(towards) = spec.towards.try_normalize() else {
            return problem("the face with the dials looks nowhere");
        };
        spec.towards = towards;
        if !(SIDE.0..=SIDE.1).contains(&spec.side) {
            return problem("the plan is too small or too large for a tower");
        }
        if parts.iter().any(|part| *part < 0.0) || spec.belfry <= 0.0 {
            return problem("a part of the tower has no height");
        }
        // Each dial is three fifths of the side across, with air around it.
        if spec.dials > MOST_DIALS || spec.shaft < f32::from(spec.dials.max(1)) * spec.side * 0.8 {
            return problem("the shaft has no room for its dials");
        }
        let (out, across) = (towards * spec.side * 0.5, towards.perp() * spec.side * 0.5);
        let corners = [out - across, out + across, across - out, -out - across];
        let Ok(outline) = Polygon::new(corners.map(|corner| spec.centre + corner)) else {
            return problem("the plan is no outline");
        };
        // The base: as deep as the tower, as wide as its loggia.
        spec.porch = spec.porch.clamp(spec.side, spec.side * WIDEST_PORCH);
        if let Some(survey) = &spec.survey {
            let levels = levels_of(&spec);
            if let Some(wrong) = survey.problem(spec.side, spec.porch, levels) {
                return problem(wrong);
            }
        }
        let wide = towards.perp() * spec.porch * 0.5;
        let corners = [out - wide, out + wide, wide - out, -out - wide];
        let Ok(foot) = Polygon::new(corners.map(|corner| spec.centre + corner)) else {
            return problem("the base is no outline");
        };
        Ok(Self {
            spec,
            look: None,
            outline,
            foot,
        })
    }

    /// The same tower as somebody saw it, if what was seen fits in it.
    pub fn seen(self, look: BellTowerLook) -> Result<Self, ElementError> {
        if let Some(problem) = look.problem(self.side(), self.levels()) {
            let id = self.id();
            return Err(ElementError::Monument { id, problem });
        }
        Ok(Self {
            look: Some(look),
            ..self
        })
    }

    /// What somebody saw of it, if it is a plain tower for bells.
    pub fn look(&self) -> Option<&BellTowerLook> {
        self.look.as_ref()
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

    /// The side of its square plan, in metres.
    pub fn side(&self) -> f32 {
        self.spec.side
    }

    /// Unit direction the face with the dials looks in.
    pub fn towards(&self) -> Vec2 {
        self.spec.towards
    }

    /// The heights at which its parts end, from the ground: stone base,
    /// brick shaft, belfry, spire.
    pub fn levels(&self) -> [f32; 4] {
        levels_of(&self.spec)
    }

    /// Its parts, where somebody measured them one by one.
    pub fn survey(&self) -> Option<&TowerSurvey> {
        self.spec.survey.as_ref()
    }

    /// How many dials its face carries.
    pub fn dials(&self) -> u8 {
        self.spec.dials
    }

    /// Its plan: a square, counter-clockwise.
    pub fn outline(&self) -> &Polygon {
        &self.outline
    }

    /// The plan of its stone base: as deep as the tower, as wide as its loggia.
    pub fn foot(&self) -> &Polygon {
        &self.foot
    }

    /// The two arches of its loggia, one to each side of the middle of the
    /// face: how far from the middle each opens, and how wide. None if the
    /// base is too narrow for three bays, or there is no base.
    pub fn bays(&self) -> Option<(f32, f32)> {
        if let Some(survey) = &self.spec.survey {
            return Some((survey.apart, survey.arch));
        }
        let (side, porch) = (self.spec.side, self.spec.porch);
        (self.spec.base > 0.0 && porch >= side * BAYS.3)
            .then(|| (porch * BAYS.0, (porch * BAYS.1).min(side * BAYS.2)))
    }

    /// How high the arches of its loggia spring: under it one walks.
    pub fn springing(&self) -> Option<f32> {
        if let Some(survey) = &self.spec.survey {
            return Some(survey.springing);
        }
        let (_, wide) = self.bays()?;
        let top = self.spec.base - CORNICE.1;
        Some((top - 0.5 - wide * 0.5).min(self.spec.base * 0.62))
    }

    /// A piece of its plan: from where to where along the face with the
    /// dials, from the middle of it, and how deep behind the face.
    fn piece(&self, (from, to): (f32, f32), deep: f32) -> Option<Polygon> {
        let front = self.spec.centre + self.spec.towards * self.spec.side * 0.5;
        let across = self.spec.towards.perp();
        let back = self.spec.towards * deep;
        survey::outline([
            front + across * from,
            front + across * to,
            front + across * to - back,
            front + across * from - back,
        ])
    }

    /// The plan of what is over the arches of its loggia: the whole base, or
    /// the front wall somebody measured.
    pub fn lintel(&self) -> Polygon {
        let half = self.spec.porch * 0.5;
        self.spec
            .survey
            .as_ref()
            .and_then(|survey| self.piece((-half, half), survey.thick))
            .unwrap_or_else(|| self.foot.clone())
    }

    /// What of its base stands on the ground, on the plan: the whole of it,
    /// or the three piers its two arches leave. One walks between them; where
    /// the loggia was measured the two at its ends are as thick as its front
    /// wall, and the one in the middle is the foot of the tower.
    pub fn piers(&self) -> Vec<Polygon> {
        if let Some(survey) = &self.spec.survey {
            let core = survey.core();
            let ends = survey.ends(self.spec.porch);
            return ends
                .into_iter()
                .map(|end| (end, survey.thick))
                .chain([((-core, core), self.spec.side)])
                .filter_map(|(span, deep)| self.piece(span, deep))
                .collect();
        }
        let Some((at, wide)) = self.bays() else {
            return vec![self.foot.clone()];
        };
        let (half, clear) = (self.spec.porch * 0.5, wide * 0.5);
        let (out, across) = (
            self.spec.towards * self.spec.side * 0.5,
            self.spec.towards.perp(),
        );
        [
            (-half, -at - clear),
            (-at + clear, at - clear),
            (at + clear, half),
        ]
        .into_iter()
        .filter_map(|(from, to)| {
            let corners = [
                out + across * from,
                out + across * to,
                across * to - out,
                across * from - out,
            ];
            Polygon::new(corners.map(|corner| self.spec.centre + corner)).ok()
        })
        .collect()
    }

    /// How wide the base is along the face with the dials, in metres.
    pub fn porch(&self) -> f32 {
        self.spec.porch
    }
}

/// See [`ClockTower::levels`].
fn levels_of(spec: &ClockTowerSpec) -> [f32; 4] {
    let base = spec.base;
    let shaft = base + spec.shaft;
    let belfry = shaft + spec.belfry;
    [base, shaft, belfry, belfry + spec.spire]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec() -> ClockTowerSpec {
        ClockTowerSpec {
            id: ElementId(9),
            name: Some("Torre".to_owned()),
            centre: Vec2::new(5.0, 5.0),
            side: 4.2,
            towards: Vec2::new(-2.0, 0.0),
            base: 7.0,
            porch: 10.0,
            shaft: 10.5,
            belfry: 3.5,
            spire: 2.0,
            dials: 2,
            survey: None,
        }
    }

    #[test]
    fn a_clock_tower_is_a_square_with_a_face_towards_the_square() {
        let tower = ClockTower::new(spec()).expect("a tower");
        assert_eq!(tower.towards(), -Vec2::X);
        assert_eq!(tower.levels(), [7.0, 17.5, 21.0, 23.0]);
        assert!((tower.outline().area() - 4.2 * 4.2).abs() < 1e-3);
        assert!(tower.outline().contains(tower.centre()));
        // The base is as deep as the tower and as wide as its loggia; never narrower than the tower.
        assert!((tower.foot().area() - 4.2 * 10.0).abs() < 1e-3);
        let mut narrow = spec();
        narrow.porch = 0.0;
        let narrow = ClockTower::new(narrow).expect("a tower");
        // The wide base opens in two arches and stands on three piers; the narrow one is whole.
        let (at, wide) = tower.bays().expect("two arches");
        assert!((at - 3.3).abs() < 1e-4 && (wide - 2.2).abs() < 1e-4);
        let piers = tower.piers();
        assert_eq!(piers.len(), 3);
        let ground: f32 = piers.iter().map(Polygon::area).sum();
        assert!((ground - 4.2 * (10.0 - 2.0 * 2.2)).abs() < 1e-2, "{ground}");
        let under_an_arch = tower.centre() + tower.towards().perp() * at;
        assert!(piers.iter().all(|pier| !pier.contains(under_an_arch)));
        assert!(piers[1].contains(tower.centre()));
        assert!(narrow.bays().is_none() && narrow.piers().len() == 1);
        assert!(
            (narrow.porch() - 4.2).abs() < 1e-6 && (narrow.foot().area() - 4.2 * 4.2).abs() < 1e-3
        );
        // Two of its corners are on the side of the dials.
        let front = tower
            .outline()
            .points()
            .iter()
            .filter(|corner| ((**corner - tower.centre()).dot(-Vec2::X) - 2.1).abs() < 1e-4)
            .count();
        assert_eq!(front, 2);
    }

    fn survey() -> TowerSurvey {
        TowerSurvey {
            arch: 2.4,
            apart: 3.3,
            springing: 3.6,
            thick: 0.5,
            plinth: 1.2,
            parapet: 8.0,
            pedestal: (4.4, 8.2),
            brick: 8.6,
            belt: 13.0,
            dials: vec![(11.0, 1.2), (15.5, 1.2)],
            bells: (1.4, 19.0),
            tip: (1.8, 22.0),
        }
    }

    #[test]
    fn a_measured_loggia_stands_on_two_thin_piers_and_on_the_foot_of_the_tower() {
        let tower = ClockTower::new(ClockTowerSpec {
            survey: Some(survey()),
            ..spec()
        })
        .expect("a tower");
        let piers = tower.piers();
        let areas: Vec<f32> = piers.iter().map(Polygon::area).collect();
        let end = (5.0 - 3.3 - 1.2) * 0.5;
        assert!((areas[0] - end).abs() < 1e-3 && (areas[1] - end).abs() < 1e-3);
        assert!((areas[2] - 4.2 * 4.2).abs() < 1e-2, "{areas:?}");
        // Behind an arch one goes on along the tower: nothing stands there,
        // and what is over the arch is as thick as the front wall.
        let behind = tower.centre() + tower.towards().perp() * 3.3;
        assert!(piers.iter().all(|pier| !pier.contains(behind)));
        assert!((tower.lintel().area() - 10.0 * 0.5).abs() < 1e-3);
        assert_eq!(tower.springing(), Some(3.6));
    }

    #[test]
    fn a_survey_whose_parts_do_not_climb_is_no_tower() {
        let refused = |change: &dyn Fn(&mut TowerSurvey)| {
            let mut survey = survey();
            change(&mut survey);
            let spec = ClockTowerSpec {
                survey: Some(survey),
                ..spec()
            };
            ClockTower::new(spec).is_err()
        };
        assert!(!refused(&|_| {}));
        assert!(refused(&|survey| survey.arch = 4.0));
        assert!(refused(&|survey| survey.springing = 6.5));
        assert!(refused(&|survey| survey.parapet = 9.0));
        assert!(refused(&|survey| survey.dials[1].0 = 12.0));
        assert!(refused(&|survey| survey.tip.1 = 30.0));
        assert!(refused(&|survey| survey.belt = f32::NAN));
        assert!(refused(&|survey| survey.pedestal.0 = 2.0));
    }

    #[test]
    fn what_was_seen_of_a_bell_tower_is_on_it() {
        let look = BellTowerLook {
            arch: (1.8, 20.0),
            dial: Some((15.0, 0.7)),
            slits: vec![(12.0, 0.4, 0.8)],
            cap: 3.2,
            cross: 2.7,
            colour: crate::city::Colour([140, 110, 98]),
        };
        // The brick starts at 7 m, the cell is from 17.5 to 21.
        let tower = || ClockTower::new(spec()).expect("a tower");
        let seen = tower().seen(look.clone()).expect("it fits");
        assert_eq!(seen.look(), Some(&look));
        assert_eq!(tower().look(), None);
        let refused = |change: &dyn Fn(&mut BellTowerLook)| {
            let mut wrong = look.clone();
            change(&mut wrong);
            tower().seen(wrong).is_err()
        };
        assert!(refused(&|look| look.arch.0 = 4.0));
        assert!(refused(&|look| look.arch.1 = 22.0));
        assert!(refused(&|look| look.arch.1 = 18.0));
        assert!(refused(&|look| look.dial = Some((17.2, 0.7))));
        assert!(refused(&|look| look.slits[0].0 = 7.1));
        assert!(refused(&|look| look.cap = f32::NAN));
        assert!(refused(&|look| look.cross = 60.0));
    }

    #[test]
    fn measures_that_make_no_tower_are_refused() {
        let refused = |change: &dyn Fn(&mut ClockTowerSpec)| {
            let mut spec = spec();
            change(&mut spec);
            matches!(ClockTower::new(spec), Err(ElementError::Monument { .. }))
        };
        assert!(refused(&|spec| spec.side = 0.5));
        assert!(refused(&|spec| spec.side = 60.0));
        assert!(refused(&|spec| spec.towards = Vec2::ZERO));
        assert!(refused(&|spec| spec.belfry = 0.0));
        assert!(refused(&|spec| spec.spire = -1.0));
        assert!(refused(&|spec| spec.shaft = 3.0));
        assert!(refused(&|spec| spec.dials = 5));
        assert!(refused(&|spec| spec.base = f32::NAN));
    }
}
