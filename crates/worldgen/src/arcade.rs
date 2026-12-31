//! The front of a palace on an arcade: steps, a portico of round arches on
//! piers under its vaults, an entablature, rows of windows in stone frames
//! one over each arch, balconies at the two ends. Built on level ground at
//! height zero, like the walls it takes the place of.
//!
//! Its frame: `x` along the front from its left end, `y` up, `z` from the
//! face into the building (what stands proud of the face is at `z < 0`).
//!
//! What gives the front its relief is modelled, not painted: the wall
//! opens at every window, cornices and capitals are profiles run along
//! their paths ([`moulding`]), the portico has its groin vaults.

mod archetti;
mod arm;
mod crown;
mod ends;
mod fittings;
mod flank;
mod flight;
mod gothic;
mod grate;
#[cfg(test)]
mod joints;
pub(crate) mod moulding;
mod niche;
mod polifora;
mod portal;
mod portico;
mod ramps;
mod sides;
mod treads;
mod wall;

use glam::{Vec2, Vec3};
use rimini_domain::city::Building;
use rimini_domain::floor::portico as shared;
use rimini_domain::front::{ArcadeFront, Hand, Order, Stair};
use rimini_domain::matter::Matter;

use crate::DUG_IN;
use crate::building::Style;
use crate::mesh::{Chunk, MeshBuffer, Surface, Tint, shade, tint};
use crate::monuments::{Frame, intrados};
use moulding::{BASE, Bed, CAPITAL, ENTABLATURE, Leads, scaled, sweep, sweep_between, wrapped};

/// Wrought iron.
const IRON: Tint = [0.13, 0.13, 0.14, 1.0];
/// The pilaster on the face of a pier: how wide, how far out.
const STRIP: (f32, f32) = (shared::PILASTER, 0.12);
/// The pedestal of a pilaster: where it starts and ends above the floor,
/// how wide, how far out. Who walks along the front walks around it.
const PEDESTAL: (f32, f32, f32, f32) = shared::PEDESTAL;
/// The capital of a pilaster and the entablature it carries, from the top
/// of the cornice over the arches downwards: how high each is.
const CROWN: (f32, f32) = (0.4, 0.61);
/// How far the entablature over the arches reaches out.
const ENTABLATURE_REACH: f32 = 0.3;
/// The cushion an arch springs from: how high, how far out.
const CUSHION: (f32, f32) = (0.3, 0.1);
/// How far along a side wall what runs along the front turns the corner.
const RETURN: f32 = 0.8;

/// Where the parts of a front go.
struct Site<'a> {
    front: &'a ArcadeFront,
    frame: Frame,
    /// The ground, the floor of the portico, the top of the cornice over
    /// the arches, the eaves.
    ground: f32,
    floor: f32,
    top: f32,
    eaves: f32,
    length: f32,
    stone: Tint,
    brick: Tint,
    /// How high the ground really is at a point of the plan, above the
    /// level the building stands at.
    land: &'a Land<'a>,
    /// Where the walls beside this one are, at its two ends, for what runs
    /// along it to turn the corner. On the front, that is at the ends of the
    /// path of what runs along it ([`Site::along`]).
    leads: Leads,
    /// Whether this is the front itself or one of the other walls.
    wall: Wall,
}

/// Which wall of its palace a site is laid along.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Wall {
    /// The front on the arcade.
    Front,
    /// A flank the portico goes round to: what runs along the front runs
    /// along it too, from around the corner.
    Flank,
    /// Any other.
    Side,
}

/// How high the ground is at a point of the plan, above the level a
/// building stands at.
pub(crate) type Land<'a> = dyn Fn(Vec2) -> f32 + 'a;

impl Site<'_> {
    /// Where the foot of something is, that stands on a rectangle of the
    /// plan of `frame`: under the lowest ground there, so that nothing hangs
    /// in the air where the square slopes.
    fn under(&self, frame: &Frame, x: (f32, f32), z: (f32, f32)) -> f32 {
        let mut low = f32::INFINITY;
        for along in [x.0, f32::midpoint(x.0, x.1), x.1] {
            for deep in [z.0, z.1] {
                let point = frame.at(along, 0.0, deep);
                low = low.min((self.land)(Vec2::new(point.x, -point.z)));
            }
        }
        self.ground.min(low) - DUG_IN
    }

    /// The same for a wall as long as this one.
    fn under_the_wall(&self) -> f32 {
        let steps = (self.length / 2.0).ceil().clamp(1.0, 200.0);
        let mut low = f32::INFINITY;
        let mut step = 0.0;
        while step < steps {
            let x = |part: f32| self.length * part / steps;
            low = low.min(self.under(&self.frame, (x(step), x(step + 1.0)), (0.0, 0.0)));
            step += 1.0;
        }
        low
    }

    /// How far past each end of this wall something `out` metres proud of it
    /// goes on, to meet what runs along the next wall at the corner.
    fn past_the_corners(&self, out: f32) -> (f32, f32) {
        let round = |lead: Option<(f32, f32)>| match lead {
            Some((_, inwards)) if inwards > 0.0 => out,
            Some(_) | None => 0.0,
        };
        round_the_front(self, out).unwrap_or((round(self.leads.0), round(self.leads.1)))
    }

    /// The middle of every pier between two arches.
    fn piers(&self) -> Vec<f32> {
        let (radius, pier) = (self.front.radius(), self.front.pier());
        self.front
            .axes()
            .skip(1)
            .map(|axis| axis - radius - pier * 0.5)
            .collect()
    }

    /// How far what runs along the front goes on along the side wall at an
    /// end of it: a little way, or all along a flank of the portico; not at
    /// all where the building does not turn a square corner.
    fn round_the_corner(&self, hand: Hand) -> Option<f32> {
        let (left, right) = self.front.square_ends();
        let square = if hand == Hand::Left { left } else { right };
        let flank = self.front.flank(hand).map(|(_, length)| length);
        square.then_some(flank.unwrap_or(RETURN))
    }

    /// The path of what runs along the whole front, on its plan: where the
    /// building turns a square corner it turns with it.
    fn along(&self) -> Vec<(f32, f32)> {
        let mut path = Vec::with_capacity(4);
        if let Some(back) = self.round_the_corner(Hand::Left) {
            path.push((0.0, back));
        }
        path.extend([(0.0, 0.0), (self.length, 0.0)]);
        if let Some(back) = self.round_the_corner(Hand::Right) {
            path.push((self.length, back));
        }
        path
    }
}

