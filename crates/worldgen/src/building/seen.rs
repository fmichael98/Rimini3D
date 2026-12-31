//! The walls of a house as somebody saw them, opening by opening.
//!
//! Where a wall was looked at ([`SeenWalls`]), nothing in it is left to the
//! dice: the openings are where they were measured, closed as they were
//! seen, with their frames, bands, hoods and grates; the plinth and the
//! string courses are at their height. A wall of the same house that nobody
//! saw is a plain one.

use glam::{Vec2, Vec3};
use rimini_domain::city::{Building, Colour};
use rimini_domain::colonnade::Colonnade;
use rimini_domain::hung::{BlindArch, Hung};
use rimini_domain::lot::{Feature, Lot};
use rimini_domain::seen::{
    Frame, Grate, Head, Leaves, OpeningKind, OpeningSpec, Quoins, SeenWalls, Side,
};

use super::balcony::balcony;
use super::blind_arch::{deep_arch, hollow};
use super::great_cornice::{cross, great_cornice};
use super::relief::relief;
use super::{DOOR_DEPTH, Painter, Run, Style, WINDOW_DEPTH, WallPlane, hung};
use super::{closed, dressing};
use crate::mesh::{Surface, Tint, shade, tint};

/// How far a flat frame and a band stand out of the wall.
const FLAT: f32 = 0.018;
/// See [`FLAT`]: the band under the eaves.
const CORNICE: f32 = 0.1;
/// How wide a flat frame around an opening is, in metres.
const FRAME: f32 = 0.13;
/// How far out of the wall a frame that somebody measured stands: it is of
/// blocks, not of paint.
const BLOCKS: f32 = 0.05;
/// The band over a window: how far from its head it starts and ends, and
/// how far past its sides it goes, in metres.
const BAND: (f32, f32, f32) = (0.02, 0.47, 0.04);
/// The hood over a window: how high it is, how far past the sides of the
/// window and out of the wall it goes, in metres.
const HOOD: (f32, f32, f32) = (0.17, 0.32, 0.22);
/// The same of painted plaster, over a frame somebody measured: how high, how
/// far past the frame, how far out; and the plain wall between the two.
const PAINTED_HOOD: (f32, f32, f32) = (0.16, 0.12, 0.2);
/// See [`PAINTED_HOOD`].
const FRIEZE: f32 = 0.12;
/// The bars of a grate: how thick, how far apart, how far out of the wall.
const BARS: (f32, f32, f32) = (0.016, 0.12, 0.05);
/// How far apart the flat bars that hold a grate together are.
const TIES: f32 = 0.55;
/// How deep a recess with nothing in it is, one with a relief at its back,
/// and a roller shutter of metal in its opening, in metres.
const NICHE: f32 = 0.2;
/// See [`NICHE`].
const RELIEF: f32 = 0.24;
/// See [`NICHE`].
const ROLLER: f32 = 0.16;
/// A pane with nothing lit behind it.
const DARK_GLASS: Tint = [0.05, 0.055, 0.06, 1.0];
/// How deep the little door of a meter sits in the wall, in metres.
const FLUSH: f32 = 0.035;
/// A ring of bricks over a door: how wide, how far out of the wall.
const RING: (f32, f32) = (0.24, 0.025);
/// Bricks nobody saw the colour of.
const BRICKS: Tint = [0.27, 0.145, 0.1, 1.0];
/// How high the crest of a wrought grate goes over the window.
const CREST: f32 = 0.45;
/// How much of its width a low arch rises.
const ARCH_RISE: f32 = 0.22;
/// A window from floor to ceiling: how deep it sits in the wall, and which
/// share of its height the pane at the foot and the leaves reach.
const GLAZED: (f32, f32, f32) = (0.34, 0.31, 0.75);
/// The pale metal of its frame.
const FRAME_OF_METAL: Tint = [0.5, 0.5, 0.49, 1.0];
/// A covered terrace: how deep it is, how wide its shutters are.
const LOGGIA: (f32, f32) = (1.1, 1.15);
/// The railing at the foot of a window that goes down to the floor.
const LOW_RAIL: f32 = 0.95;
/// The blocks at a corner: how high, how much of the width the short ones
/// have, how far they stand out.
const QUOIN: (f32, f32, f32) = (0.42, 0.68, 0.045);
/// The blocks around a great door: how high, how wide the long and the short
/// ones are, how far they stand out.
const RUSTIC: (f32, f32, f32, f32) = (0.48, 0.95, 0.7, 0.14);
/// The wall kept between an opening and the end of its stretch of wall.
const EDGE: f32 = 0.02;
/// A window at least this wide has a casement for every metre or so.
const STRIP: f32 = 1.8;
/// A roller blind of pale slats.
pub(super) const BLIND: Tint = [0.76, 0.77, 0.75, 1.0];
/// Wrought iron, and the dark frame of a shop.
const IRON: Tint = [0.05, 0.05, 0.055, 1.0];
/// Trim nobody saw the colour of.
const TRIM: Tint = [0.84, 0.82, 0.77, 1.0];

/// An opening where it falls on a stretch of wall; with nothing in it, where
/// a portico leaves the wall open.
pub(super) struct Placed<'a> {
    pub(super) x: (f32, f32),
    pub(super) y: (f32, f32),
    pub(super) seen: Option<&'a OpeningSpec>,
}

/// A stretch of wall as part of the side of the house it is on: how far
/// along that side it starts and ends.
struct Stretch {
    side: Side,
    start: f32,
    end: f32,
}

impl Stretch {
    /// The side a run is part of; `None` for a wall that only looks the same
    /// way, around a courtyard.
    fn of(run: &Run, building: &Building, lot: &Lot) -> Option<Self> {
        let side = lot.side(Vec2::new(run.direction.y, -run.direction.x));
        let point = |at: f32| {
            let point = run.plane.origin + run.plane.along * at;
            Vec2::new(point.x, -point.z)
        };
        let (from, to) = (point(run.from), point(run.to));
        // A front that goes round is built whole, in its place.
        if side == Side::Front && lot.look().curved {
            return None;
        }
        let corners = building.outline().points();
        lot.is_on(side, from.midpoint(to), corners).then(|| Self {
            side,
            start: lot.reach(side, from),
            end: lot.reach(side, to),
        })
    }

    fn way(&self) -> f32 {
        if self.end >= self.start { 1.0 } else { -1.0 }
    }

    fn holds(&self, at: f32) -> bool {
        (self.start.min(self.end)..self.start.max(self.end)).contains(&at)
    }

    /// Where on the run something `half` metres to each side of `axis` is.
    fn place(&self, run: &Run, axis: f32, half: f32) -> (f32, f32) {
        let middle = run.from + (axis - self.start) * self.way();
        (middle - half, middle + half)
    }
}

/// The openings of the side a run is part of that fall on it.
fn placed<'a>(
    run: &Run,
    base: f32,
    stretch: &Stretch,
    openings: &'a [OpeningSpec],
) -> Vec<Placed<'a>> {
    openings
        .iter()
        .filter(|opening| stretch.holds(opening.axis))
        .map(|opening| {
            let (from, to) = stretch.place(run, opening.axis, opening.width * 0.5);
            Placed {
                x: (from.max(run.from + EDGE), to.min(run.to - EDGE)),
                y: (base + opening.heights.0.max(0.0), base + opening.heights.1),
                seen: Some(opening),
            }
        })
        .filter(|placed| placed.x.1 - placed.x.0 > EDGE && placed.y.1 - placed.y.0 > EDGE)
        .collect()
}

/// Where the portico of the house leaves a run open.
fn left_open(run: &Run, base: f32, portico: &Colonnade) -> Vec<Placed<'static>> {
    let along = |point: Vec2| {
        let from = run.plane.origin;
        let (x, z) = (point.x - from.x, -point.y - from.z);
        let off = (x * run.plane.normal.x + z * run.plane.normal.z).abs();
        (off < rimini_domain::floor::ON_THE_WALL)
            .then_some(x * run.plane.along.x + z * run.plane.along.z)
    };
    portico
        .open()
        .into_iter()
        .filter_map(|(a, b, top)| {
            let (a, b) = (along(a)?, along(b)?);
            let x = (a.min(b).max(run.from), a.max(b).min(run.to));
            // Not a hair of wall beside a corner pier.
            let snap = |at: f32, end: f32| if (at - end).abs() < 0.1 { end } else { at };
            let x = (snap(x.0, run.from), snap(x.1, run.to));
            (x.1 - x.0 > EDGE).then_some(Placed {
                x,
                y: (base, base + top),
                seen: None,
            })
        })
        .collect()
}

/// What shows of the portico of a house where the house next door stands
/// against it: nothing but the beam, over whoever walks from one to the
/// other.
pub(super) fn party_wall(painter: &mut Painter, run: &Run, building: &Building) {
    let Some(portico) = building.seen().and_then(|(_, seen)| seen.portico()) else {
        return;
    };
    let height = building.base() + portico.height();
    for hole in left_open(run, building.base(), portico) {
        if hole.y.1 > height + EDGE {
            super::piers::beam_end(painter, &run.plane, hole.x, (height, hole.y.1));
        }
    }
}

