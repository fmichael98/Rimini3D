//! What was measured on an old stone bridge, arch by arch: where each arch
//! opens and how high, how the piers are turned to the stream, and what
//! is carved on it — parapets, the raised slabs of an inscription, the
//! cornice on its brackets, the blind aedicules on the piers. The Ponte di
//! Tiberio is one: five arches, no two alike.
//!
//! Everything is told along the axis of the bridge, in metres from its
//! first end, and downwards from the roadway.

use crate::city::{ElementError, ElementId};
use crate::math::sin_cos;

/// The most arches a bridge has.
pub const MOST_ARCHES: usize = 20;
/// The narrowest arch and the thinnest pier, in metres.
pub const NARROWEST: (f32, f32) = (1.0, 0.5);
/// The least stone left between the crown of an arch and the roadway.
pub const THINNEST_CROWN: f32 = 0.3;
/// How far the piers may be turned from square to the bridge, in radians.
pub const MOST_SKEW: f32 = 0.6;
/// The lowest and the highest parapet, and the thinnest and the thickest.
pub const PARAPET: ((f32, f32), (f32, f32)) = ((0.3, 2.5), (0.1, 1.5));

/// The parapets: how high above the roadway, how thick.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Parapet {
    /// From the roadway to the top, in metres.
    pub height: f32,
    /// From the inner face to the outer one.
    pub thickness: f32,
}

/// A stretch where the parapets are higher: the slabs of an inscription.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Raised {
    /// Where it begins, in metres from the first end.
    pub from: f32,
    /// Where it ends.
    pub to: f32,
    /// From the roadway to its top.
    pub height: f32,
}

/// A raised walkway at the foot of each parapet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sidewalk {
    /// How wide.
    pub width: f32,
    /// How high above the roadway.
    pub height: f32,
}

/// The cornice under the parapets: a slab carried by brackets.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cornice {
    /// How far the slab comes out of the wall.
    pub projection: f32,
    /// From the roadway down to the foot of the brackets.
    pub height: f32,
    /// From one bracket to the next.
    pub pitch: f32,
}

/// The blind aedicule on each pier: two pilasters under a pediment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Aedicule {
    /// From pilaster to pilaster, outside.
    pub width: f32,
    /// From its sill to the top of its pediment.
    pub height: f32,
    /// How far below the roadway the top of the pediment is.
    pub top: f32,
}

/// The cutwaters: a wedge at the foot of each pier, against the stream.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cutwater {
    /// How far its point is from the wall.
    pub length: f32,
    /// How far below the roadway its top is.
    pub top: f32,
    /// Whether the stream comes from the left of who walks from the first
    /// end of the bridge.
    pub on_the_left: bool,
}

/// What is left of the cutwater of one pier: a heap of its core. Where some
/// are told, the other piers have none any more.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ruin {
    /// Which pier, counted from the first end: the first is 1.
    pub pier: u8,
    /// How far below the roadway its top is.
    pub top: f32,
}

/// How much of the paleness of its stone each stretch of the two parapets
/// has kept, from 1 (clean) towards 0 (under a black crust): stretches of
/// equal length from the first end, as many as somebody read on a
/// photograph; none where nobody looked.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Paleness {
    /// The parapet on the left of who walks from the first end.
    pub left: Vec<f32>,
    /// The one on the right.
    pub right: Vec<f32>,
}

/// A stretch of a parapet whose slabs are broken on their inner face, and
/// show the mortar and the rubble behind.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Broken {
    /// Where it begins, in metres from the first end.
    pub from: f32,
    /// Where it ends.
    pub to: f32,
    /// On the left of who walks from the first end, or on the right.
    pub on_the_left: bool,
}

