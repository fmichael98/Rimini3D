//! A theatre of the nineteenth century that somebody measured: two
//! storeys of free-standing columns before a portico, and behind them one
//! long building whose bodies are not all as wide, with a nave higher
//! than its wings.
//!
//! No outline of a map tells such a building: one line around it all, one
//! height. Here it is told the way it was measured, and what does not
//! hold together is refused.
//!
//! Three numbers place everything. `x` runs **along the main front from
//! its middle**, positive towards the right of who looks at it; `depth`
//! runs **from the main front into the building**; heights are **above
//! the floor of the portico**.

pub mod rear;

use glam::Vec2;
use thiserror::Error;

use crate::city::Colour;
use rear::Behind;

/// How many bodies, naves and bays of a flank a theatre may have.
pub const MOST: (usize, usize, usize) = (8, 4, 40);
/// How wide a body may be, in metres.
pub const WIDTHS: (f32, f32) = (6.0, 90.0);
/// How deep a theatre may be.
pub const DEEPEST: f32 = 200.0;
/// How high the floor of the portico may be above the ground.
pub const HIGHEST_FLOOR: f32 = 3.0;
/// How many columns a front may have between its first and its last.
pub const BAYS: (u8, u8) = (1, 15);
/// How thick a column may be.
pub const COLUMN: (f32, f32) = (0.2, 2.5);
/// The wall that must be left between an opening and what is beside it.
pub const BETWEEN: f32 = 0.1;

/// One of the bodies the building is made of, one behind the other.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Body {
    /// Where it ends, as a depth; it starts where the one before ends.
    pub to: f32,
    /// How wide it is, wall to wall, astride the axis of the building.
    pub width: f32,
    /// The colour of its wall above the string course, where that was
    /// built again in another brick.
    pub upper: Option<Colour>,
}

/// A stretch of the nave: the higher middle part, under its own two slopes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Nave {
    /// Where it starts and where it ends, as depths.
    pub along: (f32, f32),
    /// How wide it is, wall to wall.
    pub width: f32,
    /// How high its eaves are.
    pub eaves: f32,
    /// How high its ridge is.
    pub ridge: f32,
}

/// A row of openings that end in a half circle: how wide they are, where
/// they start and where the half circle springs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Arches {
    /// How wide each is.
    pub width: f32,
    /// Where they start: the floor, or a sill.
    pub sill: f32,
    /// Where the half circle springs.
    pub springing: f32,
}

impl Arches {
    /// The top of the half circle.
    pub fn crown(&self) -> f32 {
        self.springing + self.width * 0.5
    }
}

/// One of the two orders of columns of the front, from its foot up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Storey {
    /// How thick its columns are.
    pub diameter: f32,
    /// What the bases stand on.
    pub foot: f32,
    /// Where the capitals start.
    pub capital: f32,
    /// Where they end, and the entablature starts.
    pub head: f32,
    /// Where the stone that carries it over each capital ends.
    pub beam: f32,
    /// Where the cornice starts.
    pub cornice: f32,
    /// Where it ends.
    pub top: f32,
}

impl Storey {
    /// Whether every part stands on the one before.
    fn stands(&self) -> bool {
        let up = [
            self.foot,
            self.capital,
            self.head,
            self.beam,
            self.cornice,
            self.top,
        ];
        up.iter().all(|height| height.is_finite())
            && up.windows(2).all(|pair| pair[1] >= pair[0])
            && within(self.diameter, COLUMN)
            && self.capital - self.foot > 3.0 * self.diameter
            && self.top > self.cornice
            && self.cornice > self.beam
    }
}

/// The doors at the back of the portico, one for each arch, and the
/// half-round light over each.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Doors {
    /// How wide and how high each is.
    pub size: (f32, f32),
    /// The one in the middle.
    pub middle: (f32, f32),
    /// The radius of the light over each, and where its half circle starts.
    pub light: (f32, f32),
}

/// The main front.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Facade {
    /// How many bays: one column less than there are.
    pub bays: u8,
    /// How far the axis of the first column is from the end of the front.
    pub margin: f32,
    /// How far behind the front the wall with the arches stands.
    pub wall: f32,
    /// How thick that wall is.
    pub thick: f32,
    /// How far behind the front the wall at the back of the portico stands.
    pub back: f32,
    /// The arches of the portico.
    pub arches: Arches,
    /// The large windows above them.
    pub windows: Arches,
    /// What opens in the wall at the back of the portico.
    pub doors: Doors,
    /// The order on the ground.
    pub lower: Storey,
    /// The order above it.
    pub upper: Storey,
    /// The low wall over the eaves: how far it is set back, where it
    /// starts, where it ends.
    pub attic: (f32, f32, f32),
}

