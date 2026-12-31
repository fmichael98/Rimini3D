//! What lights the town after dark: where each light is, how high, what it
//! is, its colour and how far it reaches.
//!
//! A light is a fact of the town like a chimney or a tree. How the night
//! looks (the sky, the pools on the ground, the lit windows) is for whoever
//! draws it; here is only what stands where. Of each light it is known who
//! says so ([`Known`]): the map, somebody who saw it lit, or nobody, and
//! then it is where one usually is ([`of_the_town`]).

mod usual;

use glam::Vec2;

use crate::city::{City, Colour, Mast, Prop, PropKind};

/// The light of the lamps of the old town, on their posts and on the walls:
/// warm, as the houses behind the Arch of Augustus look at night.
pub const LAMPLIGHT: Colour = Colour([255, 183, 101]);
/// How high the lantern of a street lamp on its post is, in metres: where
/// the one that is drawn has its glass.
pub const ON_A_POST: f32 = 4.2;
/// How far the light of a street lamp reaches, in metres.
pub const LAMP_REACH: f32 = 20.0;
/// How far the light of a mast over a roundabout reaches, in metres: an
/// estimate, three times its height.
pub const TOWER_REACH: f32 = 45.0;

/// The highest a light hangs, in metres above the ground.
pub const HIGHEST: f32 = 40.0;
/// The nearest and the farthest a light can reach, in metres.
pub const REACHES: (f32, f32) = (0.5, 120.0);

/// Who says that a light is there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Known {
    /// The map has it.
    OnTheMap,
    /// Somebody saw it, or saw what it lights.
    Seen,
    /// Nobody: it is put where one usually is.
    Estimated,
}

/// What a light is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LightKind {
    /// A lamp on a post.
    Post,
    /// A lantern on the wall of a house; `out` is the way the wall looks.
    Wall {
        /// The way the wall it hangs on looks, on the plan.
        out: Vec2,
        /// How far out of the wall it hangs on its wrought arm, in metres,
        /// where somebody saw it by day.
        arm: Option<f32>,
    },
    /// A floodlight, at the foot of what it lights.
    Flood {
        /// The way it is turned, on the plan.
        towards: Vec2,
        /// How far up it looks: 0 level, 90 straight up, in degrees.
        rise: f32,
        /// How wide its cone opens, from side to side, in degrees.
        spread: f32,
    },
}

/// A light as a source tells it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LightSpec {
    /// What it is.
    pub kind: LightKind,
    /// Where it is, on the plan.
    pub at: Vec2,
    /// How high above the ground, in metres.
    pub height: f32,
    /// The colour of its light.
    pub colour: Colour,
    /// How far it reaches, in metres.
    pub reach: f32,
    /// Who says so.
    pub known: Known,
}

/// Why something is no light.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum LightError {
    /// It is nowhere on the plan.
    #[error("the light is nowhere")]
    Nowhere,
    /// Underground, or in the sky.
    #[error("a light hangs between the ground and {HIGHEST} m above it")]
    Height,
    /// It lights nothing, or the whole town.
    #[error("a light reaches between {} and {} m", REACHES.0, REACHES.1)]
    Reach,
    /// It looks nowhere.
    #[error("the light looks nowhere")]
    Direction,
}

/// What a small floodlight is in, where somebody looked at it by day.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Housing {
    /// A tube on a bracket, a hand wide and two long, of this colour.
    Tube(Colour),
    /// A block on the ground, a hand and a half high.
    Block(Colour),
}

/// A light of the town.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Light(LightSpec, Option<Housing>);

/// A direction of the plan with its length made one; nothing if it has none.
fn direction(way: Vec2) -> Result<Vec2, LightError> {
    way.try_normalize().ok_or(LightError::Direction)
}

impl Light {
    /// Checks what was told.
    pub fn new(spec: LightSpec) -> Result<Self, LightError> {
        if !spec.at.is_finite() {
            return Err(LightError::Nowhere);
        }
        if !(0.0..=HIGHEST).contains(&spec.height) {
            return Err(LightError::Height);
        }
        if !(REACHES.0..=REACHES.1).contains(&spec.reach) {
            return Err(LightError::Reach);
        }
        let kind = match spec.kind {
            LightKind::Post => LightKind::Post,
            LightKind::Wall { out, arm } => LightKind::Wall {
                out: direction(out)?,
                arm: arm.filter(|arm| (0.1..=2.0).contains(arm)),
            },
            LightKind::Flood {
                towards,
                rise,
                spread,
            } => {
                if !(-90.0..=90.0).contains(&rise) || !(1.0..=180.0).contains(&spread) {
                    return Err(LightError::Direction);
                }
                LightKind::Flood {
                    towards: direction(towards)?,
                    rise,
                    spread,
                }
            }
        };
        Ok(Self(LightSpec { kind, ..spec }, None))
    }

