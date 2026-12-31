//! Buildings: the look of each one and its walls, with windows, shutters
//! and doors.
//!
//! Map data says where a building stands and, at best, how tall it is. What
//! its front looks like is invented here, in the manner of the old towns of
//! Romagna: plastered or brick fronts, windows in regular bays with louvred
//! shutters, a stone plinth, string courses. Everything follows from the
//! building's id, so a house looks the same every time the city is built.

mod balcony;
mod bent;
mod blind_arch;
mod closed;
mod columns;
pub(crate) mod dressing;
mod fittings;
mod great_cornice;
mod hung;
mod piers;
mod relief;
mod row;
mod seen;

use glam::{Vec2, Vec3};
use rimini_domain::city::{
    Area, AreaKind, Building, BuildingKind, City, Colour, GROUND_FLOOR, HEADROOM, UPPER_FLOOR,
    WallFinish, eaves_over, plaster_colour,
};
use rimini_domain::front::ArcadeFront;
use rimini_domain::lot::{Door, GroundFloor, Lot, Shutters as SeenShutters};
use rimini_domain::math::to_world;
use rimini_domain::matter::Matter;
use rimini_domain::rng::DetRng;
use rimini_domain::shape::Aabb;

use crate::mesh::{Chunk, MeshBuffer, PLAIN, Surface, Tint, shade, tint};

/// Wall left blank at each end of a front, before the first window bay.
const END_MARGIN: f32 = 0.55;
/// How deep windows sit in the wall.
const WINDOW_DEPTH: f32 = 0.17;
/// How deep doors and shop windows sit in the wall.
const DOOR_DEPTH: f32 = 0.24;
/// How far down the step before a door goes: a house on a slope stands
/// level, and at its lower end the pavement is well under its threshold.
const STOOP: f32 = 1.5;
/// How far that part of the step stands out of the wall.
const RISER_OUT: f32 = 0.16;
/// Height of the plinth.
const PLINTH: f32 = 0.95;
/// How far in front of a wall a street may be for the wall to face it.
const STREET_REACH: f32 = 30.0;
/// A front longer than this, on a house nobody named, is several houses in
/// a row: the map draws many old blocks as one building.
const LONGEST_HOUSE: f32 = 15.0;
/// How wide the houses of a row are.
const LOT_WIDTHS: (f32, f32) = (5.5, 10.5);
/// How far windows drawn flat stand out of the wall.
const FLAT_WINDOW: f32 = 0.012;
/// Distance between the probes that look for a neighbour along a wall.
const PROBE_STEP: f32 = 1.0;
/// How far in front of a wall the probes look: a crack between two houses
/// wider than this has its two walls, for one looks into it from the street.
const PROBE_REACH: f32 = 0.2;

/// Which openings a kind of building has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Openings {
    /// Bays of windows on every floor, a door, sometimes shops.
    Regular,
    /// Tall windows high up, one big door.
    Church,
    /// One opening per side at the top.
    Belfry,
    /// One wide door, nothing else.
    Garage,
    /// Blank walls.
    None,
}

/// The look of one building.
#[derive(Debug, Clone, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "four features a front has or has not, each on its own"
)]
pub(crate) struct Style {
    pub wall: Surface,
    pub wall_tint: Tint,
    pub plinth_tint: Tint,
    pub trim_tint: Tint,
    pub frame_tint: Tint,
    pub door_tint: Tint,
    /// The colour somebody saw the door in, if anybody did.
    pub own_door: Option<Tint>,
    pub shutters: Option<Tint>,
    /// Roller blinds, where somebody saw one down.
    pub blinds: Tint,
    pub openings: Openings,
    pub bay: f32,
    pub window: Vec2,
    pub surround: bool,
    pub courses: bool,
    pub plinth: bool,
    pub shops: bool,
}

const SHUTTER_COLOURS: [Colour; 5] = [
    Colour([52, 84, 62]),
    Colour([46, 74, 56]),
    Colour([92, 64, 44]),
    Colour([112, 126, 112]),
    Colour([72, 74, 78]),
];
const DOOR_COLOURS: [Colour; 4] = [
    Colour([74, 50, 34]),
    Colour([48, 70, 54]),
    Colour([96, 70, 48]),
    Colour([58, 44, 38]),
];

/// The surface dressed stone is drawn with: frames, sills, string courses,
/// cornices, the step before a door. The scanned stone is a wall of rough
/// blocks: on a piece a hand wide its joints and its hollows are as large as
/// the piece, and a frame looks hacked out with a pick. Stone that was cut
/// to be a frame is smooth: it has the fine grain of plaster, in the colour
/// that wall has on the whole ([`STONE_TONE`]), and it is stone all the same.
const DRESSED: Surface = Surface::Plaster;
/// The mean colour of the scanned stone against that of the scanned plaster.
const STONE_TONE: [f32; 3] = [0.54, 0.42, 0.3];

/// Where dressed stone goes, and how it is drawn.
fn dressed(chunk: &mut Chunk) -> (&mut MeshBuffer, f32) {
    let mesh = chunk.made_of(DRESSED, Matter::Stone);
    (mesh, DRESSED.tile_metres())
}

/// The tint that gives dressed stone the colour `trim` gives the scanned one.
fn stone_toned(trim: Tint) -> Tint {
    let [red, green, blue] = STONE_TONE;
    [trim[0] * red, trim[1] * green, trim[2] * blue, trim[3]]
}

/// Whether somebody gave a colour to a wall of bare brick (white means
/// nobody did).
fn coloured(colour: Colour) -> bool {
    colour != Colour::WHITE
}

impl Style {
    /// The look of a building, decided once and for all by its id.
    pub fn of(building: &Building) -> Self {
        let mut rng = DetRng::new(building.look_id().0 ^ 0x53_5459_4C45);
        let wall = match building.finish() {
            WallFinish::Plaster => Surface::Plaster,
            // The scanned brick is red: a tint can darken it, not make it
            // the pale, yellow or rosy brick somebody saw. That one is laid
            // in bricks painted pale, which take the colour of the wall.
            WallFinish::Brick if coloured(building.wall_colour()) => Surface::PaleBrick,
            WallFinish::Brick => Surface::Brick,
            WallFinish::Stone => Surface::Stone,
        };
        let wall_tint = match building.finish() {
            WallFinish::Plaster => tint(building.wall_colour()),
            WallFinish::Brick if coloured(building.wall_colour()) => tint(building.wall_colour()),
            // Bare materials keep their colours; no two walls weathered alike.
            WallFinish::Brick | WallFinish::Stone => {
                shade(tint(building.wall_colour()), rng.range(0.86, 1.0))
            }
        };
        let rolled = Self::rolled(building.kind(), wall, wall_tint, &mut rng);
        // What somebody saw of this house wins over the dice.
        let shutters = match building.lot().map(|lot| lot.look().shutters) {
            Some(SeenShutters::Absent) => None,
            Some(SeenShutters::Painted(colour)) => Some(tint(colour)),
            Some(SeenShutters::Present) => rolled.shutters.or(Some(tint(SHUTTER_COLOURS[0]))),
            Some(SeenShutters::Unknown) | None => rolled.shutters,
        };
        // A blind takes the colour somebody gave the shutters of the house.
        let blinds = match building.lot().map(|lot| lot.look().shutters) {
            Some(SeenShutters::Painted(colour)) => tint(colour),
            _ => rolled.blinds,
        };
        let shops = match building.lot().map(|lot| lot.look().ground_floor) {
            Some(GroundFloor::Shops) => true,
            Some(GroundFloor::Homes) => false,
            Some(GroundFloor::Unknown) | None => rolled.shops,
        };
        // String courses, frames and plinth too, where somebody looked.
        let look = building.lot().map(|lot| *lot.look()).unwrap_or_default();
        Self {
            door_tint: look.door_colour.map_or(rolled.door_tint, tint),
            own_door: look.door_colour.map(tint),
            shutters,
            blinds,
            shops,
            courses: look.courses.or(rolled.courses),
            surround: look.surrounds.or(rolled.surround),
            plinth: look.plinth.or(rolled.plinth),
            ..rolled
        }
    }

    /// The look of one house of a row drawn on the map as a single
    /// building: its own colour, shutters and windows, as if it had been
    /// built and painted by its own family.
    fn of_lot(&self, building: &Building, lot: u64) -> Self {
        let mut rng =
            DetRng::new(building.look_id().0 ^ lot.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x4C_4F54);
        let (wall, wall_tint) = if rng.unit() < 0.06 {
            (Surface::Brick, shade(PLAIN, rng.range(0.86, 1.0)))
        } else {
            (Surface::Plaster, tint(plaster_colour(&mut rng)))
        };
        Self {
            openings: self.openings,
            ..Self::rolled(building.kind(), wall, wall_tint, &mut rng)
        }
    }