/// The gable of the nave over the front: its half-round windows, its clock.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Gable {
    /// How many half-round windows.
    pub lunettes: u8,
    /// The distance from one to the next.
    pub pitch: f32,
    /// The radius of each.
    pub radius: f32,
    /// How high their crown is.
    pub crown: f32,
    /// How wide the dial of the clock is, and how high its middle.
    pub clock: (f32, f32),
    /// How high the stone figures at its three corners are.
    pub figures: f32,
}

/// What stands in a bay of a flank, on the ground.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ground {
    /// An arch one walks through: the end of the portico.
    Open,
    /// The blind arch alone.
    Blank,
    /// A tall window behind its grating.
    Window,
    /// A small window high up.
    Small,
    /// A door.
    Door,
    /// A door with a small window over it.
    DoorAndSmall,
}

/// What stands in a bay of a flank, above the string course.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Above {
    /// The blind arch alone.
    Blank,
    /// The frame of a window with nothing open in it.
    Walled,
    /// A window.
    Window,
}

/// A bay of a flank: a blind arch on each storey, and what is in it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bay {
    /// Its middle, as a depth.
    pub at: f32,
    /// On the ground.
    pub ground: Ground,
    /// Above.
    pub above: Above,
}

/// How the flanks are laid out.
#[derive(Debug, Clone, PartialEq)]
pub struct Flanks {
    /// How wide the blind arches are.
    pub width: f32,
    /// Where those on the ground spring.
    pub impost: f32,
    /// The string course the upper windows stand on.
    pub sill: f32,
    /// Where the upper arches spring.
    pub upper_impost: f32,
    /// The bays of the flank on the left of who looks at the front.
    pub left: Vec<Bay>,
    /// The bays of the one on the right.
    pub right: Vec<Bay>,
}

/// What was measured of a theatre, before it is checked.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayhouseSpec {
    /// The middle of the front on the ground.
    pub foot: Vec2,
    /// Where the front looks.
    pub towards: Vec2,
    /// How high the floor of the portico is above the ground at the front.
    pub floor: f32,
    /// How many steps climb to it, and how deep each is.
    pub steps: (u8, f32),
    /// The bodies, from the front to the back.
    pub bodies: Vec<Body>,
    /// The nave, stretch by stretch, from the front to the back.
    pub naves: Vec<Nave>,
    /// The main front.
    pub facade: Facade,
    /// The gable over it.
    pub gable: Gable,
    /// The two flanks.
    pub flanks: Flanks,
    /// The wall at the back, piece by piece; nothing if nobody saw it: then
    /// it is a bare wall.
    pub rear: Vec<Behind>,
    /// The stone of capitals, bases and copings.
    pub stone: Colour,
    /// The brick of the columns.
    pub columns: Colour,
}

/// Why what was measured does not hold together.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum PlayhouseError {
    /// The front looks nowhere, or its floor or steps are nonsense.
    #[error("the front looks nowhere, or its floor is not one")]
    Place,
    /// The bodies are not one behind the other, or not bodies.
    #[error("the bodies do not follow one another")]
    Bodies,
    /// The nave does not stand on the bodies, or is not higher than them.
    #[error("the nave does not rise out of the bodies")]
    Nave,
    /// The two orders do not stand one on the other.
    #[error("the orders of the front do not stand one on the other")]
    Orders,
    /// The arches do not pass between the columns and under their storey.
    #[error("the arches of the front do not fit between its columns")]
    Arches,
    /// The walls of the portico are not one behind the other.
    #[error("the portico has no room")]
    Portico,
    /// Attic, windows or clock of the gable do not fit.
    #[error("the gable does not hold what is in it")]
    Gable,
    /// The bays of a flank do not fit its bodies.
    #[error("the bays of a flank do not fit its bodies")]
    Flanks,
    /// What is in the wall at the back does not fit it.
    #[error("the wall at the back does not hold what is in it")]
    Rear,
}

