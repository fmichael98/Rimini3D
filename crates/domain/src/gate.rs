//! What was measured on a Roman gate that still stands: the engaged
//! columns at the sides of its opening, the entablature and the pediment
//! they carry, the shields in the spandrels, the band around the arch, the
//! podium at its foot, what a later age built on top (a wall of brick that
//! leans in, and its merlons), what is left of each face today, and the
//! stumps of the town walls still joined to its two ends. The Arch of
//! Augustus at Rimini is one.
//!
//! Everything is told as one sees it from outside the town: across from
//! the axis of the opening (to the right is positive) and up from the
//! ground at the foot of the piers, in metres.

use glam::Vec2;

use crate::city::{ElementError, ElementId};
use crate::ruin::{Ruin, RuinSpec};

/// The most flutes half a shaft shows, and the fewest.
pub const FLUTES: (u8, u8) = (4, 24);
/// The most merlons on a gate.
pub const MOST_MERLONS: u8 = 30;
/// The most slabs set in a face, and the most steps in the top of a stump.
pub const MOST_PIECES: usize = 24;

/// How far from the gate a remain can be, and how high at most, in metres.
pub const FARTHEST: f32 = 40.0;
/// The highest a remain on the ground is: higher, it is a stump of wall.
pub const LOW: f32 = 3.0;

/// The podium the piers stand on: a plain plinth under a moulded cap.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Podium {
    /// From the ground to the top of the cap.
    pub height: f32,
    /// How much of that is the cap.
    pub cap: f32,
    /// How far the podium stands out of the face of the pier.
    pub reach: f32,
}

/// The columns of an arch nobody measured: how far beyond the opening their
/// axes are, how far behind the face of the wall, how thick they are (the
/// radius at the foot).
pub const USUAL_COLUMN: (f32, f32, f32) = (0.95, 0.03, 0.52);

/// The engaged columns, one at each side of the opening on each face.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Columns {
    /// From the axis of the opening to the axis of a column.
    pub axis: f32,
    /// How thick a shaft is at its foot.
    pub diameter: f32,
    /// How high the moulded base is, on the podium.
    pub base: f32,
    /// How high the capital is, under the entablature.
    pub capital: f32,
    /// How many flutes the half of a shaft that stands out shows.
    pub flutes: u8,
}

/// The entablature over the opening, and the pediment on it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Entablature {
    /// The underside of the architrave: where the capitals end.
    pub foot: f32,
    /// The top of the architrave.
    pub architrave: f32,
    /// The top of the frieze.
    pub frieze: f32,
    /// The top of the cornice.
    pub top: f32,
    /// How far the cornice stands out of the wall.
    pub reach: f32,
    /// From the axis to each foot of the pediment.
    pub pediment: f32,
    /// The apex of the pediment.
    pub apex: f32,
}

/// The round shields in the spandrels, one at each side on each face. What
/// is carved in them is nobody: a boss.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shields {
    /// From the axis of the opening to the middle of a shield.
    pub axis: f32,
    /// How high its middle is.
    pub height: f32,
    /// Its radius, rim included.
    pub radius: f32,
}

/// What is carved around the opening.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Surround {
    /// How wide the band around the arch is.
    pub archivolt: f32,
    /// The block carved on the keystone: how wide, how high.
    pub keystone: (f32, f32),
    /// The moulding the arch springs from: its top, and how thick it is.
    pub impost: (f32, f32),
}

/// The wall of brick on top: its sides lean in from a height to a
/// narrower top, and it ends in merlons with a notch in their tops.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Crown {
    /// Where the sides begin to lean in.
    pub lean_from: f32,
    /// How wide the gate is at the sill of the merlons.
    pub top_width: f32,
    /// How far behind the outer face the brick of the top stands, above
    /// the stone of that face: a ledge.
    pub outer_back: f32,
    /// How far the inner face has leaned in at the sill of the merlons,
    /// from where its stone ends.
    pub inner_back: f32,
    /// How many merlons, the first and the last flush with the ends.
    pub merlons: u8,
    /// How wide a merlon is.
    pub merlon: f32,
    /// The top of the merlons.
    pub top: f32,
    /// How deep the notch in the top of each is (nothing: square merlons).
    pub notch: f32,
}

/// How much of the columns of a face is left.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Order {
    /// Whole shafts with their capitals, and the entablature over them.
    Whole,
    /// Shafts broken at this height: the entablature runs only over the
    /// opening.
    Broken(f32),
}

