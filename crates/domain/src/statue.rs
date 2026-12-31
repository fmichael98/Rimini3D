//! A statue on its pedestal: a plinth, a shaft that may have its corners
//! cut, a cornice, and a figure of metal on top. The monument in front of
//! the town hall in piazza Cavour is one.
//!
//! The figure is nobody: a pose and a height, never a portrait.

use glam::Vec2;

use crate::city::{Colour, ElementError, ElementId};
use crate::math::right_of;
use crate::shape::Polygon;

/// The narrowest and the widest shaft, in metres.
pub const SHAFT: (f32, f32) = (0.3, 10.0);
/// The lowest and the highest pedestal, in metres.
pub const PEDESTAL: (f32, f32) = (0.3, 25.0);
/// The smallest and the tallest figure, in metres.
pub const FIGURE: (f32, f32) = (0.4, 15.0);
/// How many times wider than the shaft the plinth and the cornice can be.
pub const WIDEST: f32 = 3.0;
/// The largest part of the width of the shaft a cut corner takes from a side.
pub const DEEPEST_CUT: f32 = 0.45;
/// The least shaft that must show between plinth and cornice, in metres.
const LEAST_SHAFT: f32 = 0.2;

/// How the figure holds itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Pose {
    /// On a seat, one arm raised.
    Seated,
    /// On its feet.
    Standing,
}

/// What is known of a statue and its pedestal before it is checked.
#[derive(Debug, Clone, PartialEq)]
pub struct StatueSpec {
    /// Id in the source.
    pub id: ElementId,
    /// What the monument is called.
    pub name: Option<String>,
    /// The middle of its plan.
    pub centre: Vec2,
    /// Where the figure looks.
    pub towards: Vec2,
    /// The plinth at the foot: how wide and how high.
    pub plinth: (f32, f32),
    /// How wide the shaft is, from face to opposite face.
    pub shaft: f32,
    /// How much of each side of the shaft a cut corner takes at each end
    /// (nothing: a square shaft).
    pub cut: f32,
    /// The cornice at the top: how wide and how high.
    pub cornice: (f32, f32),
    /// How high the whole pedestal is, plinth and cornice included.
    pub pedestal: f32,
    /// How tall the figure is.
    pub figure: f32,
    /// How the figure holds itself.
    pub pose: Pose,
    /// The colour of the stone.
    pub stone: Colour,
    /// The colour of the metal.
    pub metal: Colour,
}

/// A statue on its pedestal.
#[derive(Debug, Clone, PartialEq)]
pub struct Statue {
    spec: StatueSpec,
    outline: Polygon,
}

impl Statue {
    /// Checks the measures: a shaft within reason with plinth and cornice
    /// no narrower than it, corners cut by less than half a side, a
    /// pedestal that leaves some shaft between plinth and cornice, a figure
    /// of a size one can cast.
    pub fn new(mut spec: StatueSpec) -> Result<Self, ElementError> {
        let id = spec.id;
        let problem = |problem| Err(ElementError::Monument { id, problem });
        let measures = [
            spec.centre.x,
            spec.centre.y,
            spec.plinth.0,
            spec.plinth.1,
            spec.shaft,
            spec.cut,
            spec.cornice.0,
            spec.cornice.1,
            spec.pedestal,
            spec.figure,
        ];
        if measures.iter().any(|measure| !measure.is_finite()) {
            return problem("every measure must be a number");
        }
        let Some(towards) = spec.towards.try_normalize() else {
            return problem("the figure looks nowhere");
        };
        spec.towards = towards;
        if !(SHAFT.0..=SHAFT.1).contains(&spec.shaft) {
            return problem("the shaft is too narrow or too wide for a pedestal");
        }
        let wider = |width: f32| (spec.shaft..=spec.shaft * WIDEST).contains(&width);
        if !wider(spec.plinth.0) || !wider(spec.cornice.0) {
            return problem(
                "plinth and cornice are as wide as the shaft or wider, not more than thrice",
            );
        }
        if spec.cut < 0.0 || spec.cut > spec.shaft * DEEPEST_CUT {
            return problem("the corners are cut by more than the sides allow");
        }
        if !(PEDESTAL.0..=PEDESTAL.1).contains(&spec.pedestal) {
            return problem("the pedestal is too low or too high");
        }
        let (plinth, cornice) = (spec.plinth.1, spec.cornice.1);
        if plinth < 0.0 || cornice < 0.0 || plinth + cornice > spec.pedestal - LEAST_SHAFT {
            return problem("plinth and cornice leave no shaft between them");
        }
        if !(FIGURE.0..=FIGURE.1).contains(&spec.figure) {
            return problem("the figure is too small or too tall");
        }
        let corners = plan(spec.centre, towards, spec.plinth.0, spec.cut / spec.shaft);
        let Ok(outline) = Polygon::new(corners) else {
            return problem("the plan is no outline");
        };
        Ok(Self { spec, outline })
    }

    /// Id in the source.
    pub fn id(&self) -> ElementId {
        self.spec.id
    }

    /// What the monument is called.
    pub fn name(&self) -> Option<&str> {
        self.spec.name.as_deref()
    }

    /// The middle of its plan.
    pub fn centre(&self) -> Vec2 {
        self.spec.centre
    }

    /// Unit direction the figure looks in.
    pub fn towards(&self) -> Vec2 {
        self.spec.towards
    }

    /// The plinth at the foot: how wide and how high.
    pub fn plinth(&self) -> (f32, f32) {
        self.spec.plinth
    }

    /// How wide the shaft is, from face to opposite face.
    pub fn shaft(&self) -> f32 {
        self.spec.shaft
    }