    /// Everything about a front besides its wall, by the roll of the dice.
    fn rolled(kind: BuildingKind, wall: Surface, wall_tint: Tint, rng: &mut DetRng) -> Self {
        let grand = kind == BuildingKind::Civic || rng.unit() < 0.3;
        let openings = match kind {
            BuildingKind::House | BuildingKind::Civic => Openings::Regular,
            BuildingKind::Church => Openings::Church,
            BuildingKind::Tower => Openings::Belfry,
            BuildingKind::Utility => Openings::Garage,
            BuildingKind::Fortification | BuildingKind::Canopy => Openings::None,
        };
        let shutters = (rng.unit() < 0.88)
            .then(|| tint(SHUTTER_COLOURS[rng.below(SHUTTER_COLOURS.len() as u32) as usize]));
        Self {
            wall,
            wall_tint,
            plinth_tint: if wall == Surface::Plaster {
                shade(wall_tint, 0.72)
            } else {
                shade(wall_tint, 0.85)
            },
            trim_tint: shade(PLAIN, rng.range(0.82, 0.97)),
            frame_tint: if rng.unit() < 0.6 {
                [0.78, 0.76, 0.70, 1.0]
            } else {
                [0.12, 0.08, 0.06, 1.0]
            },
            door_tint: tint(DOOR_COLOURS[rng.below(DOOR_COLOURS.len() as u32) as usize]),
            own_door: None,
            shutters,
            blinds: seen::BLIND,
            openings,
            bay: if grand {
                rng.range(3.2, 3.9)
            } else {
                rng.range(2.6, 3.4)
            },
            window: if grand {
                Vec2::new(rng.range(1.15, 1.35), rng.range(1.9, 2.2))
            } else {
                Vec2::new(rng.range(0.95, 1.2), rng.range(1.5, 1.85))
            },
            surround: grand || rng.unit() < 0.35,
            courses: grand || rng.unit() < 0.4,
            plinth: kind != BuildingKind::Fortification && rng.unit() < 0.75,
            shops: kind == BuildingKind::House && rng.unit() < 0.3,
        }
    }
}

/// A vertical wall: where it starts, which way it runs, which way it faces.
#[derive(Debug, Clone, Copy)]
pub(crate) struct WallPlane {
    origin: Vec3,
    along: Vec3,
    normal: Vec3,
    /// Distance along the outline at which this wall starts: textures run
    /// around corners without a seam.
    offset: f32,
}

impl WallPlane {
    /// The wall from `start` in direction `along` (a unit vector on the
    /// plan), facing to the right of that direction.
    pub fn new(start: Vec2, along: Vec2, offset: f32) -> Self {
        Self {
            origin: to_world(start, 0.0),
            along: Vec3::new(along.x, 0.0, -along.y),
            normal: Vec3::new(along.y, 0.0, along.x),
            offset,
        }
    }

    /// The same plane `out` metres further out of the wall.
    fn moved(&self, out: f32) -> Self {
        Self {
            origin: self.origin + self.normal * out,
            ..*self
        }
    }

    /// The same plane for who stands behind it: `s` becomes `sum - s`.
    fn turned(&self, sum: f32) -> Self {
        Self {
            origin: self.origin + self.along * sum,
            along: -self.along,
            normal: -self.normal,
            offset: self.offset,
        }
    }

    /// The point `s` metres along the wall, `y` metres up, `out` metres in front.
    pub fn at(&self, s: f32, y: f32, out: f32) -> Vec3 {
        self.origin + self.along * s + Vec3::Y * y + self.normal * out
    }

    /// Where that point is on a picture `tile` metres wide that follows the
    /// wall.
    pub fn picture(&self, s: f32, y: f32, tile: f32) -> Vec2 {
        Vec2::new((self.offset + s) / tile, -y / tile)
    }

    /// A rectangle of wall, facing out, with the texture following the wall.
    pub fn rect(
        &self,
        mesh: &mut MeshBuffer,
        tile: f32,
        s: (f32, f32),
        y: (f32, f32),
        out: f32,
        tint: Tint,
    ) {
        if s.1 - s.0 < 2e-3 || y.1 - y.0 < 2e-3 {
            return;
        }
        let corners = [
            self.at(s.0, y.0, out),
            self.at(s.1, y.0, out),
            self.at(s.1, y.1, out),
            self.at(s.0, y.1, out),
        ];
        let uv = |s: f32, y: f32| Vec2::new((self.offset + s) / tile, -y / tile);
        mesh.quad(
            corners,
            [uv(s.0, y.0), uv(s.1, y.0), uv(s.1, y.1), uv(s.0, y.1)],
            tint,
        );
    }

    /// A stretch of wall whose two ends stand at different heights: from
    /// `low` to `high` at each end (the first of each pair at `s.0`).
    pub fn sloped(
        &self,
        mesh: &mut MeshBuffer,
        tile: f32,
        s: (f32, f32),
        low: (f32, f32),
        high: (f32, f32),
        tint: Tint,
    ) {
        if s.1 - s.0 < 2e-3 || (high.0 - low.0 < 2e-3 && high.1 - low.1 < 2e-3) {
            return;
        }
        let corners = [
            self.at(s.0, low.0, 0.0),
            self.at(s.1, low.1, 0.0),
            self.at(s.1, high.1, 0.0),
            self.at(s.0, high.0, 0.0),
        ];
        let uv = |s: f32, y: f32| Vec2::new((self.offset + s) / tile, -y / tile);
        mesh.quad(
            corners,
            [
                uv(s.0, low.0),
                uv(s.1, low.1),
                uv(s.1, high.1),
                uv(s.0, high.0),
            ],
            tint,
        );
    }

    /// A rectangle with one whole texture stretched over it (a door leaf, a
    /// shutter), optionally mirrored left to right.
    pub fn panel(
        &self,
        mesh: &mut MeshBuffer,
        s: (f32, f32),
        y: (f32, f32),
        out: f32,
        tint: Tint,
        mirrored: bool,
    ) {
        if s.1 - s.0 < 2e-3 || y.1 - y.0 < 2e-3 {
            return;
        }
        let corners = [
            self.at(s.0, y.0, out),
            self.at(s.1, y.0, out),
            self.at(s.1, y.1, out),
            self.at(s.0, y.1, out),
        ];
        let (left, right) = if mirrored { (1.0, 0.0) } else { (0.0, 1.0) };
        let uvs = [
            Vec2::new(left, 1.0),
            Vec2::new(right, 1.0),
            Vec2::new(right, 0.0),
            Vec2::new(left, 0.0),
        ];
        mesh.quad(corners, uvs, tint);
    }

    /// The four inner sides of an opening sunk `depth` metres into the wall.
    fn reveals(
        &self,
        mesh: &mut MeshBuffer,
        tile: f32,
        s: (f32, f32),
        y: (f32, f32),
        depth: f32,
        tint: Tint,
    ) {
        let p = |s: f32, y: f32, out: f32| self.at(s, y, out);
        let down = -Vec3::Y;
        // Left and right jambs, then sill and head.
        mesh.quad_mapped(
            [
                p(s.0, y.0, 0.0),
                p(s.0, y.0, -depth),
                p(s.0, y.1, -depth),
                p(s.0, y.1, 0.0),
            ],
            -self.normal,
            down,
            tile,
            tint,
        );
        mesh.quad_mapped(
            [
                p(s.1, y.0, -depth),
                p(s.1, y.0, 0.0),
                p(s.1, y.1, 0.0),
                p(s.1, y.1, -depth),
            ],
            self.normal,
            down,
            tile,
            tint,
        );
        mesh.quad_mapped(
            [
                p(s.0, y.0, 0.0),
                p(s.1, y.0, 0.0),
                p(s.1, y.0, -depth),
                p(s.0, y.0, -depth),
            ],
            self.along,
            -self.normal,
            tile,
            tint,
        );
        mesh.quad_mapped(
            [
                p(s.0, y.1, -depth),
                p(s.1, y.1, -depth),
                p(s.1, y.1, 0.0),
                p(s.0, y.1, 0.0),
            ],
            self.along,
            self.normal,
            tile,
            tint,
        );
    }

    /// A ledge sticking `out` metres from the wall: its front and its top.
    fn ledge(
        &self,
        mesh: &mut MeshBuffer,
        tile: f32,
        s: (f32, f32),
        y: (f32, f32),
        out: f32,
        tint: Tint,
    ) {
        self.rect(mesh, tile, s, y, out, tint);
        let p = |s: f32, out: f32| self.at(s, y.1, out);
        mesh.quad_mapped(
            [p(s.0, out), p(s.1, out), p(s.1, 0.0), p(s.0, 0.0)],
            self.along,
            -self.normal,
            tile,
            tint,
        );
        let q = |s: f32, out: f32| self.at(s, y.0, out);
        mesh.quad_mapped(
            [q(s.0, 0.0), q(s.1, 0.0), q(s.1, out), q(s.0, out)],
            self.along,
            self.normal,
            tile,
            tint,
        );
    }
}

/// A stretch of wall between two corners, as far as neighbours are concerned.
#[derive(Debug, Clone, Copy)]
struct Run {
    plane: WallPlane,
    direction: Vec2,
    from: f32,
    to: f32,
    /// `Some(top)`: another building stands against this stretch, up to `top`.
    neighbour_top: Option<f32>,
    /// Whether it looks onto a street or a square, where people walk past.
    public: bool,
    /// Whether it is a front that goes round, laid out flat to be bent.
    round: bool,
}

impl Run {
    fn length(&self) -> f32 {
        self.to - self.from
    }

    /// This stretch as a wall to build like the front: from its end that
    /// has the building on the left, and from the ground or from the top
    /// of what stands against it.
    fn stretch(&self, building: &Building) -> crate::arcade::Stretch {
        let plan = |at: f32| {
            let point = self.plane.origin + self.plane.along * at;
            Vec2::new(point.x, -point.z)
        };
        let (start, end) = (plan(self.from), plan(self.to));
        let along = (end - start).normalize_or(self.direction);
        let left = Vec2::new(-along.y, along.x);
        let inside = building
            .outline()
            .contains(start.midpoint(end) + left * 0.3);
        let (from, along) = if inside {
            (start, along)
        } else {
            (end, -along)
        };
        crate::arcade::Stretch {
            from,
            along,
            length: self.length(),
            bottom: self
                .neighbour_top
                .map_or(building.base(), |top| top.max(building.base())),
        }
    }