/// The style of a house whose walls somebody saw.
fn as_seen(style: &Style, seen: &SeenWalls, side: Option<Side>) -> Style {
    let plinth = (seen.plinth(side)).and_then(|(_, colour)| colour.map(tint));
    Style {
        plinth_tint: plinth.unwrap_or(style.plinth_tint),
        trim_tint: seen.trim().map_or(TRIM, tint),
        ..style.clone()
    }
}

/// Builds a stretch of the wall of a house as it was seen: the whole of it,
/// or what rises over `above`, the top of a lower neighbour.
pub(super) fn wall(
    painter: &mut Painter,
    run: &Run,
    above: Option<f32>,
    building: &Building,
    lot: &Lot,
    seen: &SeenWalls,
) {
    let stretch = Stretch::of(run, building, lot);
    wall_of(painter, run, above, building, seen, stretch);
}

/// The whole of a front that goes round, laid out flat: `run` is as long as
/// the front, from its left end.
pub(super) fn flat_front(painter: &mut Painter, run: &Run, building: &Building, seen: &SeenWalls) {
    let stretch = Stretch {
        side: Side::Front,
        start: run.from,
        end: run.to,
    };
    wall_of(painter, run, None, building, seen, Some(stretch));
}

/// See [`wall`]: `stretch` is the part of a side of the house the run is.
fn wall_of(
    painter: &mut Painter,
    run: &Run,
    above: Option<f32>,
    building: &Building,
    seen: &SeenWalls,
    stretch: Option<Stretch>,
) {
    let side = stretch.as_ref().map(|stretch| stretch.side);
    let style = as_seen(painter.style, seen, side);
    let (base, eaves) = (building.base(), building.eaves());
    let mut hand = Hand {
        painter: Painter {
            style: &style,
            chunk: &mut *painter.chunk,
            rng: painter.rng.clone(),
            plinth_top: seen.plinth(side).map(|(height, _)| base + height),
        },
        plane: run.plane,
    };
    let mut openings = stretch.as_ref().map_or_else(Vec::new, |stretch| {
        placed(run, base, stretch, seen.on(stretch.side))
    });
    if let Some(portico) = seen.portico() {
        openings.extend(left_open(run, base, portico));
    }
    let bottom = above.map_or(base, |top| top.max(base));
    // What the neighbour hides, even in part, is not there.
    openings.retain(|opening| above.is_none() || opening.y.0 >= bottom);
    let arches = stretch
        .as_ref()
        .map_or_else(Vec::new, |stretch| deep_arches(run, stretch, seen));
    // What is in a deep arch is in the stone at its back.
    let mut recessed: Vec<Vec<Placed>> = Vec::new();
    for (x, arch) in &arches {
        let (across, upright) = hollow(*x, base, arch);
        let (mut within, without): (Vec<_>, Vec<_>) =
            openings.into_iter().partition(|opening: &Placed| {
                let middle = f32::midpoint(opening.x.0, opening.x.1);
                (across.0..across.1).contains(&middle) && opening.y.1 <= upright.1
            });
        within.sort_by(|a, b| a.y.0.total_cmp(&b.y.0));
        recessed.push(within);
        openings = without;
        openings.push(Placed {
            x: across,
            y: upright,
            seen: None,
        });
    }
    openings.sort_by(|a, b| a.y.0.total_cmp(&b.y.0));
    let shows = |from: f32| above.is_none() || base + from >= bottom;
    let whole = (run.from, run.to);
    hand.body(whole, (bottom, eaves), &openings);
    for opening in &openings {
        hand.opening(opening);
    }
    for ((x, arch), within) in arches.iter().zip(&recessed) {
        deep_arch(&mut hand.painter, &run.plane, *x, base, arch, within);
    }
    if let Some(stretch) = &stretch {
        // What hangs on the wall, clear of what the neighbour hides.
        for thing in seen.hung(stretch.side) {
            let (from, to) = thing.span();
            let (axis, half) = (f32::midpoint(from, to), (to - from) * 0.5);
            if shows(thing.foot()) && stretch.holds(axis) {
                let x = stretch.place(run, axis, half);
                let x = (x.0.max(run.from), x.1.min(run.to).max(x.0.max(run.from)));
                let chunk = &mut *hand.painter.chunk;
                hung::hang(building, &run.plane, x, thing, &openings, chunk);
            }
        }
    }
    for course in seen.courses() {
        let (from, to) = course.heights;
        if !shows(from) {
            continue;
        }
        hand.ledge(whole, (base + from, base + to), course.out);
    }
    if let Some(height) = seen.cornice() {
        hand.ledge(whole, (eaves - height, eaves), CORNICE);
    }
    let trim = hand.painter.style.trim_tint;
    hand.crowned(run, building, seen, side);
    if let Some(brackets) = seen.brackets() {
        dressing::brackets(&run.plane, whole, eaves, brackets, trim, hand.painter.chunk);
    }
    if let Some(stretch) = stretch {
        hand.standing_out(run, base, seen, &stretch, &shows);
    }
}

/// The deep arches of a side that fall on a run, with where they are on it.
fn deep_arches<'a>(
    run: &Run,
    stretch: &Stretch,
    seen: &'a SeenWalls,
) -> Vec<((f32, f32), &'a BlindArch)> {
    seen.hung(stretch.side)
        .filter_map(|thing| match thing {
            Hung::Arch(arch) if arch.deep.is_some() && stretch.holds(arch.axis) => {
                Some((stretch.place(run, arch.axis, arch.width * 0.5), arch))
            }
            _ => None,
        })
        .collect()
}

/// The stone at the back of a deep arch: a wall like any other, `x` along
/// `plane` and `y` up, with the openings that are in it.
pub(super) fn stone_wall(
    painter: &mut Painter,
    plane: WallPlane,
    (x, y): ((f32, f32), (f32, f32)),
    openings: &[Placed],
) {
    let mut hand = Hand {
        painter: Painter {
            style: painter.style,
            chunk: &mut *painter.chunk,
            rng: painter.rng.clone(),
            plinth_top: None,
        },
        plane,
    };
    hand.body(x, y, openings);
    for opening in openings {
        hand.opening(opening);
    }
}

/// The wall at the back of a portico: `x` along `plane`, `y` from its floor
/// to its ceiling, with what somebody saw in it. `place` turns the measure
/// along the side of the house into one along the plane.
pub(super) fn inner_wall(
    painter: &mut Painter,
    plane: WallPlane,
    (x, y): ((f32, f32), (f32, f32)),
    openings: &[OpeningSpec],
    place: &dyn Fn(f32) -> f32,
) {
    let mut placed: Vec<Placed> = openings
        .iter()
        .map(|opening| {
            let (from, to) = opening.span();
            let (a, b) = (place(from), place(to));
            Placed {
                x: (a.min(b).max(x.0 + EDGE), a.max(b).min(x.1 - EDGE)),
                y: (opening.heights.0.max(y.0), opening.heights.1.min(y.1)),
                seen: Some(opening),
            }
        })
        .filter(|placed| placed.x.1 - placed.x.0 > EDGE && placed.y.1 - placed.y.0 > EDGE)
        .collect();
    placed.sort_by(|a, b| a.y.0.total_cmp(&b.y.0));
    let mut hand = Hand {
        painter: Painter {
            style: painter.style,
            chunk: &mut *painter.chunk,
            rng: painter.rng.clone(),
            plinth_top: None,
        },
        plane,
    };
    hand.body(x, y, &placed);
    for opening in &placed {
        hand.opening(opening);
    }
}

/// Whoever builds a stretch of wall.
struct Hand<'a> {
    painter: Painter<'a>,
    plane: WallPlane,
}