    /// How much of each side of the shaft a cut corner takes at each end.
    pub fn cut(&self) -> f32 {
        self.spec.cut
    }

    /// The cornice at the top: how wide and how high.
    pub fn cornice(&self) -> (f32, f32) {
        self.spec.cornice
    }

    /// How high the whole pedestal is.
    pub fn pedestal(&self) -> f32 {
        self.spec.pedestal
    }

    /// How tall the figure is.
    pub fn figure(&self) -> f32 {
        self.spec.figure
    }

    /// How the figure holds itself.
    pub fn pose(&self) -> Pose {
        self.spec.pose
    }

    /// The colour of the stone.
    pub fn stone(&self) -> Colour {
        self.spec.stone
    }

    /// The colour of the metal.
    pub fn metal(&self) -> Colour {
        self.spec.metal
    }

    /// How high the top of the figure is above the paving.
    pub fn height(&self) -> f32 {
        self.spec.pedestal + self.spec.figure
    }

    /// The plan of the plinth: what one walks around.
    pub fn outline(&self) -> &Polygon {
        &self.outline
    }

    /// The plan of the pedestal where it is `width` wide: the corners,
    /// counter-clockwise, cut as those of the shaft are; the side after
    /// the last corner is the one the figure looks out over.
    pub fn plan(&self, width: f32) -> Vec<Vec2> {
        let cut = self.spec.cut / self.spec.shaft;
        plan(self.spec.centre, self.spec.towards, width, cut)
    }
}

/// The corners of a square of a given width whose corners are cut by `cut`
/// (a part of the width, at each end of each side), counter-clockwise; the
/// side after the last corner looks `towards`.
fn plan(centre: Vec2, towards: Vec2, width: f32, cut: f32) -> Vec<Vec2> {
    let (half, right) = (width * 0.5, right_of(towards));
    let flat = half - width * cut;
    let at = |across: f32, along: f32| centre + right * across + towards * along;
    if cut <= 1e-4 {
        return vec![
            at(-half, half),
            at(-half, -half),
            at(half, -half),
            at(half, half),
        ];
    }
    vec![
        at(-flat, half),
        at(-half, flat),
        at(-half, -flat),
        at(-flat, -half),
        at(flat, -half),
        at(half, -flat),
        at(half, flat),
        at(flat, half),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec() -> StatueSpec {
        StatueSpec {
            id: ElementId(5),
            name: Some("Monumento".to_owned()),
            centre: Vec2::new(12.0, 30.0),
            towards: Vec2::new(3.0, 0.0),
            plinth: (3.1, 0.9),
            shaft: 2.3,
            cut: 0.55,
            cornice: (2.9, 0.9),
            pedestal: 4.7,
            figure: 3.05,
            pose: Pose::Seated,
            stone: Colour([236, 234, 226]),
            metal: Colour([70, 78, 66]),
        }
    }

    #[test]
    fn the_pedestal_has_its_corners_cut_and_a_face_under_the_eyes_of_the_figure() {
        let statue = Statue::new(spec()).expect("a statue");
        assert_eq!(statue.towards(), Vec2::X);
        assert!((statue.height() - 7.75).abs() < 1e-5);
        let shaft = statue.plan(statue.shaft());
        assert_eq!(shaft.len(), 8);
        // The face in front is what the cuts leave of the side.
        let front = (shaft[7], shaft[0]);
        assert!((front.0.distance(front.1) - (2.3 - 2.0 * 0.55)).abs() < 1e-4);
        let middle = front.0.midpoint(front.1) - statue.centre();
        assert!(middle.distance(Vec2::X * 1.15) < 1e-4, "{middle}");
        // The plinth is the same plan, larger: one walks around it.
        let plinth = statue.outline();
        assert_eq!(plinth.points().len(), 8);
        let bounds = plinth.bounds();
        assert!((bounds.size() - Vec2::splat(3.1)).length() < 1e-3);
        assert!(shaft.iter().all(|corner| plinth.contains(*corner)));
        // Without cuts it is a square.
        let mut square = spec();
        square.cut = 0.0;
        let square = Statue::new(square).expect("a statue");
        assert_eq!(square.outline().points().len(), 4);
        assert!((square.outline().area() - 3.1 * 3.1).abs() < 1e-3);
    }

    #[test]
    fn measures_that_make_no_monument_are_refused() {
        let refused = |change: &dyn Fn(&mut StatueSpec)| {
            let mut spec = spec();
            change(&mut spec);
            matches!(Statue::new(spec), Err(ElementError::Monument { .. }))
        };
        assert!(refused(&|spec| spec.towards = Vec2::ZERO));
        assert!(refused(&|spec| spec.centre.y = f32::NAN));
        assert!(refused(&|spec| spec.shaft = 0.1));
        assert!(refused(&|spec| spec.shaft = 40.0));
        assert!(refused(&|spec| spec.plinth.0 = 2.0));
        assert!(refused(&|spec| spec.plinth.0 = 9.0));
        assert!(refused(&|spec| spec.cornice.0 = 1.0));
        assert!(refused(&|spec| spec.cut = 1.2));
        assert!(refused(&|spec| spec.cut = -0.1));
        assert!(refused(&|spec| spec.pedestal = 0.1));
        assert!(refused(&|spec| spec.pedestal = 90.0));
        // Plinth and cornice must leave some shaft.
        assert!(refused(&|spec| spec.cornice.1 = 3.7));
        assert!(refused(&|spec| spec.plinth.1 = -0.5));
        assert!(refused(&|spec| spec.figure = 0.1));
        assert!(refused(&|spec| spec.figure = 60.0));
    }
}