/// A slab of stone set in the brick: the piece of an inscription, a block
/// of the lost attic. Nothing is written on it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Slab {
    /// Its left and right edge.
    pub across: (f32, f32),
    /// Its foot and its top.
    pub up: (f32, f32),
}

/// What is left of a face today.
#[derive(Debug, Clone, PartialEq)]
pub struct Face {
    /// How high the dressed stone still covers the whole face; above it,
    /// outside the entablature and the pediment, there is brick.
    pub stone: f32,
    /// Its columns.
    pub order: Order,
    /// The slabs set in its brick.
    pub slabs: Vec<Slab>,
}

/// A blind arch in a stump of wall: a ring of bricks over a walled-up
/// opening.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlindArch {
    /// Where it begins and ends, in metres from the gate.
    pub along: (f32, f32),
    /// Where it springs.
    pub springing: f32,
    /// Its crown.
    pub crown: f32,
}

/// What is left of the town wall at one end of the gate.
#[derive(Debug, Clone, PartialEq)]
pub struct Stump {
    /// Whether it is at the right end, seen from outside the town.
    pub on_the_right: bool,
    /// How far behind the outer face of the gate its outer face is.
    pub back: f32,
    /// How thick it is.
    pub thick: f32,
    /// Its top, from the gate outwards: how long each stretch is and how
    /// high.
    pub steps: Vec<(f32, f32)>,
    /// The blind arch in the side that looks into town, if there is one.
    pub arch: Option<BlindArch>,
    /// The ruin of rubble beyond its end: how long it is and how high it
    /// begins (it slopes to the ground).
    pub ruin: Option<(f32, f32)>,
}

/// A low remain of masonry on the ground in front of the gate: a piece of
/// the base of a tower that stood there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Remain {
    /// Its left and right edge.
    pub across: (f32, f32),
    /// How far in front of the outer face it begins and ends.
    pub front: (f32, f32),
    /// How high it still stands.
    pub height: f32,
}

/// What is known of a gate before it is checked.
#[derive(Debug, Clone, PartialEq)]
pub struct ArchSurveySpec {
    /// The podium.
    pub podium: Podium,
    /// The columns.
    pub columns: Columns,
    /// The entablature and the pediment.
    pub entablature: Entablature,
    /// The shields, if there are any.
    pub shields: Option<Shields>,
    /// What is carved around the opening.
    pub surround: Surround,
    /// The wall on top and its merlons.
    pub crown: Crown,
    /// The face that looks out of town.
    pub outer: Face,
    /// The face that looks into town.
    pub inner: Face,
    /// The stumps of the town walls.
    pub stumps: Vec<Stump>,
    /// What is left on the ground in front of it.
    pub remains: Vec<Remain>,
    /// What is left of it piece by piece, if somebody read it stone by stone:
    /// then this is what is built, on the measures above.
    pub ruin: Option<Box<RuinSpec>>,
}

/// A gate as it was measured: the measures fit each other and the arch
/// they are told of.
#[derive(Debug, Clone, PartialEq)]
pub struct ArchSurvey {
    spec: ArchSurveySpec,
    ruin: Option<Box<Ruin>>,
}

/// The measures of the arch a survey must fit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Body {
    /// How wide the arch is at its foot.
    pub width: f32,
    /// How thick.
    pub depth: f32,
    /// The top of its wall: the sill of the merlons.
    pub height: f32,
    /// How wide its opening is.
    pub opening_width: f32,
    /// The crown of its opening.
    pub opening_height: f32,
}