/// On the front itself the corners are known from its fitting.
fn round_the_front(site: &Site, out: f32) -> Option<(f32, f32)> {
    (site.wall == Wall::Front).then(|| {
        let (left, right) = site.front.square_ends();
        let past = |square: bool| if square { out } else { 0.0 };
        (past(left), past(right))
    })
}

/// The meshes of a front, each of one material.
#[derive(Default)]
struct Parts {
    /// The brick (or plaster) of the wall.
    wall: MeshBuffer,
    /// Dressed stone and the plaster of the portico.
    stone: MeshBuffer,
    blinds: MeshBuffer,
    /// The stones one climbs, and the edge of a floor.
    steps: MeshBuffer,
    /// The slabs of a floor.
    floor: MeshBuffer,
    /// The cobbles of a terrace.
    setts: MeshBuffer,
    /// Courses of big stones.
    ashlar: MeshBuffer,
    iron: MeshBuffer,
    glass: MeshBuffer,
    wood: MeshBuffer,
    /// Slabs with letters nobody reads here, beasts of stone.
    marble: MeshBuffer,
}

/// A box between two corners of the frame; `under` adds its underside.
fn boxed(
    mesh: &mut MeshBuffer,
    frame: &Frame,
    [x, y, z]: [(f32, f32); 3],
    under: bool,
    colour: Tint,
) {
    boxed_by(1.0, mesh, frame, [x, y, z], under, colour);
}

/// The same with a picture that is `tile` metres wide.
fn boxed_by(
    tile: f32,
    mesh: &mut MeshBuffer,
    frame: &Frame,
    [x, y, z]: [(f32, f32); 3],
    under: bool,
    colour: Tint,
) {
    let base = frame.at(f32::midpoint(x.0, x.1), y.0, f32::midpoint(z.0, z.1));
    let size = Vec3::new(x.1 - x.0, y.1 - y.0, z.1 - z.0);
    if under {
        mesh.slab(base, frame.x, size, tile, colour);
    } else {
        mesh.block(base, frame.x, size, tile, colour);
    }
}

fn rect(x: (f32, f32), y: (f32, f32)) -> [(f32, f32); 4] {
    [(x.0, y.0), (x.1, y.0), (x.1, y.1), (x.0, y.1)]
}

/// A wall of `building` to build like its front: it starts at `from`, runs
/// `length` metres along `along` with the building on its left, and shows
/// from `bottom` up.
pub(crate) struct Stretch {
    pub(crate) from: Vec2,
    pub(crate) along: Vec2,
    pub(crate) length: f32,
    pub(crate) bottom: f32,
}

/// Where a wall of `building` is built: the front itself, or another wall
/// laid out like it.
fn site<'a>(
    building: &Building,
    front: &'a ArcadeFront,
    style: &Style,
    (from, along, length): (Vec2, Vec2, f32),
    land: &'a Land<'a>,
) -> Site<'a> {
    let floor = building.base() + front.floor();
    Site {
        front,
        frame: Frame::new(from, along),
        ground: building.base(),
        floor,
        top: floor + front.cornice(),
        // A front that ends in merlons is walled up to their parapet.
        eaves: match front.battlements() {
            Some(battlements) => floor + battlements.sill,
            None => building.eaves().max(floor + front.cornice() + 1.0),
        },
        length,
        stone: tint(front.stone()),
        brick: style.wall_tint,
        land,
        leads: (None, None),
        wall: Wall::Front,
    }
}

/// Hands the meshes of a wall to the chunk, each to its material.
fn hand_over(parts: &Parts, style: &Style, chunk: &mut Chunk) {
    chunk.surface(style.wall).append(&parts.wall);
    // Dressed stone is drawn with the grain of plaster (tinted pale): it is stone all the same.
    chunk
        .made_of(Surface::Plaster, Matter::Stone)
        .append(&parts.stone);
    chunk.surface(Surface::Shutter).append(&parts.blinds);
    chunk.surface(Surface::Kerb).append(&parts.steps);
    chunk.surface(Surface::SawnSlabs).append(&parts.floor);
    chunk.surface(Surface::Sett).append(&parts.setts);
    chunk.surface(Surface::Ashlar).append(&parts.ashlar);
    chunk.surface(Surface::Metal).append(&parts.iron);
    chunk.surface(Surface::Glass).append(&parts.glass);
    chunk.surface(Surface::Wood).append(&parts.wood);
    chunk.surface(Surface::Marble).append(&parts.marble);
}

/// How the outline turns at the two ends of a stretch of wall, as a point
/// of the next wall in the frame of this one: `z` > 0 where it goes back
/// (a corner that sticks out), < 0 where it comes forward (one that goes
/// in); nothing where the wall goes on or the corner is not square.
fn corners(building: &Building, stretch: &Stretch) -> Leads {
    let (along, inwards) = (stretch.along, Vec2::new(-stretch.along.y, stretch.along.x));
    let inside = |point: Vec2| building.outline().contains(point);
    let turn = |corner: Vec2, onwards: Vec2| {
        let (beyond, near) = (corner + onwards * 0.15, corner - onwards * 0.15);
        let (behind, before) = (inwards * 0.15, -inwards * 0.15);
        match (
            inside(near + behind),
            inside(beyond + behind),
            inside(beyond + before),
        ) {
            (true, false, false) => Some(1.0),
            (true, true, true) if !inside(near + before) => Some(-1.0),
            _ => None,
        }
    };
    let to = stretch.from + along * stretch.length;
    (
        turn(stretch.from, -along).map(|z| (0.0, z)),
        turn(to, along).map(|z| (stretch.length, z)),
    )
}

/// Builds a wall of `building` that is not its front, like the front: with
/// the rows of windows of its sides, its string course and its crown. Does
/// nothing where nobody said the sides are like the front.
pub(crate) fn side_on(
    building: &Building,
    front: &ArcadeFront,
    style: &Style,
    stretch: &Stretch,
    land: &Land,
    chunk: &mut Chunk,
) {
    let Some(rows) = front.sides() else {
        return;
    };
    let along = (stretch.from, stretch.along, stretch.length);
    let turned = front.turned_along(stretch.from, stretch.along, stretch.length);
    let site = Site {
        leads: corners(building, stretch),
        wall: if turned.is_some() {
            Wall::Flank
        } else {
            Wall::Side
        },
        ..site(building, front, style, along, land)
    };
    let seen = front.openings_along(stretch.from, stretch.along, stretch.length);
    let mut parts = Parts::default();
    if let Some(turned) = turned.filter(|turned| !turned.arches.is_empty()) {
        flank::build(&site, &turned, stretch.bottom, &mut parts);
    } else {
        let exit = front
            .exit_along(stretch.from, stretch.along, stretch.length)
            .filter(|_| stretch.bottom <= site.ground + 0.1);
        let ends = sides::Ends {
            bottom: stretch.bottom,
            exit,
            gable: front.gable_along(stretch.from, stretch.along),
        };
        sides::build(&site, rows, &seen, ends, &mut parts);
    }
    hand_over(&parts, style, chunk);
}