    /// The same light in what somebody saw it in.
    #[must_use]
    pub fn housed(mut self, housing: Housing) -> Self {
        self.1 = Some(housing);
        self
    }

    /// What it is in, where somebody looked.
    pub fn housing(&self) -> Option<Housing> {
        self.1
    }

    /// What it is.
    pub fn kind(&self) -> LightKind {
        self.0.kind
    }

    /// Where it is, on the plan.
    pub fn at(&self) -> Vec2 {
        self.0.at
    }

    /// How high above the ground, in metres.
    pub fn height(&self) -> f32 {
        self.0.height
    }

    /// The colour of its light.
    pub fn colour(&self) -> Colour {
        self.0.colour
    }

    /// How far it reaches, in metres.
    pub fn reach(&self) -> f32 {
        self.0.reach
    }

    /// Who says that it is there.
    pub fn known(&self) -> Known {
        self.0.known
    }

    /// Whether it lights the street under it, and not a monument.
    pub fn is_a_lamp(&self) -> bool {
        !matches!(self.0.kind, LightKind::Flood { .. })
    }
}

/// Where the lights of a street lamp are, on the plan and above the ground,
/// and how far each reaches; none for what is no lamp. A tall one lights
/// as much ground around it as the others: nobody measured it.
///
/// What a post gives is the post's: two lamps on it share it, they do not
/// double it. How strong a lamp is goes with the square of its reach, so
/// each of two reaches as far as makes half of one.
fn lamps(prop: &Prop) -> Vec<(Vec2, f32, f32)> {
    if let PropKind::Mast(mast) = prop.kind {
        let height = mast.height() - 0.2;
        let around = Vec2::new(LAMP_REACH, height).length();
        return vec![(prop.at + mast.towards() * Mast::ARM, height, around)];
    }
    let lamps = prop.kind.lamps();
    let whole = match prop.kind {
        PropKind::LightTower(_) => TOWER_REACH,
        _ => LAMP_REACH,
    };
    let reach = whole / (lamps.len().max(1) as f32).sqrt();
    lamps
        .into_iter()
        .map(|(out, height)| (prop.at + out, height, reach))
        .collect()
}