impl ArchSurvey {
    /// Checks the measures against the arch: columns that stand between
    /// the opening and the ends, on a podium and under the entablature; an
    /// entablature above the crown of the opening, each part over the one
    /// before, with the pediment on top and under the top of the wall;
    /// shields that fit in the spandrels; merlons that leave a gap between
    /// one and the next; stumps that are lower than the gate.
    pub fn new(id: ElementId, spec: &ArchSurveySpec, body: Body) -> Result<Self, ElementError> {
        let problem = |problem| Err(ElementError::Monument { id, problem });
        if !all_finite(spec) {
            return problem("every measure of the gate must be a number");
        }
        let (half, radius) = (body.width * 0.5, body.opening_width * 0.5);
        let (podium, columns, entablature) = (spec.podium, spec.columns, spec.entablature);
        if podium.cap <= 0.0 || podium.height <= podium.cap || podium.reach < 0.0 {
            return problem("the podium is a plinth under a cap");
        }
        if !(FLUTES.0..=FLUTES.1).contains(&columns.flutes)
            || columns.diameter <= 0.1
            || columns.axis - columns.diameter * 0.5 < radius
            || columns.axis + columns.diameter * 0.5 > half
        {
            return problem("the columns stand between the opening and the ends of the gate");
        }
        let shaft = entablature.foot - podium.height - columns.base - columns.capital;
        if columns.base <= 0.0 || columns.capital <= 0.0 || shaft < columns.diameter {
            return problem("the columns have no shaft between base and capital");
        }
        let rising = [
            body.opening_height,
            entablature.foot,
            entablature.architrave,
            entablature.frieze,
            entablature.top,
            entablature.apex,
            body.height,
        ];
        if rising.windows(2).any(|pair| pair[1] <= pair[0]) || entablature.reach <= 0.0 {
            return problem("the entablature rises over the opening, the pediment on it");
        }
        if entablature.pediment <= 0.5 || entablature.pediment > half {
            return problem("the pediment is as wide as the gate at most");
        }
        if let Some(shields) = spec.shields
            && (shields.radius <= 0.05
                || shields.axis - shields.radius < 0.0
                || shields.axis + shields.radius > half
                || shields.height + shields.radius > entablature.architrave
                || Vec2::new(
                    shields.axis,
                    shields.height - (body.opening_height - radius),
                )
                .length()
                    < radius + shields.radius)
        {
            return problem("the shields do not fit in the spandrels");
        }
        let surround = spec.surround;
        if surround.archivolt <= 0.0
            || surround.archivolt > half - radius
            || surround.keystone.0 <= 0.0
            || surround.keystone.1 <= 0.0
            || surround.impost.1 <= 0.0
            || surround.impost.0 > body.opening_height - radius + 0.5
            || surround.impost.0 - surround.impost.1 < podium.height
        {
            return problem("the band, the keystone and the impost do not fit the opening");
        }
        if let Some(wrong) = crown_problem(&spec.crown, body) {
            return problem(wrong);
        }
        for face in [&spec.outer, &spec.inner] {
            if let Some(wrong) = face_problem(face, spec, body) {
                return problem(wrong);
            }
        }
        if spec.stumps.len() > 2 || spec.stumps.iter().any(|stump| !stump_fits(stump, body)) {
            return problem("the stumps of the walls do not fit the ends of the gate");
        }
        let low = |remain: &Remain| {
            remain.across.0 < remain.across.1
                && remain.front.0 < remain.front.1
                && remain.front.0 >= 0.0
                && remain.front.1 <= FARTHEST
                && remain.across.0.abs().max(remain.across.1.abs()) <= FARTHEST
                && (0.1..=LOW).contains(&remain.height)
        };
        if spec.remains.len() > MOST_PIECES || !spec.remains.iter().all(low) {
            return problem("the remains in front of the gate are low, and near it");
        }
        let ruin = spec
            .ruin
            .clone()
            .map(|ruin| Ruin::new(id, *ruin, body).map(Box::new))
            .transpose()?;
        let spec = ArchSurveySpec {
            ruin: None,
            ..spec.clone()
        };
        Ok(Self { spec, ruin })
    }

    /// What is left of it piece by piece, if somebody read it stone by stone.
    pub fn ruin(&self) -> Option<&Ruin> {
        self.ruin.as_deref()
    }

    /// The podium.
    pub fn podium(&self) -> Podium {
        self.spec.podium
    }

    /// The columns.
    pub fn columns(&self) -> Columns {
        self.spec.columns
    }

    /// The entablature and the pediment.
    pub fn entablature(&self) -> Entablature {
        self.spec.entablature
    }

    /// The shields, if there are any.
    pub fn shields(&self) -> Option<Shields> {
        self.spec.shields
    }

    /// What is carved around the opening.
    pub fn surround(&self) -> Surround {
        self.spec.surround
    }

    /// The wall on top and its merlons.
    pub fn crown(&self) -> Crown {
        self.spec.crown
    }

    /// The face that looks out of town.
    pub fn outer(&self) -> &Face {
        &self.spec.outer
    }

    /// The face that looks into town.
    pub fn inner(&self) -> &Face {
        &self.spec.inner
    }

    /// The stumps of the town walls.
    pub fn stumps(&self) -> &[Stump] {
        &self.spec.stumps
    }