/// The same on level ground.
#[cfg(test)]
pub(crate) fn side(
    building: &Building,
    front: &ArcadeFront,
    style: &Style,
    stretch: &Stretch,
    chunk: &mut Chunk,
) {
    side_on(building, front, style, stretch, &|_| 0.0, chunk);
}

/// Builds the front of `building` on level ground.
#[cfg(test)]
pub(crate) fn front(building: &Building, front: &ArcadeFront, style: &Style, chunk: &mut Chunk) {
    front_on(building, front, style, &|_| 0.0, chunk);
}

/// Where what runs along the front goes on, past the far end of a flank it
/// was run along: around the corner there, along the wall at the back.
fn around_the_flanks(front: &ArcadeFront) -> Leads {
    if front.sides().is_none() {
        return (None, None);
    }
    let far = |hand: Hand| front.flank(hand).map(|(_, length)| length);
    (
        far(Hand::Left).map(|length| (1.0, length)),
        far(Hand::Right).map(|length| (front.length() - 1.0, length)),
    )
}

/// Whether the wall of `building` from `from` to `to` goes down to the
/// ground by itself, however low it lies: its front on an arcade, and every
/// wall made like it. The others stand on a footing.
pub(crate) fn reaches_down(building: &Building, from: Vec2, to: Vec2) -> bool {
    building.front().is_some_and(|front| {
        let from_the_left = from.midpoint(to) - front.from();
        let on_the_front = !front.is_walled()
            && from_the_left.dot(front.towards()).abs() < 0.3
            && (to - from).normalize_or_zero().dot(front.along()).abs() > 0.99
            && (-0.1..=front.length() + 0.1).contains(&from_the_left.dot(front.along()));
        on_the_front || front.sides().is_some()
    })
}

/// Builds the front of `building` in place of its plain wall, on ground as
/// high as `land` says.
pub(crate) fn front_on(
    building: &Building,
    front: &ArcadeFront,
    style: &Style,
    land: &Land,
    chunk: &mut Chunk,
) {
    // With no arcade the wall that looks that way is a wall like the others.
    if front.is_walled() {
        return;
    }
    let whole = (front.from(), front.along(), front.length());
    let site = Site {
        leads: around_the_flanks(front),
        ..site(building, front, style, whole, land)
    };
    let mut parts = Parts::default();
    arches(&site, &mut parts);
    if let Some(wide) = front.archivolt() {
        for axis in front.axes() {
            gothic::archivolt(&site, axis, wide, &mut parts);
        }
    }
    match front.order() {
        Order::Pilasters => {
            order(&site, &mut parts);
            ends::piers(&site, &mut parts);
            entablature(&site, &mut parts.stone);
            fittings::balconies(&site, &mut parts);
        }
        Order::Responds(respond) => gothic::responds(&site, respond, &mut parts),
    }
    if let Some(bars) = front.gothic().grate {
        grate::build(&site, bars, &mut parts);
    }
    if let Some(doorway) = &front.gothic().portal {
        portal::build(&site, doorway, &mut parts);
    }
    wall::upper(&site, &mut parts);
    crown::build(&site, &mut parts);
    treads::build(&site, &mut parts);
    if let Stair::Ramps(ramps) = front.stair() {
        ramps::build(&site, &ramps, &mut parts);
    }
    portico::build(&site, &mut parts);
    for hand in [Hand::Left, Hand::Right] {
        if front.comes_down(hand) {
            arm::build(&site, hand, &mut parts);
        }
    }
    fittings::downpipes(&site, &mut parts.iron);
    hand_over(&parts, style, chunk);
}

/// The wall of the arcade: piers on their plinths, the wall over each
/// arch, the inside of the arches.
fn arches(site: &Site, parts: &mut Parts) {
    let (front, frame, brick) = (site.front, &site.frame, site.brick);
    let (radius, thick) = (front.radius(), front.thick());
    let springing = site.floor + front.springing();
    let axes: Vec<f32> = front.axes().collect();
    // The piers: from the end of one arch to the start of the next.
    let mut starts = vec![0.0];
    starts.extend(axes.iter().map(|axis| axis + radius));
    let mut ends: Vec<f32> = axes.iter().map(|axis| axis - radius).collect();
    ends.push(site.length);
    let last = starts.len() - 1;
    for (index, (&from, &to)) in starts.iter().zip(&ends).enumerate() {
        // Under an order of pilasters the piers at the two ends are of
        // stone; the others, and all those of a loggia, of brick.
        let dressed = matches!(front.order(), Order::Pilasters);
        let (mesh, colour) = if dressed && (index == 0 || index == last) {
            (&mut parts.stone, site.stone)
        } else {
            (&mut parts.wall, brick)
        };
        if let Order::Responds(respond) = front.order() {
            // The half columns take the edges of the pier under the arches.
            let arches = (index > 0, index < last);
            gothic::pier(site, (from, to), arches, respond, parts);
            continue;
        }
        let pier = rect((from, to), (site.floor, site.top));
        frame.upright(mesh, -1.0, 0.0, &pier, colour);
        frame.upright(mesh, 1.0, thick, &pier, shade(colour, 0.85));
        // The plinth it stands on, down to the ground and a little above the floor.
        let (x, z) = ((from - 0.04, to + 0.04), (-0.06, thick + 0.04));
        let plinth = [x, (site.under(frame, x, z), site.floor + PEDESTAL.0), z];
        boxed(&mut parts.stone, frame, plinth, false, site.stone);
    }
    // Through the thickness of the wall, around its middle.
    let through = Frame::new(
        front.from() - front.towards() * (thick * 0.5),
        front.along(),
    );
    let wall = &mut parts.wall;
    for &axis in &axes {
        let arch = gothic::line(front.arch(), axis, radius, springing, 0.0);
        for pair in arch.windows(2) {
            let ((x0, y0), (x1, y1)) = (pair[0], pair[1]);
            let over = [(x0, y0), (x1, y1), (x1, site.top), (x0, site.top)];
            frame.upright(wall, -1.0, 0.0, &over, brick);
            frame.upright(wall, 1.0, thick, &over, shade(brick, 0.85));
        }
        // Over half columns the sides of a pier are theirs, up to the springing.
        let foot = match front.order() {
            Order::Pilasters => site.floor,
            Order::Responds(_) => springing,
        };
        intrados(&through, wall, &arch, foot, thick * 0.5, shade(brick, 0.9));
    }
}