/// Every light of a city: those somebody wrote down, one for each street
/// lamp that stands in it, and the lanterns of the streets where nobody
/// looked ([`usual::lanterns`]).
#[must_use]
pub fn of_the_town(city: &City) -> Vec<Light> {
    let posts = city.props().iter().flat_map(|prop| {
        // What is not in the map was put there by somebody who saw it.
        let known = if prop.id.is_ours() {
            Known::Seen
        } else {
            Known::OnTheMap
        };
        lamps(prop)
            .into_iter()
            .filter_map(move |(at, height, reach)| {
                Light::new(LightSpec {
                    kind: LightKind::Post,
                    at,
                    height,
                    colour: LAMPLIGHT,
                    reach,
                    known,
                })
                .ok()
            })
    });
    let mut lights: Vec<Light> = city.lights().iter().copied().chain(posts).collect();
    let estimated = usual::lanterns(city, &lights);
    lights.extend(estimated);
    lights
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::{ElementId, ElementSource, PropKind};
    use crate::fixtures;

    fn flood() -> LightSpec {
        LightSpec {
            kind: LightKind::Flood {
                towards: Vec2::new(0.0, 3.0),
                rise: 70.0,
                spread: 60.0,
            },
            at: Vec2::new(4.0, 5.0),
            height: 0.1,
            colour: Colour([255, 220, 180]),
            reach: 25.0,
            known: Known::Seen,
        }
    }

    #[test]
    fn a_light_is_somewhere_reaches_something_and_looks_some_way() {
        let light = Light::new(flood()).expect("a floodlight");
        assert_eq!(
            light.kind(),
            LightKind::Flood {
                towards: Vec2::Y,
                rise: 70.0,
                spread: 60.0
            }
        );
        assert!(!light.is_a_lamp());
        let with = |change: &dyn Fn(&mut LightSpec)| {
            let mut spec = flood();
            change(&mut spec);
            Light::new(spec).err()
        };
        assert_eq!(
            with(&|spec| spec.at.x = f32::NAN),
            Some(LightError::Nowhere)
        );
        assert_eq!(with(&|spec| spec.height = -0.5), Some(LightError::Height));
        assert_eq!(
            with(&|spec| spec.height = f32::NAN),
            Some(LightError::Height)
        );
        assert_eq!(with(&|spec| spec.reach = 0.0), Some(LightError::Reach));
        let looks = |towards: Vec2, rise: f32, spread: f32| {
            with(&|spec| {
                spec.kind = LightKind::Flood {
                    towards,
                    rise,
                    spread,
                };
            })
        };
        assert_eq!(looks(Vec2::ZERO, 70.0, 60.0), Some(LightError::Direction));
        assert_eq!(looks(Vec2::X, 95.0, 60.0), Some(LightError::Direction));
        assert_eq!(looks(Vec2::X, 70.0, 0.0), Some(LightError::Direction));
        assert_eq!(looks(Vec2::X, 90.0, 180.0), None);
        assert_eq!(
            with(&|spec| spec.kind = LightKind::Wall {
                out: Vec2::ZERO,
                arm: None
            }),
            Some(LightError::Direction)
        );
    }

    #[test]
    fn a_tall_lamp_is_lit_at_the_end_of_its_arm() {
        let mut parts = fixtures::district_parts();
        let mast = Mast::new(12.0, 90.0).expect("a pole");
        let lamp = parts.props.iter_mut().find(|it| it.kind == PropKind::Lamp);
        let lamp = lamp.expect("a lamp");
        lamp.kind = PropKind::Mast(mast);
        let head = lamp.at + Vec2::X * Mast::ARM;
        let lights = of_the_town(&City::new(parts).expect("a city"));
        let near = |light: &&Light| light.at().distance(head) < 1e-3;
        let light = lights.iter().find(near).expect("its light");
        assert!((light.height() - 11.8).abs() < 1e-3 && light.reach() > LAMP_REACH);
        assert!(light.is_a_lamp() && light.known() == Known::OnTheMap);
    }

    #[test]
    fn every_lamp_that_stands_in_the_town_is_lit_and_says_who_put_it_there() {
        let city = City::new(fixtures::district_parts()).expect("a city");
        let lamps: Vec<Vec2> = city
            .props()
            .iter()
            .filter(|prop| prop.kind == PropKind::Lamp)
            .map(|prop| prop.at)
            .collect();
        assert_ne!(lamps.len(), 0);
        let lights = of_the_town(&city);
        let on_the_map: Vec<Vec2> = lights
            .iter()
            .filter(|light| light.known() == Known::OnTheMap)
            .map(Light::at)
            .collect();
        assert_eq!(on_the_map, lamps);
        // One that somebody wrote down beside the map was seen.
        let mut parts = fixtures::district_parts();
        let lamp = parts.props.iter_mut().find(|it| it.kind == PropKind::Lamp);
        let lamp = lamp.expect("a lamp");
        lamp.id = ElementId::of(ElementSource::Node, ElementId::OURS + 7);
        let at = lamp.at;
        let ours = of_the_town(&City::new(parts).expect("a city"));
        let light = ours.iter().find(|light| light.at() == at).expect("lit");
        assert_eq!(light.known(), Known::Seen);
        // One with two arms has two lights, at the ends of its arms.
        let twin = PropKind::TwinLamp(62, 90).lamps();
        assert!(twin[0].0.distance(Vec2::X * 0.92) < 1e-4 && (twin[1].1 - 5.25).abs() < 1e-4);
        assert_eq!(PropKind::Bench.lamps(), []);
        // Together they give what one post gives: a square of twins is not
        // twice as bright.
        let given = |kind: PropKind| -> f32 {
            let at = Vec2::ZERO;
            super::lamps(&Prop {
                kind,
                at,
                ..city.props()[0]
            })
            .iter()
            .map(|(_, _, reach)| reach * reach)
            .sum()
        };
        let twins = given(PropKind::TwinLamp(62, 90));
        assert!((twins - given(PropKind::Lamp)).abs() < 0.01, "{twins}");
        assert_eq!(lights, of_the_town(&city), "the same every time");
    }
}