    /// What is left on the ground in front of it.
    pub fn remains(&self) -> &[Remain] {
        &self.spec.remains
    }

    /// Where the shafts begin: the top of the bases.
    pub fn shaft_foot(&self) -> f32 {
        self.spec.podium.height + self.spec.columns.base
    }

    /// Where the capitals begin.
    pub fn capital_foot(&self) -> f32 {
        self.spec.entablature.foot - self.spec.columns.capital
    }

    /// From one merlon to the next, on a top of this width.
    pub fn merlon_pitch(&self) -> f32 {
        let crown = self.spec.crown;
        (crown.top_width - crown.merlon) / f32::from(crown.merlons.max(2) - 1)
    }
}

fn all_finite(spec: &ArchSurveySpec) -> bool {
    let (p, c, e, s, k) = (
        spec.podium,
        spec.columns,
        spec.entablature,
        spec.surround,
        spec.crown,
    );
    let mut measures = vec![
        p.height,
        p.cap,
        p.reach,
        c.axis,
        c.diameter,
        c.base,
        c.capital,
        e.foot,
        e.architrave,
        e.frieze,
        e.top,
        e.reach,
        e.pediment,
        e.apex,
        s.archivolt,
        s.keystone.0,
        s.keystone.1,
        s.impost.0,
        s.impost.1,
        k.lean_from,
        k.top_width,
        k.outer_back,
        k.inner_back,
        k.merlon,
        k.top,
        k.notch,
    ];
    if let Some(shields) = spec.shields {
        measures.extend([shields.axis, shields.height, shields.radius]);
    }
    for face in [&spec.outer, &spec.inner] {
        measures.push(face.stone);
        if let Order::Broken(at) = face.order {
            measures.push(at);
        }
        for slab in &face.slabs {
            measures.extend([slab.across.0, slab.across.1, slab.up.0, slab.up.1]);
        }
    }
    for stump in &spec.stumps {
        measures.extend([stump.back, stump.thick]);
        measures.extend(stump.steps.iter().flat_map(|step| [step.0, step.1]));
        if let Some(arch) = stump.arch {
            measures.extend([arch.along.0, arch.along.1, arch.springing, arch.crown]);
        }
        if let Some(ruin) = stump.ruin {
            measures.extend([ruin.0, ruin.1]);
        }
    }
    for remain in &spec.remains {
        measures.extend([
            remain.across.0,
            remain.across.1,
            remain.front.0,
            remain.front.1,
            remain.height,
        ]);
    }
    measures.iter().all(|measure| measure.is_finite())
}

fn crown_problem(crown: &Crown, body: Body) -> Option<&'static str> {
    if crown.lean_from < 0.0
        || crown.lean_from >= body.height
        || crown.top_width > body.width
        || crown.top_width < body.opening_width
    {
        return Some("the top of the gate is narrower than its foot, not than its opening");
    }
    if crown.outer_back < 0.0
        || crown.inner_back < 0.0
        || crown.outer_back + crown.inner_back > body.depth * 0.6
    {
        return Some("the brick of the top leaves a wall between its two faces");
    }
    let merlons = f32::from(crown.merlons);
    if !(2..=MOST_MERLONS).contains(&crown.merlons)
        || crown.merlon <= 0.1
        || crown.merlon * merlons >= crown.top_width
        || crown.top <= body.height
        || crown.notch < 0.0
        || crown.notch >= crown.top - body.height
    {
        return Some("the merlons leave a gap between one and the next, above their sill");
    }
    None
}

fn face_problem(face: &Face, spec: &ArchSurveySpec, body: Body) -> Option<&'static str> {
    if face.stone <= 0.0 || face.stone > body.height {
        return Some("the stone of a face ends below the top of the wall");
    }
    if let Order::Broken(at) = face.order {
        let foot = spec.podium.height + spec.columns.base;
        if at <= foot || at > spec.entablature.foot - spec.columns.capital {
            return Some("a broken shaft ends between its base and where its capital was");
        }
    }
    let half = body.width * 0.5;
    let fits = |slab: &Slab| {
        slab.across.0 < slab.across.1
            && slab.up.0 < slab.up.1
            && slab.across.0 >= -half
            && slab.across.1 <= half
            && slab.up.0 >= face.stone.min(spec.entablature.top)
            && slab.up.1 <= body.height
    };
    if face.slabs.len() > MOST_PIECES || !face.slabs.iter().all(fits) {
        return Some("a slab is set in the brick of a face, above its stone");
    }
    None
}