/// A theatre whose measures hold together.
#[derive(Debug, Clone, PartialEq)]
pub struct Playhouse {
    spec: PlayhouseSpec,
}

fn within(value: f32, (low, high): (f32, f32)) -> bool {
    value.is_finite() && (low..=high).contains(&value)
}

impl Playhouse {
    /// Checks what was measured.
    pub fn new(mut spec: PlayhouseSpec) -> Result<Self, PlayhouseError> {
        use PlayhouseError as E;
        spec.towards = spec.towards.try_normalize().ok_or(E::Place)?;
        let climbs = spec.steps.0 > 0 && within(spec.steps.1, (0.2, 1.0));
        if !spec.foot.is_finite() || !within(spec.floor, (0.0, HIGHEST_FLOOR)) || !climbs {
            return Err(E::Place);
        }
        let house = Self { spec };
        house.bodies_follow()?;
        house.orders_stand()?;
        house.nave_rises()?;
        house.gable_holds()?;
        house.flanks_fit()?;
        house.rear_fits()?;
        Ok(house)
    }

    fn bodies_follow(&self) -> Result<(), PlayhouseError> {
        let bodies = &self.spec.bodies;
        let mut from = 0.0;
        for body in bodies {
            if !within(body.to, (from + 2.0, DEEPEST)) || !within(body.width, WIDTHS) {
                return Err(PlayhouseError::Bodies);
            }
            from = body.to;
        }
        if bodies.is_empty() || bodies.len() > MOST.0 {
            return Err(PlayhouseError::Bodies);
        }
        Ok(())
    }

    fn orders_stand(&self) -> Result<(), PlayhouseError> {
        use PlayhouseError as E;
        let facade = &self.spec.facade;
        let (lower, upper) = (&facade.lower, &facade.upper);
        if !(lower.stands() && upper.stands() && upper.foot >= lower.top && lower.foot >= 0.0) {
            return Err(E::Orders);
        }
        let front = self.width_at(0.0);
        if !(BAYS.0..=BAYS.1).contains(&facade.bays)
            || !within(facade.margin, (lower.diameter * 0.5, front * 0.25))
        {
            return Err(E::Orders);
        }
        let room = self.spacing() - lower.diameter.max(upper.diameter);
        let passes = |arches: &Arches, storey: &Storey| {
            within(arches.width, (0.6, room))
                && arches.sill >= storey.foot - 1e-3
                && arches.springing > arches.sill
                && arches.crown() < storey.head
        };
        if !(passes(&facade.arches, lower) && passes(&facade.windows, upper)) {
            return Err(E::Arches);
        }
        let first = self.spec.bodies.first().map_or(0.0, |body| body.to);
        let depths = [
            lower.diameter.max(upper.diameter),
            facade.wall,
            facade.wall + facade.thick,
            facade.back,
            first,
        ];
        // Doors no wider than their bay, under their lights, under the ceiling.
        let doors = &facade.doors;
        let leaves = [doors.size, doors.middle].iter().all(|&(width, height)| {
            within(width, (0.6, room)) && within(height, (1.8, doors.light.1))
        });
        let lit =
            within(doors.light.0, (0.2, room * 0.5)) && doors.light.0 + doors.light.1 < lower.head;
        let follow = depths.windows(2).all(|pair| pair[1] >= pair[0] + 0.1);
        if !(facade.thick > 0.1 && follow && leaves && lit) {
            return Err(E::Portico);
        }
        Ok(())
    }

    fn nave_rises(&self) -> Result<(), PlayhouseError> {
        let (naves, facade) = (&self.spec.naves, &self.spec.facade);
        let mut from = facade.back - 1e-3;
        for nave in naves {
            let (near, far) = nave.along;
            // As narrow as the narrowest body it stands on allows.
            let room = self
                .spec
                .bodies
                .iter()
                .enumerate()
                .filter(|(index, body)| self.start_of(*index) < far && body.to > near)
                .map(|(_, body)| body.width)
                .fold(f32::INFINITY, f32::min);
            let stands = near >= from
                && far > near + 1.0
                && far < self.depth()
                && within(nave.width, (2.0, room - 1.0))
                && nave.eaves > facade.upper.top
                && nave.ridge > nave.eaves
                && nave.ridge.is_finite();
            if !stands {
                return Err(PlayhouseError::Nave);
            }
            from = far - 1e-3;
        }
        if naves.is_empty() || naves.len() > MOST.1 {
            return Err(PlayhouseError::Nave);
        }
        Ok(())
    }