/// The order on the face of every pier between two arches.
fn order(site: &Site, parts: &mut Parts) {
    for middle in site.piers() {
        dress(site, middle, site.front.pier() * 0.5, parts);
    }
}

/// What dresses a pier, `half` as wide as it is on each side of its
/// `middle`: a pilaster of brick on its pedestal, with base and capital of
/// stone, and the cushion the arches spring from, all around the pier.
fn dress(site: &Site, middle: f32, half: f32, parts: &mut Parts) {
    let (front, frame, floor) = (site.front, &site.frame, site.floor);
    let thick = front.thick();
    let springing = floor + front.springing();
    let level = Bed::level(frame, 0.0);
    let cushion = scaled(&CAPITAL, CUSHION.1, (springing - CUSHION.0, CUSHION.0));
    let capital = site.top - CROWN.1 - CROWN.0;
    let strip = STRIP.0 * 0.5;
    let face = (middle - strip, middle + strip);
    // The cushion dies against the two sides of the pilaster.
    let around = [
        (middle + strip, 0.0),
        (middle + half, 0.0),
        (middle + half, thick),
        (middle - half, thick),
        (middle - half, 0.0),
        (middle - strip, 0.0),
    ];
    let stone = &mut parts.stone;
    sweep(stone, &level, &around, &cushion, false, site.stone);
    pedestal(site, middle, stone);
    let shaft = [
        face,
        (floor + PEDESTAL.1, site.top - CROWN.1),
        (-STRIP.1, 0.0),
    ];
    boxed(&mut parts.wall, frame, shaft, false, site.brick);
    let foot = scaled(&BASE, 0.07, (floor + PEDESTAL.1, 0.18));
    let head = scaled(&CAPITAL, 0.1, (capital, CROWN.0));
    for profile in [foot, head] {
        let out = (0.0, STRIP.1);
        wrapped(&mut parts.stone, &level, face, out, &profile, site.stone);
    }
}

/// The pedestal of a pilaster: a die between its base and its cap, on a
/// plinth that goes down to the ground.
fn pedestal(site: &Site, middle: f32, stone: &mut MeshBuffer) {
    let (frame, floor) = (&site.frame, site.floor);
    let (from, to, width, out) = PEDESTAL;
    let x = (middle - width * 0.5, middle + width * 0.5);
    let (beside, before) = shared::PEDESTAL_FOOT;
    let (wider, deep) = ((x.0 - beside, x.1 + beside), (-out - before, -before));
    let plinth = [wider, (site.under(frame, wider, deep), floor + from), deep];
    boxed(stone, frame, plinth, false, site.stone);
    let die = [x, (floor + from, floor + to), (-out, 0.0)];
    boxed(stone, frame, die, false, site.stone);
    let level = Bed::level(frame, 0.0);
    let base = scaled(&BASE, 0.05, (floor + from, 0.16));
    wrapped(stone, &level, x, (0.0, out), &base, site.stone);
    let cap = scaled(&CAPITAL, 0.06, (floor + to - 0.15, 0.15));
    wrapped(stone, &level, x, (0.0, out), &cap, site.stone);
}

/// Where an entablature steps forward: from where to where, how far out.
type Step = (f32, f32, f32);

/// What the entablature steps over along the side wall at an end of the
/// front, from the corner on, and how far it goes there: past the column,
/// or all along a flank. Nothing where the building turns no square corner.
fn stepped_beside(site: &Site, hand: Hand) -> Option<(Vec<Step>, f32)> {
    site.round_the_corner(hand)?;
    let column = ends::forward(site).first().copied();
    let back = match site.front.flank(hand) {
        Some((_, length)) => length,
        None => column.map_or(RETURN, |(_, to, _)| to + 0.3),
    };
    let mut steps: Vec<Step> = column.into_iter().collect();
    steps.extend(flank::forward(site, hand));
    Some((steps, back))
}

/// The entablature over the arches, as long as the front: it steps
/// forward over every pilaster and over the columns at the two ends, and
/// turns the corner where the building does — along a whole flank, where the
/// portico goes round to it.
fn entablature(site: &Site, stone: &mut MeshBuffer) {
    let mut forward: Vec<(f32, f32, f32)> = site
        .piers()
        .iter()
        .map(|middle| (middle - STRIP.0 * 0.5, middle + STRIP.0 * 0.5, STRIP.1))
        .collect();
    forward.extend(ends::forward(site));
    forward.sort_by(|a, b| a.0.total_cmp(&b.0));
    let length = site.length;
    let mut path = Vec::new();
    if let Some((steps, back)) = stepped_beside(site, Hand::Left) {
        path.push((0.0, back));
        for &(from, to, out) in steps.iter().rev() {
            path.extend([(0.0, to), (-out, to), (-out, from), (0.0, from)]);
        }
    }
    path.push((0.0, 0.0));
    for (from, to, out) in forward {
        path.extend([(from, 0.0), (from, -out), (to, -out), (to, 0.0)]);
    }
    path.push((length, 0.0));
    if let Some((steps, back)) = stepped_beside(site, Hand::Right) {
        for (from, to, out) in steps {
            path.extend([
                (length, from),
                (length + out, from),
                (length + out, to),
                (length, to),
            ]);
        }
        path.push((length, back));
    }
    let profile = scaled(
        &ENTABLATURE,
        ENTABLATURE_REACH,
        (site.top - CROWN.1, CROWN.1),
    );
    let level = Bed::level(&site.frame, 0.0);
    sweep_between(
        stone, &level, &path, site.leads, &profile, false, site.stone,
    );
}

#[cfg(test)]
mod tests {
    use glam::Vec2;
    use rimini_domain::city::{BuildingKind, BuildingSpec, Colour, ElementId, WallFinish};
    use rimini_domain::front::{
        ArcadeFrontSpec, ArchShape, BackOpening, Battlements, Ceiling, CornerColumn, Crown,
        Downpipe, Eaves, Merlon, Niche, Opening, Polifora, Relief, Respond, SideRow, Sides, Stair,
        StoneRow, WindowRow,
    };