/// What is known of the arches of a bridge before it is checked.
#[derive(Debug, Clone, PartialEq)]
pub struct BridgeSurveySpec {
    /// From the first end to where the first arch opens, on the axis.
    pub abutment: f32,
    /// How wide each arch opens, from the first end.
    pub spans: Vec<f32>,
    /// How thick each pier between two arches is.
    pub piers: Vec<f32>,
    /// How far below the roadway the crown of each arch is.
    pub crowns: Vec<f32>,
    /// How far each arch rises from its springing to its crown.
    pub rises: Vec<f32>,
    /// How far the piers are turned clockwise (seen from above) from
    /// square to the bridge, in radians.
    pub skew: f32,
    /// The parapets.
    pub parapet: Parapet,
    /// The higher stretch of the parapets, if there is one.
    pub raised: Option<Raised>,
    /// The walkways, if there are any.
    pub sidewalk: Option<Sidewalk>,
    /// The cornice, if there is one.
    pub cornice: Option<Cornice>,
    /// The aedicules on the piers, if there are any.
    pub aedicule: Option<Aedicule>,
    /// How deep the ring of stones around each arch is; nothing if it does
    /// not show.
    pub archivolt: Option<f32>,
    /// The cutwaters, if there are any.
    pub cutwater: Option<Cutwater>,
    /// The cutwaters that are left, in ruins; none told: all stand whole.
    pub ruins: Vec<Ruin>,
    /// Where the parapets are pale and where they are black.
    pub paleness: Paleness,
    /// Where the slabs of a parapet are broken.
    pub broken: Option<Broken>,
}

/// One arch, on the axis of its bridge.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Opening {
    /// Where it begins, in metres from the first end.
    pub start: f32,
    /// Where it ends.
    pub end: f32,
    /// How far below the roadway its crown is.
    pub crown: f32,
    /// How far it rises from its springing to its crown.
    pub rise: f32,
}

impl Opening {
    /// The middle of the arch along the bridge.
    pub fn middle(&self) -> f32 {
        f32::midpoint(self.start, self.end)
    }

    /// How far below the roadway the arch springs.
    pub fn springing(&self) -> f32 {
        self.crown + self.rise
    }
}

/// The arches of a bridge and what is carved on it, measures that fit one
/// another and the bridge they are on.
#[derive(Debug, Clone, PartialEq)]
pub struct BridgeSurvey {
    openings: Vec<Opening>,
    /// The tangent of the skew: how far along the bridge a pier moves for
    /// each metre across it, towards its left.
    shear: f32,
    parapet: Parapet,
    raised: Option<Raised>,
    sidewalk: Option<Sidewalk>,
    cornice: Option<Cornice>,
    aedicule: Option<Aedicule>,
    archivolt: Option<f32>,
    cutwater: Option<Cutwater>,
    ruins: Vec<Ruin>,
    paleness: Paleness,
    broken: Option<Broken>,
}

impl BridgeSurvey {
    /// Checks the measures against one another and against the bridge:
    /// `length` from end to end, `width` between the parapets.
    pub fn new(
        id: ElementId,
        spec: &BridgeSurveySpec,
        length: f32,
        width: f32,
    ) -> Result<Self, ElementError> {
        let problem = |problem| Err(ElementError::Monument { id, problem });
        let count = spec.spans.len();
        if count == 0 || count > MOST_ARCHES {
            return problem("between 1 and 20 arches");
        }
        if spec.piers.len() + 1 != count || spec.crowns.len() != count || spec.rises.len() != count
        {
            return problem("the lists of the arches are not as long as one another");
        }
        let lists = [&spec.spans, &spec.piers, &spec.crowns, &spec.rises];
        let measures = [spec.abutment, spec.skew, length, width];
        if lists.iter().any(|list| list.iter().any(|m| !m.is_finite()))
            || measures.iter().any(|measure| !measure.is_finite())
        {
            return problem("every measure must be a number");
        }
        if spec.spans.iter().any(|span| *span < NARROWEST.0)
            || spec.piers.iter().any(|pier| *pier < NARROWEST.1)
        {
            return problem("an arch or a pier is too narrow");
        }
        let arches = spec.crowns.iter().zip(&spec.rises).zip(&spec.spans);
        for ((crown, rise), span) in arches {
            if *crown < THINNEST_CROWN || *rise < 0.2 || *rise > span * 2.0 {
                return problem("an arch has no stone above it, or does not rise, or is a needle");
            }
        }
        if spec.skew.abs() > MOST_SKEW {
            return problem("the piers are turned too far");
        }
        // Clockwise from above: the right end of a pier moves back along
        // the bridge, its left end moves on.
        let (sin, cos) = sin_cos(spec.skew);
        let shear = sin / cos;
        let parapet = checked_parapet(spec.parapet).ok_or(ElementError::Monument {
            id,
            problem: "the parapets are no parapets",
        })?;
        // On the two faces the arches are moved by the skew: they must
        // still open within the bridge.
        let slide = shear.abs() * (width * 0.5 + parapet.thickness);
        let arcade: f32 = spec.spans.iter().sum::<f32>() + spec.piers.iter().sum::<f32>();
        if spec.abutment < slide || spec.abutment + arcade + slide > length + 0.05 {
            return problem("the arches do not fit between the ends of the bridge");
        }
        let mut openings = Vec::with_capacity(count);
        let mut start = spec.abutment;
        for (index, span) in spec.spans.iter().enumerate() {
            openings.push(Opening {
                start,
                end: start + span,
                crown: spec.crowns[index],
                rise: spec.rises[index],
            });
            start += span + spec.piers.get(index).copied().unwrap_or(0.0);
        }
        let survey = Self {
            openings,
            shear,
            parapet,
            raised: spec.raised,
            sidewalk: spec.sidewalk,
            cornice: spec.cornice,
            aedicule: spec.aedicule,
            archivolt: spec.archivolt,
            cutwater: spec.cutwater,
            ruins: spec.ruins.clone(),
            paleness: spec.paleness.clone(),
            broken: spec.broken,
        };
        match survey.carvings(length, width) {
            Some(problem) => Err(ElementError::Monument { id, problem }),
            None => Ok(survey),
        }
    }