    /// Whether this stretch of wall is on the street front of the house
    /// somebody described: between its two ends, looking the way it looks,
    /// as near its line as the wall of a block may bend.
    fn is_front_of(&self, lot: &Lot) -> bool {
        let middle = self.plane.origin + self.plane.along * f32::midpoint(self.from, self.to);
        let from_the_left = Vec2::new(middle.x, -middle.z) - lot.from();
        let outward = Vec2::new(self.direction.y, -self.direction.x);
        outward.dot(lot.inwards()) < -0.8
            && (0.0..=lot.width()).contains(&from_the_left.dot(lot.along()))
            && from_the_left.dot(lot.inwards()).abs() < rimini_domain::lot::BEND + 0.5
    }

    /// Whether this stretch of wall is part of the front on an arcade.
    fn lies_on(&self, front: &ArcadeFront) -> bool {
        let middle = self.plane.origin + self.plane.along * f32::midpoint(self.from, self.to);
        let from_the_left = Vec2::new(middle.x, -middle.z) - front.from();
        let along = from_the_left.dot(front.along());
        // With no arcade the wall that looks that way is a wall like the others.
        !front.is_walled()
            && from_the_left.dot(front.towards()).abs() < 0.3
            && self.direction.dot(front.along()).abs() > 0.99
            && (-0.1..=front.length() + 0.1).contains(&along)
    }
}

/// What the walls tell the roof: the direction of the longest free front
/// and how much of the outline is built against.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Fronts {
    pub longest_free: Option<Vec2>,
    pub built_against: f32,
}

/// The squares of a city with the box around each: looked up many times.
type Squares<'a> = Vec<(Aabb, &'a Area)>;

fn squares_of(city: &City) -> Squares<'_> {
    city.areas()
        .iter()
        .filter(|area| matches!(area.kind(), AreaKind::Square(_)))
        .map(|area| (area.outline().bounds(), area))
        .collect()
}

/// Whether a wall looks onto a street or a square: somewhere people walk
/// and see it from close by. Courtyards and back gardens do not count.
fn looks_onto_a_street(city: &City, squares: &Squares, from: Vec2, outward: Vec2) -> bool {
    let start = from + outward * 0.6;
    // As far as the house across the way, if there is one.
    let open = city
        .building_ahead(start, outward, STREET_REACH)
        .map_or(STREET_REACH, |(_, distance)| distance);
    let mut along: f32 = 1.0;
    loop {
        let point = start + outward * along.min(open);
        if city.is_near_a_street(point, 2.0)
            || squares
                .iter()
                .any(|(bounds, square)| bounds.contains(point) && square.covers(point))
        {
            return true;
        }
        if along >= open {
            return false;
        }
        along += 3.0;
    }
}

/// How high what stands right before a wall hides it, at a point outside it,
/// over the level the wall stands at; nothing where one can come up to it
/// and look.
fn hidden_up_to(city: &City, building: &Building, point: Vec2) -> Option<f32> {
    let level = |of: &Building| rimini_domain::standing::level(city.terrain(), of);
    city.building_at(point)
        // A roof on posts hides nothing of the wall it leans on, nor does an
        // open hall: one sees the houses beside it through its arches. And
        // the house itself hides nothing of its own: where two of its walls
        // meet in a narrow corner both go on to the bottom of it.
        .filter(|other| {
            other.id() != building.id()
                && other.base() <= HEADROOM
                && other.kind() != BuildingKind::Canopy
                && other.loggia().is_none()
        })
        // Downhill the house next door ends lower, however high it is.
        .map(|other| other.wall_top_near(point) + level(other) - level(building))
}

/// Cuts a wall `length` metres long where what stands before it begins and
/// ends: from where to where, and how high it is hidden. It is looked at
/// every metre and at its two ends, and where two looks part the place is
/// found to a finger: half a metre of wall left out beside a neighbour is a
/// gap one sees through the house by. What shows goes on for a palm behind
/// what hides the rest.
fn stretches_of(
    length: f32,
    hidden_at: &dyn Fn(f32) -> Option<f32>,
) -> Vec<(f32, f32, Option<f32>)> {
    /// How far from the two ends of the wall the first and the last look are.
    const END: f32 = 0.05;
    /// How far a wall goes on behind what hides it, in metres.
    const BEHIND: f32 = 0.2;
    /// How many times the place where two looks part is halved.
    const HALVES: u8 = 7;
    let probes = ((length / PROBE_STEP).round() as usize).max(1);
    let end = END.min(length * 0.25);
    let looks = core::iter::once(end)
        .chain((0..probes).map(|probe| (probe as f32 + 0.5) / probes as f32 * length))
        .chain([length - end]);
    let mut stretches: Vec<(f32, f32, Option<f32>)> = Vec::new();
    let mut before = 0.0;
    for look in looks {
        let found = hidden_at(look);
        match stretches.last_mut() {
            // The lowest neighbour decides how much wall shows above.
            Some((_, to, top)) if top.is_some() == found.is_some() => {
                *top = top.zip(found).map(|(one, other)| one.min(other));
                *to = look;
            }
            Some((_, to, top)) => {
                let (mut same, mut other) = (before, look);
                for _ in 0..HALVES {
                    let middle = f32::midpoint(same, other);
                    if hidden_at(middle).is_some() == top.is_some() {
                        same = middle;
                    } else {
                        other = middle;
                    }
                }
                let cut = f32::midpoint(same, other);
                *to = cut;
                stretches.push((cut, look, found));
            }
            None => stretches.push((0.0, look, found)),
        }
        before = look;
    }
    if let Some((_, to, _)) = stretches.last_mut() {
        *to = length;
    }
    // One looks past the corner of a neighbour that stands askew.
    for next in 1..stretches.len() {
        let (left, right) = (stretches[next - 1], stretches[next]);
        let into = |hidden: (f32, f32, Option<f32>)| BEHIND.min((hidden.1 - hidden.0) * 0.25);
        let cut = if right.2.is_some() {
            left.1 + into(right)
        } else {
            left.1 - into(left)
        };
        stretches[next - 1].1 = cut;
        stretches[next].0 = cut;
    }
    stretches
}

/// Splits the outline of a building into runs: free fronts and stretches
/// with a neighbour against them.
fn runs_of(city: &City, building: &Building) -> Vec<Run> {
    let mut runs = Vec::new();
    let squares = squares_of(city);
    let outer = building.outline().points().to_vec();
    let yards = building.courtyards().iter().map(|yard| {
        // Seen from the courtyard, the wall's outside is the yard.
        let mut ring = yard.points().to_vec();
        ring.reverse();
        ring
    });
    for ring in std::iter::once(outer).chain(yards) {
        let mut offset = 0.0;
        for index in 0..ring.len() {
            let (a, b) = (ring[index], ring[(index + 1) % ring.len()]);
            let length = a.distance(b);
            if length < 0.05 {
                continue;
            }
            let direction = (b - a) / length;
            let outward = Vec2::new(direction.y, -direction.x);
            let plane = WallPlane::new(a, direction, offset);
            // Seen from a street at a quarter, half or three quarters of its length.
            let public = |from: f32, to: f32| {
                [0.25, 0.5, 0.75].iter().any(|share| {
                    looks_onto_a_street(
                        city,
                        &squares,
                        a + direction * (from + (to - from) * share),
                        outward,
                    )
                })
            };
            let hidden_at =
                |s: f32| hidden_up_to(city, building, a + direction * s + outward * PROBE_REACH);
            for (from, to, neighbour_top) in stretches_of(length, &hidden_at) {
                runs.push(Run {
                    plane,
                    direction,
                    from,
                    to,
                    neighbour_top,
                    public: neighbour_top.is_none() && public(from, to),
                    round: false,
                });
            }
            offset += length;
        }
    }
    runs
}

/// The floors of a building as (bottom, top) heights.
fn floors_of(building: &Building) -> Vec<(f32, f32)> {
    let levels = building.levels().max(1);
    let scale = (building.eaves() - building.base()) / eaves_over(levels);
    let mut floors = Vec::with_capacity(usize::from(levels));
    let mut bottom = building.base();
    for level in 0..levels {
        let height = if level == 0 {
            GROUND_FLOOR
        } else {
            UPPER_FLOOR
        } * scale;
        let top = if level + 1 == levels {
            building.eaves()
        } else {
            bottom + height
        };
        floors.push((bottom, top));
        bottom += height;
    }
    floors
}

/// An opening in a wall: from where to where along it, between which
/// heights, and what fills it.
type Hole = ((f32, f32), (f32, f32), Fill);
/// The window of a bay: where it is, like a [`Hole`], and how its shutters stand.
type Window = ((f32, f32), (f32, f32), Shutters);

#[derive(Debug, Clone, Copy, PartialEq)]
enum Fill {
    Window {
        shutters: Shutters,
    },
    Door,
    Shop,
    /// A dark hole: the bell chamber of a tower.
    Void,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shutters {
    None,
    Open,
    Closed,
}

/// What is asked of a front beyond what its length and the dice say.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Asked {
    /// How many bays, where somebody counted them.
    bays: Option<usize>,
    /// The door of the front.
    door: DoorAsked,
}