impl Hand<'_> {
    /// The great cornice over a stretch of wall and, on the front gable, its
    /// cross.
    fn crowned(&mut self, run: &Run, building: &Building, seen: &SeenWalls, side: Option<Side>) {
        let at_an_end = matches!(side, Some(Side::Front | Side::Back));
        let shows = |lot: &Lot| lot.look().gable == Feature::Present;
        let gable = at_an_end && building.lot().is_some_and(shows);
        let rise = building.roof_height().filter(|_| gable);
        let trim = self.painter.style.trim_tint;
        let chunk = &mut *self.painter.chunk;
        if let Some(crown) = seen.crown() {
            great_cornice(building, run, crown, rise, trim, chunk);
        }
        if let Some((sign, rise)) = seen.cross().zip(rise)
            && side == Some(Side::Front)
        {
            let tip = (f32::midpoint(run.from, run.to), building.eaves() + rise);
            cross(&run.plane, tip, sign, chunk);
        }
    }

    /// What stands out of a stretch of wall once it is there: its pilasters,
    /// its balconies, the blocks at its corners. `shows` tells what the
    /// neighbour leaves in sight, from how high it starts.
    fn standing_out(
        &mut self,
        run: &Run,
        base: f32,
        seen: &SeenWalls,
        stretch: &Stretch,
        shows: &dyn Fn(f32) -> bool,
    ) {
        let style = self.painter.style;
        let trim = style.trim_tint;
        for strip in seen.lesenes(stretch.side) {
            if stretch.holds(strip.axis) && shows(strip.heights.0) {
                let x = stretch.place(run, strip.axis, strip.width * 0.5);
                let y = (base + strip.heights.0, base + strip.heights.1);
                let chunk = &mut *self.painter.chunk;
                match strip.plain {
                    Some(out) => {
                        let of = (style.wall, style.wall_tint);
                        let x = (x.0.max(run.from), x.1.min(run.to));
                        dressing::strip_of_wall(&run.plane, of, x, y, out, chunk);
                    }
                    None => dressing::lesene(&run.plane, x, y, trim, chunk),
                }
            }
        }
        for hung in seen.balconies(stretch.side) {
            if stretch.holds(hung.axis) && shows(hung.floor) {
                let x = stretch.place(run, hung.axis, hung.width * 0.5);
                balcony(
                    &run.plane,
                    x,
                    base + hung.floor,
                    hung,
                    trim,
                    self.painter.chunk,
                );
            }
        }
        if let Some(quoins) = seen
            .quoins()
            .filter(|quoins| seen.saw(stretch.side) && shows(quoins.heights.0))
        {
            self.quoins((run.from, run.to), base, quoins);
        }
    }

    /// A flat rectangle in front of the wall (or behind its face).
    fn flat(&mut self, surface: Surface, x: (f32, f32), y: (f32, f32), out: f32, colour: Tint) {
        let mesh = self.painter.chunk.surface(surface);
        self.plane
            .rect(mesh, surface.tile_metres(), x, y, out, colour);
    }

    /// A band of trim that stands out of the wall.
    fn ledge(&mut self, x: (f32, f32), y: (f32, f32), out: f32) {
        let surface = Surface::Plaster;
        let colour = self.painter.style.trim_tint;
        let mesh = self.painter.chunk.surface(surface);
        self.plane
            .ledge(mesh, surface.tile_metres(), x, y, out, colour);
    }

    /// The wall around its openings, column by column.
    fn body(&mut self, (from, to): (f32, f32), (bottom, top): (f32, f32), openings: &[Placed]) {
        let mut cuts = vec![from, to];
        cuts.extend(
            openings
                .iter()
                .flat_map(|opening| [opening.x.0, opening.x.1]),
        );
        cuts.sort_by(f32::total_cmp);
        cuts.dedup_by(|a, b| (*a - *b).abs() < 1e-3);
        for column in cuts.windows(2) {
            let (x, middle) = ((column[0], column[1]), f32::midpoint(column[0], column[1]));
            let mut from = bottom;
            for opening in openings {
                if (opening.x.0..opening.x.1).contains(&middle) {
                    self.painter.wall(&self.plane, x, (from, opening.y.0));
                    from = opening.y.1;
                }
            }
            self.painter.wall(&self.plane, x, (from, top));
        }
    }

    /// An opening with all there is in it, around it and in front of it.
    fn opening(&mut self, opening: &Placed) {
        let (x, y) = (opening.x, opening.y);
        let Some(seen) = opening.seen else { return };
        let usual = match seen.kind {
            // A little door of metal, over the meters: flush with the wall.
            OpeningKind::Hatch if seen.colour.is_some() => FLUSH,
            OpeningKind::Window => WINDOW_DEPTH,
            OpeningKind::Door | OpeningKind::Shop | OpeningKind::Hatch => DOOR_DEPTH,
            OpeningKind::Glazed => GLAZED.0,
            OpeningKind::Loggia => LOGGIA.0,
            OpeningKind::Niche => NICHE,
            OpeningKind::Relief => RELIEF,
            OpeningKind::Roller => ROLLER,
        };
        let depth = seen.depth.unwrap_or(usual);
        self.jambs(x, y, depth, seen.head);
        match seen.kind {
            OpeningKind::Window => self.window(x, y, depth, seen),
            OpeningKind::Door => {
                let y = self.under_the_rays(x, y, depth, seen);
                self.door(x, y, depth, seen);
            }
            OpeningKind::Shop => {
                let y = self.under_the_rays(x, y, depth, seen);
                self.shop(x, y, depth, seen.colour);
            }
            OpeningKind::Roller => {
                let mut hand = closed::Shop::new(&self.plane, self.painter.chunk);
                hand.roller(x, y, depth, seen);
            }
            OpeningKind::Niche => {
                let style = self.painter.style;
                let (back, shown) = match seen.colour {
                    // A panel plastered in a wall of brick.
                    Some(colour) => (Surface::Plaster, tint(colour)),
                    None => (style.wall, shade(style.wall_tint, 0.97)),
                };
                self.flat(back, x, y, -depth, shown);
            }
            OpeningKind::Relief => {
                let ground = seen.colour.map_or(self.painter.style.wall_tint, tint);
                self.flat(Surface::Marble, x, y, -depth, shade(ground, 0.94));
                let (foot, half) = (Vec2::new(f32::midpoint(x.0, x.1), y.0), (x.1 - x.0) * 0.5);
                relief(&self.plane, foot, half, -depth, ground, self.painter.chunk);
            }
            OpeningKind::Hatch => match seen.colour {
                Some(colour) => self.flat(Surface::Metal, x, y, -depth, tint(colour)),
                None => self.flat(Surface::Glass, x, y, -depth, [0.03, 0.03, 0.03, 1.0]),
            },
            OpeningKind::Glazed => self.glazed(x, y),
            OpeningKind::Loggia => self.loggia(x, y),
        }
        if seen.frame == Frame::Rusticated {
            self.rustic(x, y);
        }
        match seen.head {
            Head::Flat => {}
            Head::LowArch => self.low_arch(x, y.1),
            Head::Round | Head::Circle => {
                let (surface, colour) = (self.painter.style.wall, self.painter.style.wall_tint);
                let mesh = self.painter.chunk.surface(surface);
                let tile = surface.tile_metres();
                dressing::round_head(&self.plane, mesh, x, y.1, tile, colour);
                if seen.head == Head::Circle {
                    dressing::round_foot(&self.plane, mesh, x, y.0, tile, colour);
                }
            }
        }
        self.around(x, y, seen);
        match seen.grate {
            Grate::Absent => {}
            // One sees through the shutter itself: nothing stands before it.
            _ if seen.kind == OpeningKind::Roller => {}
            Grate::Bars => self.grate(x, y, seen.head),
            Grate::Crested => {
                self.grate(x, y, seen.head);
                self.crest(x, y.1);
            }
            Grate::Rail => self.railing(x, (y.0, (y.0 + LOW_RAIL).min(y.1)), 0.04, IRON),
        }
    }

    /// The inner sides of an opening: straight, or round where its head is.
    fn jambs(&mut self, x: (f32, f32), y: (f32, f32), depth: f32, head: Head) {
        let (surface, colour) = (self.painter.style.wall, self.painter.style.wall_tint);
        let (tile, shaded) = (surface.tile_metres(), shade(colour, 0.9));
        let mesh = self.painter.chunk.surface(surface);
        match head {
            Head::Flat | Head::LowArch => self.plane.reveals(mesh, tile, x, y, depth, shaded),
            Head::Round | Head::Circle => {
                let whole = head == Head::Circle;
                dressing::arched_reveals(&self.plane, mesh, (x, y), depth, whole, tile, shaded);
            }
        }
    }

    /// The glass in the round head of an opening, with its rays of iron; what
    /// is left under it for the door or the shop. The whole of it where there
    /// are no rays.
    fn under_the_rays(
        &mut self,
        x: (f32, f32),
        y: (f32, f32),
        depth: f32,
        seen: &OpeningSpec,
    ) -> (f32, f32) {
        if !seen.rayed || seen.head != Head::Round {
            return y;
        }
        let half = (x.1 - x.0) * 0.5;
        let spring = (y.1 - half).max(y.0);
        self.flat(Surface::Glass, x, (spring, y.1), -depth, DARK_GLASS);
        let mesh = self.painter.chunk.surface(Surface::Metal);
        let middle = Vec2::new(f32::midpoint(x.0, x.1), spring);
        dressing::rays(&self.plane, mesh, middle, half, (false, 0.05 - depth), IRON);
        // The bar the door ends at.
        self.flat(
            Surface::Metal,
            x,
            (spring - 0.05, spring),
            0.03 - depth,
            IRON,
        );
        (y.0, spring - 0.05)
    }

    /// What closes a window, and the sill it stands on.
    fn window(&mut self, x: (f32, f32), y: (f32, f32), depth: f32, seen: &OpeningSpec) {
        if seen.rayed {
            let half = (x.1 - x.0) * 0.5;
            let whole = seen.head == Head::Circle;
            // Stained glass from the street is dull: a dark sheet of many
            // little panes that mirrors nothing.
            let (sheet, glass) = match seen.colour {
                Some(colour) if whole => (Surface::Plaster, tint(colour)),
                Some(colour) => (Surface::Glass, tint(colour)),
                None => (Surface::Glass, DARK_GLASS),
            };
            self.flat(sheet, x, y, -depth, glass);
            let mesh = self.painter.chunk.surface(Surface::Metal);
            let middle = Vec2::new(f32::midpoint(x.0, x.1), y.1 - half);
            dressing::rays(&self.plane, mesh, middle, half, (whole, 0.03 - depth), IRON);
            return;
        }
        let (style, leaves) = (self.painter.style, seen.leaves);
        let own = seen.colour.map(tint);
        let shutters = own.or(style.shutters).unwrap_or(style.door_tint);
        // With no shutters, the colour somebody saw is that of the frame.
        let frame = match leaves {
            Leaves::Absent => own.unwrap_or(style.frame_tint),
            _ => style.frame_tint,
        };
        let (middle, half) = (f32::midpoint(x.0, x.1), (x.1 - x.0) * 0.5);
        match leaves {
            Leaves::Closed => {
                let mesh = self.painter.chunk.surface(Surface::Shutter);
                self.plane
                    .panel(mesh, (x.0, middle), y, -0.05, shutters, false);
                self.plane
                    .panel(mesh, (middle, x.1), y, -0.05, shutters, true);
            }
            Leaves::Blind if seen.lowered > 0.99 => {
                self.flat(Surface::Shutter, x, y, -0.1, own.unwrap_or(style.blinds));
            }
            Leaves::Absent | Leaves::Open | Leaves::Ajar | Leaves::Awning | Leaves::Blind => {
                // A strip of glass is several casements side by side.
                let wide = x.1 - x.0;
                let casements = if wide < STRIP { 1.0 } else { wide.round() };
                let mesh = self.painter.chunk.surface(Surface::Window);
                for casement in 0..casements as usize {
                    let at = |edge: usize| x.0 + wide * edge as f32 / casements;
                    let pane = (at(casement), at(casement + 1));
                    self.plane.panel(mesh, pane, y, -depth, frame, false);
                }
            }
        }
        let mut before = closed::Shop::new(&self.plane, self.painter.chunk);
        match leaves {
            Leaves::Blind if seen.lowered <= 0.99 => {
                before.blind(x, y, seen.lowered, own.unwrap_or(style.blinds));
            }
            Leaves::Awning => before.pushed_out(x, y, own.unwrap_or(style.blinds)),
            Leaves::Ajar => before.ajar(x, y, shutters),
            _ => {}
        }
        if leaves == Leaves::Open {
            let mesh = self.painter.chunk.surface(Surface::Shutter);
            let (left, right) = (
                (x.0 - half - 0.02, x.0 - 0.02),
                (x.1 + 0.02, x.1 + half + 0.02),
            );
            self.plane.panel(mesh, left, y, 0.045, shutters, true);
            self.plane.panel(mesh, right, y, 0.045, shutters, false);
        }
        self.ledge((x.0 - 0.09, x.1 + 0.09), (y.0 - 0.07, y.0), 0.07);
    }

    /// A door: one leaf if it is narrow, two if it is wide.
    fn door(&mut self, x: (f32, f32), y: (f32, f32), depth: f32, seen: &OpeningSpec) {
        let style = self.painter.style;
        let own = seen.colour.map(tint).or(style.own_door);
        let colour = own.or(style.shutters).unwrap_or(style.door_tint);
        let mesh = self.painter.chunk.surface(Surface::Door);
        if x.1 - x.0 < 1.15 {
            self.plane.panel(mesh, x, y, -depth, colour, false);
        } else {
            let middle = f32::midpoint(x.0, x.1);
            self.plane
                .panel(mesh, (x.0, middle), y, -depth, colour, false);
            self.plane
                .panel(mesh, (middle, x.1), y, -depth, colour, true);
        }
    }

    /// A shop: panes in a dark frame, as many as its width asks, with a
    /// panel at the foot; one of them is the door.
    fn shop(&mut self, x: (f32, f32), y: (f32, f32), depth: f32, own: Option<Colour>) {
        let glass = [0.1, 0.105, 0.11, 1.0];
        let frame = own.map_or(IRON, tint);
        self.flat(Surface::Glass, x, y, -depth, glass);
        let (out, bar) = (-depth + 0.03, 0.08);
        let panes = ((x.1 - x.0) / 1.15).round().max(1.0) as usize;
        for index in 0..=panes {
            let at = x.0 + (x.1 - x.0) * index as f32 / panes as f32;
            let post = ((at - bar * 0.5).max(x.0), (at + bar * 0.5).min(x.1));
            self.flat(Surface::Metal, post, y, out, frame);
        }
        for (from, to) in [(y.0, y.0 + 0.24), (y.1 - bar, y.1)] {
            self.flat(Surface::Metal, x, (from, to), out, frame);
        }
    }

    /// A window from floor to ceiling: a pane at the foot nobody sees
    /// through, two leaves, a pane over them, in a frame of pale metal.
    fn glazed(&mut self, x: (f32, f32), y: (f32, f32)) {
        let (depth, foot, over) = GLAZED;
        let (height, bar) = (y.1 - y.0, 0.07);
        self.flat(Surface::Glass, x, y, -depth, [0.13, 0.14, 0.15, 1.0]);
        let pane = (y.0, y.0 + height * foot);
        self.flat(
            Surface::Glass,
            x,
            pane,
            -depth + 0.01,
            [0.36, 0.42, 0.4, 1.0],
        );
        let out = -depth + 0.03;
        let transom = y.0 + height * over;
        let middle = f32::midpoint(x.0, x.1);
        for (from, to) in [
            (y.0, y.0 + bar),
            (pane.1 - bar * 0.5, pane.1 + bar * 0.5),
            (transom - bar * 0.5, transom + bar * 0.5),
            (y.1 - bar, y.1),
        ] {
            self.flat(Surface::Metal, x, (from, to), out, FRAME_OF_METAL);
        }
        for (post, y) in [
            ((x.0, x.0 + bar), y),
            ((x.1 - bar, x.1), y),
            ((middle - bar * 0.5, middle + bar * 0.5), (pane.1, transom)),
        ] {
            self.flat(Surface::Metal, post, y, out + 0.002, FRAME_OF_METAL);
        }
    }

    /// A covered terrace: at the back, tall shutters side by side.
    fn loggia(&mut self, x: (f32, f32), y: (f32, f32)) {
        let (depth, wide) = LOGGIA;
        let style = self.painter.style;
        let colour = style.shutters.unwrap_or(style.door_tint);
        let leaves = ((x.1 - x.0) / wide).round().max(1.0);
        let mesh = self.painter.chunk.surface(Surface::Shutter);
        let at = |leaf: f32| x.0 + (x.1 - x.0) * leaf / leaves;
        let mut leaf = 0.0;
        while leaf < leaves {
            let across = (at(leaf), at(leaf + 1.0));
            self.plane
                .panel(mesh, across, y, -depth, colour, leaf % 2.0 > 0.5);
            leaf += 1.0;
        }
    }

    /// A railing of upright bars, seen from its two sides.
    fn railing(&mut self, x: (f32, f32), y: (f32, f32), out: f32, colour: Tint) {
        let (thick, apart) = (0.018, 0.115);
        let behind = self.plane.turned(x.0 + x.1);
        let bars = ((x.1 - x.0) / apart).round().max(1.0) as usize;
        let mesh = self.painter.chunk.surface(Surface::Metal);
        let tile = Surface::Metal.tile_metres();
        let mut both = |x: (f32, f32), y: (f32, f32)| {
            self.plane.rect(mesh, tile, x, y, out, colour);
            behind.rect(mesh, tile, x, y, -out, colour);
        };
        for bar in 0..=bars {
            let at = x.0 + (x.1 - x.0) * bar as f32 / bars as f32;
            both((at - thick * 0.5, at + thick * 0.5), y);
        }
        both(x, (y.1 - 0.045, y.1));
        both(x, (y.0 + 0.06, y.0 + 0.09));
    }

    /// A block of pale stone that stands out of the wall.
    fn block(&mut self, x: (f32, f32), y: (f32, f32), out: f32) {
        let (surface, within) = (Surface::Marble, 0.05);
        let trim = self.painter.style.trim_tint;
        let mesh = self.painter.chunk.surface(surface);
        let base = self
            .plane
            .at(f32::midpoint(x.0, x.1), y.0, (out - within) * 0.5);
        let size = Vec3::new(x.1 - x.0, y.1 - y.0, out + within);
        mesh.slab(base, self.plane.along, size, surface.tile_metres(), trim);
    }

    /// The blocks at the two ends of a wall: one long, one short, all as
    /// high; they go round the corner by as much as they stand out.
    fn quoins(&mut self, x: (f32, f32), base: f32, quoins: Quoins) {
        let (from, to) = (base + quoins.heights.0, base + quoins.heights.1);
        let (high, short, out) = QUOIN;
        let courses = ((to - from) / high).round().max(1.0);
        let mut course = 0.0;
        while course < courses {
            let at = |course: f32| from + (to - from) * course / courses;
            let width = quoins.width * if course % 2.0 > 0.5 { short } else { 1.0 };
            let y = (at(course), at(course + 1.0) - 0.02);
            self.block((x.0 - out, x.0 + width), y, out);
            self.block((x.1 - width, x.1 + out), y, out);
            course += 1.0;
        }
    }

    /// The frame of rusticated blocks around a great door.
    fn rustic(&mut self, x: (f32, f32), y: (f32, f32)) {
        let (high, wide, short, out) = RUSTIC;
        let courses = ((y.1 - y.0) / high).round().max(1.0);
        let mut course = 0.0;
        while course < courses {
            let at = |course: f32| y.0 + (y.1 - y.0) * course / courses;
            let band = (at(course), at(course + 1.0) - 0.03);
            let (deep, out) = if course % 2.0 > 0.5 {
                (short, out * 0.6)
            } else {
                (wide, out)
            };
            self.block((x.0 - deep, x.0), band, out);
            self.block((x.1, x.1 + deep), band, out);
            course += 1.0;
        }
        // Wedges over the door, the middle one the furthest out.
        let (from, to) = (x.0 - wide, x.1 + wide);
        for wedge in 0..7_u8 {
            let at = |wedge: f32| from + (to - from) * wedge / 7.0;
            let across = (
                at(f32::from(wedge)) + 0.012,
                at(f32::from(wedge) + 1.0) - 0.012,
            );
            let out = if wedge == 3 { out * 1.5 } else { out };
            self.block(across, (y.1, y.1 + high * 1.3), out);
        }
    }

    /// The wall that comes down at the two sides of a low arch, in front of
    /// the square head of its opening.
    fn low_arch(&mut self, x: (f32, f32), top: f32) {
        const STEPS: usize = 8;
        let (surface, colour) = (self.painter.style.wall, self.painter.style.wall_tint);
        let (half, tile) = ((x.1 - x.0) * 0.5, surface.tile_metres());
        let rise = half * 2.0 * ARCH_RISE;
        // A parabola is within a finger of so low an arch.
        let under = |step: usize| {
            let share = step as f32 / STEPS as f32 * 2.0 - 1.0;
            (x.0 + half * (1.0 + share), top - rise * share * share)
        };
        let mesh = self.painter.chunk.surface(surface);
        for step in 0..STEPS {
            let (a, b) = (under(step), under(step + 1));
            self.plane
                .sloped(mesh, tile, (a.0, b.0), (a.1, b.1), (top, top), colour);
        }
    }

    /// The flat frame, the band and the hood of an opening.
    fn around(&mut self, x: (f32, f32), y: (f32, f32), seen: &OpeningSpec) {
        let trim = self.painter.style.trim_tint;
        if seen.panel > 0.0 {
            self.flat(Surface::Plaster, x, (y.0 - seen.panel, y.0), FLAT, trim);
        }
        let round = matches!(seen.head, Head::Round | Head::Circle);
        let (frame, out) = seen.border.map_or((FRAME, FLAT), |wide| (wide, BLOCKS));
        if seen.frame == Frame::Moulded && seen.head != Head::Circle {
            let outer = (x.0 - frame, x.1 + frame);
            // A round head has its frame going round it.
            let sides = if round {
                (y.0, y.1 - (x.1 - x.0) * 0.5)
            } else {
                y
            };
            for x in [(outer.0, x.0), (x.1, outer.1)] {
                self.flat(Surface::Plaster, x, sides, out, trim);
            }
            if !round {
                self.flat(Surface::Plaster, outer, (y.1, y.1 + frame), out, trim);
            }
        }
        if round && seen.frame != Frame::Plain && seen.frame != Frame::Rusticated {
            let (surface, size, colour) = if seen.frame == Frame::Bricks {
                (Surface::PaleBrick, RING, BRICKS)
            } else {
                (Surface::Plaster, (frame, out), trim)
            };
            let mesh = self.painter.chunk.surface(surface);
            let whole = seen.head == Head::Circle;
            let tile = surface.tile_metres();
            dressing::ring(&self.plane, mesh, (x, y.1), size, whole, tile, colour);
        }
        let mut top = y.1
            + if seen.frame == Frame::Moulded && !round {
                frame
            } else {
                0.0
            };
        if seen.banded {
            let (from, to, past) = BAND;
            let across = (x.0 - past, x.1 + past);
            self.flat(Surface::Plaster, across, (top + from, top + to), FLAT, trim);
            top += to;
        }
        if let Some(wide) = seen.border.filter(|_| seen.hooded) {
            // Of the same plaster as the frame somebody measured: it goes a
            // hand past it.
            let (height, more, out) = PAINTED_HOOD;
            let mesh = self.painter.chunk.surface(Surface::Plaster);
            let tile = Surface::Plaster.tile_metres();
            let middle = f32::midpoint(x.0, x.1);
            let across = x.1 - x.0 + wide * 2.0;
            let top = top + FRIEZE;
            for (low, high, past, out) in [(0.0, 0.5, more * 0.5, out * 0.6), (0.5, 1.0, more, out)]
            {
                let foot = self.plane.at(middle, top + height * low, out * 0.5);
                let size = Vec3::new(across + past * 2.0, height * (high - low), out);
                mesh.slab(foot, self.plane.along, size, tile, trim);
            }
        } else if seen.hooded {
            let (height, past, out) = HOOD;
            let across = (x.0 - past, x.1 + past);
            // Grey stone, weathered: a slab on a narrower moulding.
            let mesh = self.painter.chunk.surface(Surface::Stone);
            let (tile, grey) = (Surface::Stone.tile_metres(), shade(trim, 0.72));
            let split = top + height * 0.45;
            let narrower = (across.0 + 0.08, across.1 - 0.08);
            self.plane
                .ledge(mesh, tile, narrower, (top, split), out * 0.5, grey);
            self.plane
                .ledge(mesh, tile, across, (split, top + height), out, grey);
        }
    }

    /// The bars in front of an opening, and what ties them together.
    fn grate(&mut self, x: (f32, f32), y: (f32, f32), head: Head) {
        let (thick, apart, out) = BARS;
        let (middle, half) = (f32::midpoint(x.0, x.1), (x.1 - x.0) * 0.5);
        // Under a round head each bar goes up to the arch, no further.
        let top = |at: f32| match head {
            Head::Round => {
                let off = (at - middle).abs().min(half);
                y.1 - half + (half * half - off * off).sqrt()
            }
            _ => y.1,
        };
        let bars = ((x.1 - x.0) / apart).round().max(1.0) as usize;
        for bar in 0..=bars {
            let at = x.0 + (x.1 - x.0) * bar as f32 / bars as f32;
            let across = (at - thick * 0.5, at + thick * 0.5);
            self.flat(Surface::Metal, across, (y.0, top(at)), out, IRON);
        }
        let y = (y.0, if head == Head::Round { y.1 - half } else { y.1 });
        let ties = ((y.1 - y.0) / TIES).round().max(1.0) as usize;
        for tie in 0..=ties {
            let at = y.0 + (y.1 - y.0) * tie as f32 / ties as f32;
            self.flat(
                Surface::Metal,
                x,
                (at - thick, at + thick),
                out + 0.002,
                IRON,
            );
        }
    }

    /// The crest of a wrought grate: two slopes up to a point, and what
    /// fills them.
    fn crest(&mut self, x: (f32, f32), top: f32) {
        let middle = f32::midpoint(x.0, x.1);
        let mesh = self.painter.chunk.surface(Surface::Metal);
        let (tile, out) = (Surface::Metal.tile_metres(), BARS.2);
        // A plane as far in front of the wall as the bars are.
        let mut front = self.plane;
        front.origin = front.at(0.0, 0.0, out);
        for (thick, share) in [(0.035, 1.0), (0.02, 0.6), (0.015, 0.3)] {
            let (half, up) = ((x.1 - x.0) * 0.5 * share, CREST * share);
            front.sloped(
                mesh,
                tile,
                (middle - half, middle),
                (top, top + up - thick),
                (top + thick, top + up),
                IRON,
            );
            front.sloped(
                mesh,
                tile,
                (middle, middle + half),
                (top + up - thick, top),
                (top + up, top + thick),
                IRON,
            );
        }
        let spike = (middle - 0.012, middle + 0.012);
        self.flat(Surface::Metal, spike, (top, top + CREST * 1.3), out, IRON);
    }
}