    use super::*;

    fn palace() -> Building {
        palace_with(Relief::default())
    }

    /// What was measured on Palazzo Garampi besides arches and windows.
    pub(super) fn relief() -> Relief {
        let opening = |kind, axis, (sill, head), width| BackOpening {
            kind,
            axis,
            sill,
            head,
            width,
        };
        Relief {
            sides: Sides::default(),
            walls: Vec::new(),
            gothic: rimini_domain::front::Gothic::default(),
            crown: Crown::Cornice(Eaves {
                foot: 18.28,
                reach: 0.53,
            }),
            archivolt: None,
            stones: Vec::new(),
            ceiling: Ceiling::Vaults { tied: true },
            rustic: Some(0.31),
            column: Some(CornerColumn {
                diameter: 0.87,
                foot: 1.5,
                head: 7.2,
            }),
            niche: Some(Niche {
                axis: 39.93,
                sill: 10.6,
                head: 12.6,
                width: 1.05,
                canopy: Some(14.1),
            }),
            downpipes: vec![Downpipe {
                at: 12.18,
                foot: Some(12.9),
            }],
            back: vec![
                opening(Opening::Portal, 4.9, (0.0, 4.95), 2.1),
                opening(Opening::Window, 10.1, (1.05, 3.2), 1.05),
                opening(Opening::Door, 15.2, (0.0, 3.95), 2.6),
            ],
            ..Relief::default()
        }
    }

    pub(super) fn palace_with(relief: Relief) -> Building {
        Building::new(palace_spec(relief)).expect("a palace")
    }

    pub(super) fn palace_spec(relief: Relief) -> BuildingSpec {
        let outline = [(0.0, 0.0), (41.7, 0.0), (41.7, 20.0), (0.0, 20.0)];
        let outline = outline.iter().map(|&(x, y)| Vec2::new(x, y)).collect();
        BuildingSpec {
            height: Some(24.3),
            roof_height: Some(4.9),
            finish: Some(WallFinish::Brick),
            wall_colour: Some(Colour([224, 209, 183])),
            front: Some(ArcadeFrontSpec {
                towards: Vec2::new(0.0, -1.0),
                bays: 7,
                floor: 0.78,
                steps: 4,
                springing: 5.56,
                pier: 1.77,
                stair: Stair::Between,
                arch: ArchShape::Round,
                corners: (1.97, 1.97),
                order: Order::Pilasters,
                polifore: Vec::new(),
                thick: 1.4,
                depth: 6.0,
                cornice: 8.58,
                rows: vec![
                    WindowRow {
                        sill: 9.79,
                        lintel: 12.89,
                        width: 1.46,
                        hooded: true,
                        recess: 0.2,
                    },
                    WindowRow {
                        sill: 16.68,
                        lintel: 17.94,
                        width: 1.27,
                        hooded: false,
                        recess: 0.1,
                    },
                ],
                course: Some((16.38, 16.68)),
                stone: Colour([240, 240, 230]),
                blinds: Colour([172, 60, 76]),
                relief,
            }),
            ..BuildingSpec::new(ElementId(9), outline, BuildingKind::Civic)
        }
    }

    /// The triangles of a surface that lie on the face of the front (south, at y = 0 on the plan).
    fn on_the_face(chunk: &Chunk, surface: Surface) -> Vec<[Vec3; 3]> {
        at_depth(chunk, surface, 0.0)
    }

    /// The triangles of a surface that stand upright `depth` metres behind the face.
    fn at_depth(chunk: &Chunk, surface: Surface, depth: f32) -> Vec<[Vec3; 3]> {
        chunk
            .surfaces()
            .filter(|(found, _)| *found == surface)
            .flat_map(|(_, mesh)| {
                mesh.indices.chunks(3).map(|corners| {
                    [0, 1, 2].map(|at| Vec3::from_array(mesh.positions[corners[at] as usize]))
                })
            })
            .filter(|corners| corners.iter().all(|corner| (corner.z + depth).abs() < 1e-3))
            .collect()
    }

    fn covers(triangle: &[Vec3; 3], x: f32, y: f32) -> bool {
        let side = |a: Vec3, b: Vec3| (b.x - a.x) * (y - a.y) - (b.y - a.y) * (x - a.x);
        let turns = [
            side(triangle[0], triangle[1]),
            side(triangle[1], triangle[2]),
            side(triangle[2], triangle[0]),
        ];
        turns.iter().all(|turn| *turn >= 0.0) || turns.iter().all(|turn| *turn <= 0.0)
    }

    #[test]
    fn a_front_on_an_arcade_is_open_under_its_arches_and_walled_between_them() {
        let building = palace();
        let front = building.front().expect("its front");
        let style = Style::of(&building);
        let mut chunk = Chunk::default();
        super::front(&building, front, &style, &mut chunk);
        let face = on_the_face(&chunk, style.wall);
        let stone = on_the_face(&chunk, Surface::Plaster);
        let wall_at = |x: f32, y: f32| {
            face.iter()
                .chain(&stone)
                .any(|triangle| covers(triangle, x, y))
        };
        let axes: Vec<f32> = front.axes().collect();
        for &axis in &axes {
            // Open from the floor to just under the top of the arch; wall above it.
            assert!(!wall_at(axis, 0.78 + 3.0), "arch at {axis}");
            assert!(!wall_at(axis, 0.78 + front.crown() - 0.1), "arch at {axis}");
            assert!(
                wall_at(axis, 0.78 + front.crown() + 0.1),
                "over the arch at {axis}"
            );
            // And open beside the middle up to the springing, where the arch is still wide.
            assert!(
                !wall_at(axis + front.radius() - 0.1, 0.78 + 5.0),
                "arch at {axis}"
            );
        }
        // A pier between two arches, the pier at the corner, the wall above the cornice.
        assert!(wall_at(axes[0] + front.spacing() * 0.5, 0.78 + 3.0));
        assert!(wall_at(0.5, 0.78 + 3.0) && wall_at(41.2, 0.78 + 3.0));
        assert!(wall_at(20.0, 15.0));
        // The blinds are as many as the arches, each over its own.
        let blinds: Vec<Vec3> = chunk
            .surfaces()
            .filter(|(found, _)| *found == Surface::Shutter)
            .flat_map(|(_, mesh)| mesh.positions.iter().map(|p| Vec3::from_array(*p)))
            .collect();
        for &axis in &axes {
            assert!(blinds.iter().any(|corner| (corner.x - axis).abs() < 0.8));
        }
        // The portico has a wall at the back, six metres in (north is -z).
        let deepest = stone_of(&chunk)
            .iter()
            .fold(0.0_f32, |deep, corner| deep.min(corner.z));
        assert!((deepest + 6.0).abs() < 0.1, "{deepest}");
    }