/// The door asked of a front.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DoorAsked {
    /// The front has none.
    None,
    /// In the middle bay.
    Middle,
    /// In the bay somebody saw it in, from the left and from zero.
    InBay(usize),
}

/// What the front of a house somebody described asks of each run of wall
/// it is made of: the windows counted on it are shared among the runs by
/// their length, and the door goes where it was seen.
fn asked_of(lot: &Lot, runs: &[Run]) -> Vec<(usize, Asked)> {
    let look = lot.look();
    // Where each run starts along the front, from its left end.
    let mut on_front: Vec<(usize, f32, f32)> = runs
        .iter()
        .enumerate()
        .filter(|(_, run)| run.neighbour_top.is_none() && run.is_front_of(lot))
        .map(|(index, run)| {
            let plan = |at: f32| {
                let point = run.plane.origin + run.plane.along * at;
                Vec2::new(point.x, -point.z)
            };
            let (a, b) = (plan(run.from), plan(run.to));
            let along = |point: Vec2| (point - lot.from()).dot(lot.along());
            (index, along(a).min(along(b)), run.length())
        })
        .collect();
    on_front.sort_by(|a, b| a.1.total_cmp(&b.1));
    let total: f32 = on_front.iter().map(|(_, _, length)| length).sum();
    let Some(bays) = look.bays.map(usize::from).filter(|_| total > 0.0) else {
        // Nobody counted the windows: only the door is asked, of the run
        // it falls on if somebody said where it is, else of the longest.
        let longest = on_front
            .iter()
            .max_by(|a, b| a.2.total_cmp(&b.2))
            .map(|(index, ..)| *index);
        return on_front
            .iter()
            .map(|(index, ..)| {
                let door = match look.door {
                    Door::Unknown | Door::InBay(_) if Some(*index) == longest => DoorAsked::Middle,
                    _ => DoorAsked::None,
                };
                (*index, Asked { bays: None, door })
            })
            .collect();
    };
    // Each run takes the bays whose middle falls on it.
    let mut asked = Vec::with_capacity(on_front.len());
    let (mut walked, mut given) = (0.0, 0);
    for (place, (index, _, length)) in on_front.iter().enumerate() {
        walked += length;
        let upto = if place + 1 == on_front.len() {
            bays
        } else {
            ((walked / total * bays as f32).round() as usize).clamp(given, bays)
        };
        let here = upto - given;
        // Unless somebody said, in the middle bay of the front, whichever
        // run that is on.
        let bay = match look.door {
            Door::Absent => None,
            Door::InBay(bay) => Some(usize::from(bay).saturating_sub(1)),
            Door::Unknown => Some(bays / 2),
        };
        let door = match bay {
            Some(bay) if (given..upto).contains(&bay) => DoorAsked::InBay(bay - given),
            _ => DoorAsked::None,
        };
        asked.push((
            *index,
            Asked {
                bays: Some(here),
                door,
            },
        ));
        given = upto;
    }
    asked
}

struct Painter<'a> {
    style: &'a Style,
    chunk: &'a mut Chunk,
    rng: DetRng,
    plinth_top: Option<f32>,
}