#[cfg(test)]
mod tests {
    use rimini_domain::city::{BuildingKind, BuildingSpec, City, ElementId, WallFinish};
    use rimini_domain::colonnade::{ArmSpec, ColonnadeSpec, End, PierShape};
    use rimini_domain::fixtures;
    use rimini_domain::lot::{HouseLook, LotSpec};
    use rimini_domain::seen::{BalconySpec, Course, Parapet, SeenWallsSpec};
    use rimini_domain::shape::Polygon;

    use super::super::walls;
    use super::*;
    use crate::mesh::Chunk;

    /// A house 12 m wide and 8 deep standing alone, its front to the south,
    /// with what somebody saw in its walls.
    fn town(seen: SeenWallsSpec) -> City {
        let corners = [(0.0, 0.0), (12.0, 0.0), (12.0, 8.0), (0.0, 8.0)]
            .map(|(x, y)| Vec2::new(x, y))
            .to_vec();
        let block = Polygon::new(corners.clone()).expect("a block");
        let front = LotSpec {
            from: Vec2::ZERO,
            to: Vec2::new(12.0, 0.0),
            depth: Some(8.0),
            look: HouseLook::default(),
        };
        let mut spec = BuildingSpec::new(ElementId(5), corners, BuildingKind::House);
        spec.eaves = Some(8.0);
        spec.finish = Some(WallFinish::Plaster);
        spec.wall_colour = Some(Colour([230, 230, 230]));
        spec.lot = Some(Lot::new(front, &block, &[]).expect("a house"));
        spec.seen = Some(seen);
        let mut parts = fixtures::district_parts();
        parts.buildings = vec![Building::new(spec).expect("a building")];
        parts.barriers.clear();
        parts.props.clear();
        parts.monuments.clear();
        City::new(parts).expect("a city")
    }