    fn stone_of(chunk: &Chunk) -> Vec<Vec3> {
        chunk
            .surfaces()
            .filter(|(found, _)| *found == Surface::Plaster)
            .flat_map(|(_, mesh)| mesh.positions.iter().map(|p| Vec3::from_array(*p)))
            .collect()
    }

    #[test]
    fn pale_brick_is_drawn_in_its_colour_and_red_brick_as_brick() {
        let pale = palace();
        assert_eq!(Style::of(&pale).wall, Surface::PaleBrick);
        let outline = vec![
            Vec2::ZERO,
            Vec2::new(9.0, 0.0),
            Vec2::new(9.0, 9.0),
            Vec2::new(0.0, 9.0),
        ];
        let red = Building::new(BuildingSpec {
            finish: Some(WallFinish::Brick),
            ..BuildingSpec::new(ElementId(10), outline, BuildingKind::Civic)
        })
        .expect("a house of brick");
        assert_eq!(Style::of(&red).wall, Surface::Brick);
    }

    /// A loggia like the Arengo's: six pointed arches on piers with half
    /// columns, four polifore under blind arches, stones, dentils, merlons.
    pub(super) fn loggia() -> Building {
        loggia_with(Relief::default())
    }

    /// The same palace, with its other walls, its terrace and what is
    /// written of its walls as `said`.
    pub(super) fn loggia_with(said: Relief) -> Building {
        let outline = [(0.0, 0.0), (39.0, 0.0), (39.0, 16.9), (0.0, 16.9)];
        let outline = outline.iter().map(|&(x, y)| Vec2::new(x, y)).collect();
        let polifora = |axis: f32, lights: u8| Polifora {
            axis,
            lights,
            pitch: 1.15,
            sill: 10.51,
            springing: 11.87,
            head: 12.37,
            blind: Some(0.12),
        };
        Building::new(BuildingSpec {
            height: Some(23.9),
            roof_height: Some(2.0),
            finish: Some(WallFinish::Brick),
            wall_colour: Some(Colour([220, 198, 173])),
            front: Some(ArcadeFrontSpec {
                towards: Vec2::new(0.0, -1.0),
                bays: 6,
                floor: 1.0,
                steps: 4,
                stair: Stair::Along { tread: 0.45 },
                arch: ArchShape::Pointed { rise: 2.6 },
                springing: 3.55,
                pier: 1.49,
                corners: (2.55, 2.9),
                order: Order::Responds(Respond {
                    diameter: 0.55,
                    plinth: 0.39,
                    capital: 0.18,
                }),
                thick: 1.0,
                depth: 7.0,
                cornice: 10.37,
                rows: Vec::new(),
                polifore: vec![
                    polifora(6.35, 5),
                    polifora(14.63, 6),
                    polifora(24.4, 6),
                    polifora(32.64, 5),
                ],
                course: Some((10.37, 10.51)),
                stone: Colour([244, 241, 234]),
                blinds: Colour::WHITE,
                relief: Relief {
                    sides: said.sides,
                    walls: said.walls,
                    terrace: said.terrace,
                    crown: Crown::Battlements(Battlements {
                        merlons: 17,
                        sill: 20.9,
                        top: 22.42,
                        width: 1.43,
                        shape: Merlon::Swallowtail { notch: 0.45 },
                        thick: 0.6,
                        dentils: Some((20.05, 20.34)),
                    }),
                    archivolt: Some(0.45),
                    stones: vec![StoneRow {
                        foot: 17.7,
                        count: 13,
                        width: 0.46,
                        height: 0.33,
                        reach: 0.25,
                        first: 2.8,
                        pitch: 2.79,
                    }],
                    ..Relief::default()
                },
            }),
            ..BuildingSpec::new(ElementId(11), outline, BuildingKind::Civic)
        })
        .expect("a loggia")
    }

    #[test]
    fn a_loggia_has_pointed_arches_lights_under_little_arches_and_merlons_with_gaps() {
        let building = loggia();
        let front = building.front().expect("its front");
        let chunk = built(&building);
        let wall = on_the_face(&chunk, Style::of(&building).wall);
        let wall_at = |x: f32, y: f32| wall.iter().any(|triangle| covers(triangle, x, y));
        let (floor, half) = (1.0, front.radius());
        for axis in front.axes() {
            // Open on the axis above where a round arch of this span would
            // close, walled beside it at the same height: the arch is pointed.
            let high = floor + 3.55 + half + 0.25;
            assert!(!wall_at(axis, high), "arch at {axis}");
            assert!(
                wall_at(axis + half * 0.75, high),
                "beside the point at {axis}"
            );
            assert!(
                wall_at(axis, floor + 3.55 + 2.6 + 0.1),
                "over the point at {axis}"
            );
            assert!(!wall_at(axis + half - 0.1, floor + 2.0), "arch at {axis}");
        }
        // Every light of a polifora is open under its little arch; the stone
        // between two lights is wall.
        let window = front.polifore()[1];
        let lights: Vec<f32> = window.lights().collect();
        assert_eq!(lights.len(), 6);
        for &light in &lights {
            assert!(!wall_at(light, floor + 11.0), "light at {light}");
            assert!(
                !wall_at(light, floor + 12.3),
                "under the little arch at {light}"
            );
            assert!(
                wall_at(light, floor + 12.5),
                "over the little arch at {light}"
            );
        }
        assert!(wall_at(f32::midpoint(lights[0], lights[1]), floor + 11.0));
        // Seventeen merlons, one flush with each end, and a gap after each.
        let battlements = front.battlements().expect("its merlons");
        let pitch = battlements.pitch(front.length());
        let over = floor + 21.5;
        for merlon in 0..17_u8 {
            let middle = 0.715 + f32::from(merlon) * pitch;
            assert!(wall_at(middle - 0.5, over), "merlon {merlon}");
            if merlon < 16 {
                assert!(
                    !wall_at(middle + pitch * 0.5, over),
                    "gap after merlon {merlon}"
                );
            }
        }
        // A swallowtail: in the middle of a merlon the top is lower than at its sides.
        assert!(wall_at(0.1, floor + 22.2) && !wall_at(0.715, floor + 22.2));
        // The wall ends at the parapet: nothing above it between two merlons.
        assert!(wall_at(0.715 + pitch * 0.5, floor + 20.8));
    }