impl Painter<'_> {
    /// Plain wall; below the plinth line a plinth stands before it. The wall
    /// goes on down behind it: the plinth is a sheet a finger in front, and
    /// over its top and at the corners one would look past it into the house.
    fn wall(&mut self, plane: &WallPlane, s: (f32, f32), y: (f32, f32)) {
        let (surface, tile) = (self.style.wall, self.style.wall.tile_metres());
        let mesh = self.chunk.surface(surface);
        match self.plinth_top {
            Some(top) if y.0 < top => {
                let split = top.min(y.1);
                plane.rect(mesh, tile, s, (y.0, split), 0.025, self.style.plinth_tint);
                if y.1 > split {
                    plane.rect(mesh, tile, s, y, 0.0, self.style.wall_tint);
                }
            }
            _ => plane.rect(mesh, tile, s, y, 0.0, self.style.wall_tint),
        }
    }

    /// An opening and what fills it. The wall around it is the caller's.
    fn opening(
        &mut self,
        plane: &WallPlane,
        s: (f32, f32),
        y: (f32, f32),
        fill: Fill,
        leaf_room: f32,
    ) {
        let style = self.style;
        let trim = stone_toned(style.trim_tint);
        let depth = if matches!(fill, Fill::Window { .. }) {
            WINDOW_DEPTH
        } else {
            DOOR_DEPTH
        };
        let (reveal, tile, reveal_tint) = if style.surround {
            let (mesh, tile) = dressed(self.chunk);
            (mesh, tile, trim)
        } else {
            let tint = shade(style.wall_tint, 0.9);
            let mesh = self.chunk.surface(style.wall);
            (mesh, style.wall.tile_metres(), tint)
        };
        plane.reveals(reveal, tile, s, y, depth, reveal_tint);
        let (width, middle) = (s.1 - s.0, f32::midpoint(s.0, s.1));

        match fill {
            Fill::Window { shutters } => {
                if shutters == Shutters::Closed {
                    let tint = style.shutters.unwrap_or(style.door_tint);
                    let mesh = self.chunk.surface(Surface::Shutter);
                    plane.panel(mesh, (s.0, middle), y, -0.05, tint, false);
                    plane.panel(mesh, (middle, s.1), y, -0.05, tint, true);
                } else {
                    self.glazing(plane, s, y, depth, true);
                    if let (Shutters::Open, Some(tint)) = (shutters, style.shutters) {
                        let leaf = (width * 0.5).min(leaf_room);
                        let mesh = self.chunk.surface(Surface::Shutter);
                        plane.panel(mesh, (s.0 - leaf - 0.02, s.0 - 0.02), y, 0.045, tint, true);
                        plane.panel(mesh, (s.1 + 0.02, s.1 + leaf + 0.02), y, 0.045, tint, false);
                    }
                }
                // The sill, and a stone frame on the richer fronts.
                let (mesh, tile) = dressed(self.chunk);
                let sill = (s.0 - 0.09, s.1 + 0.09);
                plane.ledge(mesh, tile, sill, (y.0 - 0.07, y.0), 0.07, trim);
                if style.surround {
                    self.surround(plane, s, y, 0.13);
                }
            }
            Fill::Door => {
                let mesh = self.chunk.surface(Surface::Door);
                plane.panel(mesh, (s.0, middle), y, -depth, style.door_tint, false);
                plane.panel(mesh, (middle, s.1), y, -depth, style.door_tint, true);
                self.surround(plane, s, y, 0.16);
                // The step, down into the pavement whatever its slope.
                let (mesh, tile) = dressed(self.chunk);
                let step = (s.0 - 0.16, s.1 + 0.16);
                plane.ledge(mesh, tile, step, (y.0, y.0 + 0.09), 0.28, trim);
                // What carries it, set back under its lip.
                // (A room over a passage has nothing but air there.)
                if y.0 < 0.5 {
                    plane.ledge(mesh, tile, step, (y.0 - STOOP, y.0), RISER_OUT, trim);
                }
            }
            Fill::Shop => {
                self.glazing(plane, s, y, depth, false);
                // The sign board above.
                let mesh = self.chunk.surface(Surface::Wood);
                plane.rect(
                    mesh,
                    Surface::Wood.tile_metres(),
                    s,
                    (y.1, y.1 + 0.42),
                    0.04,
                    shade(style.door_tint, 0.7),
                );
            }
            Fill::Void => {
                let mesh = self.chunk.surface(Surface::Glass);
                plane.rect(mesh, 1.0, s, y, -0.6, [0.02, 0.02, 0.02, 1.0]);
            }
        }
    }

    /// What closes an opening that lets light in. A window is one panel
    /// (frame, bars and panes are in its texture); a shop front is a sheet
    /// of glass in a thin dark frame.
    fn glazing(
        &mut self,
        plane: &WallPlane,
        s: (f32, f32),
        y: (f32, f32),
        depth: f32,
        window: bool,
    ) {
        if window {
            let mesh = self.chunk.surface(Surface::Window);
            plane.panel(mesh, s, y, -depth, self.style.frame_tint, false);
            return;
        }
        // Each pane is a slightly different mirror.
        let glass = self.rng.range(0.75, 1.0);
        let mesh = self.chunk.surface(Surface::Glass);
        plane.rect(
            mesh,
            Surface::Glass.tile_metres(),
            s,
            y,
            -depth,
            [glass, glass, glass, 1.0],
        );
        let (frame, tint) = (0.06, [0.05, 0.05, 0.055, 1.0]);
        let (mesh, tile, out) = (
            self.chunk.surface(Surface::Wood),
            Surface::Wood.tile_metres(),
            -depth + 0.02,
        );
        plane.rect(mesh, tile, (s.0, s.0 + frame), y, out, tint);
        plane.rect(mesh, tile, (s.1 - frame, s.1), y, out, tint);
        plane.rect(
            mesh,
            tile,
            (s.0 + frame, s.1 - frame),
            (y.0, y.0 + frame),
            out,
            tint,
        );
        plane.rect(
            mesh,
            tile,
            (s.0 + frame, s.1 - frame),
            (y.1 - frame, y.1),
            out,
            tint,
        );
    }

    /// A band of stone around the sides and the top of an opening.
    fn surround(&mut self, plane: &WallPlane, s: (f32, f32), y: (f32, f32), width: f32) {
        let tint = stone_toned(self.style.trim_tint);
        let (mesh, tile) = dressed(self.chunk);
        plane.rect(
            mesh,
            tile,
            (s.0 - width, s.0),
            (y.0, y.1 + width),
            0.022,
            tint,
        );
        plane.rect(
            mesh,
            tile,
            (s.1, s.1 + width),
            (y.0, y.1 + width),
            0.022,
            tint,
        );
        plane.rect(mesh, tile, (s.0, s.1), (y.1, y.1 + width), 0.022, tint);
    }

    /// The window of a bay: where it is and how its shutters stand.
    fn window(
        &mut self,
        bay: (f32, f32),
        floor: (f32, f32),
        ground: bool,
        attic: bool,
    ) -> Option<Window> {
        self.window_as(bay, floor, ground, attic, false)
    }

    /// The window of a bay; one somebody counted is never walled up.
    fn window_as(
        &mut self,
        (c0, c1): (f32, f32),
        (bottom, top): (f32, f32),
        ground: bool,
        attic: bool,
        counted: bool,
    ) -> Option<Window> {
        let style = self.style;
        let (bay, middle) = (c1 - c0, f32::midpoint(c0, c1));
        // The dice are thrown all the same: the shutters that follow do
        // not depend on who counted the windows.
        if self.rng.unit() < 0.05 && !counted {
            return None; // A window walled up long ago.
        }
        let width = style.window.x.min(bay - 0.75);
        let sill = bottom + if ground { 1.25 } else { 0.95 };
        let height = (if attic { 1.05 } else { style.window.y }).min(top - 0.45 - sill)
            * if ground { 0.85 } else { 1.0 };
        let room = (bay - width) * 0.5 - 0.06;
        let roll = self.rng.unit();
        let shutters = match style.shutters {
            Some(_) if roll < 0.3 => Shutters::Closed,
            Some(_) if roll < 0.82 && room >= width * 0.5 => Shutters::Open,
            _ => Shutters::None,
        };
        (width >= 0.6 && height >= 0.7).then_some((
            (middle - width * 0.5, middle + width * 0.5),
            (sill, sill + height),
            shutters,
        ))
    }

    /// A long street front cut into a row of houses, each with its own
    /// look. With light detail every house is drawn flat, like the fronts
    /// nobody walks past; otherwise each has its door and its relief.
    fn row_of_houses(&mut self, run: &Run, building: &Building, detail: crate::Detail) {
        for row::RowHouse { look, windows, run } in row::houses(run, building, &mut self.rng) {
            let look = self.style.of_lot(building, look);
            let mut house = Painter {
                style: &look,
                chunk: &mut *self.chunk,
                rng: DetRng::new(building.look_id().0 ^ windows),
                plinth_top: (look.plinth && building.base() < 0.5)
                    .then(|| building.base() + PLINTH),
            };
            match detail {
                crate::Detail::Light => house.back(&run, building),
                crate::Detail::Full => house.front(&run, building, true),
            }
        }
    }

    /// A front nobody walks past (a courtyard, a back garden): the same
    /// windows and shutters, drawn flat on the wall. Seen from the air or
    /// across a garden it reads the same and takes a tenth of the triangles.
    fn back(&mut self, run: &Run, building: &Building) {
        let (style, plane) = (self.style, &run.plane);
        let floors = floors_of(building);
        self.wall(
            plane,
            (run.from, run.to),
            (building.base(), building.eaves()),
        );
        let bays = (((run.length() - 2.0 * END_MARGIN) / style.bay).floor() as usize).min(200);
        let bay = (run.length() - 2.0 * END_MARGIN) / bays.max(1) as f32;
        let on_ground = building.base() < 0.5;
        for (level, &(bottom, top)) in floors.iter().enumerate() {
            for index in 0..bays {
                let c0 = run.from + END_MARGIN + index as f32 * bay;
                let attic = level > 0 && level + 1 == floors.len() && top - bottom < 3.0;
                let Some((s, y, shutters)) = self.window(
                    (c0, c0 + bay),
                    (bottom, top),
                    level == 0 && on_ground,
                    attic,
                ) else {
                    continue;
                };
                let (middle, leaf) = (f32::midpoint(s.0, s.1), (s.1 - s.0) * 0.5);
                match (shutters, style.shutters) {
                    (Shutters::Closed, Some(tint)) => {
                        let mesh = self.chunk.surface(Surface::Shutter);
                        plane.panel(mesh, (s.0, middle), y, FLAT_WINDOW, tint, false);
                        plane.panel(mesh, (middle, s.1), y, FLAT_WINDOW, tint, true);
                    }
                    (shutters, colour) => {
                        plane.panel(
                            self.chunk.surface(Surface::Window),
                            s,
                            y,
                            FLAT_WINDOW,
                            style.frame_tint,
                            false,
                        );
                        if let (Shutters::Open, Some(tint)) = (shutters, colour) {
                            let mesh = self.chunk.surface(Surface::Shutter);
                            plane.panel(mesh, (s.0 - leaf, s.0), y, FLAT_WINDOW, tint, true);
                            plane.panel(mesh, (s.1, s.1 + leaf), y, FLAT_WINDOW, tint, false);
                        }
                    }
                }
            }
        }
        self.dressing(run, building, &floors);
    }

    /// A free front: bays of openings on every floor, as many as fit and
    /// with the door in the middle one.
    fn front(&mut self, run: &Run, building: &Building, door: bool) {
        let door = if door {
            DoorAsked::Middle
        } else {
            DoorAsked::None
        };
        self.front_as(run, building, Asked { bays: None, door });
    }

    /// A free front: bays of openings on every floor, as they are asked.
    fn front_as(&mut self, run: &Run, building: &Building, asked: Asked) {
        let (style, plane) = (self.style, &run.plane);
        let floors = floors_of(building);
        let fitting = (((run.length() - 2.0 * END_MARGIN) / style.bay).floor() as usize).min(200);
        let bays = asked.bays.unwrap_or(fitting);
        let on_ground = building.base() < 0.5;
        if bays == 0 || style.openings != Openings::Regular {
            self.special_front(run, building, asked.door != DoorAsked::None, &floors);
            return;
        }
        let bay = (run.length() - 2.0 * END_MARGIN) / bays as f32;
        let door_bay = match asked.door {
            DoorAsked::None => None,
            DoorAsked::Middle => Some(bays / 2),
            DoorAsked::InBay(bay) => Some(bay.min(bays - 1)),
        };
        // Windows somebody counted are all there: none was walled up.
        let counted = asked.bays.is_some();
        for (level, &(bottom, top)) in floors.iter().enumerate() {
            let ground = level == 0 && on_ground;
            self.wall(plane, (run.from, run.from + END_MARGIN), (bottom, top));
            self.wall(plane, (run.to - END_MARGIN, run.to), (bottom, top));
            for index in 0..bays {
                let (c0, c1) = (
                    run.from + END_MARGIN + index as f32 * bay,
                    run.from + END_MARGIN + (index + 1) as f32 * bay,
                );
                let middle = f32::midpoint(c0, c1);
                let opening = if ground && door_bay == Some(index) {
                    let width = (bay - 0.8).min(if building.kind() == BuildingKind::Civic {
                        2.0
                    } else {
                        1.45
                    });
                    (width >= 0.95).then(|| {
                        (
                            (middle - width * 0.5, middle + width * 0.5),
                            (bottom, (top - 0.5).min(bottom + width * 1.9)),
                            Fill::Door,
                        )
                    })
                } else if ground && style.shops {
                    let width = bay - 0.7;
                    Some((
                        (middle - width * 0.5, middle + width * 0.5),
                        (bottom + 0.4, (bottom + 2.9).min(top - 0.6)),
                        Fill::Shop,
                    ))
                } else if !counted && self.rng.unit() < 0.05 {
                    None // A window walled up long ago.
                } else {
                    let attic = level > 0 && level + 1 == floors.len() && top - bottom < 3.0;
                    self.window_as((c0, c1), (bottom, top), ground, attic, counted)
                        .map(|(s, y, shutters)| (s, y, Fill::Window { shutters }))
                };
                match opening {
                    None => self.wall(plane, (c0, c1), (bottom, top)),
                    Some((s, y, fill)) => {
                        self.wall(plane, (c0, s.0), (bottom, top));
                        self.wall(plane, (s.1, c1), (bottom, top));
                        self.wall(plane, s, (bottom, y.0));
                        self.wall(plane, s, (y.1, top));
                        self.opening(plane, s, y, fill, (bay - (s.1 - s.0)) * 0.5 - 0.06);
                    }
                }
            }
        }
        self.dressing(run, building, &floors);
    }

    /// Fronts of churches, towers, garages; and fronts too short for a bay.
    fn special_front(&mut self, run: &Run, building: &Building, door: bool, floors: &[(f32, f32)]) {
        let (style, plane) = (self.style, &run.plane);
        let (bottom, top) = (building.base(), building.eaves());
        let middle = f32::midpoint(run.from, run.to);
        let mut holes: Vec<Hole> = Vec::new();
        match style.openings {
            Openings::Church => {
                if door && run.length() > 5.0 {
                    holes.push((
                        (middle - 1.3, middle + 1.3),
                        (bottom, bottom + 3.9),
                        Fill::Door,
                    ));
                } else {
                    // Tall windows, one every six metres or so, high up.
                    let count = (run.length() / 6.0).floor() as usize;
                    let step = run.length() / count.max(1) as f32;
                    let (sill, head) = (
                        bottom + (top - bottom) * 0.5,
                        bottom + (top - bottom) * 0.84,
                    );
                    for index in 0..count {
                        let at = run.from + (index as f32 + 0.5) * step;
                        holes.push((
                            (at - 0.6, at + 0.6),
                            (sill, head),
                            Fill::Window {
                                shutters: Shutters::None,
                            },
                        ));
                    }
                }
            }
            Openings::Belfry if run.length() > 3.2 && top - bottom > 8.0 => {
                holes.push((
                    (middle - 0.75, middle + 0.75),
                    (top - 4.2, top - 1.4),
                    Fill::Void,
                ));
            }
            Openings::Garage if door && run.length() > 3.2 => {
                let half = ((run.length() - 0.8) * 0.5).min(1.25);
                holes.push((
                    (middle - half, middle + half),
                    (bottom, (top - 0.4).min(bottom + 2.3)),
                    Fill::Door,
                ));
            }
            Openings::Regular if door && run.length() > 1.6 => {
                // Too narrow for a bay, wide enough for the door.
                let top = floors.first().map_or(top, |floor| floor.1);
                holes.push((
                    (middle - 0.55, middle + 0.55),
                    (bottom, (top - 0.5).min(bottom + 2.3)),
                    Fill::Door,
                ));
            }
            _ => {}
        }
        // Wall between the holes, which stand side by side at one height.
        let mut from = run.from;
        for &(s, y, fill) in &holes {
            self.wall(plane, (from, s.0), (bottom, top));
            self.wall(plane, s, (bottom, y.0));
            self.wall(plane, s, (y.1, top));
            self.opening(plane, s, y, fill, 0.0);
            from = s.1;
        }
        self.wall(plane, (from, run.to), (bottom, top));
        self.dressing(run, building, floors);
    }

    /// String courses between the floors and the cornice under the eaves.
    fn dressing(&mut self, run: &Run, building: &Building, floors: &[(f32, f32)]) {
        let (style, plane) = (self.style, &run.plane);
        let trim = stone_toned(style.trim_tint);
        let span = (run.from, run.to);
        if style.courses && style.openings == Openings::Regular {
            for &(bottom, _) in floors.iter().skip(1) {
                let (mesh, tile) = dressed(self.chunk);
                let course = (bottom - 0.09, bottom + 0.07);
                plane.ledge(mesh, tile, span, course, 0.04, trim);
            }
        }
        if building.kind() != BuildingKind::Fortification {
            let (mesh, tile, tint) = if style.courses {
                let (mesh, tile) = dressed(self.chunk);
                (mesh, tile, trim)
            } else {
                let mesh = self.chunk.surface(style.wall);
                let tint = shade(style.wall_tint, 0.93);
                (mesh, style.wall.tile_metres(), tint)
            };
            let top = building.eaves();
            plane.ledge(mesh, tile, span, (top - 0.3, top), 0.08, tint);
        }
    }
}