    fn built(seen: SeenWallsSpec) -> Chunk {
        let city = town(seen);
        let house = &city.buildings()[0];
        let mut chunk = Chunk::default();
        walls(&city, house, &Style::of(house), &mut chunk);
        chunk
    }

    /// How much of a surface looks a way, in m², on the wall that does: not
    /// in the jambs of the openings of the others.
    fn area(chunk: &Chunk, wanted: Surface, way: [f32; 3]) -> f32 {
        let mut area = 0.0;
        let way = Vec3::from_array(way);
        let on_the_wall = way.dot(Vec3::new(12.0, 0.0, 0.0)).max(0.0)
            + way.dot(Vec3::new(0.0, 0.0, -8.0)).max(0.0)
            - 0.3;
        for (_, mesh) in chunk.surfaces().filter(|(surface, _)| *surface == wanted) {
            for face in mesh.indices.chunks(3) {
                let [a, b, c] =
                    [0, 1, 2].map(|corner| Vec3::from_array(mesh.positions[face[corner] as usize]));
                let normal = Vec3::from_array(mesh.normals[face[0] as usize]);
                if normal.dot(way) > 0.99 && a.dot(way) > on_the_wall {
                    area += (b - a).cross(c - a).length() * 0.5;
                }
            }
        }
        area
    }