fn stump_fits(stump: &Stump, body: Body) -> bool {
    let length: f32 = stump.steps.iter().map(|step| step.0).sum();
    let steps = !stump.steps.is_empty()
        && stump.steps.len() <= MOST_PIECES
        && stump
            .steps
            .iter()
            .all(|&(long, high)| long > 0.05 && high > 0.2 && high < body.height);
    let lowest = stump
        .steps
        .iter()
        .map(|step| step.1)
        .fold(f32::INFINITY, f32::min);
    let arch = stump.arch.is_none_or(|arch| {
        arch.along.0 >= 0.0
            && arch.along.1 > arch.along.0 + 0.5
            && arch.along.1 <= length
            && arch.springing > 0.0
            && arch.crown > arch.springing
            && arch.crown < lowest
    });
    let ruin = stump
        .ruin
        .is_none_or(|(long, high)| long > 0.2 && high > 0.2 && high <= lowest);
    steps
        && arch
        && ruin
        && stump.thick > 0.2
        && stump.back >= 0.0
        && stump.back + stump.thick <= body.depth
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The arch the survey of the tests is told of.
    const BODY: Body = Body {
        width: 15.2,
        depth: 4.1,
        height: 17.2,
        opening_width: 8.84,
        opening_height: 10.0,
    };

    fn roman() -> ArchSurveySpec {
        crate::fixtures::roman_gate()
    }

    #[test]
    fn a_gate_as_it_was_measured_fits_its_arch() {
        let id = ElementId(1);
        let survey = ArchSurvey::new(id, &roman(), BODY).expect("it fits");
        // Shafts from the bases to the capitals, seven merlons 2.2 m apart.
        assert!((survey.shaft_foot() - 2.1).abs() < 1e-4);
        assert!((survey.capital_foot() - 10.4).abs() < 1e-4);
        assert!((survey.merlon_pitch() - 2.2233).abs() < 1e-3);
        assert_eq!(survey.outer().order, Order::Whole);
        assert_eq!((survey.stumps().len(), survey.remains().len()), (2, 1));
    }

    #[test]
    fn measures_that_do_not_fit_the_arch_are_refused() {
        let id = ElementId(1);
        let refused = |change: &dyn Fn(&mut ArchSurveySpec)| {
            let mut spec = roman();
            change(&mut spec);
            ArchSurvey::new(id, &spec, BODY).is_err()
        };
        // A column in the opening, or beyond the end of the gate.
        assert!(refused(&|spec| spec.columns.axis = 4.6));
        assert!(refused(&|spec| spec.columns.axis = 7.4));
        // An entablature under the crown of the opening, a frieze under its architrave.
        assert!(refused(&|spec| spec.entablature.foot = 9.5));
        assert!(refused(&|spec| spec.entablature.frieze = 12.0));
        // A pediment through the top of the wall.
        assert!(refused(&|spec| spec.entablature.apex = 17.5));
        // Shields in the opening, or in the architrave.
        assert!(refused(&|spec| spec.shields = Some(Shields {
            axis: 4.7,
            height: 6.5,
            radius: 0.52,
        })));
        assert!(refused(&|spec| spec.shields = Some(Shields {
            axis: 4.7,
            height: 12.0,
            radius: 0.52,
        })));
        // Merlons that touch, or no higher than their sill.
        assert!(refused(&|spec| spec.crown.merlon = 2.2));
        assert!(refused(&|spec| spec.crown.top = 17.0));
        // A top wider than the foot, or with no wall left between its faces.
        assert!(refused(&|spec| spec.crown.top_width = 16.0));
        assert!(refused(&|spec| spec.crown.inner_back = 2.0));
        // A shaft broken above where its capital was, a slab in the stone.
        assert!(refused(&|spec| spec.inner.order = Order::Broken(11.0)));
        assert!(refused(&|spec| spec.outer.slabs[0].up = (12.0, 12.5)));
        // A stump higher than the gate, or thicker than it.
        assert!(refused(&|spec| spec.stumps[0].steps[0].1 = 18.0));
        assert!(refused(&|spec| spec.stumps[0].thick = 3.5));
        // A remain as high as a wall, or behind the face.
        assert!(refused(&|spec| spec.remains[0].height = 4.0));
        assert!(refused(&|spec| spec.remains[0].front = (-1.0, 2.0)));
        // A measure that is not a number.
        assert!(refused(&|spec| spec.podium.reach = f32::NAN));
    }
}