/// Builds the walls of a building into its chunk and reports its fronts.
#[cfg(test)]
pub(crate) fn walls(city: &City, building: &Building, style: &Style, chunk: &mut Chunk) -> Fronts {
    walls_with(city, building, style, chunk, crate::Detail::Full)
}

/// Builds what stands in place of the usual walls, and says whether it
/// did: the posts of a canopy, or the walls of a building whose elevation
/// somebody measured, opening by opening.
fn built_otherwise(
    building: &Building,
    style: &Style,
    runs: &[Run],
    land: &crate::arcade::Land,
    chunk: &mut Chunk,
) -> bool {
    if building.kind() == BuildingKind::Canopy {
        posts(building, chunk);
        return true;
    }
    if let Some(house) = building.playhouse() {
        crate::playhouse::build(building, house, style.wall_tint, land, chunk);
        return true;
    }
    if let Some(hall) = building.loggia() {
        crate::loggia::build(building, hall, style.wall_tint, land, chunk);
        return true;
    }
    if let Some(church) = building.church() {
        crate::church::build(church, building.look_id().0, chunk);
        return true;
    }
    if let Some(church) = building.basilica() {
        crate::basilica::build(church, building.look_id().0, chunk);
        return true;
    }
    let Some(elevation) = building.elevation() else {
        return false;
    };
    for run in runs {
        let stretch = (run.from, run.to);
        let against = run.neighbour_top;
        crate::elevation::wall(
            building, elevation, style, &run.plane, stretch, against, chunk,
        );
    }
    true
}

/// Whether a stretch of wall belongs to a front on an arcade: the front
/// itself, which is built whole in its place, or another wall of a palace
/// whose sides are like its front, built here.
fn of_the_front(
    building: &Building,
    style: &Style,
    run: &Run,
    land: &crate::arcade::Land,
    chunk: &mut Chunk,
) -> bool {
    let Some(front) = building.front() else {
        return false;
    };
    if run.lies_on(front) {
        return true;
    }
    if front.sides().is_none() {
        return false;
    }
    let stretch = run.stretch(building);
    crate::arcade::side_on(building, front, style, &stretch, land, chunk);
    true
}

/// Builds a run of a house somebody saw opening by opening, where nothing is
/// left to the dice; whether the whole run is done.
fn as_seen(painter: &mut Painter, run: &Run, building: &Building) -> bool {
    let Some((lot, walls)) = building.seen() else {
        return false;
    };
    if let Some(top) = run.neighbour_top {
        seen::party_wall(painter, run, building);
        if building.eaves() > top + 0.2 {
            seen::wall(painter, run, Some(top), building, lot, walls);
        }
        return true;
    }
    seen::wall(painter, run, None, building, lot, walls);
    true
}

/// Which share of its walls a building has against its neighbours.
fn built_against(runs: &[Run]) -> f32 {
    let along = |taken: bool| -> f32 {
        let of = |run: &&Run| !taken || run.neighbour_top.is_some();
        runs.iter().filter(of).map(Run::length).sum()
    };
    let total = along(false);
    if total > 0.0 {
        along(true) / total
    } else {
        0.0
    }
}

/// Builds the walls of a building with the detail asked for.
pub(crate) fn walls_with(
    city: &City,
    building: &Building,
    style: &Style,
    chunk: &mut Chunk,
    detail: crate::Detail,
) -> Fronts {
    let runs = runs_of(city, building);
    let free = |run: &&Run| run.neighbour_top.is_none();
    let by_length = |a: &&Run, b: &&Run| a.length().total_cmp(&b.length());
    let longest = runs.iter().filter(free).max_by(by_length);
    // What the front of a house somebody described asks of its runs.
    let asked: Vec<(usize, Asked)> = building
        .lot()
        .map(|lot| asked_of(lot, &runs))
        .unwrap_or_default();
    let said = building
        .lot()
        .is_some_and(|lot| lot.look().door != Door::Unknown);
    // The door goes on the longest front; a church has it on a short side.
    // Where somebody said where the door of a house is, or that its front
    // has none, the other fronts are left to the windows.
    let with_door = if said && style.openings == Openings::Regular {
        None
    } else if style.openings == Openings::Church {
        runs.iter()
            .filter(free)
            .filter(|run| run.length() > 5.0)
            .min_by(by_length)
    } else {
        longest
    }
    .map(|run| (run.plane.offset, run.from));
    let fronts = Fronts {
        longest_free: longest.map(|run| run.direction),
        built_against: built_against(&runs),
    };

    let level = rimini_domain::standing::level(city.terrain(), building);
    let land = |point: Vec2| city.ground(point) - level;
    if built_otherwise(building, style, &runs, &land, chunk) {
        return fronts;
    }
    let mut painter = Painter {
        style,
        chunk,
        rng: DetRng::new(building.id().0 ^ 0x57_41_4C_4C),
        plinth_top: (style.plinth && building.base() < 0.5).then(|| building.base() + PLINTH),
    };
    // What stands before a palace goes down to the ground where it is.
    // A long front of a house nobody named is a row of houses; one that
    // somebody told from its block and described is one house, however long.
    let in_lots = building.kind() == BuildingKind::House
        && building.name().is_none()
        && building.lot().is_none();
    for (index, run) in runs.iter().enumerate() {
        if of_the_front(building, style, run, &land, painter.chunk) {
            continue;
        }
        if bent::takes(building, run) || as_seen(&mut painter, run, building) {
            continue;
        }
        let asked = asked
            .iter()
            .find(|(of_run, _)| *of_run == index)
            .map(|(_, asked)| *asked);
        match run.neighbour_top {
            None if in_lots && run.public && row::is_row(run, building) => {
                painter.row_of_houses(run, building, detail);
            }
            None if (!run.public || detail == crate::Detail::Light)
                && style.openings == Openings::Regular
                && asked.is_none() =>
            {
                painter.back(run, building);
            }
            // The front somebody described, with its windows and its door.
            None if asked.is_some_and(|_| style.openings == Openings::Regular) => {
                if let Some(asked) = asked {
                    painter.front_as(run, building, asked);
                    hung::usual_pipe(run, building, painter.chunk);
                }
            }
            None => painter.front(
                run,
                building,
                with_door == Some((run.plane.offset, run.from)),
            ),
            // Only the part that rises above the neighbour shows.
            Some(top) if building.eaves() > top + 0.2 => {
                let mesh = painter.chunk.surface(style.wall);
                run.plane.rect(
                    mesh,
                    style.wall.tile_metres(),
                    (run.from, run.to),
                    (top.max(building.base()), building.eaves()),
                    0.0,
                    shade(style.wall_tint, 0.95),
                );
            }
            Some(_) => {}
        }
    }
    if let Some(front) = building.front() {
        crate::arcade::front_on(building, front, style, &land, painter.chunk);
    }
    bent::front(&mut painter, building);
    if let Some(portico) = building.seen().and_then(|(_, seen)| seen.portico()) {
        piers::build(&mut painter, portico, &land);
    }
    fronts
}