    const SOUTH: [f32; 3] = [0.0, 0.0, 1.0];
    const EAST: [f32; 3] = [1.0, 0.0, 0.0];
    const NORTH: [f32; 3] = [0.0, 0.0, -1.0];

    fn window(axis: f32, bottom: f32) -> OpeningSpec {
        OpeningSpec::plain(OpeningKind::Window, axis, (bottom, bottom + 1.5), 1.0)
    }

    #[test]
    fn a_downpipe_runs_down_the_wall_and_comes_out_to_the_gutter() {
        use rimini_domain::hung::{Downpipe, Hung};
        let pipe = Hung::Pipe(Downpipe {
            axis: 3.0,
            foot: 0.5,
            head: Some(7.0),
            colour: None,
        });
        let chunk = built(SeenWallsSpec {
            walls: vec![(Side::Front, Vec::new())],
            hung: vec![(Side::Front, pipe)],
            ..SeenWallsSpec::default()
        });
        let iron: Vec<[f32; 3]> = chunk
            .surfaces()
            .filter(|(surface, _)| *surface == Surface::Metal)
            .flat_map(|(_, mesh)| mesh.positions.clone())
            .collect();
        let far = |low: f32, high: f32| {
            iron.iter()
                .filter(|p| (low..=high).contains(&p[1]))
                .map(|p| p[2])
                .fold(0.0, f32::max)
        };
        assert!(far(0.4, 0.6) < 0.2 && far(6.9, 7.1) > 0.5);
        assert!(iron.iter().all(|p| (p[0] - 3.0).abs() < 0.1));
    }

    #[test]
    fn pilasters_and_brackets_stand_out_and_a_round_window_leaves_its_corners() {
        use rimini_domain::seen::{Brackets, Lesene};
        let whole = OpeningSpec {
            head: Head::Circle,
            ..OpeningSpec::plain(OpeningKind::Window, 6.0, (3.0, 5.0), 2.0)
        };
        let chunk = built(SeenWallsSpec {
            walls: vec![(Side::Front, vec![whole])],
            lesenes: vec![(
                Side::Front,
                Lesene {
                    axis: 2.0,
                    heights: (0.0, 7.0),
                    width: 0.6,
                    plain: None,
                },
            )],
            brackets: Some(Brackets {
                apart: 0.6,
                out: 0.5,
                height: 0.3,
            }),
            ..SeenWallsSpec::default()
        });
        let points: Vec<[f32; 3]> = chunk
            .surfaces()
            .filter(|(surface, _)| *surface == Surface::Plaster)
            .flat_map(|(_, mesh)| mesh.positions.clone())
            .collect();
        let out = |low: f32, high: f32, x: (f32, f32)| {
            points
                .iter()
                .filter(|p| (low..=high).contains(&p[1]) && (x.0..=x.1).contains(&p[0]))
                .map(|p| p[2])
                .fold(0.0, f32::max)
        };
        assert!((out(0.0, 0.3, (1.5, 2.5)) - 0.12).abs() < 0.02);
        assert!((out(7.6, 7.75, (0.0, 12.0)) - 0.5).abs() < 0.02);
        // The rim of the window goes round it, above and below its middle.
        for height in [3.0, 5.0] {
            let on_the_axis = points
                .iter()
                .any(|p| (p[0] - 6.0).abs() < 1e-3 && (p[1] - height).abs() < 1e-3);
            assert!(on_the_axis, "{height}");
        }
    }

    #[test]
    fn a_balcony_sticks_out_of_its_wall_at_its_floor_with_its_parapet() {
        let hung = |parapet: Parapet| {
            let balcony = BalconySpec {
                axis: 5.0,
                floor: 4.0,
                width: 4.0,
                out: 1.2,
                parapet,
                rail: None,
                bracketed: false,
            };
            built(SeenWallsSpec {
                walls: vec![(Side::Front, vec![window(3.0, 4.0)])],
                balconies: vec![(Side::Front, balcony)],
                ..SeenWallsSpec::default()
            })
        };
        let bare = built(SeenWallsSpec {
            walls: vec![(Side::Front, vec![window(3.0, 4.0)])],
            ..SeenWallsSpec::default()
        });
        for (parapet, surface) in [
            (Parapet::Railing, Surface::Metal),
            (Parapet::Glass, Surface::Glass),
            (Parapet::Masonry, Surface::Plaster),
        ] {
            let chunk = hung(parapet);
            // South of the house: the front of the balcony, from under its
            // slab to its rail, and nothing past its ends.
            let points: Vec<[f32; 3]> = chunk
                .surfaces()
                .filter(|(kind, _)| *kind == surface)
                .flat_map(|(_, mesh)| mesh.positions.clone())
                .filter(|point| point[2] > 1.0)
                .collect();
            assert!(!points.is_empty(), "{parapet:?}");
            for [x, y, z] in points {
                assert!((2.99..7.01).contains(&x) && z < 1.21, "{x} {z}");
                assert!((3.79..5.01).contains(&y), "{y}");
            }
            let more = chunk.triangle_count() - bare.triangle_count();
            assert!(more < 260, "{parapet:?}: {more} triangles");
        }
    }