    fn gable_holds(&self) -> Result<(), PlayhouseError> {
        let (gable, attic) = (&self.spec.gable, self.spec.facade.attic);
        let nave = self.spec.naves.first().ok_or(PlayhouseError::Nave)?;
        let low = attic.0 >= 0.0
            && attic.0 < self.spec.facade.back
            && attic.1 >= self.spec.facade.upper.top
            && attic.2 > attic.1
            && attic.2 < nave.eaves;
        let across = gable.pitch * (f32::from(gable.lunettes.max(1)) - 1.0) + gable.radius * 2.0;
        let lights = within(gable.radius, (0.2, 6.0))
            && gable.pitch >= gable.radius * 2.0 + BETWEEN
            && across < nave.width - 2.0 * BETWEEN
            && within(gable.crown, (attic.1 + gable.radius, nave.eaves - BETWEEN));
        let (dial, middle) = gable.clock;
        let ticks = dial > 0.3
            && middle - dial * 0.5 > nave.eaves
            && middle + dial * 0.5 < nave.ridge
            && within(gable.figures, (0.0, 5.0));
        if low && lights && ticks {
            Ok(())
        } else {
            Err(PlayhouseError::Gable)
        }
    }

    fn rear_fits(&self) -> Result<(), PlayhouseError> {
        let spec = &self.spec;
        let half = spec.bodies.last().map_or(0.0, |body| body.width * 0.5);
        // The window of the gable is under the slopes of the last nave.
        let lit = spec.rear.iter().all(|piece| match piece {
            Behind::Gable { sill, radius } => spec.naves.last().is_some_and(|nave| {
                let rise = (nave.ridge - nave.eaves) / (nave.width * 0.5);
                *sill > spec.facade.upper.top
                    && sill + radius < nave.ridge - radius * rise - BETWEEN
                    && *radius < nave.width * 0.5
            }),
            _ => true,
        });
        if lit && rear::fits(&spec.rear, half, spec.facade.upper.cornice) {
            Ok(())
        } else {
            Err(PlayhouseError::Rear)
        }
    }

    fn flanks_fit(&self) -> Result<(), PlayhouseError> {
        let (flanks, facade) = (&self.spec.flanks, &self.spec.facade);
        let radius = flanks.width * 0.5;
        let up = [
            0.0,
            flanks.impost,
            flanks.impost + radius,
            facade.lower.cornice,
            facade.lower.top,
            flanks.sill,
            flanks.upper_impost,
            flanks.upper_impost + radius,
            facade.upper.cornice,
        ];
        let climbs = up.iter().all(|height| height.is_finite())
            && up.windows(2).all(|pair| pair[1] >= pair[0]);
        let bays_fit = |bays: &[Bay]| {
            let mut from = 0.0;
            bays.len() <= MOST.2
                && bays.iter().all(|bay| {
                    let span = (bay.at - radius, bay.at + radius);
                    let alone = span.0 >= from + BETWEEN;
                    from = span.1;
                    // Inside one body, clear of its corners.
                    let inside = self.spec.bodies.iter().enumerate().any(|(index, body)| {
                        span.0 >= self.start_of(index) + BETWEEN && span.1 <= body.to - BETWEEN
                    });
                    let through = bay.ground != Ground::Open
                        || (span.0 > facade.wall && span.1 < facade.back);
                    alone && inside && through
                })
        };
        if within(flanks.width, (0.8, 12.0))
            && climbs
            && bays_fit(&flanks.left)
            && bays_fit(&flanks.right)
        {
            Ok(())
        } else {
            Err(PlayhouseError::Flanks)
        }
    }

    /// Where a body starts, as a depth.
    pub fn start_of(&self, body: usize) -> f32 {
        body.checked_sub(1)
            .and_then(|before| self.spec.bodies.get(before))
            .map_or(0.0, |before| before.to)
    }

    /// How wide the building is at a depth.
    pub fn width_at(&self, depth: f32) -> f32 {
        self.spec
            .bodies
            .iter()
            .find(|body| depth < body.to)
            .or(self.spec.bodies.last())
            .map_or(0.0, |body| body.width)
    }