/// The posts of a canopy: one at every corner.
fn posts(building: &Building, chunk: &mut Chunk) {
    let mesh = chunk.surface(Surface::Metal);
    let (wide, _) = rimini_domain::stops::POST;
    for foot in rimini_domain::stops::posts(building) {
        mesh.block(
            to_world(foot, building.base()),
            Vec3::X,
            Vec3::new(wide, building.eaves() - building.base(), wide),
            1.2,
            [0.2, 0.2, 0.2, 1.0],
        );
    }
}

#[cfg(test)]
mod tests {
    use rimini_domain::fixtures;
    use rimini_domain::lot::{Feature, HouseLook};

    use super::*;

    fn city() -> City {
        City::new(fixtures::district_parts()).expect("the fixture is a city")
    }

    #[test]
    fn a_wall_is_cut_right_where_its_neighbour_ends() {
        // Hidden from 2.3 to 5.85 m, lower at the start; a sliver at the end.
        let hidden = |s: f32| match s {
            s if (2.3..3.1).contains(&s) => Some(6.0),
            s if (3.1..5.85).contains(&s) => Some(9.0),
            s if s > 9.9 => Some(4.0),
            _ => None,
        };
        let cut = stretches_of(10.0, &hidden);
        let tops: Vec<Option<f32>> = cut.iter().map(|(_, _, top)| *top).collect();
        assert_eq!(tops, [None, Some(6.0), None, Some(4.0)]);
        let ends: Vec<f32> = cut.iter().map(|(_, to, _)| *to).collect();
        // What shows goes on for a palm where there is one: of the sliver at
        // the end, for a quarter of it.
        for (found, wanted) in ends.iter().zip([2.5, 5.65, 9.925, 10.0]) {
            assert!((found - wanted).abs() < 0.01, "{ends:?}");
        }
        assert!(
            cut.windows(2)
                .all(|pair| pair[0].1.total_cmp(&pair[1].0).is_eq())
        );
        // One nobody stands against is whole, however short.
        assert_eq!(stretches_of(0.06, &|_| None), [(0.0, 0.06, None)]);
    }

    #[test]
    fn row_houses_show_their_fronts_and_hide_their_party_walls() {
        let city = city();
        // A house in the middle of a row: two party walls, a front, a back.
        let house = city
            .buildings()
            .iter()
            .find(|building| {
                let runs = runs_of(&city, building);
                building.kind() == BuildingKind::House
                    && runs
                        .iter()
                        .filter(|run| run.neighbour_top.is_some())
                        .count()
                        == 2
                    && runs.len() == 4
            })
            .expect("a house between two others");
        let mut chunk = Chunk::default();
        let fronts = walls(&city, house, &Style::of(house), &mut chunk);
        assert!(
            fronts.built_against > 0.3 && fronts.built_against < 0.8,
            "{fronts:?}"
        );
        let front = fronts.longest_free.expect("a free front");
        // The front runs along the street, not along the party walls.
        let party = runs_of(&city, house)
            .into_iter()
            .find(|run| run.neighbour_top.is_some())
            .expect("a party wall");
        assert!(front.dot(party.direction).abs() < 0.1);
        assert!(chunk.triangle_count() > 40, "{}", chunk.triangle_count());
    }

    #[test]
    fn every_wall_faces_away_from_its_building() {
        let city = city();
        let mut checked = 0;
        for building in city
            .buildings()
            .iter()
            .filter(|b| b.kind() == BuildingKind::Fortification)
            .take(1)
            .chain(city.buildings().iter().take(40))
        {
            let mut chunk = Chunk::default();
            walls(&city, building, &Style::of(building), &mut chunk);
            let wall = Style::of(building).wall;
            for (surface, mesh) in chunk.surfaces().filter(|(surface, _)| *surface == wall) {
                for face in mesh.indices.as_chunks::<6>().0 {
                    let position = Vec3::from_array(mesh.positions[face[0] as usize]);
                    let normal = Vec3::from_array(mesh.normals[face[0] as usize]);
                    if normal.y.abs() > 0.5 {
                        continue; // Sills, heads, ledges.
                    }
                    // Just behind the face is inside the footprint, just in front is not (reveals aside).
                    let behind = rimini_domain::math::to_plan(position - normal * 0.4);
                    let ahead = rimini_domain::math::to_plan(position + normal * 0.05);
                    // Only the faces that lie on the outline: jambs and sills go inwards.
                    let on_outline = face[..3].iter().all(|index| {
                        let corner = Vec3::from_array(mesh.positions[*index as usize]);
                        building
                            .outline()
                            .distance_to_edge(rimini_domain::math::to_plan(corner))
                            < 0.03
                    });
                    if on_outline {
                        assert!(
                            building.outline().contains(behind)
                                || !building.outline().contains(ahead),
                            "{surface:?} of {:?}",
                            building.id()
                        );
                        checked += 1;
                    }
                }
            }
        }
        assert!(checked > 500, "{checked}");
    }

    #[test]
    fn the_same_building_gets_the_same_front_and_kinds_differ() {
        let city = city();
        let house = &city.buildings()[10];
        let (mut first, mut second) = (Chunk::default(), Chunk::default());
        walls(&city, house, &Style::of(house), &mut first);
        walls(&city, house, &Style::of(house), &mut second);
        assert_eq!(first, second);
        let surfaces = |kind: BuildingKind| {
            let building = city
                .buildings()
                .iter()
                .find(|b| b.kind() == kind)
                .expect("in the fixture");
            let mut chunk = Chunk::default();
            walls(&city, building, &Style::of(building), &mut chunk);
            chunk
                .surfaces()
                .map(|(surface, _)| surface)
                .collect::<Vec<_>>()
        };
        assert!(surfaces(BuildingKind::Civic).contains(&Surface::Window));
        assert!(surfaces(BuildingKind::Church).contains(&Surface::Door));
        assert!(!surfaces(BuildingKind::Fortification).contains(&Surface::Window));
        assert_eq!(
            surfaces(BuildingKind::Utility)
                .iter()
                .filter(|s| **s == Surface::Shutter)
                .count(),
            0
        );
    }

    /// A city of one block 30 m long on a street, described or not.
    fn city_of_one_block(look: Option<HouseLook>) -> City {
        use rimini_domain::city::{BuildingSpec, ElementId, Street, StreetKind};
        use rimini_domain::lot::{Lot, LotSpec};
        use rimini_domain::shape::Polygon;
        let outline = vec![
            Vec2::new(0.0, 0.0),
            Vec2::new(30.0, 0.0),
            Vec2::new(30.0, 12.0),
            Vec2::new(0.0, 12.0),
        ];
        let block = Polygon::new(outline.clone()).expect("a rectangle");
        let mut spec = BuildingSpec::new(ElementId(77), outline, BuildingKind::House);
        spec.levels = Some(3);
        spec.wall_colour = Some(Colour([231, 207, 157]));
        spec.finish = Some(WallFinish::Plaster);
        spec.lot = look.map(|look| {
            let front = LotSpec {
                from: Vec2::new(0.0, 0.0),
                to: Vec2::new(30.0, 0.0),
                depth: None,
                look,
            };
            Lot::new(front, &block, &[]).expect("a house")
        });
        let street = Street::new(
            ElementId(78),
            vec![Vec2::new(-20.0, -5.0), Vec2::new(50.0, -5.0)],
            StreetKind::Pedestrian,
            Some(6.0),
            None,
            Some("Corso".to_owned()),
            false,
        )
        .expect("a street");
        let mut parts = fixtures::district_parts();
        parts.buildings = vec![Building::new(spec).expect("a building")];
        parts.streets = vec![street];
        parts.areas.clear();
        parts.barriers.clear();
        parts.props.clear();
        parts.places.clear();
        parts.monuments.clear();
        parts.marks.clear();
        parts.inlays.clear();
        City::new(parts).expect("a city")
    }

    /// The tints of the plaster of the front on the street (the wall at y = 0).
    fn plaster_on_the_street(city: &City) -> Vec<[u32; 4]> {
        let house = &city.buildings()[0];
        let mut chunk = Chunk::default();
        walls(city, house, &Style::of(house), &mut chunk);
        let mut tints = Vec::new();
        for (_, mesh) in chunk
            .surfaces()
            .filter(|(surface, _)| *surface == Surface::Plaster)
        {
            let corners = mesh.positions.iter().zip(&mesh.normals).zip(&mesh.colours);
            for ((position, normal), colour) in corners {
                // The face of the wall on the street, above the plinth.
                let on_the_street = position[2].abs() < 0.01 && normal[2] > 0.9;
                if on_the_street && position[1] > 1.2 && position[1] < 9.0 {
                    tints.push(colour.map(f32::to_bits));
                }
            }
        }
        tints.sort_unstable();
        tints.dedup();
        tints
    }