    #[test]
    fn a_wall_has_the_openings_somebody_saw_and_nothing_else() {
        let chunk = built(SeenWallsSpec {
            walls: vec![
                (
                    Side::Front,
                    vec![
                        window(3.0, 1.0),
                        window(3.0, 4.5),
                        OpeningSpec::plain(OpeningKind::Door, 8.0, (0.0, 2.2), 1.0),
                    ],
                ),
                (Side::Right, vec![window(6.0, 4.0)]),
            ],
            ..SeenWallsSpec::default()
        });
        // The wall is whole but for its openings.
        let wall = |way| area(&chunk, Surface::Plaster, way);
        let sills = 2.0 * 1.18 * 0.07;
        for (way, whole) in [
            (SOUTH, 12.0 * 8.0 - 2.0 * 1.5 - 2.2 + sills),
            (EAST, 8.0 * 8.0 - 1.5 + sills * 0.5),
            // The back, which nobody saw, is a plain wall.
            (NORTH, 12.0 * 8.0),
        ] {
            let built = wall(way);
            assert!((built - whole).abs() < 0.02, "{way:?}: {built} of {whole}");
        }
        assert!((area(&chunk, Surface::Window, SOUTH) - 3.0).abs() < 1e-3);
        assert!((area(&chunk, Surface::Window, EAST) - 1.5).abs() < 1e-3);
        assert!((area(&chunk, Surface::Door, SOUTH) - 2.2).abs() < 1e-3);
        // The window of the side is six metres from the front.
        let (_, panes) = chunk
            .surfaces()
            .find(|(surface, _)| *surface == Surface::Window)
            .expect("windows");
        let east: Vec<f32> = panes
            .positions
            .iter()
            .filter(|p| p[0] > 11.0)
            .map(|p| -p[2])
            .collect();
        assert_eq!(east.len(), 4);
        assert!(east.iter().all(|y| (y - 6.0).abs() < 0.501));
    }

    #[test]
    fn a_round_door_has_its_ring_of_bricks_and_a_grate_that_stops_at_the_arch() {
        let door = OpeningSpec {
            head: Head::Round,
            frame: Frame::Bricks,
            grate: Grate::Bars,
            ..OpeningSpec::plain(OpeningKind::Door, 6.0, (0.0, 2.6), 1.2)
        };
        let chunk = built(SeenWallsSpec {
            walls: vec![(Side::Front, vec![door])],
            ..SeenWallsSpec::default()
        });
        let points = |wanted: Surface| -> Vec<Vec3> {
            chunk
                .surfaces()
                .filter(|(surface, _)| *surface == wanted)
                .flat_map(|(_, mesh)| mesh.positions.iter().copied().map(Vec3::from))
                .collect()
        };
        // The middle of the arch is 2 m up; the ring goes round it from
        // there, between the edge of the opening and a hand further.
        let from_the_middle = |p: &Vec3| Vec2::new(p.x - 6.0, p.y - 2.0).length();
        let bricks = points(Surface::PaleBrick);
        assert_ne!(bricks, []);
        for point in &bricks {
            assert!(point.y > 2.0 - 1e-3, "{point}");
            let far = from_the_middle(point);
            assert!((0.599..0.6 + RING.0 + 1e-3).contains(&far), "{point}");
        }
        // No bar sticks out over the arch.
        let bars = points(Surface::Metal);
        assert!(bars.iter().any(|p| p.y > 2.5));
        for point in bars.iter().filter(|p| p.y > 2.05) {
            assert!(from_the_middle(point) < 0.6 + BARS.0 * 2.0, "{point}");
        }
    }

    #[test]
    fn an_opening_is_in_its_own_colour_where_somebody_saw_one() {
        let (green, white) = (Colour([20, 120, 60]), Colour([240, 240, 235]));
        let shutters = |colour: Option<Colour>| OpeningSpec {
            leaves: Leaves::Closed,
            colour,
            ..window(3.0, 4.0)
        };
        let hatch = OpeningSpec {
            colour: Some(white),
            ..OpeningSpec::plain(OpeningKind::Hatch, 9.0, (0.4, 0.9), 0.5)
        };
        let chunk = |own: Option<Colour>| {
            built(SeenWallsSpec {
                walls: vec![(Side::Front, vec![shutters(own), hatch])],
                ..SeenWallsSpec::default()
            })
        };
        let has = |chunk: &Chunk, wanted: Surface, colour: Colour| {
            let near = |of: &[f32; 4]| (0..3).all(|c| (of[c] - tint(colour)[c]).abs() < 1e-4);
            chunk
                .surfaces()
                .filter(|(surface, _)| *surface == wanted)
                .any(|(_, mesh)| mesh.colours.iter().any(near))
        };
        let seen = chunk(Some(green));
        assert!(has(&seen, Surface::Shutter, green));
        assert!(!has(&chunk(None), Surface::Shutter, green));
        // The little door of a meter is of painted metal, flush.
        assert!(has(&seen, Surface::Metal, white));
    }

    #[test]
    fn plinth_courses_and_cornice_are_at_their_height_all_around() {
        let red = Colour([200, 10, 10]);
        let chunk = built(SeenWallsSpec {
            walls: vec![(Side::Front, vec![window(3.0, 1.0)])],
            plinth: Some((0.6, Some(red))),
            courses: vec![Course {
                heights: (3.4, 3.6),
                out: 0.05,
            }],
            cornice: Some(0.5),
            trim: Some(Colour([10, 200, 10])),
            ..SeenWallsSpec::default()
        });
        for (colour, low, high) in [
            (tint(red), 0.0, 0.6),
            (tint(Colour([10, 200, 10])), 0.93, 8.0),
        ] {
            let (_, plaster) = chunk
                .surfaces()
                .find(|(surface, _)| *surface == Surface::Plaster)
                .expect("plaster");
            let heights: Vec<f32> = plaster
                .positions
                .iter()
                .zip(&plaster.colours)
                .filter(|(_, tint)| **tint == colour)
                .map(|(p, _)| p[1])
                .collect();
            let (bottom, top) = heights.iter().fold((f32::MAX, f32::MIN), |(low, high), y| {
                (low.min(*y), high.max(*y))
            });
            assert!((bottom - low).abs() < 1e-3, "{bottom}");
            assert!((top - high).abs() < 1e-3, "{top}");
        }
    }

    #[test]
    fn a_front_faced_with_stone_keeps_its_facing_to_itself() {
        let (grey, pale) = (Colour([90, 90, 90]), Colour([220, 214, 201]));
        let chunk = built(SeenWallsSpec {
            walls: vec![(Side::Front, vec![window(3.0, 1.0)])],
            plinth: Some((0.6, Some(grey))),
            plinths: vec![(Side::Front, (3.9, Some(pale)))],
            ..SeenWallsSpec::default()
        });
        let (_, plaster) = chunk
            .surfaces()
            .find(|(surface, _)| *surface == Surface::Plaster)
            .expect("plaster");
        let top = |colour: Colour| {
            let corners = plaster.positions.iter().zip(&plaster.colours);
            let of_it = corners.filter(|(_, tint)| **tint == super::tint(colour));
            of_it.map(|(p, _)| p[1]).fold(f32::NEG_INFINITY, f32::max)
        };
        assert!((top(grey) - 0.6).abs() < 1e-3 && (top(pale) - 3.9).abs() < 1e-3);
    }

    #[test]
    fn grates_blinds_shutters_and_hoods_are_there_where_they_were_seen() {
        let with = |change: &dyn Fn(&mut OpeningSpec)| {
            let mut opening = window(3.0, 1.0);
            change(&mut opening);
            built(SeenWallsSpec {
                walls: vec![(Side::Front, vec![opening])],
                ..SeenWallsSpec::default()
            })
        };
        let of = |chunk: &Chunk, surface| area(chunk, surface, SOUTH);
        let plain = with(&|_| {});
        assert!(of(&plain, Surface::Shutter) < 1e-6 && of(&plain, Surface::Metal) < 1e-6);
        // Two open leaves are as wide as the window, beside it.
        let open = with(&|window| window.leaves = Leaves::Open);
        assert!((of(&open, Surface::Shutter) - 1.5).abs() < 1e-3);
        assert!(of(&open, Surface::Window) > 1.4);
        // Closed, or with its blind down, there is no glass to see.
        for leaves in [Leaves::Closed, Leaves::Blind] {
            let closed = with(&|window| window.leaves = leaves);
            assert!((of(&closed, Surface::Shutter) - 1.5).abs() < 1e-3);
            assert!(of(&closed, Surface::Window) < 1e-6);
        }
        let barred = with(&|window| window.grate = Grate::Bars);
        let crested = with(&|window| window.grate = Grate::Crested);
        assert!(of(&barred, Surface::Metal) > 0.1);
        assert!(of(&crested, Surface::Metal) > of(&barred, Surface::Metal) + 0.02);
        let hooded = with(&|window| {
            window.banded = true;
            window.hooded = true;
        });
        assert!(of(&hooded, Surface::Stone) > 0.2);
        assert!(of(&hooded, Surface::Plaster) > of(&plain, Surface::Plaster) + 0.4);
        // Over a frame somebody measured the hood is painted like it.
        let framed = with(&|window| {
            window.frame = Frame::Moulded;
            window.border = Some(0.2);
        });
        let painted = with(&|window| {
            window.frame = Frame::Moulded;
            window.border = Some(0.2);
            window.hooded = true;
        });
        assert!(of(&painted, Surface::Stone) < 1e-6);
        assert!(of(&painted, Surface::Plaster) > of(&framed, Surface::Plaster) + 0.2);
    }