    #[test]
    fn the_other_walls_of_a_palace_are_like_its_front_with_their_windows_and_merlons() {
        let row = SideRow {
            sill: 10.5,
            lintel: 12.4,
            width: 1.2,
            pitch: 4.0,
            round: true,
        };
        let building = loggia_with(Relief {
            sides: Sides::Like(vec![row]),
            ..Relief::default()
        });
        let front = building.front().expect("its front");
        let style = Style::of(&building);
        // A flank 16.9 m long, laid where the helpers look: along x, the
        // building behind it.
        let flank = |bottom: f32| {
            let mut chunk = Chunk::default();
            let stretch = Stretch {
                from: Vec2::ZERO,
                along: Vec2::X,
                length: 16.9,
                bottom,
            };
            side(&building, front, &style, &stretch, &mut chunk);
            chunk
        };
        let (chunk, floor) = (flank(0.0), 1.0);
        let wall = on_the_face(&chunk, style.wall);
        let wall_at = |x: f32, y: f32| wall.iter().any(|triangle| covers(triangle, x, y));
        // No arcade on a flank: it is walled from the ground.
        assert!(wall_at(8.0, 0.5) && wall_at(8.0, floor + 5.0));
        // Four windows 4 m apart, each open up to its round head.
        let middles = row.middles(16.9);
        assert_eq!(middles.len(), 4);
        for &middle in &middles {
            assert!(!wall_at(middle, floor + 11.0), "window at {middle}");
            assert!(!wall_at(middle, floor + 12.3), "its head at {middle}");
            assert!(wall_at(middle + 0.55, floor + 12.35), "beside its head");
            assert!(wall_at(middle, floor + 12.6), "over it");
        }
        assert!(wall_at(f32::midpoint(middles[0], middles[1]), floor + 11.0));
        assert_ne!(points(&chunk, Surface::Glass).len(), 0);
        // The merlons of the front go on: eight on this length, one flush
        // with each end, a gap after each.
        let merlons = front
            .battlements()
            .and_then(|merlons| merlons.along(front.length(), 16.9))
            .expect("merlons on the flank");
        assert_eq!(merlons.merlons, 8);
        let (pitch, over) = (merlons.pitch(16.9), floor + 21.5);
        for merlon in 0..8_u8 {
            let middle = 0.715 + f32::from(merlon) * pitch;
            assert!(wall_at(middle - 0.5, over), "merlon {merlon}");
            if merlon < 7 {
                assert!(!wall_at(middle + pitch * 0.5, over), "gap after {merlon}");
            }
        }
        // The dentils and the stones under them are of stone, out of the wall.
        let out = points(&chunk, Surface::Plaster)
            .iter()
            .any(|point| point.z > 0.05 && point.y > floor + 17.0);
        assert!(out, "nothing stands out of the wall under the merlons");
        // Where a lower building stands against the wall, it shows from the
        // top of that building, and the windows it hides are not opened.
        let above = flank(floor + 15.0);
        let wall = on_the_face(&above, style.wall);
        let wall_at = |x: f32, y: f32| wall.iter().any(|triangle| covers(triangle, x, y));
        assert!(!wall_at(8.0, floor + 5.0) && wall_at(8.0, floor + 18.0));
        assert!(wall_at(middles[0], floor + 21.5), "its merlons still stand");
        assert_eq!(points(&above, Surface::Glass).len(), 0);
        // A palace nobody said this of keeps its plain walls.
        let mut plain = Chunk::default();
        let plain_palace = loggia();
        let stretch = Stretch {
            from: Vec2::ZERO,
            along: Vec2::X,
            length: 16.9,
            bottom: 0.0,
        };
        let its_front = plain_palace.front().expect("its front");
        side(&plain_palace, its_front, &style, &stretch, &mut plain);
        assert_eq!(plain.triangle_count(), 0);
    }

    #[test]
    fn the_dressed_stone_of_a_front_is_stone_and_its_wall_is_brick() {
        let building = palace();
        let chunk = built(&building);
        let made: Vec<(Surface, Matter)> = chunk.pieces().map(|(s, m, _)| (s, m)).collect();
        // Pilasters, cornices and frames: drawn pale like plaster, made of stone.
        assert!(
            made.contains(&(Surface::Plaster, Matter::Stone)),
            "{made:?}"
        );
        assert!(
            !made.contains(&(Surface::Plaster, Matter::Plaster)),
            "{made:?}"
        );
        assert!(
            made.contains(&(Style::of(&building).wall, Matter::Brick)),
            "{made:?}"
        );
    }

    fn built(building: &Building) -> Chunk {
        let front = building.front().expect("its front");
        let mut chunk = Chunk::default();
        super::front(building, front, &Style::of(building), &mut chunk);
        chunk
    }

    pub(super) fn points(chunk: &Chunk, surface: Surface) -> Vec<Vec3> {
        chunk
            .surfaces()
            .filter(|(found, _)| *found == surface)
            .flat_map(|(_, mesh)| mesh.positions.iter().map(|p| Vec3::from_array(*p)))
            .collect()
    }

    #[test]
    fn the_wall_opens_at_every_window_and_the_blind_hangs_behind_it() {
        let building = palace();
        let chunk = built(&building);
        let face = on_the_face(&chunk, Surface::PaleBrick);
        let wall_at = |x: f32, y: f32| face.iter().any(|triangle| covers(triangle, x, y));
        for axis in building.front().expect("its front").axes() {
            // The main floor and the attic: open in the opening, wall beside and above it.
            for (middle, half, lintel) in [(11.3, 0.73, 12.89), (17.3, 0.635, 17.94)] {
                assert!(!wall_at(axis, 0.78 + middle), "window at {axis}");
                assert!(!wall_at(axis + half - 0.05, 0.78 + lintel - 0.05));
                assert!(wall_at(axis + half + 0.05, 0.78 + middle));
                assert!(wall_at(axis, 0.78 + lintel + 0.05));
            }
        }
        // The blinds: 0.2 m behind the face on the main floor, 0.1 m in the attic.
        let blinds = points(&chunk, Surface::Shutter);
        // Two rows of seven, each of two triangles.
        assert_eq!(blinds.len(), 2 * 7 * 6);
        for blind in blinds {
            let behind = if blind.y < 15.0 { 0.2 } else { 0.1 };
            assert!((blind.z + behind).abs() < 1e-3, "{blind}");
        }
    }