    #[test]
    fn a_house_somebody_described_is_one_house_however_long_its_front() {
        use rimini_domain::lot::HouseLook;
        // Thirty metres of front: nobody described it, so it is a row of
        // houses of many colours.
        let row = plaster_on_the_street(&city_of_one_block(None));
        assert!(row.len() > 1, "{row:?}");
        // Described, it is one house of the colour somebody saw.
        let city = city_of_one_block(Some(HouseLook::default()));
        let one = plaster_on_the_street(&city);
        let wanted = tint(Colour([231, 207, 157])).map(f32::to_bits);
        assert_eq!(one, vec![wanted]);
    }

    #[test]
    fn the_shutters_of_a_house_are_those_somebody_saw() {
        use rimini_domain::lot::HouseLook;
        let with = |shutters: SeenShutters| {
            let city = city_of_one_block(Some(HouseLook {
                shutters,
                ..HouseLook::default()
            }));
            let house = &city.buildings()[0];
            let style = Style::of(house);
            let mut chunk = Chunk::default();
            walls(&city, house, &style, &mut chunk);
            let leaves = chunk
                .surfaces()
                .filter(|(surface, _)| *surface == Surface::Shutter)
                .map(|(_, mesh)| mesh.triangle_count())
                .sum::<usize>();
            (style.shutters, leaves)
        };
        assert_eq!(with(SeenShutters::Absent), (None, 0));
        let green = Colour([27, 53, 60]);
        let (painted, leaves) = with(SeenShutters::Painted(green));
        assert_eq!(painted, Some(tint(green)));
        assert!(leaves > 0);
        assert!(with(SeenShutters::Present).0.is_some());
        // Nothing said: the same dice as for a house nobody described.
        let city = city_of_one_block(None);
        assert_eq!(
            with(SeenShutters::Unknown).0,
            Style::of(&city.buildings()[0]).shutters
        );
    }

    /// The middles along the street of the leaves of a surface that face
    /// it (the wall at y = 0), from the left of who looks at the front, and
    /// the height of the lowest corner of each.
    fn on_the_street(city: &City, surface: Surface) -> Vec<(f32, f32)> {
        let house = &city.buildings()[0];
        let mut chunk = Chunk::default();
        walls(city, house, &Style::of(house), &mut chunk);
        let mut found = Vec::new();
        for (_, mesh) in chunk.surfaces().filter(|(of, _)| *of == surface) {
            for face in mesh.indices.as_chunks::<6>().0 {
                let corners: Vec<Vec3> = face
                    .iter()
                    .map(|index| Vec3::from_array(mesh.positions[*index as usize]))
                    .collect();
                if mesh.normals[face[0] as usize][2] < 0.9 {
                    continue;
                }
                let (low, high) = corners
                    .iter()
                    .fold((f32::MAX, f32::MIN), |(low, high), corner| {
                        (low.min(corner.x), high.max(corner.x))
                    });
                let bottom = corners
                    .iter()
                    .map(|corner| corner.y)
                    .fold(f32::MAX, f32::min);
                found.push((f32::midpoint(low, high), bottom));
            }
        }
        found.sort_by(|a, b| a.partial_cmp(b).expect("numbers"));
        found
    }

    #[test]
    fn the_windows_somebody_counted_are_all_there_with_the_door_where_it_was_seen() {
        use rimini_domain::lot::HouseLook;
        // Thirty metres of front, three floors: seven axes, the door in
        // the second from the left, no shutters to hide a window.
        let city = city_of_one_block(Some(HouseLook {
            bays: Some(7),
            door: Door::InBay(2),
            ground_floor: GroundFloor::Homes,
            shutters: SeenShutters::Absent,
            ..HouseLook::default()
        }));
        let bay = (30.0 - 2.0 * END_MARGIN) / 7.0;
        let axis = |index: usize| END_MARGIN + (index as f32 + 0.5) * bay;
        // Seven windows on each of the two upper floors, six beside the door.
        let windows = on_the_street(&city, Surface::Window);
        assert_eq!(windows.len(), 7 + 7 + 6, "{windows:?}");
        for index in 0..7 {
            let on_axis = windows
                .iter()
                .filter(|(middle, _)| (middle - axis(index)).abs() < 0.01)
                .count();
            assert_eq!(on_axis, if index == 1 { 2 } else { 3 }, "axis {index}");
        }
        // The two leaves of the door, either side of the second axis.
        let leaves = on_the_street(&city, Surface::Door);
        assert_eq!(leaves.len(), 2, "{leaves:?}");
        let middle = f32::midpoint(leaves[0].0, leaves[1].0);
        assert!((middle - axis(1)).abs() < 0.01, "{leaves:?}");
        assert!(leaves.iter().all(|(_, bottom)| bottom.abs() < 0.01));
        // Nobody said how the ground floor is: no shop either way here.
        assert_eq!(on_the_street(&city, Surface::Glass), []);
    }

    #[test]
    fn a_front_with_no_door_has_none_and_shops_where_somebody_saw_them() {
        use rimini_domain::lot::HouseLook;
        let city = city_of_one_block(Some(HouseLook {
            bays: Some(6),
            door: Door::Absent,
            ground_floor: GroundFloor::Shops,
            shutters: SeenShutters::Absent,
            ..HouseLook::default()
        }));
        assert_eq!(on_the_street(&city, Surface::Door), []);
        // Six shop windows on the ground, six windows on each floor above.
        assert_eq!(on_the_street(&city, Surface::Window).len(), 12);
        let panes: Vec<f32> = on_the_street(&city, Surface::Glass)
            .into_iter()
            .map(|(middle, _)| middle)
            .collect();
        let bay = (30.0 - 2.0 * END_MARGIN) / 6.0;
        for index in 0..6 {
            let axis = END_MARGIN + (index as f32 + 0.5) * bay;
            assert!(
                panes.iter().any(|middle| (middle - axis).abs() < 0.01),
                "axis {index}: {panes:?}"
            );
        }
        // With the door where nobody said, it is in the middle axis.
        let city = city_of_one_block(Some(HouseLook {
            bays: Some(5),
            ..HouseLook::default()
        }));
        let leaves = on_the_street(&city, Surface::Door);
        let middle = f32::midpoint(leaves[0].0, leaves[1].0);
        assert!((middle - 15.0).abs() < 0.01, "{leaves:?}");
    }

    #[test]
    fn the_dressing_of_a_front_is_what_somebody_saw_of_it() {
        use rimini_domain::lot::{Feature, HouseLook};
        let style = |feature: Feature| {
            let city = city_of_one_block(Some(HouseLook {
                courses: feature,
                surrounds: feature,
                plinth: feature,
                ..HouseLook::default()
            }));
            Style::of(&city.buildings()[0])
        };
        let (bare, dressed) = (style(Feature::Absent), style(Feature::Present));
        assert!(!bare.courses && !bare.surround && !bare.plinth);
        assert!(dressed.courses && dressed.surround && dressed.plinth);
        // Nothing said: the dice, as for a house nobody described.
        let rolled = Style::of(&city_of_one_block(None).buildings()[0]);
        let unknown = style(Feature::Unknown);
        assert_eq!(
            (unknown.courses, unknown.surround, unknown.plinth),
            (rolled.courses, rolled.surround, rolled.plinth)
        );
        // String courses are stone on the wall: with them there is more of it.
        let stone = |feature: Feature| {
            let city = city_of_one_block(Some(HouseLook {
                courses: feature,
                surrounds: Feature::Absent,
                shutters: SeenShutters::Absent,
                bays: Some(5),
                ..HouseLook::default()
            }));
            let house = &city.buildings()[0];
            let mut chunk = Chunk::default();
            walls(&city, house, &Style::of(house), &mut chunk);
            chunk
                .pieces()
                .filter(|(_, matter, _)| *matter == Matter::Stone)
                .map(|(_, _, mesh)| mesh.triangle_count())
                .sum::<usize>()
        };
        assert!(stone(Feature::Present) > stone(Feature::Absent));
    }

    #[test]
    fn frames_sills_and_cornices_are_smooth_stone_not_pieces_of_a_wall_of_blocks() {
        let city = city_of_one_block(Some(HouseLook {
            courses: Feature::Present,
            surrounds: Feature::Present,
            shutters: SeenShutters::Absent,
            bays: Some(5),
            ..HouseLook::default()
        }));
        let house = &city.buildings()[0];
        let mut chunk = Chunk::default();
        walls(&city, house, &Style::of(house), &mut chunk);
        // The scanned stone repeats every three metres, joints a hand deep
        // and all: none of it is on a front of plaster.
        assert!(Surface::Stone.tile_metres() > 2.0);
        let mut smooth = 0;
        for (surface, matter, mesh) in chunk.pieces() {
            assert_ne!(surface, Surface::Stone, "rough blocks in the trim");
            if matter == Matter::Stone {
                assert_eq!(surface, DRESSED);
                assert!(surface.coloured_by_geometry());
                smooth += mesh.triangle_count();
                // As dark as the scanned stone is, not white like the plaster.
                assert!(mesh.colours.iter().all(|colour| colour[0] < 0.6));
            }
        }
        assert!(smooth > 100, "{smooth}");
    }

    #[test]
    fn floors_fill_the_wall_from_base_to_eaves() {
        let city = city();
        for building in city.buildings() {
            let floors = floors_of(building);
            assert_eq!(floors.len(), usize::from(building.levels()));
            assert!((floors[0].0 - building.base()).abs() < 1e-5);
            assert!((floors[floors.len() - 1].1 - building.eaves()).abs() < 1e-5);
            assert!(
                floors
                    .windows(2)
                    .all(|pair| (pair[0].1 - pair[1].0).abs() < 1e-4 && pair[0].1 > pair[0].0)
            );
        }
    }
}