    #[test]
    fn a_house_on_piers_has_no_wall_between_them_and_one_at_the_back() {
        let pier = ArmSpec {
            piers: vec![0.5, 6.0, 11.5],
            floor: Some(0.3),
            ends: (End::Open, End::Walled),
            ..ArmSpec::along(Side::Front)
        };
        let chunk = built(SeenWallsSpec {
            walls: vec![(Side::Front, vec![window(3.0, 5.5)])],
            portico: Some(ColonnadeSpec {
                height: 4.0,
                beam: 4.5,
                depth: 3.0,
                pier: (0.6, 0.6),
                shape: PierShape::Square,
                springing: None,
                set_back: 0.2,
                stone: None,
                lintel: Some(Colour([10, 10, 200])),
                inside: Some(Colour([200, 10, 10])),
                arms: vec![pier],
            }),
            ..SeenWallsSpec::default()
        });
        // The wall over the beam and the beam a hand behind it, and nothing
        // below.
        let wall = area(&chunk, Surface::Plaster, SOUTH);
        let above = 12.0 * 3.5 - 1.5 + 1.18 * 0.07 + 12.0 * 0.5;
        assert!((wall - above).abs() < 0.05, "{wall} of {above}");
        let of = |colour: Colour, faces: Vec3| {
            let mut found = 0.0;
            for (_, mesh) in chunk.surfaces() {
                for face in mesh.indices.chunks(3) {
                    let at =
                        |corner: usize| Vec3::from_array(mesh.positions[face[corner] as usize]);
                    let same = mesh.colours[face[0] as usize] == tint(colour);
                    let normal = Vec3::from_array(mesh.normals[face[0] as usize]);
                    if same && normal.dot(faces) > 0.99 {
                        found += (at(1) - at(0)).cross(at(2) - at(0)).length() * 0.5;
                    }
                }
            }
            found
        };
        // The wall at the back from the floor to the ceiling, and the one
        // across the end nobody walks out of; the beam over the piers.
        let south = Vec3::Z;
        let red = Colour([200, 10, 10]);
        assert!((of(red, south) - 12.0 * 3.72).abs() < 0.05);
        assert!((of(red, Vec3::NEG_X) - 3.0 * 3.72).abs() < 0.05);
        assert!(of(red, Vec3::X) < 0.01);
        assert!((of(Colour([10, 10, 200]), south) - 12.0 * 0.5).abs() < 0.05);
        // The left end is open up to the ceiling, for as deep as it is.
        let west = area(&chunk, Surface::Plaster, [-1.0, 0.0, 0.0]);
        let whole = 8.0 * 8.0 - 3.0 * 4.0;
        assert!((west - whole).abs() < 2.0, "{west} of {whole}");
    }

    #[test]
    fn a_courtyard_that_looks_the_way_of_a_side_has_none_of_its_windows() {
        let city = town(SeenWallsSpec {
            walls: vec![(Side::Front, vec![window(6.0, 4.0)])],
            ..SeenWallsSpec::default()
        });
        let house = &city.buildings()[0];
        let (lot, _) = house.seen().expect("walls somebody saw");
        let corners = house.outline().points();
        assert!(lot.is_on(Side::Front, Vec2::new(6.0, 0.0), corners));
        assert!(!lot.is_on(Side::Front, Vec2::new(6.0, 5.0), corners));
        assert!(lot.is_on(Side::Back, Vec2::new(6.0, 8.0), corners));
        assert!(!lot.is_on(Side::Left, Vec2::new(4.0, 3.0), corners));
    }

    #[test]
    fn balconies_quoins_and_tall_glass_stand_where_they_were_seen() {
        let plain = built(SeenWallsSpec {
            walls: vec![(Side::Front, vec![])],
            ..SeenWallsSpec::default()
        });
        let opening = |kind| OpeningSpec::plain(kind, 6.0, (3.0, 6.0), 2.0);
        let with = |kind| {
            built(SeenWallsSpec {
                walls: vec![(Side::Front, vec![opening(kind)])],
                ..SeenWallsSpec::default()
            })
        };
        let of = |chunk: &Chunk, surface| area(chunk, surface, SOUTH);
        assert!(of(&plain, Surface::Glass) < 1e-6);
        assert!(
            of(&with(OpeningKind::Glazed), Surface::Glass) < 1e-6,
            "set back"
        );
        assert!(with(OpeningKind::Glazed).triangle_count() > plain.triangle_count() + 20);
        assert!(with(OpeningKind::Loggia).triangle_count() > plain.triangle_count() + 8);
        let dressed = built(SeenWallsSpec {
            walls: vec![(Side::Front, vec![])],
            balconies: vec![(
                Side::Front,
                BalconySpec {
                    axis: 6.0,
                    floor: 4.0,
                    width: 3.0,
                    out: 1.2,
                    parapet: Parapet::Railing,
                    rail: None,
                    bracketed: false,
                },
            )],
            quoins: Some(Quoins {
                heights: (0.0, 7.0),
                width: 1.2,
            }),
            ..SeenWallsSpec::default()
        });
        // The front of the slab, and the blocks at the two ends.
        let slab = of(&dressed, Surface::Plaster) - of(&plain, Surface::Plaster);
        assert!((slab - 3.0 * 0.2).abs() < 1e-3, "{slab}");
        let blocks = of(&dressed, Surface::Marble);
        assert!((10.0..2.0 * 1.2 * 7.0).contains(&blocks), "{blocks}");
        let far = |axis: usize, sign: f32| {
            let (_, metal) = dressed
                .surfaces()
                .find(|(surface, _)| *surface == Surface::Metal)
                .expect("a railing");
            let reach = metal.positions.iter().map(|p| p[axis] * sign);
            reach.fold(f32::NEG_INFINITY, f32::max)
        };
        // It goes out over the street and not into the house.
        assert!((far(2, 1.0) - 1.2).abs() < 0.06 && far(2, -1.0) < 0.02);
    }

    #[test]
    fn where_a_portico_goes_on_next_door_the_beam_shows_from_both_sides() {
        let block = Polygon::new(
            [(0.0, 0.0), (24.0, 0.0), (24.0, 8.0), (0.0, 8.0)].map(|(x, y)| Vec2::new(x, y)),
        )
        .expect("a block");
        let house = |id: u64, from: f32, arm: ArmSpec, height: f32| {
            let corners = [
                (from, 0.0),
                (from + 12.0, 0.0),
                (from + 12.0, 8.0),
                (from, 8.0),
            ]
            .map(|(x, y)| Vec2::new(x, y))
            .to_vec();
            let front = LotSpec {
                from: Vec2::new(from, 0.0),
                to: Vec2::new(from + 12.0, 0.0),
                depth: Some(8.0),
                look: HouseLook::default(),
            };
            let mut spec = BuildingSpec::new(ElementId(id), corners, BuildingKind::House);
            spec.eaves = Some(9.0);
            spec.lot = Some(Lot::new(front, &block, &[]).expect("a house"));
            spec.seen = Some(SeenWallsSpec {
                portico: Some(ColonnadeSpec {
                    height,
                    beam: height + 0.5,
                    depth: 3.0,
                    pier: (0.6, 0.6),
                    shape: PierShape::Square,
                    springing: None,
                    set_back: 0.2,
                    stone: None,
                    lintel: None,
                    inside: None,
                    arms: vec![arm],
                }),
                ..SeenWallsSpec::default()
            });
            Building::new(spec).expect("a building")
        };
        let along = |side: Side, ends| ArmSpec {
            piers: vec![3.0],
            ends,
            ..ArmSpec::along(side)
        };
        // The second goes round its corner along the wall of the first.
        let mut parts = fixtures::district_parts();
        parts.buildings = vec![
            house(5, 0.0, along(Side::Front, (End::Walled, End::Open)), 4.0),
            house(6, 12.0, along(Side::Left, (End::Walled, End::Walled)), 4.0),
        ];
        parts.barriers.clear();
        parts.props.clear();
        parts.monuments.clear();
        let city = City::new(parts).expect("a city");
        let second = &city.buildings()[1];
        let mut chunk = Chunk::default();
        walls(&city, second, &Style::of(second), &mut chunk);
        // On the party wall at x = 12, over whoever walks through.
        let (mut east, mut west) = (0.0, 0.0);
        for (_, mesh) in chunk.surfaces() {
            for face in mesh.indices.chunks(3) {
                let at = |corner: usize| Vec3::from_array(mesh.positions[face[corner] as usize]);
                let on_it = (0..3).all(|corner| {
                    (at(corner).x - 12.0).abs() < 1e-3 && (3.9..4.6).contains(&at(corner).y)
                });
                if on_it {
                    let area = (at(1) - at(0)).cross(at(2) - at(0)) * 0.5;
                    east += area.x.max(0.0);
                    west += (-area.x).max(0.0);
                }
            }
        }
        assert!(
            (east - 4.0).abs() < 0.1 && (west - 4.0).abs() < 0.1,
            "{east} {west}"
        );
    }
}