    /// How deep the whole building is.
    pub fn depth(&self) -> f32 {
        self.spec.bodies.last().map_or(0.0, |body| body.to)
    }

    /// The direction `x` grows in: to the right of who looks at the front.
    pub fn along(&self) -> Vec2 {
        Vec2::new(-self.spec.towards.y, self.spec.towards.x)
    }

    /// A point of the plan, from its `x` and its depth.
    pub fn at(&self, x: f32, depth: f32) -> Vec2 {
        self.spec.foot + self.along() * x - self.spec.towards * depth
    }

    /// The footprint, counter-clockwise from the left end of the front.
    pub fn outline(&self) -> Vec<Vec2> {
        let mut right = Vec::new();
        for (index, body) in self.spec.bodies.iter().enumerate() {
            let half = body.width * 0.5;
            right.push((half, self.start_of(index)));
            right.push((half, body.to));
        }
        let left = right.iter().rev().map(|&(x, depth)| (-x, depth));
        let mut ring: Vec<Vec2> = right
            .iter()
            .copied()
            .chain(left)
            .map(|(x, depth)| self.at(x, depth))
            .collect();
        ring.dedup_by(|a, b| a.distance(*b) < 1e-3);
        ring
    }

    /// The distance between the axes of two columns.
    pub fn spacing(&self) -> f32 {
        let facade = &self.spec.facade;
        (self.width_at(0.0) - 2.0 * facade.margin) / f32::from(facade.bays.max(1))
    }