    /// What is wrong with the carvings, if anything is.
    fn carvings(&self, length: f32, width: f32) -> Option<&'static str> {
        let positive = |measures: &[f32]| measures.iter().all(|m| m.is_finite() && *m > 0.0);
        if let Some(raised) = self.raised
            && !(positive(&[raised.to - raised.from, raised.height - self.parapet.height])
                && raised.from >= 0.0
                && raised.to <= length)
        {
            return Some("the raised parapet is not on the bridge, or is not higher");
        }
        if let Some(walk) = self.sidewalk
            && !(positive(&[walk.width, walk.height, width - walk.width * 2.0 - 1.0])
                && walk.height <= 0.5)
        {
            return Some("the walkways leave no roadway, or are steps");
        }
        let highest = self
            .openings
            .iter()
            .map(|opening| opening.crown)
            .fold(f32::INFINITY, f32::min);
        if let Some(cornice) = self.cornice
            && !(positive(&[cornice.projection, cornice.height, cornice.pitch])
                && cornice.height < highest
                && cornice.projection <= 2.0
                && cornice.pitch >= 0.2)
        {
            return Some("the cornice hangs into the arches, or has no measure");
        }
        let thinnest = self
            .openings
            .windows(2)
            .map(|pair| pair[1].start - pair[0].end)
            .fold(f32::INFINITY, f32::min);
        if let Some(aedicule) = self.aedicule
            && !(positive(&[aedicule.width, aedicule.height, aedicule.top])
                && aedicule.width <= thinnest
                && aedicule.top >= self.cornice.map_or(0.0, |cornice| cornice.height))
        {
            return Some("the aedicules are wider than a pier, or in the cornice");
        }
        if let Some(depth) = self.archivolt
            && !(positive(&[depth]) && depth <= 3.0)
        {
            return Some("the ring of an arch has no measure");
        }
        if let Some(cutwater) = self.cutwater
            && !(positive(&[cutwater.length, cutwater.top]) && cutwater.length <= 10.0)
        {
            return Some("the cutwaters have no measure");
        }
        let piers = self.openings.len().saturating_sub(1);
        let on_a_pier =
            |ruin: &Ruin| (1..=piers).contains(&usize::from(ruin.pier)) && positive(&[ruin.top]);
        if !self.ruins.iter().all(on_a_pier) || (self.cutwater.is_none() && !self.ruins.is_empty())
        {
            return Some("the ruin of a cutwater is at no pier");
        }
        if let Some(broken) = self.broken
            && !(positive(&[broken.to - broken.from]) && broken.from >= 0.0 && broken.to <= length)
        {
            return Some("the broken slabs are not on the bridge");
        }
        let mut kept = self.paleness.left.iter().chain(&self.paleness.right);
        if !kept.all(|kept| *kept > 0.0 && *kept <= 1.0) {
            return Some("a parapet paler than its stone, or with no colour");
        }
        None
    }

    /// The arches on the axis of the bridge, from its first end.
    pub fn openings(&self) -> &[Opening] {
        &self.openings
    }

    /// How far along the bridge a pier moves for each metre across it,
    /// towards the left of who walks from the first end: the tangent of the
    /// skew.
    pub fn shear(&self) -> f32 {
        self.shear
    }

    /// The parapets.
    pub fn parapet(&self) -> Parapet {
        self.parapet
    }

    /// The higher stretch of the parapets.
    pub fn raised(&self) -> Option<Raised> {
        self.raised
    }

    /// The walkways.
    pub fn sidewalk(&self) -> Option<Sidewalk> {
        self.sidewalk
    }

    /// The cornice.
    pub fn cornice(&self) -> Option<Cornice> {
        self.cornice
    }

    /// The aedicules on the piers.
    pub fn aedicule(&self) -> Option<Aedicule> {
        self.aedicule
    }

    /// How deep the ring of stones around each arch is.
    pub fn archivolt(&self) -> Option<f32> {
        self.archivolt
    }

    /// The cutwaters at the foot of the piers.
    pub fn cutwater(&self) -> Option<Cutwater> {
        self.cutwater
    }

    /// The cutwaters that are left, if they are in ruins.
    pub fn ruins(&self) -> &[Ruin] {
        &self.ruins
    }

    /// Where the slabs of a parapet are broken.
    pub fn broken(&self) -> Option<Broken> {
        self.broken
    }

    /// How much of its paleness a parapet has kept at a `share` of the
    /// bridge from its first end (0 to 1), if somebody looked.
    pub fn paleness(&self, on_the_left: bool, share: f32) -> Option<f32> {
        let read = if on_the_left {
            &self.paleness.left
        } else {
            &self.paleness.right
        };
        let stretch = (share.clamp(0.0, 1.0) * read.len() as f32) as usize;
        read.get(stretch).or(read.last()).copied()
    }
}