    #[test]
    fn a_niche_opens_the_wall_under_its_round_head() {
        let chunk = built(&palace_with(relief()));
        let face = on_the_face(&chunk, Surface::PaleBrick);
        let wall_at = |x: f32, y: f32| face.iter().any(|triangle| covers(triangle, x, y));
        let floor = 0.78;
        // Open in its middle and under the top of the head; wall over it,
        // and in the corner the half circle leaves.
        assert!(!wall_at(39.93, floor + 11.5));
        assert!(!wall_at(39.93, floor + 12.55));
        assert!(wall_at(39.93, floor + 12.65));
        assert!(wall_at(39.93 + 0.47, floor + 12.55));
        assert!(!wall_at(39.93 + 0.47, floor + 11.5));
        // The hollow goes half its width into the wall (north is -z).
        let deepest = points(&chunk, Surface::Plaster)
            .into_iter()
            .filter(|p| (p.x - 39.93).abs() < 0.1 && (p.y - floor - 11.0).abs() < 0.5)
            .fold(0.0_f32, |deep, p| deep.min(p.z));
        assert!((deepest + 0.525).abs() < 0.01, "{deepest}");
    }

    #[test]
    fn a_vaulted_portico_rises_to_the_top_of_its_arches_and_is_tied_where_they_spring() {
        let building = palace_with(relief());
        let chunk = built(&building);
        let (floor, crown) = (0.78, building.front().expect("its front").crown());
        // Inside the portico, clear of the wall at the back and of the piers.
        let inside = |p: &Vec3| p.z < -1.5 && p.z > -5.9 && p.x > 2.0 && p.x < 39.0;
        let cover: Vec<Vec3> = points(&chunk, Surface::Plaster)
            .into_iter()
            .filter(|p| inside(p) && p.y > floor + 5.6)
            .collect();
        let highest = cover.iter().fold(0.0_f32, |high, p| high.max(p.y));
        assert!((highest - floor - crown).abs() < 1e-3, "{highest}");
        // Over the middle of a bay the vault is at its highest all the way
        // back; beside a pier it comes down to the springing.
        let over = |x: f32, z: f32| {
            cover
                .iter()
                .filter(|p| (p.x - x).abs() < 0.2 && (p.z - z).abs() < 0.2)
                .fold(f32::MAX, |low, p| low.min(p.y))
        };
        assert!(over(20.85, -3.7) > floor + crown - 0.1);
        assert!(over(20.85 - 1.9, -1.6) < floor + 5.56 + 0.8);
        // A tie across every arch, at the springing, in the thickness of the wall.
        let ties = points(&chunk, Surface::Metal);
        for axis in building.front().expect("its front").axes() {
            assert!(ties.iter().any(|p| {
                (p.x - axis).abs() < 1.95 && (p.y - floor - 5.68).abs() < 0.05 && p.z > -1.4
            }));
        }
        // A flat ceiling has none, and is flat.
        let flat = built(&palace());
        let ceiling = points(&flat, Surface::Plaster)
            .into_iter()
            .filter(|p| inside(p) && p.y > floor + 5.6)
            .fold(f32::MAX, |low, p| low.min(p.y));
        assert!(ceiling > floor + crown);
    }

    #[test]
    fn the_wall_at_the_back_opens_at_its_doors_and_windows() {
        let chunk = built(&palace_with(relief()));
        let back = at_depth(&chunk, Surface::Plaster, 6.0);
        let wall_at = |x: f32, y: f32| back.iter().any(|triangle| covers(triangle, x, y));
        let floor = 0.78;
        // The portal with its round head, the window, the door; the wall between them.
        assert!(!wall_at(4.9, floor + 2.0) && !wall_at(4.9, floor + 4.9));
        assert!(wall_at(4.9 + 1.0, floor + 4.9) && wall_at(4.9, floor + 5.1));
        assert!(!wall_at(10.1, floor + 2.0) && wall_at(10.1, floor + 0.5));
        assert!(!wall_at(15.2, floor + 0.2) && wall_at(15.2, floor + 4.2));
        assert!(wall_at(7.5, floor + 2.0) && wall_at(30.0, floor + 2.0));
        // The leaves of the portal are of wood, set back in the wall.
        let leaves = points(&chunk, Surface::Wood);
        assert!(leaves.iter().all(|p| (p.z + 6.3).abs() < 1e-3));
        assert!(leaves.iter().any(|p| (p.y - floor - 4.95).abs() < 0.01));
    }

    #[test]
    fn columns_stand_against_the_piers_at_the_ends_and_pipes_come_down_to_the_ground() {
        let (plain, rich) = (built(&palace()), built(&palace_with(relief())));
        // How far out of the face the stone stands, half way up the arcade
        // at the middle of the first pier (south is +z).
        let proud = |chunk: &Chunk| {
            points(chunk, Surface::Plaster)
                .into_iter()
                .filter(|p| (p.x - 0.985).abs() < 0.5 && (p.y - 4.5).abs() < 1.0)
                .fold(0.0_f32, |out, p| out.max(p.z))
        };
        assert!(proud(&plain) < 0.1, "{}", proud(&plain));
        // A column 0.87 m thick, a little more than three quarters clear of the wall.
        assert!((proud(&rich) - 0.74).abs() < 0.05, "{}", proud(&rich));
        // The pipe: above the portico where it was measured, at the ground where it ends.
        let pipe = points(&rich, Surface::Metal);
        assert!(pipe.iter().any(|p| (p.x - 12.18).abs() < 0.1 && p.y > 18.0));
        assert!(pipe.iter().any(|p| (p.x - 12.9).abs() < 0.1 && p.y < 0.01));
        assert!(!points(&plain, Surface::Metal).iter().any(|p| p.y < 0.01));
    }

    #[test]
    fn all_the_relief_of_a_palace_stays_within_what_a_palace_may_cost() {
        let (plain, rich) = (built(&palace()), built(&palace_with(relief())));
        assert!(plain.triangle_count() < rich.triangle_count());
        assert!(rich.triangle_count() < 60_000, "{}", rich.triangle_count());
        // And it is the same palace every time.
        assert_eq!(rich, built(&palace_with(relief())));
    }
}