    /// The axes of the columns, along the front.
    pub fn columns(&self) -> impl Iterator<Item = f32> + '_ {
        let first = self.spec.facade.margin - self.width_at(0.0) * 0.5;
        let spacing = self.spacing();
        (0..=self.spec.facade.bays).map(move |column| first + spacing * f32::from(column))
    }

    /// The axes of the arches between them.
    pub fn axes(&self) -> impl Iterator<Item = f32> + '_ {
        let half = self.spacing() * 0.5;
        self.columns()
            .take(usize::from(self.spec.facade.bays))
            .map(move |column| column + half)
    }

    /// Everything that was measured.
    pub fn measures(&self) -> &PlayhouseSpec {
        &self.spec
    }

    /// The top of the walls above the ground at the front.
    pub fn eaves(&self) -> f32 {
        self.spec.floor + self.spec.facade.upper.top
    }

    /// The highest ridge above the ground at the front.
    pub fn ridge(&self) -> f32 {
        let top = |high: f32, nave: &Nave| high.max(nave.ridge);
        self.spec.floor + self.spec.naves.iter().fold(self.spec.facade.upper.top, top)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::small_theatre;
    use crate::shape::Polygon;

    #[test]
    fn its_footprint_steps_out_where_a_body_is_wider() {
        let house = Playhouse::new(small_theatre()).expect("a theatre");
        assert!((house.depth() - 40.0).abs() < 1e-6);
        let widths = [1.0, 17.0, 29.9, 30.1, 45.0].map(|depth| house.width_at(depth));
        assert_eq!(widths, [16.0, 19.0, 19.0, 16.0, 16.0]);
        let ring = house.outline();
        assert_eq!(ring.len(), 12);
        let outline = Polygon::new(ring.iter().copied()).expect("an outline");
        assert!((outline.area() - (16.0 * 16.0 + 14.0 * 19.0 + 10.0 * 16.0)).abs() < 1e-2);
        // The front looks south: its right end, for who looks at it, is east.
        assert_eq!(house.at(8.0, 0.0), Vec2::new(8.0, 0.0));
        assert_eq!(house.at(0.0, 5.0), Vec2::new(0.0, 5.0));
        // Counter-clockwise, as every outline.
        assert_eq!(outline.points().len(), 12);
        let doubled: f32 = (0..ring.len())
            .map(|at| ring[at].perp_dot(ring[(at + 1) % ring.len()]))
            .sum();
        assert!(doubled > 0.0);
    }

    #[test]
    fn columns_stand_evenly_and_the_arches_pass_between_them() {
        let house = Playhouse::new(small_theatre()).expect("a theatre");
        let columns: Vec<f32> = house.columns().collect();
        assert_eq!(columns.len(), 4);
        assert!((columns[0] + 7.4).abs() < 1e-5 && (columns[3] - 7.4).abs() < 1e-4);
        let axes: Vec<f32> = house.axes().collect();
        assert_eq!(axes.len(), 3);
        assert!(axes[1].abs() < 1e-5);
        assert!((house.eaves() - 15.5).abs() < 1e-5);
        assert!((house.ridge() - 22.0).abs() < 1e-5);
    }

    fn refused(change: impl FnOnce(&mut PlayhouseSpec)) -> PlayhouseError {
        let mut spec = small_theatre();
        change(&mut spec);
        Playhouse::new(spec).expect_err("refused")
    }

    #[test]
    fn what_does_not_hold_together_is_refused() {
        use PlayhouseError as E;
        assert_eq!(refused(|spec| spec.towards = Vec2::ZERO), E::Place);
        assert_eq!(refused(|spec| spec.steps.0 = 0), E::Place);
        assert_eq!(refused(|spec| spec.floor = f32::NAN), E::Place);
        // A body that ends before the one in front of it.
        assert_eq!(refused(|spec| spec.bodies[1].to = 15.0), E::Bodies);
        assert_eq!(refused(|spec| spec.bodies.clear()), E::Bodies);
        // A capital under its base, an upper order inside the lower one.
        assert_eq!(refused(|spec| spec.facade.lower.capital = -1.0), E::Orders);
        assert_eq!(refused(|spec| spec.facade.upper.foot = 6.0), E::Orders);
        // An arch as wide as the bay, a window higher than its order.
        assert_eq!(refused(|spec| spec.facade.arches.width = 5.0), E::Arches);
        assert_eq!(
            refused(|spec| spec.facade.windows.springing = 13.0),
            E::Arches
        );
        // No room between the wall of the arches and the one behind it.
        assert_eq!(refused(|spec| spec.facade.back = 2.0), E::Portico);
        assert_eq!(refused(|spec| spec.facade.back = 17.0), E::Portico);
        // A door that rises into its light.
        assert_eq!(refused(|spec| spec.facade.doors.size.1 = 4.5), E::Portico);
    }

    #[test]
    fn nave_gable_and_flanks_have_to_fit_the_bodies() {
        use PlayhouseError as E;
        // A nave as wide as its body, one lower than the walls, one past the end.
        assert_eq!(refused(|spec| spec.naves[0].width = 15.8), E::Nave);
        assert_eq!(refused(|spec| spec.naves[1].eaves = 14.0), E::Nave);
        assert_eq!(refused(|spec| spec.naves[1].along.1 = 41.0), E::Nave);
        // A clock that comes down into the cornice, windows wider than the gable.
        assert_eq!(refused(|spec| spec.gable.clock.1 = 19.2), E::Gable);
        assert_eq!(refused(|spec| spec.gable.lunettes = 4), E::Gable);
        // A bay across the corner of a body, two in the same place, an open
        // arch that leads into the wall.
        assert_eq!(refused(|spec| spec.flanks.left[1].at = 15.5), E::Flanks);
        assert_eq!(refused(|spec| spec.flanks.right[3].at = 21.0), E::Flanks);
        assert_eq!(
            refused(|spec| spec.flanks.right[1].ground = Ground::Open),
            E::Flanks
        );
        // Upper arches that rise into the cornice.
        assert_eq!(refused(|spec| spec.flanks.upper_impost = 14.0), E::Flanks);
    }

    #[test]
    fn a_measured_theatre_stands_where_it_was_measured_whatever_the_map_draws() {
        use crate::city::{Building, BuildingKind, BuildingSpec, ElementError, ElementId};
        let drawn = [(1.0, 1.0), (15.0, 1.0), (15.0, 50.0), (1.0, 50.0)];
        let outline = drawn.map(|(x, y)| Vec2::new(x, y)).to_vec();
        let mut spec = BuildingSpec::new(ElementId(7), outline, BuildingKind::Civic);
        spec.playhouse = Some(small_theatre());
        let building = Building::new(spec.clone()).expect("a building");
        assert_eq!(building.outline().points().len(), 12);
        assert!((building.eaves() - 15.5).abs() < 1e-4);
        assert!(building.playhouse().is_some());
        // Measures that do not hold together are refused with their reason.
        if let Some(measured) = &mut spec.playhouse {
            measured.floor = -1.0;
        }
        assert_eq!(
            Building::new(spec),
            Err(ElementError::Playhouse {
                id: ElementId(7),
                problem: PlayhouseError::Place
            })
        );
    }
}