/// A parapet within reason.
fn checked_parapet(parapet: Parapet) -> Option<Parapet> {
    let ((lowest, highest), (thinnest, thickest)) = PARAPET;
    ((lowest..=highest).contains(&parapet.height)
        && (thinnest..=thickest).contains(&parapet.thickness))
    .then_some(parapet)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A bridge of three arches, 40 m long and 6 m wide.
    fn spec() -> BridgeSurveySpec {
        BridgeSurveySpec {
            abutment: 3.0,
            spans: vec![8.0, 10.0, 8.0],
            piers: vec![4.0, 4.0],
            crowns: vec![2.0, 2.2, 2.0],
            rises: vec![4.0, 4.2, 4.0],
            skew: 0.0,
            parapet: Parapet {
                height: 1.0,
                thickness: 0.6,
            },
            raised: Some(Raised {
                from: 15.0,
                to: 25.0,
                height: 1.4,
            }),
            sidewalk: Some(Sidewalk {
                width: 0.6,
                height: 0.25,
            }),
            cornice: Some(Cornice {
                projection: 0.6,
                height: 1.0,
                pitch: 0.9,
            }),
            aedicule: Some(Aedicule {
                width: 2.2,
                height: 3.7,
                top: 1.4,
            }),
            archivolt: Some(0.9),
            cutwater: Some(Cutwater {
                length: 2.5,
                top: 5.2,
                on_the_left: true,
            }),
            ruins: Vec::new(),
            paleness: Paleness::default(),
            broken: Some(Broken {
                from: 16.0,
                to: 19.0,
                on_the_left: true,
            }),
        }
    }

    #[test]
    fn a_parapet_is_as_pale_as_it_was_read_stretch_by_stretch() {
        let read = |left: Vec<f32>| {
            let paleness = Paleness {
                left,
                right: Vec::new(),
            };
            survey(&BridgeSurveySpec { paleness, ..spec() })
        };
        let bridge = read(vec![1.0, 0.3, 0.6, 0.8]).expect("valid");
        let seen = [0.0, 0.3, 0.74, 1.0].map(|share| bridge.paleness(true, share));
        assert_eq!(seen, [Some(1.0), Some(0.3), Some(0.6), Some(0.8)]);
        // Slabs broken beyond the end of the bridge, or nowhere.
        for (from, to) in [(38.0, 41.0), (19.0, 16.0)] {
            let broken = Some(Broken {
                from,
                to,
                on_the_left: true,
            });
            assert!(survey(&BridgeSurveySpec { broken, ..spec() }).is_err());
        }
        // The ruin of a cutwater at a pier that is not there.
        for (pier, fits) in [(0, false), (1, true), (2, true), (3, false)] {
            let ruins = vec![Ruin { pier, top: 4.0 }];
            assert_eq!(survey(&BridgeSurveySpec { ruins, ..spec() }).is_ok(), fits);
        }
        // Nobody looked at the other one.
        assert_eq!(bridge.paleness(false, 0.5), None);
        for wrong in [0.0, 1.2, f32::NAN] {
            assert!(read(vec![0.5, wrong]).is_err());
        }
    }

    fn survey(spec: &BridgeSurveySpec) -> Result<BridgeSurvey, ElementError> {
        BridgeSurvey::new(ElementId(7), spec, 40.0, 6.0)
    }

    #[test]
    fn the_arches_follow_one_another_from_the_first_end() {
        let survey = survey(&spec()).expect("valid");
        let openings = survey.openings();
        assert_eq!(openings.len(), 3);
        let places: Vec<(f32, f32)> = openings.iter().map(|o| (o.start, o.end)).collect();
        assert_eq!(places, [(3.0, 11.0), (15.0, 25.0), (29.0, 37.0)]);
        assert!((openings[1].middle() - 20.0).abs() < 1e-6);
        assert!((openings[1].springing() - 6.4).abs() < 1e-6);
        assert!(survey.shear().abs() < 1e-6);
    }

    #[test]
    fn piers_turned_clockwise_move_on_towards_the_left_of_the_bridge() {
        let turned = survey(&BridgeSurveySpec {
            skew: 12.0_f32.to_radians(),
            ..spec()
        })
        .expect("valid");
        assert!((turned.shear() - 0.212_556_56).abs() < 1e-4);
        // Turned so far that on one face the first arch would open before
        // the bridge begins.
        assert!(
            survey(&BridgeSurveySpec {
                skew: 0.55,
                abutment: 1.0,
                ..spec()
            })
            .is_err()
        );
        assert!(
            survey(&BridgeSurveySpec {
                skew: 0.7,
                ..spec()
            })
            .is_err()
        );
    }

    #[test]
    fn lists_that_do_not_match_are_refused() {
        for broken in [
            BridgeSurveySpec {
                piers: vec![4.0],
                ..spec()
            },
            BridgeSurveySpec {
                crowns: vec![2.0, 2.0],
                ..spec()
            },
            BridgeSurveySpec {
                rises: vec![],
                ..spec()
            },
            BridgeSurveySpec {
                spans: vec![],
                piers: vec![],
                crowns: vec![],
                rises: vec![],
                ..spec()
            },
            BridgeSurveySpec {
                spans: vec![8.0, f32::NAN, 8.0],
                ..spec()
            },
        ] {
            assert!(survey(&broken).is_err());
        }
    }

    #[test]
    fn arches_that_do_not_fit_the_bridge_are_refused() {
        // Longer than the bridge.
        assert!(
            survey(&BridgeSurveySpec {
                abutment: 7.0,
                ..spec()
            })
            .is_err()
        );
        // A slit, a wafer of a pier, an arch through the roadway, one that
        // does not rise.
        for (spans, piers, crowns, rises) in [
            (
                vec![0.5, 10.0, 8.0],
                vec![4.0, 4.0],
                vec![2.0; 3],
                vec![4.0; 3],
            ),
            (
                vec![8.0, 10.0, 8.0],
                vec![0.2, 4.0],
                vec![2.0; 3],
                vec![4.0; 3],
            ),
            (
                vec![8.0, 10.0, 8.0],
                vec![4.0, 4.0],
                vec![0.1, 2.0, 2.0],
                vec![4.0; 3],
            ),
            (
                vec![8.0, 10.0, 8.0],
                vec![4.0, 4.0],
                vec![2.0; 3],
                vec![0.0, 4.0, 4.0],
            ),
        ] {
            assert!(
                survey(&BridgeSurveySpec {
                    spans,
                    piers,
                    crowns,
                    rises,
                    ..spec()
                })
                .is_err()
            );
        }
    }

    #[test]
    fn carvings_that_do_not_fit_are_refused() {
        let parapet = |height, thickness| BridgeSurveySpec {
            parapet: Parapet { height, thickness },
            raised: None,
            ..spec()
        };
        assert!(survey(&parapet(0.1, 0.6)).is_err());
        assert!(survey(&parapet(1.0, 3.0)).is_err());
        let raised = |from, to, height| BridgeSurveySpec {
            raised: Some(Raised { from, to, height }),
            ..spec()
        };
        // Lower than the parapet, backwards, off the bridge.
        assert!(survey(&raised(15.0, 25.0, 0.9)).is_err());
        assert!(survey(&raised(25.0, 15.0, 1.4)).is_err());
        assert!(survey(&raised(35.0, 45.0, 1.4)).is_err());
        let walk = |width, height| BridgeSurveySpec {
            sidewalk: Some(Sidewalk { width, height }),
            ..spec()
        };
        assert!(survey(&walk(2.6, 0.25)).is_err());
        assert!(survey(&walk(0.6, 0.8)).is_err());
        let cornice = |projection, height, pitch| BridgeSurveySpec {
            cornice: Some(Cornice {
                projection,
                height,
                pitch,
            }),
            ..spec()
        };
        // Lower than the crown of an arch, or brackets with no pitch.
        assert!(survey(&cornice(0.6, 2.1, 0.9)).is_err());
        assert!(survey(&cornice(0.6, 1.0, 0.0)).is_err());
        let aedicule = |width, height, top| BridgeSurveySpec {
            aedicule: Some(Aedicule { width, height, top }),
            ..spec()
        };
        // Wider than a pier, or with its pediment in the cornice.
        assert!(survey(&aedicule(4.5, 3.7, 1.4)).is_err());
        assert!(survey(&aedicule(2.2, 3.7, 0.5)).is_err());
        assert!(
            survey(&BridgeSurveySpec {
                archivolt: Some(0.0),
                ..spec()
            })
            .is_err()
        );
        assert!(
            survey(&BridgeSurveySpec {
                cutwater: Some(Cutwater {
                    length: -1.0,
                    top: 5.2,
                    on_the_left: true,
                }),
                ..spec()
            })
            .is_err()
        );
        // And a bridge with nothing carved on it is still a bridge.
        let plain = survey(&BridgeSurveySpec {
            raised: None,
            sidewalk: None,
            cornice: None,
            aedicule: None,
            archivolt: None,
            cutwater: None,
            ..spec()
        })
        .expect("valid");
        assert!(plain.cornice().is_none() && plain.aedicule().is_none());
        assert!(plain.cutwater().is_none() && plain.parapet().height > 0.9);
    }

    #[test]
    fn a_surveyed_bridge_has_the_arches_of_its_survey() {
        use crate::city::ArchBridge;
        use glam::Vec2;

        let bridge = |length: f32| {
            ArchBridge::new(
                ElementId(7),
                None,
                Vec2::ZERO,
                Vec2::new(0.0, length),
                6.0,
                9,
                3.0,
            )
            .expect("a bridge")
        };
        assert!(bridge(40.0).survey().is_none());
        let surveyed = bridge(40.0).surveyed(&spec()).expect("it fits");
        assert_eq!(surveyed.arches(), 3);
        assert_eq!(surveyed.survey().expect("kept").openings().len(), 3);
        // The same arches on a shorter bridge do not fit.
        assert!(bridge(30.0).surveyed(&spec()).is_err());
    }
}
