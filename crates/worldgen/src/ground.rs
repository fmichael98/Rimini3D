//! The ground: streets, squares, pavements, grass, water and its banks.
//!
//! Everything lies in one skin without overlaps, so nothing flickers where
//! two surfaces meet. Whoever comes first takes the ground, who comes later
//! gets what is left:
//!
//! 1. the water, and the platforms of the railway, which stand on no ground;
//! 2. the stone pavings: the squares, then the streets (the larger stones
//!    first, then the more important streets). They are level from wall to
//!    wall, as in the old town;
//! 3. the paint on the carriageways, then the carriageways themselves:
//!    asphalt roads and car parks, lower than everything else by a kerb;
//! 4. the kerb stones along them, and the beds of the railway tracks;
//! 5. cycle paths, asphalt paths, gravel, lawns;
//! 6. the pavements along the carriageways; what lies beside the stone
//!    streets, from the last of their strips to the houses; and whatever is
//!    left.
//!
//! A paving is laid *along* its street: the joints of the slabs follow the
//! street, not the compass. Every street has its own shade, and what people
//! walk on is mottled over a few metres (dirt, damp, wear), so the same
//! photograph of a stone never looks the same twice.

use std::collections::HashMap;

use glam::{Vec2, Vec3};
use rimini_domain::bank::Blocked;
use rimini_domain::barrier::Masonry;
use rimini_domain::bed::Bed;
use rimini_domain::city::{
    Area, AreaKind, City, Colour, KERB, Monument, Paving, RoadMark, RoadMarkKind, Street,
    StreetKind,
};
use rimini_domain::inlay::{Inlay, Stone};
use rimini_domain::math::{TAU, atan2, sin_cos, to_world};
use rimini_domain::rng::DetRng;
use rimini_domain::shape::Aabb;
use rimini_domain::strip::Beside;
use rimini_domain::terrain::Terrain;
use rimini_domain::tone::Tone;

use crate::building::WallPlane;
use crate::mesh::{MeshBuffer, PLAIN, Surface, Tint, World, shade, tint};
use crate::monuments::facing;
use crate::plan::{
    Region, area, band, difference, fine_triangles, grown, intersection, region_of, triangles,
    union,
};
use crate::relief;
use crate::stone_bridge;

mod arcs;
mod blocks;
mod bricks;
mod covers;
mod flags;
mod lawns;
mod quays;
mod rounds;
mod run;
mod slabs;
mod streets;
mod sun;
mod tracks;
mod waves;

use blocks::Block;
use covers::Where;
use run::{Run, Sides};
use sun::Sun;
use waves::straying;
pub(crate) use waves::wave;

/// The stone pavings and what each is laid in, the larger stones first:
/// where two meet, the larger stay whole and the cubes are cut around them.
const STONE: [(Paving, Surface); 14] = [
    (Paving::Granite, Surface::Granite),
    (Paving::Flagstone, Surface::Flagstone),
    (Paving::Chevron, Surface::Chevron),
    (Paving::SawnSlabs, Surface::SawnSlabs),
    (Paving::Slabs, Surface::Slabs),
    (Paving::SplitSlabs, Surface::SplitSlabs),
    (Paving::Porphyry, Surface::Porphyry),
    (Paving::Cubes, Surface::Cubes),
    (Paving::TwoToneCubes, Surface::TwoToneCubes),
    (Paving::Sett, Surface::Sett),
    (Paving::Pebbles, Surface::Pebbles),
    // Not stone, but level like it and laid piece by piece.
    (Paving::Planks, Surface::Wood),
    (Paving::Concrete, Surface::Concrete),
    (Paving::Bricks, Surface::PaleBrick),
];
/// Boards that have lain in the weather for years: grey, a breath of brown.
const BOARDS: Tint = [0.36, 0.33, 0.29, 1.0];
/// Cubes nobody saw the colour of: the grey and sandy ones of the Corso, seen
/// from the air a shade lighter than the flagstones between them.
const CUBES: Tint = [0.53, 0.52, 0.51, 1.0];
/// Sawn slabs nobody saw the colour of: the grey stone of the Corso. They
/// are painted as pale as those in front of the station.
const SAWN: Tint = [0.54, 0.54, 0.54, 1.0];
/// Concrete nobody saw the colour of: that of the paths by the bridge of
/// Tiberius, as it is seen from the air.
const CAST: Tint = [0.75, 0.75, 0.7, 1.0];
/// Bricks laid on the ground, where nobody saw their colour.
const BRICKS: Tint = [0.42, 0.15, 0.07, 1.0];
/// The pavings painted much paler than most of them are laid: the part of
/// the picture a colour is has to be reckoned in light. (The others stay
/// within a shade or two of their picture, and their tints were chosen by
/// eye with the numbers of the picture itself.)
const PAINTED_PALE: [Surface; 4] = [
    Surface::SawnSlabs,
    Surface::Concrete,
    Surface::PaleBrick,
    Surface::Asphalt,
];
/// From the numbers of a picture to light, as a power.
const GAMMA: f32 = 2.2;
/// The middle colour of each stone paving as it is laid (red, green, blue
/// of 255): of the photographs of the first two, measured on the files in
/// `assets/materials`, and of the others as they are painted (a test paints
/// them and compares). A tint is a part of this, so this is the lightest
/// and warmest they can be.
const AS_LAID: [(Surface, [f32; 3]); 14] = [
    (Surface::Slabs, [158.0, 144.0, 126.0]),
    (Surface::Sett, [145.0, 139.0, 127.0]),
    // Made paler than any road by `scripts/asfalto_liscio.py`.
    (Surface::Asphalt, [150.0, 148.0, 144.0]),
    (Surface::Porphyry, PAINTED[0]),
    (Surface::Flagstone, PAINTED[1]),
    (Surface::Granite, PAINTED[2]),
    (Surface::Pebbles, PAINTED[3]),
    (Surface::SawnSlabs, PAINTED[4]),
    (Surface::Cubes, PAINTED[5]),
    (Surface::SplitSlabs, PAINTED[6]),
    (Surface::TwoToneCubes, PAINTED[7]),
    // Brought to `rimini_materials::PALE`, like all that takes its colour
    // from what is built with it.
    (Surface::Concrete, [236.0, 236.0, 236.0]),
    (Surface::PaleBrick, [236.0, 236.0, 236.0]),
    (Surface::Chevron, PAINTED[8]),
];
/// The middle colours of the pavings painted in code: porphyry, flagstones,
/// granite, pebbles, sawn slabs, cubes in rows, split slabs, cubes in two
/// tones, blocks in a chevron.
const PAINTED: [[f32; 3]; 9] = [
    [137.0, 127.0, 122.0],
    [156.0, 156.0, 152.0],
    [186.0, 186.0, 182.0],
    [154.0, 146.0, 134.0],
    [209.0, 209.0, 204.0],
    [206.0, 198.0, 186.0],
    [167.0, 167.0, 166.0],
    [164.0, 159.0, 151.0],
    [120.0, 115.0, 110.0],
];
/// The darkest a paving is tinted, whatever the picture from the air says:
/// a square in the shade all day would otherwise be laid in soot.
const DARKEST_TONE: f32 = 0.55;
/// The same for a boardwalk: the photograph of the planks is nearly white,
/// and a deck of old wood by the water is brown even in the sun.
const DARKEST_PLANKS: f32 = 0.2;
/// The ground nobody mapped: yards, corners. Plain worn stone.
const LEFTOVER: (Surface, Tint) = (Surface::Slabs, [0.72, 0.7, 0.68, 1.0]);
/// The pavements along the carriageways: stone a little cleaner than a yard.
const PAVEMENT: (Surface, Tint) = (Surface::Slabs, [0.8, 0.79, 0.76, 1.0]);
/// How wide the pavement on each side of a carriageway is, in metres (less
/// where a house stands nearer).
const PAVEMENT_WIDTH: f32 = 2.2;
/// The kerb stones: how wide, and their colour (pale grey stone: the
/// texture is nearly white, the tint is the stone).
const KERB_STONE: (f32, Tint) = (0.25, [0.4, 0.39, 0.37, 1.0]);
/// How near a carriageway comes to the foot of a building, in metres.
const BESIDE_A_WALL: f32 = 0.35;
/// A road with asphalt from wall to wall: how far beyond its width it is
/// looked for a wall (a parapet is thicker than this, so the asphalt never
/// comes out behind one), and the hair left between it and a house, so that
/// the face at its side and the foot of the house are not in one plane.
const TO_THE_WALLS: (f32, f32) = (0.7, 0.015);
/// What is drawn into a paving: limestone a fifth paler than the slabs
/// around it (measured on the pictures from the air), in long stones laid
/// end to end along each band. None of the photographs of stone is as
/// pale: it is the pale stone of the kerbs, tinted.
const INLAY: (Surface, Tint) = (Surface::Kerb, [0.77, 0.76, 0.73, 1.0]);
/// The warmer one of piazza Tre Martiri, tinted until it came out in the
/// sun as on the photographs of it (200, 194, 183 of 255).
const IVORY: (Surface, Tint) = (Surface::Kerb, [0.82, 0.745, 0.605, 1.0]);
/// Cubes in two tones nobody saw the colour of.
const TWO_TONE: Tint = [0.74, 0.74, 0.74, 1.0];
/// The dark guide in a pale paving, as it is seen from the air (120 of 255):
/// the same long stones, tinted.
const DARK_STONE: Tint = [0.24, 0.24, 0.26, 1.0];
/// The mesh of a grating let into the ground: redder and darker than the
/// plates of the risers beside it, for one walks on it (by eye, on
/// photographs of piazza sull'Acqua from near by).
const MESH: Tint = [0.31, 0.107, 0.055, 1.0];
/// Concrete with its gravel washed out (by eye, on the same photographs).
const WASHED: Tint = [0.78, 0.7, 0.57, 1.0];
/// How wide the frame around a grating is, in metres.
const FRAME: f32 = 0.03;
/// The guide stones of the lanes of the Borgo, as brown as the blocks beside
/// them.
const BROWN_STONE: Tint = [0.44, 0.38, 0.31, 1.0];
/// A ring is laid in stretches about this long, in metres, each with its
/// stones along the ring (and never fewer than this many stretches).
const RING_STRETCH: (f32, u16) = (2.4, 8);
/// How many sides the circles of a design have for each metre of radius
/// (and the fewest, and the most).
const ROUND: (f32, u16, u16) = (7.0, 16, 96);
/// Gravel paths, a little warmer than the photograph.
const GRAVEL: Tint = [0.95, 0.9, 0.8, 1.0];
/// The middle colour of the photograph of the gravel.
const GRAVEL_AS_LAID: [f32; 3] = [170.0, 166.0, 155.0];
/// The asphalt of a road nobody saw the colour of: from the darkest, laid
/// last, to the palest, that has been in the sun for years.
const ROADS: (f32, f32) = (94.0, 122.0);
/// Asphalt in a place that is not a street, as a tint.
pub(crate) const ASPHALT: Tint = [0.52, 0.52, 0.52, 1.0];
/// A trench closed not long ago, and a strip the sun has bleached.
const FRESH: Colour = Colour([78, 78, 80]);
const BLEACHED: Colour = Colour([139, 137, 132]);
/// Cycle paths: asphalt that was red.
const CYCLE_PATH: Colour = Colour([112, 78, 71]);
/// Road paint.
const WHITE: Tint = [0.95, 0.95, 0.92, 1.0];
/// The same for the buses, worn by them.
const YELLOW: Tint = [0.74, 0.47, 0.08, 1.0];
/// The red a crossing is painted on, faded in the sun.
const RED: Tint = [0.6, 0.2, 0.19, 1.0];
/// Tar, that never quite dries.
const TAR: Tint = [0.03, 0.031, 0.034, 1.0];
/// What people walk on is cut in triangles about this large, in metres:
/// the mottling needs corners to hang on.
const FINEST: f32 = 5.0;
/// How much darker the mottling makes a paving at most (a share of 1).
const MOTTLING: f32 = 0.14;
/// How much darker than the next a street can be (a share of 1).
const SHADES: f32 = 0.1;
/// Arcs laid by eye stray, and by how much is reckoned at the corners of the
/// triangles: with sides longer than this, in metres, two pieces that meet
/// would not agree in between, and the cubes along the seam would be broken.
const ARCS_STRAIGHT: f32 = 1.6;
/// A triangle whose area, doubled, is not more than this (m²) is three
/// corners in a line.
const SPLINTER: f32 = 2e-4;
/// A piece of ground smaller than this, in m², is a leftover of the
/// arithmetic and is not laid.
const CRUMB: f32 = 0.02;
/// A taken region wider than this, in metres, is filed in pieces; how many
/// times it is halved at most; and by how much two halves overlap.
const SPRAWLING: f32 = 150.0;
const MOST_HALVINGS: u8 = 10;
const OVERLAP: f32 = 0.002;
/// The side of the squares the taken ground is filed under, in metres.
const FILE: f32 = 48.0;
/// How far the fields around the town reach, in metres.
const COUNTRY: f32 = 6_000.0;
/// The colour of those fields, seen from afar: drier than a lawn.
const FIELDS: Tint = [0.78, 0.74, 0.6, 1.0];
/// How far the banks go down below the water.
const BANK_DEPTH: f32 = 1.2;
/// Water somebody measured still lies this far below its lowest bank.
const FREEBOARD: f32 = 0.25;

/// Paint on a carriageway, in metres.
mod paint {
    /// A stripe of a pedestrian crossing: how long and how wide, and the gap
    /// to the next one.
    pub const STRIPE: (f32, f32, f32) = (3.0, 0.5, 0.5);
    /// How thick a stop line is.
    pub const STOP: f32 = 0.5;
    /// A triangle of a give-way line: its base, its height, the gap to the next.
    pub const TOOTH: (f32, f32, f32) = (0.5, 0.6, 0.25);
    /// A lane line: how wide, how long each dash, how long each gap.
    pub const LANE: (f32, f32, f32) = (0.12, 3.0, 4.5);
    /// Lane lines stop this far from the ends of a street: the junction.
    pub const BEFORE_A_JUNCTION: f32 = 7.0;
    /// A lane line stays this far from a kerb.
    pub const MARGIN: f32 = 0.3;
}

/// How far below the streets the water lies.
pub(crate) fn water_drop(city: &City) -> f32 {
    city.monuments()
        .iter()
        .filter_map(|monument| match monument {
            Monument::Bridge(bridge) => Some(bridge.drop()),
            Monument::Arch(_)
            | Monument::Temple(_)
            | Monument::ClockTower(_)
            | Monument::Fountain(_)
            | Monument::Statue(_)
            | Monument::Castle(_) => None,
        })
        .fold(None, |lowest: Option<f32>, drop| {
            Some(lowest.map_or(drop, |low| low.max(drop)))
        })
        .unwrap_or(2.2)
}

/// How far below the surface of the water its bed lies.
pub(crate) const BED: f32 = BANK_DEPTH;

/// How a patch of ground is laid.
#[derive(Debug, Clone, Copy)]
struct Laying {
    height: f32,
    surface: Surface,
    tint: Tint,
    /// Unit direction on the plan along which the texture runs.
    grain: Vec2,
    /// Whether people walk on it: cut fine and mottled.
    walked: bool,
}

/// A smooth number between 0 and 1 for a place: the same place, the same
/// number. Slow waves a dozen metres long with shorter ones on top.
fn mottle(at: Vec2) -> f32 {
    0.62 * wave(at, 13.0, 1) + 0.38 * wave(at, 4.7, 2)
}

/// Grass where it is well and where it is worn or dry, over the picture of
/// it. The picture is of dry grass and the tints are linear: the lawns of
/// the town are tended and a full green, half as bright as the stone beside
/// them (read on two photographs of the lawn at the arch of Augustus), with
/// bare earth showing here and there (the photographs from the air).
const LAWN: ([f32; 3], [f32; 3]) = ([0.32, 0.58, 0.15], [0.56, 0.66, 0.26]);

/// The tint of a lawn at a place: patches a couple of dozen metres across,
/// with no triangle more than the ground has anyway.
fn lawn(at: Vec2) -> Tint {
    let worn = 0.6 * wave(at, 27.0, 3) + 0.4 * wave(at, 11.0, 4);
    let part = ((worn - 0.3) / 0.4).clamp(0.0, 1.0);
    let [red, green, blue] =
        [0, 1, 2].map(|channel| LAWN.0[channel] + (LAWN.1[channel] - LAWN.0[channel]) * part);
    [red, green, blue, 1.0]
}

/// Whether a paving is laid by eye, and strays a little from its lines.
fn strays(surface: Surface) -> bool {
    matches!(surface, Surface::Porphyry | Surface::PorphyryPointed)
}

/// Cuts triangles until no side is longer than `longest` metres. A side is
/// cut in the middle or not at all, whatever triangle it is looked at from:
/// two that shared it before share its halves after.
fn refined(mut pieces: Vec<[Vec2; 3]>, longest: f32) -> Vec<[Vec2; 3]> {
    let mut done = Vec::with_capacity(pieces.len());
    while let Some([a, b, c]) = pieces.pop() {
        let long = |from: Vec2, to: Vec2| from.distance_squared(to) > longest * longest;
        let (ab, bc, ca) = (a.midpoint(b), b.midpoint(c), c.midpoint(a));
        match (long(a, b), long(b, c), long(c, a)) {
            (false, false, false) => done.push([a, b, c]),
            (true, false, false) => pieces.extend([[a, ab, c], [ab, b, c]]),
            (false, true, false) => pieces.extend([[a, b, bc], [a, bc, c]]),
            (false, false, true) => pieces.extend([[a, b, ca], [ca, b, c]]),
            (true, true, false) => pieces.extend([[a, ab, c], [ab, b, bc], [ab, bc, c]]),
            (false, true, true) => pieces.extend([[a, b, bc], [a, bc, ca], [ca, bc, c]]),
            (true, false, true) => pieces.extend([[a, ab, ca], [ab, b, c], [ab, c, ca]]),
            (true, true, true) => {
                pieces.extend([[a, ab, ca], [ab, b, bc], [ca, bc, c], [ab, bc, ca]]);
            }
        }
    }
    done
}

/// Lays some regions, with their texture along the grain: on the ground of
/// a terrain, each corner at the height of the ground under it (plus the
/// height of the laying), or level at the height of the laying alone.
fn lay(world: &mut World, regions: &[Region], laying: Laying, on: Option<&Terrain>) {
    let run = Run::by_the_compass(laying.grain);
    lay_along(world, regions, laying, on, &|_| run);
}

/// Lays some regions like [`lay`], but each piece with its texture running
/// as `run_at` says for its middle: the stones of a kerb follow the kerb
/// round every bend, flagstones laid herringbone the middle of their street.
fn lay_along(
    world: &mut World,
    regions: &[Region],
    laying: Laying,
    on: Option<&Terrain>,
    run_at: &dyn Fn(Vec2) -> Run,
) {
    // On ground that is not flat every piece is cut where the ground bends;
    // on flat ground only what is walked on is cut fine, for its mottling.
    let rough = on.filter(|terrain| !terrain.is_flat());
    let (points, indices) = if laying.walked && rough.is_none() {
        fine_triangles(regions, FINEST)
    } else {
        triangles(regions)
    };
    let corners_of = |corner: &[u32; 3]| {
        let corners = [0, 1, 2].map(|index| points.get(corner[index] as usize).copied());
        match corners {
            [Some(a), Some(b), Some(c)] => Some([a, b, c]),
            _ => None,
        }
    };
    let mut pieces: Vec<[Vec2; 3]> = indices
        .as_chunks::<3>()
        .0
        .iter()
        .filter_map(corners_of)
        .collect();
    if let Some(terrain) = rough {
        pieces = relief::on_the_lattice(terrain, &pieces);
    }
    if strays(laying.surface) {
        pieces = refined(pieces, ARCS_STRAIGHT);
    }
    // The town is laid on the lattice; a quay has its own pieces.
    let height = |point: Vec2| laying.height + on.map_or(0.0, |terrain| terrain.lattice_at(point));
    let tile = laying.surface.tile_metres();
    let tint = |point: Vec2| {
        if laying.surface == Surface::Grass {
            lawn(point)
        } else if laying.walked {
            shade(laying.tint, 1.0 - MOTTLING * mottle(point))
        } else {
            laying.tint
        }
    };
    // Arcs are set out with a string and laid by eye: they stray a little.
    let laid_from = |point: Vec2| {
        if strays(laying.surface) {
            point + straying(point)
        } else {
            point
        }
    };
    for [a, b, c] in pieces {
        // Three corners in a line make no ground (and the rounding of the
        // numbers could turn them upside down).
        if (b - a).perp_dot(c - a) <= SPLINTER {
            continue;
        }
        let middle = (a + b + c) / 3.0;
        let run = run_at(middle);
        let mesh = world.chunk_at(middle).surface(laying.surface);
        mesh.triangle_tinted(
            [a, b, c].map(|point| to_world(point, height(point))),
            [a, b, c].map(|point| run.uv(laid_from(point), tile)),
            [a, b, c].map(tint),
        );
    }
}

/// The box around some regions.
fn bounds_of(regions: &[Region]) -> Option<Aabb> {
    Aabb::around(
        regions
            .iter()
            .filter_map(|region| region.first())
            .flatten()
            .map(|point| Vec2::from_array(*point)),
    )
}

/// The ground taken so far, filed by place so that a newcomer is compared
/// only with its neighbours.
#[derive(Default)]
struct Taken {
    pieces: Vec<(Aabb, Region)>,
    files: HashMap<(i32, i32), Vec<u32>>,
}

impl Taken {
    fn files_of(bounds: Aabb) -> impl Iterator<Item = (i32, i32)> {
        let file = |value: f32| (value / FILE).floor() as i32;
        let (columns, rows) = (
            file(bounds.min.x)..=file(bounds.max.x),
            file(bounds.min.y)..=file(bounds.max.y),
        );
        rows.flat_map(move |row| columns.clone().map(move |column| (column, row)))
    }

    /// What of some regions nobody has taken yet.
    fn left(&self, wanted: &[Region]) -> Vec<Region> {
        let Some(bounds) = bounds_of(wanted) else {
            return Vec::new();
        };
        let mut near: Vec<u32> = Self::files_of(bounds)
            .filter_map(|file| self.files.get(&file))
            .flatten()
            .copied()
            .collect();
        near.sort_unstable();
        near.dedup();
        let neighbours: Vec<Region> = near
            .into_iter()
            .filter_map(|index| self.pieces.get(index as usize))
            .filter(|(theirs, _)| theirs.overlaps(&bounds))
            .map(|(_, region)| region.clone())
            .collect();
        let mut free = if neighbours.is_empty() {
            // Nobody to give way to; still put in order: a band can come
            // turned the other way round, or folded over itself.
            union(wanted)
        } else {
            difference(wanted, &neighbours)
        };
        // Two outlines that should coincide never quite do: what is left
        // between them is a hair, not ground.
        free.retain(|region| area(std::slice::from_ref(region)) > CRUMB);
        free
    }

    fn take(&mut self, regions: &[Region]) {
        for region in regions {
            self.file(region.clone(), 0);
        }
    }

    /// Files a region; one that sprawls (the kerbs of half the town are a
    /// single ring) is first cut in two across its longer side, again and
    /// again: else every newcomer anywhere near would be compared with all of it.
    fn file(&mut self, region: Region, halvings: u8) {
        let Some(bounds) = bounds_of(std::slice::from_ref(&region)) else {
            return;
        };
        let size = bounds.size();
        if halvings < MOST_HALVINGS && size.max_element() > SPRAWLING {
            let middle = bounds.centre();
            let (low, high) = (bounds.min - Vec2::ONE, bounds.max + Vec2::ONE);
            // The two halves overlap by a hair, so that nothing slips between them.
            let halves = if size.x >= size.y {
                [
                    (low, Vec2::new(middle.x + OVERLAP, high.y)),
                    (Vec2::new(middle.x - OVERLAP, low.y), high),
                ]
            } else {
                [
                    (low, Vec2::new(high.x, middle.y + OVERLAP)),
                    (Vec2::new(low.x, middle.y - OVERLAP), high),
                ]
            };
            for (from, to) in halves {
                let half: Region = vec![vec![
                    from.to_array(),
                    [to.x, from.y],
                    to.to_array(),
                    [from.x, to.y],
                ]];
                for piece in intersection(std::slice::from_ref(&region), &[half]) {
                    self.file(piece, halvings + 1);
                }
            }
            return;
        }
        let index = self.pieces.len() as u32;
        for file in Self::files_of(bounds) {
            self.files.entry(file).or_default().push(index);
        }
        self.pieces.push((bounds, region));
    }
}

/// The skin being laid: what is taken, and the world it goes into.
struct Skin<'a> {
    taken: Taken,
    world: &'a mut World,
    /// The ground everything is laid on.
    terrain: &'a Terrain,
}

impl Skin<'_> {
    /// Lays what is still free of some regions, takes it, and says what it was.
    fn claim(&mut self, wanted: &[Region], laying: Laying) -> Vec<Region> {
        let run = Run::by_the_compass(laying.grain);
        self.claim_along(wanted, laying, &|_| run)
    }

    /// Takes what is still free of some regions for somebody who lays it
    /// himself, and says what it was.
    fn take(&mut self, wanted: &[Region]) -> Vec<Region> {
        let free = self.taken.left(wanted);
        self.taken.take(&free);
        free
    }

    /// Lays some triangles on the ground: where each corner is on the
    /// picture of a surface, and its tint.
    fn put(
        &mut self,
        pieces: &[[Vec2; 3]],
        surface: Surface,
        uv: &dyn Fn(Vec2) -> Vec2,
        tint: &dyn Fn(Vec2) -> Tint,
    ) {
        if self.terrain.is_flat() {
            self.put_small(pieces, surface, uv, tint);
        } else {
            let cut = relief::on_the_lattice(self.terrain, pieces);
            self.put_small(&cut, surface, uv, tint);
        }
    }

    /// The same for pieces so small (a cube) that the ground does not bend
    /// under them: only their corners are laid on it, and none is cut.
    fn put_small(
        &mut self,
        pieces: &[[Vec2; 3]],
        surface: Surface,
        uv: &dyn Fn(Vec2) -> Vec2,
        tint: &dyn Fn(Vec2) -> Tint,
    ) {
        for &[a, b, c] in pieces {
            if (b - a).perp_dot(c - a) <= SPLINTER {
                continue;
            }
            let on_the_ground = |point: Vec2| to_world(point, self.terrain.lattice_at(point));
            let corners = [a, b, c].map(on_the_ground);
            self.world
                .chunk_at((a + b + c) / 3.0)
                .surface(surface)
                .triangle_tinted(corners, [a, b, c].map(uv), [a, b, c].map(tint));
        }
    }

    /// The same, each piece with its texture running as `run_at` says.
    fn claim_along(
        &mut self,
        wanted: &[Region],
        laying: Laying,
        run_at: &dyn Fn(Vec2) -> Run,
    ) -> Vec<Region> {
        let free = self.taken.left(wanted);
        lay_along(self.world, &free, laying, Some(self.terrain), run_at);
        self.taken.take(&free);
        free
    }
}

/// The direction each paving is laid along, and how dark each street is.
struct Grains<'a> {
    /// One direction for all the stretches of a street with a name, so that
    /// its paving goes on unbroken from one stretch to the next.
    named: HashMap<&'a str, Vec2>,
    /// The direction of the town: the one most of its streets run along or across.
    town: Vec2,
}

/// The direction of some stretches taken together, when going one way or
/// the other (`turns` = 2) or along or across (`turns` = 4) is the same
/// thing. Longer stretches say more.
fn common_direction(stretches: impl Iterator<Item = (Vec2, Vec2)>, turns: u8) -> Option<Vec2> {
    let mut sum = Vec2::ZERO;
    for (from, to) in stretches {
        let length = from.distance(to);
        let Some(unit) = (to - from).try_normalize() else {
            continue;
        };
        // The direction with its angle doubled: opposite ways add up.
        let mut turned = Vec2::new(unit.x * unit.x - unit.y * unit.y, 2.0 * unit.x * unit.y);
        if turns == 4 {
            turned = Vec2::new(
                turned.x * turned.x - turned.y * turned.y,
                2.0 * turned.x * turned.y,
            );
        }
        sum += turned * length;
    }
    (sum.length() > 1e-3).then(|| {
        let (sin, cos) = sin_cos(atan2(sum.y, sum.x) / f32::from(turns));
        Vec2::new(cos, sin)
    })
}

impl<'a> Grains<'a> {
    fn of(city: &'a City) -> Self {
        let mut by_name: HashMap<&str, Vec<(Vec2, Vec2)>> = HashMap::new();
        for street in city.streets() {
            if let Some(name) = street.name() {
                by_name
                    .entry(name)
                    .or_default()
                    .extend(street.line().segments());
            }
        }
        Self {
            named: by_name
                .into_iter()
                .filter_map(|(name, stretches)| {
                    Some((name, common_direction(stretches.into_iter(), 2)?))
                })
                .collect(),
            town: common_direction(
                city.streets()
                    .iter()
                    .filter(|street| street.kind() != StreetKind::Footpath)
                    .flat_map(|street| street.line().segments()),
                4,
            )
            .unwrap_or(Vec2::X),
        }
    }

    /// The direction a street is paved along.
    fn along(&self, street: &Street) -> Vec2 {
        street
            .name()
            .and_then(|name| self.named.get(name).copied())
            .or_else(|| common_direction(street.line().segments(), 2))
            .unwrap_or(self.town)
    }
}

/// A tint a little darker or lighter than the next: the same name (or, for
/// a street without one, the same number), the same shade.
fn shaded(tint: Tint, name: Option<&str>, number: u64) -> Tint {
    shade(tint, 1.0 - SHADES * chance_of(name, number).unit())
}

/// The asphalt of a street nobody saw the colour of: some grey, warmer or
/// colder, always the same for the same street.
fn of_its_year(name: Option<&str>, number: u64) -> Tint {
    let mut chance = chance_of(name, number);
    let (light, warm) = (chance.range(ROADS.0, ROADS.1), chance.range(-2.0, 3.0));
    let colour = [light + warm, light, light - warm].map(|channel| channel.round() as u8);
    asphalt_seen(Colour(colour))
}

/// The tint that gives asphalt a colour somebody saw from the ground.
fn asphalt_seen(colour: Colour) -> Tint {
    seen_as(Surface::Asphalt, Tone::FromTheGround(colour))
}

/// The chance that belongs to a street: to its name if it has one.
fn chance_of(name: Option<&str>, number: u64) -> DetRng {
    // FNV-1a: the same on every machine.
    let seed = name.map_or(number, |name| {
        name.bytes().fold(0xCBF2_9CE4_8422_2325_u64, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01B3)
        })
    });
    DetRng::new(seed ^ 0x53_54_52_41_44_41)
}

/// Streets, the more important first; among equals the wider, then the
/// lower number: always the same order.
fn by_importance<'a>(streets: impl Iterator<Item = &'a Street>) -> Vec<&'a Street> {
    let rank = |street: &Street| match street.kind() {
        StreetKind::Main => 0,
        StreetKind::Pedestrian => 1,
        StreetKind::Local => 2,
        StreetKind::Service => 3,
        StreetKind::Cycleway => 4,
        StreetKind::Footpath => 5,
        StreetKind::Steps => 6,
    };
    let mut sorted: Vec<&Street> = streets.collect();
    sorted.sort_by(|a, b| {
        rank(a)
            .cmp(&rank(b))
            .then(b.width().total_cmp(&a.width()))
            .then(a.id().cmp(&b.id()))
    });
    sorted
}

/// A rectangle on the plan: its middle, the unit direction of its length,
/// half its length and half its width.
pub(crate) fn bar(middle: Vec2, along: Vec2, half_length: f32, half_width: f32) -> Region {
    let (lengthways, sideways) = (along * half_length, along.perp() * half_width);
    vec![
        [
            middle - lengthways - sideways,
            middle + lengthways - sideways,
            middle + lengthways + sideways,
            middle - lengthways + sideways,
        ]
        .map(|corner| corner.to_array())
        .to_vec(),
    ]
}

/// The paint of a mark across a street.
fn painted(mark: &RoadMark) -> Vec<Region> {
    let (at, along, across) = (mark.at(), mark.along(), mark.along().perp());
    match mark.kind() {
        RoadMarkKind::Crossing => {
            let (long, wide, gap) = paint::STRIPE;
            // As many stripes as fit from kerb to kerb, evenly from the middle.
            let step = wide + gap;
            let count = ((mark.width() - gap) / step).floor().max(2.0);
            (0..count as u32)
                .map(|stripe| {
                    let offset = (stripe as f32 - (count - 1.0) * 0.5) * step;
                    bar(at + across * offset, along, long * 0.5, wide * 0.5)
                })
                .collect()
        }
        RoadMarkKind::Stop => vec![bar(at, along, paint::STOP * 0.5, mark.width() * 0.5)],
        RoadMarkKind::GiveWay => {
            let (base, height, gap) = paint::TOOTH;
            let step = base + gap;
            let count = (mark.width() / step).floor().max(1.0);
            (0..count as u32)
                .map(|tooth| {
                    let middle = at + across * ((tooth as f32 - (count - 1.0) * 0.5) * step);
                    // The point of each triangle looks at who is arriving.
                    vec![
                        [
                            middle - across * (base * 0.5),
                            middle - along * height,
                            middle + across * (base * 0.5),
                        ]
                        .map(|corner| corner.to_array())
                        .to_vec(),
                    ]
                })
                .collect()
        }
    }
}

/// The lines between the lanes of a street: dashes, away from the junctions.
fn lane_lines(street: &Street) -> Vec<Region> {
    let lanes = street.lined_lanes();
    if lanes < 2 || street.kind() == StreetKind::Service {
        return Vec::new();
    }
    let (wide, dash, gap) = paint::LANE;
    let lane = (street.width() - 2.0 * paint::MARGIN) / f32::from(lanes);
    let (line, length) = (street.line(), street.line().length());
    let mut dashes = Vec::new();
    let mut at = paint::BEFORE_A_JUNCTION;
    while at + dash <= length - paint::BEFORE_A_JUNCTION {
        let (middle, along) = line.point_at(at + dash * 0.5);
        for between in 1..lanes {
            let offset = (f32::from(between) - f32::from(lanes) * 0.5) * lane;
            dashes.push(bar(
                middle + along.perp() * offset,
                along,
                dash * 0.5,
                wide * 0.5,
            ));
        }
        at += dash + gap;
    }
    dashes
}

/// A circle on the plan, counter-clockwise.
fn circle(centre: Vec2, radius: f32) -> Vec<[f32; 2]> {
    let (per_metre, fewest, most) = ROUND;
    let sides = ((radius * per_metre) as u16).clamp(fewest, most);
    (0..sides)
        .map(|side| {
            let (sin, cos) = sin_cos(TAU * f32::from(side) / f32::from(sides));
            (centre + Vec2::new(cos, sin) * radius).to_array()
        })
        .collect()
}

/// A stretch of a ring between two of the corners of its circles.
fn ring_stretch(centre: Vec2, radii: (f32, f32), corners: (u16, u16), sides: u16) -> Region {
    let at = |corner: u16, radius: f32| {
        let (sin, cos) = sin_cos(TAU * f32::from(corner % sides) / f32::from(sides));
        (centre + Vec2::new(cos, sin) * radius).to_array()
    };
    // Out along the outer circle, back along the inner: counter-clockwise.
    let outer = (corners.0..=corners.1).map(|corner| at(corner, radii.1));
    let inner = (corners.0..=corners.1)
        .rev()
        .map(|corner| at(corner, radii.0));
    vec![outer.chain(inner).collect()]
}

/// What a piece of a design covers, part by part, each with the direction
/// its stones run in (none: no direction of its own).
fn drawn(inlay: &Inlay) -> Vec<(Region, Option<Vec2>)> {
    match *inlay {
        Inlay::Stripe {
            from, to, width, ..
        } => {
            let along = (to - from).normalize_or_zero();
            vec![(
                bar(
                    from.midpoint(to),
                    along,
                    from.distance(to) * 0.5,
                    width * 0.5,
                ),
                (to - from).try_normalize(),
            )]
        }
        Inlay::Ring {
            centre,
            radius,
            width,
            ..
        } => {
            // The same corners as the circles around it, so that the
            // paving beside the ring meets it corner for corner.
            let (per_metre, fewest, most) = ROUND;
            let sides = (((radius + width * 0.5) * per_metre) as u16).clamp(fewest, most);
            let (long, least) = RING_STRETCH;
            let stretches = ((TAU * radius / long) as u16).clamp(least, sides);
            (0..stretches)
                .map(|stretch| {
                    (
                        stretch * sides / stretches,
                        (stretch + 1) * sides / stretches,
                    )
                })
                .filter(|corners| {
                    let turn = f32::from(corners.0 + corners.1) * 0.5 / f32::from(sides);
                    inlay.shows_at(90.0 - 360.0 * turn)
                })
                .map(|corners| {
                    let (sin, cos) =
                        sin_cos(TAU * f32::from(corners.0 + corners.1) * 0.5 / f32::from(sides));
                    (
                        ring_stretch(
                            centre,
                            (radius - width * 0.5, radius + width * 0.5),
                            corners,
                            sides,
                        ),
                        // Along the ring: across the spoke through its middle.
                        Some(Vec2::new(-sin, cos)),
                    )
                })
                .collect()
        }
        // Slab by slab: see `slab_by_slab`.
        Inlay::Sun { .. } => slab_by_slab(inlay, None)
            .iter()
            .map(|block| (block.region(), Some(block.grain)))
            .collect(),
    }
}

/// The slabs of what is drawn with single stones: a sun, and a ring of the
/// same limestone. A ring round a sun has a joint where a flame points.
fn slab_by_slab(inlay: &Inlay, sun: Option<Vec2>) -> Vec<Block> {
    match *inlay {
        Inlay::Sun {
            centre,
            disc,
            tips,
            rays,
            towards,
        } => Sun {
            centre,
            disc,
            tips,
            rays,
            towards,
        }
        .blocks(),
        Inlay::Ring {
            centre,
            radius,
            width,
            stone: Stone::Ivory,
            ..
        } => sun::voussoirs(centre, (radius, width), sun.unwrap_or(Vec2::Y), &|way| {
            inlay.shows_at(90.0 - atan2(way.y, way.x).to_degrees())
        }),
        Inlay::Ring { .. } | Inlay::Stripe { .. } => Vec::new(),
    }
}

/// What a piece of a design is made of.
fn drawn_with(stone: Stone) -> (Surface, Tint) {
    match stone {
        Stone::Pale => INLAY,
        Stone::Ivory => IVORY,
        Stone::Grey => (Surface::Kerb, KERB_STONE.1),
        Stone::Dark => (Surface::Kerb, DARK_STONE),
        Stone::Brown => (Surface::Kerb, BROWN_STONE),
        Stone::Slip => (Surface::SplitSlabs, slabs::SANDSTONE),
        Stone::Cubes => (Surface::TwoToneCubes, TWO_TONE),
        Stone::Paint => (Surface::Paint, WHITE),
        Stone::YellowPaint => (Surface::Paint, YELLOW),
        Stone::Grate => (Surface::Corten, PLAIN),
        Stone::Cast => (Surface::Concrete, WASHED),
        Stone::RedPaint => (Surface::Paint, RED),
        Stone::Tar => (Surface::Paint, TAR),
        Stone::FreshAsphalt => (Surface::Asphalt, asphalt_seen(FRESH)),
        Stone::WornAsphalt => (Surface::Asphalt, asphalt_seen(BLEACHED)),
    }
}

/// What is drawn into the pavings, in its own stone, each piece with the
/// stone running its own way. It is laid before the pavings themselves,
/// which then go around it; where two pieces cross, the first stays whole.
///
/// Those on a lane that lies a kerb lower (`low`) wait for it.
fn inlays(city: &City, grains: &Grains, low: bool, skin: &mut Skin) {
    let lanes: Vec<&Area> = (city.areas().iter())
        .filter(|area| area.is_sunken())
        .collect();
    for inlay in city.inlays() {
        if lanes.iter().any(|lane| lane.covers(inlay.middle())) != low {
            continue;
        }
        if inlay.stone().is_paint() && is_on_the_road(city, inlay.middle()) {
            // Painted with the other marks, a kerb lower.
            continue;
        }
        let sun = city.inlays().iter().find_map(|other| match other {
            Inlay::Sun {
                centre, towards, ..
            } if centre.distance(inlay.middle()) < 0.5 => Some(*towards),
            _ => None,
        });
        let blocks = slab_by_slab(inlay, sun);
        if !blocks.is_empty() {
            let at = inlay.middle();
            let seed = (u64::from(at.x.to_bits()) << 20) ^ u64::from(at.y.to_bits());
            blocks::lay(&blocks, (seed, blocks::CREAM), skin);
            continue;
        }
        let (surface, tint) = drawn_with(inlay.stone());
        for (part, grain) in drawn(inlay) {
            let part = union(&[part]);
            let laying = Laying {
                height: if low { -KERB } else { 0.0 },
                surface,
                tint,
                grain: grain.unwrap_or(grains.town),
                walked: true,
            };
            if inlay.stone().is_grate() {
                // The grating first; its frame is what is left around it.
                let within = grown(&part, -FRAME);
                let (surface, tint) = (Surface::Grating, MESH);
                skin.claim(
                    &within,
                    Laying {
                        surface,
                        tint,
                        ..laying
                    },
                );
            }
            match *inlay {
                Inlay::Stripe {
                    from,
                    to,
                    width,
                    stone: Stone::Slip,
                } => slabs::slip(&part, (from, to, width), laying, skin),
                Inlay::Stripe {
                    from,
                    width,
                    stone: Stone::Cubes,
                    ..
                } => {
                    // Whole rows, from the edge of the strip.
                    let run = Run {
                        origin: from + laying.grain.perp() * (width * 0.5),
                        along: laying.grain,
                        start: from.x + from.y,
                    };
                    skin.claim_along(&part, laying, &|_| run);
                }
                Inlay::Stripe { .. } | Inlay::Ring { .. } | Inlay::Sun { .. } => {
                    skin.claim(&part, laying);
                }
            }
        }
    }
}

/// Whether a place is on the asphalt between two kerbs: on a carriageway or
/// on a square of asphalt, and not where a street or a square of stone runs
/// over it.
fn is_on_the_road(city: &City, at: Vec2) -> bool {
    let on = |street: &&Street| {
        let aside = if streets::reaches_the_walls(street) {
            TO_THE_WALLS.0
        } else {
            0.0
        };
        street.line().distance_to(at) <= street.width() * 0.5 + aside
    };
    let stone = city.areas().iter().any(|area| {
        matches!(area.kind(), AreaKind::Square(paving) if paving.is_stone())
            && !area.is_sunken()
            && area.covers(at)
    }) || city
        .streets()
        .iter()
        .filter(|street| street.paving().is_stone())
        .any(|street| on(&street));
    let asphalt = AreaKind::Square(Paving::Asphalt);
    let mut parks = (city.areas().iter()).filter(|area| area.kind() == asphalt || area.is_sunken());
    let mut roads = city.streets().iter();
    !stone
        && (roads.any(|street| street.is_carriageway() && on(&street))
            || parks.any(|area| area.covers(at)))
}

/// The lines somebody saw painted along the roads, on their asphalt.
fn lines_on_the_road(city: &City, paint: Stone) -> Vec<Region> {
    city.inlays()
        .iter()
        .filter(|inlay| inlay.stone() == paint && is_on_the_road(city, inlay.middle()))
        .flat_map(drawn)
        .map(|(part, _)| part)
        .collect()
}

/// The tint that gives a paving the colour its square was seen in from the
/// air: channel by channel, the part of the photograph's own colour that
/// colour is. A photograph cannot be made lighter: where the square is
/// lighter than it, the tint keeps the hue of the square (grey stone stays
/// grey) and gives up the lightness.
fn toned(surface: Surface, tone: Colour) -> Tint {
    let tint = part_of(surface, tone);
    if PAINTED_PALE.contains(&surface) {
        in_light(tint)
    } else {
        tint
    }
}

/// The tint of a square by the colour it was seen in. A tint is a part of
/// the *light* a stone gives back: made of the numbers of a picture it
/// takes only half as much away. For a colour seen from the air that has
/// always been enough (it is a hint, and the town was judged by eye with
/// it); one seen from the ground is the colour of the stone, and comes out
/// as it was seen.
fn seen_as(surface: Surface, tone: Tone) -> Tint {
    match tone {
        Tone::FromTheAir(colour) => toned(surface, colour),
        Tone::FromTheGround(colour) => in_light(part_of(surface, colour)),
    }
}

/// The same for gravel, which is a photograph of its own: a path is as pale
/// as the picture at most, and keeps its hue.
fn gravel_seen_as(tone: Tone) -> Tint {
    let (Tone::FromTheAir(colour) | Tone::FromTheGround(colour)) = tone;
    let part = [0, 1, 2].map(|at| f32::from(colour.0[at]) / GRAVEL_AS_LAID[at]);
    let most = part.iter().copied().fold(1.0, f32::max);
    let [red, green, blue] = part.map(|channel| (channel / most).max(DARKEST_TONE));
    in_light([red, green, blue, 1.0])
}

/// A part of the numbers of a picture as a part of its light.
fn in_light([red, green, blue, opacity]: Tint) -> Tint {
    let [red, green, blue] = [red, green, blue].map(|channel| channel.powf(GAMMA));
    [red, green, blue, opacity]
}

/// The part a colour is of the photograph's own, in the numbers of a picture.
fn part_of(surface: Surface, tone: Colour) -> Tint {
    let photographed = AS_LAID
        .iter()
        .find(|(known, _)| *known == surface)
        .map_or([255.0; 3], |(_, colour)| *colour);
    let part = [0, 1, 2].map(|channel| f32::from(tone.0[channel]) / photographed[channel]);
    let most = part.iter().copied().fold(1.0, f32::max);
    let darkest = match surface {
        Surface::Wood => DARKEST_PLANKS,
        // Paler than any road: a fresh trench is half of it.
        Surface::Asphalt => 0.3,
        // Painted nearly white: the whole colour is in the tint.
        Surface::PaleBrick => 0.0,
        _ => DARKEST_TONE,
    };
    let [red, green, blue] = part.map(|channel| (channel / most).max(darkest));
    [red, green, blue, 1.0]
}

/// The squares of a kind, each without the lawns drawn inside it, and the
/// fields of another stone: a lawn inside a square is a lawn, the smaller
/// shape is the more precise one.
fn squares(city: &City, wanted: Paving) -> impl Iterator<Item = (&Area, Vec<Region>)> {
    let lawns: Vec<&Area> = city
        .areas()
        .iter()
        .filter(|area| area.kind() == AreaKind::Green)
        .collect();
    let fields: Vec<&Area> = city
        .areas()
        .iter()
        .filter(|area| matches!(area.kind(), AreaKind::Square(paving) if paving.is_stone()))
        .collect();
    city.areas()
        .iter()
        .filter(move |area| area.kind() == AreaKind::Square(wanted))
        .map(move |square| {
            let (size, bounds) = (square.outline().area(), square.outline().bounds());
            let smaller = |area: &&&Area| {
                area.outline().area() < size && area.outline().bounds().overlaps(&bounds)
            };
            // One that only overlaps it is a slip of the map: whichever is
            // of the larger stones keeps the place. A lane that somebody saw
            // lie lower was put there on purpose, from edge to edge.
            let within = |field: &&&Area| {
                let mut corners = field.outline().points().iter();
                field.is_sunken() || corners.all(|corner| square.outline().contains(*corner))
            };
            let inside: Vec<Region> = lawns
                .iter()
                .filter(smaller)
                .chain(fields.iter().filter(smaller).filter(within))
                .flat_map(|field| {
                    let own = region_of(field.outline(), field.holes());
                    if field.is_sunken() && !square.is_sunken() {
                        // Room for the kerb along it.
                        grown(&[own], KERB_STONE.0)
                    } else {
                        vec![own]
                    }
                })
                .collect();
            let whole = [region_of(square.outline(), square.holes())];
            (square, difference(&whole, &union(&inside)))
        })
}

/// The stone pavings, level with the doorsteps: the squares, then the
/// streets. A square is paved from wall to wall, whatever street the map
/// draws across it.
fn stone_pavings(city: &City, grains: &Grains, skin: &mut Skin) {
    squares_of_stone(city, 0.0, skin);
    streets::carriageways(city, grains, skin);
}

/// The squares of stone that lie at a height: those level with the
/// doorsteps, or those a kerb lower.
fn squares_of_stone(city: &City, height: f32, skin: &mut Skin) {
    for (paving, surface) in STONE {
        for (square, region) in squares(city, paving) {
            if square.is_sunken() != (height < 0.0) {
                continue;
            }
            let grain = square.outline().oriented_box().axis;
            let laying = Laying {
                height,
                surface,
                // The colour it was seen in, if anybody looked.
                tint: square.tone().map_or_else(
                    || shaded(streets::plain(surface), square.name(), square.id().0),
                    |tone| seen_as(surface, tone),
                ),
                grain,
                walked: true,
            };
            match paving {
                Paving::Porphyry => {
                    arcs::pave(city, &region, laying, skin);
                    continue;
                }
                Paving::SplitSlabs => {
                    slabs::pave(city, (square.id().0, &region), laying, skin);
                    continue;
                }
                Paving::TwoToneCubes => {
                    // Round a place whatever other field is drawn there: the
                    // slabs have left the circle free.
                    let whole = [region_of(square.outline(), square.holes())];
                    rounds::pave(city, &whole, laying, skin);
                }
                _ => {}
            }
            // Every square starts its paving where it likes: the same
            // stone is not found at the same place of two squares.
            let mut started = DetRng::new(square.id().0 ^ 0x50_4F_53_41);
            let origin = Vec2::new(started.unit(), started.unit()) * surface.tile_metres();
            let towards = |along: Vec2| Run {
                origin,
                along,
                start: 0.0,
            };
            // First the parts of it somebody saw laid another way.
            for bed in city.beds() {
                if let Bed::Turned {
                    outline,
                    towards: along,
                } = bed
                {
                    let part = intersection(&region, &[region_of(outline, &[])]);
                    let run = towards(*along);
                    skin.claim_along(
                        &part,
                        Laying {
                            grain: *along,
                            ..laying
                        },
                        &|_| run,
                    );
                }
            }
            let run = towards(grain);
            skin.claim_along(&region, laying, &|_| run);
        }
    }
}

/// The lanes and the gutters of stone that lie a kerb lower than what is
/// around them.
fn sunken(city: &City) -> impl Iterator<Item = Region> {
    let areas = city.areas().iter().filter(|area| area.is_sunken());
    areas.map(|area| region_of(area.outline(), area.holes()))
}

/// The carriageways and the car parks with their paint, a kerb lower than
/// the rest. Returns all the low ground together.
fn carriageways(city: &City, grains: &Grains, skin: &mut Skin) -> Vec<Region> {
    let roads = by_importance(
        city.streets()
            .iter()
            .filter(|street| street.is_carriageway()),
    );
    // A carriageway stops short of the foot of the houses.
    let beds: Vec<Vec<Region>> = roads
        .iter()
        .map(|road| {
            let (aside, margin) = if streets::reaches_the_walls(road) {
                TO_THE_WALLS
            } else {
                (0.0, BESIDE_A_WALL)
            };
            let bed = band(road.line().points(), road.width() + 2.0 * aside);
            let Some(bounds) = bounds_of(&bed) else {
                return bed;
            };
            let houses: Vec<Region> = city
                .buildings_in(bounds.grown(BESIDE_A_WALL))
                .into_iter()
                .filter(|building| building.base() < 0.5)
                .map(|building| region_of(building.outline(), building.courtyards()))
                .collect();
            difference(&bed, &grown(&union(&houses), margin))
        })
        .collect();
    let everywhere = union(
        &beds
            .iter()
            .flatten()
            .cloned()
            .chain(squares(city, Paving::Asphalt).flat_map(|(_, region)| region))
            .chain(sunken(city))
            .collect::<Vec<_>>(),
    );

    // All the low ground at once: what the stone pavings have left of the
    // roads. Paint and asphalt share it between them.
    let lower = skin.taken.left(&everywhere);
    let low = -KERB;
    covers::lay(city, Where::Road, grains, skin);
    inlays(city, grains, true, skin);
    // The paint first: it is cut into the asphalt, not laid over it.
    let marks: Vec<Region> = city
        .marks()
        .iter()
        .flat_map(painted)
        .chain(roads.iter().flat_map(|road| lane_lines(road)))
        .chain(lines_on_the_road(city, Stone::Paint))
        .collect();
    for (marks, tint) in [
        (marks, WHITE),
        (lines_on_the_road(city, Stone::YellowPaint), YELLOW),
        (lines_on_the_road(city, Stone::RedPaint), RED),
        (lines_on_the_road(city, Stone::Tar), TAR),
    ] {
        skin.claim(
            &intersection(&union(&marks), &lower),
            Laying {
                height: low,
                surface: Surface::Paint,
                tint,
                grain: grains.town,
                walked: false,
            },
        );
    }
    squares_of_stone(city, low, skin);
    let asphalt = |tint: Tint| Laying {
        height: low,
        surface: Surface::Asphalt,
        tint,
        grain: grains.town,
        walked: true,
    };
    // The patches, each one with a tone of its own; then the roads somebody
    // saw the colour of.
    for stone in [Stone::FreshAsphalt, Stone::WornAsphalt] {
        let patches = union(&lines_on_the_road(city, stone));
        skin.claim(
            &intersection(&patches, &lower),
            asphalt(drawn_with(stone).1),
        );
    }
    let (seen, others): (Vec<_>, Vec<_>) =
        squares(city, Paving::Asphalt).partition(|(square, _)| square.tone().is_some());
    for (square, park) in seen {
        let tone = square
            .tone()
            .map_or(ASPHALT, |tone| seen_as(Surface::Asphalt, tone));
        skin.claim(&park, asphalt(tone));
    }
    // Every street was laid in a year of its own: no two are of the same
    // grey. Bed by bed, each one a small job.
    for (road, bed) in roads.iter().zip(&beds) {
        skin.claim(bed, asphalt(of_its_year(road.name(), road.id().0)));
    }
    for (square, park) in others {
        skin.claim(&park, asphalt(of_its_year(None, square.id().0)));
    }
    lower
}

/// The kerbs around the low ground: a row of stones level with the
/// pavement, and the face that goes down to the asphalt.
fn kerbs(city: &City, lower: &[Region], grains: &Grains, skin: &mut Skin) {
    let (wide, tint) = KERB_STONE;
    // The stones lie end to end along the side of the road they border.
    let sides = Sides::of(lower, wide * 2.0);
    let town = Run::by_the_compass(grains.town);
    let stones = difference(&grown(lower, wide), lower);
    let mut row = |part: &[Region], tint: Tint| {
        let laying = Laying {
            height: 0.0,
            surface: Surface::Kerb,
            tint,
            grain: grains.town,
            walked: false,
        };
        skin.claim_along(part, laying, &|at| sides.nearest(at).unwrap_or(town));
    };
    // First those of a stone somebody saw, then all the others.
    let seen: Vec<(&Area, Tint)> = city
        .areas()
        .iter()
        .filter_map(|area| Some((area, crate::mesh::tint(area.kerb_tone()?))))
        .collect();
    for (area, tint) in &seen {
        let around = grown(&[region_of(area.outline(), &[])], wide * 1.1);
        row(&intersection(&stones, &around), *tint);
    }
    row(&stones, tint);
    // The face of a stone is of the area on whose side it stands.
    let of_the_side = |at: Vec2, towards: Vec2| {
        let mut own = seen.iter().filter(|(area, _)| {
            area.covers(at + towards * wide * 0.5) || area.covers(at - towards * wide * 0.5)
        });
        own.next().map_or(tint, |(_, tint)| *tint)
    };
    let tile = Surface::Kerb.tile_metres();
    for ring in lower.iter().flatten() {
        for index in 0..ring.len() {
            // Backwards along the ring: the asphalt is on the right, where the face looks.
            let (from, to) = (
                Vec2::from_array(ring[(index + 1) % ring.len()]),
                Vec2::from_array(ring[index]),
            );
            let Some(direction) = (to - from).try_normalize() else {
                continue;
            };
            // The joints of the face are those of the stones on top of it
            // (which are the same read backwards).
            let face = WallPlane::new(from, direction, from.dot(direction));
            // Stretch by stretch of ground: the face follows it.
            for pair in relief::along(skin.terrain, from, to).windows(2) {
                let ground = (
                    skin.terrain.lattice_at(pair[0]),
                    skin.terrain.lattice_at(pair[1]),
                );
                let mesh = skin
                    .world
                    .chunk_at((pair[0] + pair[1]) * 0.5)
                    .surface(Surface::Kerb);
                face.sloped(
                    mesh,
                    tile,
                    (from.distance(pair[0]), from.distance(pair[1])),
                    (ground.0 - KERB, ground.1 - KERB),
                    ground,
                    shade(
                        of_the_side(pair[0].midpoint(pair[1]), direction.perp()),
                        0.9,
                    ),
                );
            }
        }
    }
}

/// What is walked or ridden on beside the carriageways: cycle paths, asphalt
/// and gravel paths, lawns, and the pavements.
fn paths_and_pavements(city: &City, grains: &Grains, skin: &mut Skin) {
    let level = |surface: Surface, tint: Tint, grain: Vec2| Laying {
        height: 0.0,
        surface,
        tint,
        grain,
        walked: true,
    };
    let asphalt = city
        .streets()
        .iter()
        .filter(|street| street.paving() == Paving::Asphalt && !street.is_carriageway());
    for path in by_importance(asphalt) {
        let tint = if path.kind() == StreetKind::Cycleway {
            shaded(asphalt_seen(CYCLE_PATH), path.name(), path.id().0)
        } else {
            of_its_year(path.name(), path.id().0)
        };
        skin.claim(
            &band(path.line().points(), path.width()),
            level(Surface::Asphalt, tint, grains.along(path)),
        );
    }
    for (square, region) in squares(city, Paving::Gravel) {
        let grain = square.outline().oriented_box().axis;
        let tint = square.tone().map_or(GRAVEL, gravel_seen_as);
        skin.claim(&region, level(Surface::Gravel, tint, grain));
    }
    let gravel = city
        .streets()
        .iter()
        .filter(|street| street.paving() == Paving::Gravel);
    for path in by_importance(gravel) {
        skin.claim(
            &band(path.line().points(), path.width()),
            level(Surface::Gravel, GRAVEL, grains.along(path)),
        );
    }
    lawns::lay(city, skin);
    streets::measured_sides(city, grains, skin);
    // A pavement on each side of every carriageway, laid along it.
    let roads = city
        .streets()
        .iter()
        .filter(|street| street.is_carriageway());
    for road in by_importance(roads.filter(|road| !streets::reaches_the_walls(road))) {
        // Of slabs, unless somebody saw what it is paved with.
        let (surface, tint) = road
            .beside()
            .and_then(Beside::rest)
            .and_then(streets::stone_surface)
            .map_or(PAVEMENT, |surface| (surface, streets::plain(surface)));
        skin.claim(
            &band(road.line().points(), road.width() + 2.0 * PAVEMENT_WIDTH),
            level(
                surface,
                shaded(tint, road.name(), road.id().0),
                grains.along(road),
            ),
        );
    }
    streets::out_to_the_houses(city, grains, skin);
}

/// The stretches of water of a city, each with the height of its surface.
#[derive(Debug, Clone, Default)]
pub(crate) struct Waters(Vec<(Region, f32)>);

impl Waters {
    /// The stretches of water, each an outline with its islands.
    pub(crate) fn stretches(&self) -> impl Iterator<Item = &Region> {
        self.0.iter().map(|(stretch, _)| stretch)
    }

    /// The height of the water at a point of the plan, if there is water.
    pub(crate) fn level_at(&self, point: Vec2) -> Option<f32> {
        self.0
            .iter()
            .find(|(stretch, _)| covers(stretch, point))
            .map(|(_, level)| *level)
    }
}

/// Whether a point is in a region: inside its outline and in none of its holes.
fn covers(region: &Region, point: Vec2) -> bool {
    let mut inside = false;
    for ring in region {
        for (index, from) in ring.iter().enumerate() {
            let to = ring[(index + 1) % ring.len()];
            if (from[1] > point.y) != (to[1] > point.y) {
                let across = from[0] + (point.y - from[1]) / (to[1] - from[1]) * (to[0] - from[0]);
                if point.x < across {
                    inside = !inside;
                }
            }
        }
    }
    inside
}

/// The height of the surface of a stretch of water: the one somebody
/// measured, if anybody did, or as far below its lowest bank as the bridges
/// of the city say.
fn level_of(city: &City, stretch: &Region) -> f32 {
    let lowest_bank = stretch
        .iter()
        .flatten()
        .map(|point| city.ground(Vec2::from_array(*point)))
        .fold(f32::INFINITY, f32::min);
    let lowest_bank = if lowest_bank.is_finite() {
        lowest_bank
    } else {
        0.0
    };
    let measured = city
        .areas()
        .iter()
        .filter(|area| {
            area.kind() == AreaKind::Water && covers(stretch, area.outline().interior_point())
        })
        .filter_map(Area::level)
        .fold(None, |lowest: Option<f32>, level| {
            Some(lowest.map_or(level, |low| low.min(level)))
        });
    match measured {
        // Water does not stand above its banks, whatever was measured.
        Some(level) => level.min(lowest_bank - FREEBOARD),
        None => lowest_bank - water_drop(city),
    }
}

/// The foot of a bank, black and green with weed.
const WEEDY: Tint = [0.09, 0.085, 0.045, 1.0];

/// What time did to the banks somebody looked at: stumps of masonry that
/// stand out of them, and what hangs from their joints.
fn worn_banks(city: &City, waters: &Waters, world: &mut World) {
    for bank in city.banks() {
        let wear = bank.wear();
        // The way the wall looks is where the water is.
        let place = |along: f32| {
            let (at, direction) = bank.line().point_at(along);
            let aside = direction.perp();
            let wet = |side: Vec2| waters.level_at(at + side * 0.8);
            wet(aside)
                .map(|level| (at, aside, level))
                .or_else(|| wet(-aside).map(|level| (at, -aside, level)))
        };
        let (surface, tint) = faced(bank.masonry(), bank.colour());
        for stump in &wear.stumps {
            let Some((at, out, level)) = place(stump.along) else {
                continue;
            };
            let foot = level + wear.weed;
            let middle = at + out * (stump.out * 0.5 - 0.1);
            let size = |low: f32, high: f32| Vec3::new(stump.wide, high - low, stump.out + 0.2);
            let along = to_world(out.perp(), 0.0);
            let mesh = world.chunk_at(at).surface(surface);
            let mut block = |low: f32, high: f32, tint: Tint| {
                if high > low {
                    let tile = surface.tile_metres();
                    mesh.block(to_world(middle, low), along, size(low, high), tile, tint);
                }
            };
            block(level - BANK_DEPTH, foot, WEEDY);
            block(foot, stump.top, shade(tint, 0.85));
        }
        for arch in &wear.blocked {
            if let Some((at, out, level)) = place(arch.along) {
                let mesh = world.chunk_at(at).surface(surface);
                walled_up(mesh, (at, out), (level + wear.weed, *arch), tint);
            }
        }
        for (number, growth) in wear.growth.iter().enumerate() {
            let Some((at, out, _)) = place(growth.along) else {
                continue;
            };
            let seed = u64::from(at.x.to_bits()) << 32 | u64::from(at.y.to_bits());
            let size = (growth.wide, growth.tall);
            let at = to_world(at, growth.height);
            let seed = seed ^ number as u64;
            crate::shrubs::on_a_wall(at, to_world(out, 0.0), size, seed, world);
        }
    }
}

/// A low arch walled up in a bank: its ring of bricks, a hand out of the
/// wall, and within it the masonry that shut it, paler and greyer.
fn walled_up(
    mesh: &mut MeshBuffer,
    (at, out): (Vec2, Vec2),
    (foot, arch): (f32, Blocked),
    tint: Tint,
) {
    const STEPS: usize = 10;
    const RING: f32 = 0.3;
    let along = out.perp();
    let toward = to_world(out, 0.0);
    let grain = to_world(along, 0.0);
    let on = |x: f32, y: f32, proud: f32| to_world(at + along * x + out * proud, y);
    let curve = |more: f32| {
        (0..=STEPS).map(move |step| {
            let turn = core::f32::consts::PI * step as f32 / STEPS as f32;
            let (half, rise) = (arch.wide * 0.5 + more, arch.crown - arch.springing + more);
            (-half * turn.cos(), arch.springing + rise * turn.sin())
        })
    };
    let tile = Surface::PaleBrick.tile_metres();
    let within = [tint[0] * 0.95, tint[1] * 1.12, tint[2] * 1.2, 1.0];
    let ring = [tint[0] * 0.9, tint[1] * 0.72, tint[2] * 0.6, 1.0];
    let inner: Vec<(f32, f32)> = curve(0.0).collect();
    let outer: Vec<(f32, f32)> = curve(RING).collect();
    for (near, far) in inner.windows(2).zip(outer.windows(2)) {
        let floor = |(x, _): (f32, f32)| on(x, foot.min(arch.springing), 0.03);
        let lit = |(x, y): (f32, f32)| on(x, y, 0.03);
        let proud = |(x, y): (f32, f32)| on(x, y, 0.07);
        let quads = [
            (
                [floor(near[0]), floor(near[1]), lit(near[1]), lit(near[0])],
                within,
            ),
            (
                [proud(near[0]), proud(near[1]), proud(far[1]), proud(far[0])],
                ring,
            ),
        ];
        for ([a, b, c, d], tint) in quads {
            facing(mesh, [a, b, c], toward, grain, tile, tint);
            facing(mesh, [a, c, d], toward, grain, tile, tint);
        }
    }
}

/// The bank of a river nobody looked at: stone.
const BANK: (Surface, Tint) = (Surface::Stone, [0.8, 0.79, 0.76, 1.0]);

/// What a wall by the water is faced with, as somebody saw it.
fn faced(masonry: Masonry, colour: Option<Colour>) -> (Surface, Tint) {
    let seen = colour.map(tint);
    let plain = [0.93, 0.93, 0.93, 1.0];
    match masonry {
        Masonry::Brick => colour.map_or((Surface::Brick, plain), crate::brickwork::laid),
        Masonry::OldBrick => (
            Surface::OldBrick,
            crate::barriers::old(seen.unwrap_or(crate::barriers::REDS)),
        ),
        Masonry::Concrete | Masonry::Plaster => (Surface::Plaster, seen.unwrap_or(BANK.1)),
        Masonry::Stone => (Surface::Stone, seen.unwrap_or(BANK.1)),
        Masonry::Marble => (Surface::Marble, seen.unwrap_or(plain)),
        Masonry::Sheet => (Surface::Metal, seen.unwrap_or(plain)),
        Masonry::Corten => (Surface::Corten, seen.unwrap_or(PLAIN)),
    }
}

/// The water, each stretch at its level, and the banks that hold it: from
/// the ground beside the water down to its bed.
fn water_and_banks(city: &City, water: &[Region], world: &mut World) -> Waters {
    let terrain = city.terrain();
    let decks = crate::bridges::decks_of_today(city);
    let mut waters = Vec::with_capacity(water.len());
    for stretch in water {
        let level = level_of(city, stretch);
        lay(
            world,
            std::slice::from_ref(stretch),
            Laying {
                height: level,
                surface: Surface::Water,
                tint: [1.0, 1.0, 1.0, 1.0],
                grain: Vec2::X,
                walked: false,
            },
            None,
        );
        let bed = level - BANK_DEPTH;
        for ring in stretch {
            let mut offset = 0.0;
            for index in 0..ring.len() {
                // Backwards along the ring: the water is on the right, where the wall faces.
                let (a, b) = (
                    Vec2::from_array(ring[(index + 1) % ring.len()]),
                    Vec2::from_array(ring[index]),
                );
                let length = a.distance(b);
                let Some(direction) = (b - a).try_normalize() else {
                    continue;
                };
                let wall = WallPlane::new(a, direction, offset);
                let inland = Vec2::new(-direction.y, direction.x);
                for pair in quays::bank_pieces(terrain, &decks, a, b).windows(2) {
                    let middle = (pair[0] + pair[1]) * 0.5;
                    let seen = city.banks().iter().find(|bank| bank.holds(middle));
                    let (surface, tint) =
                        seen.map_or(BANK, |bank| faced(bank.masonry(), bank.colour()));
                    let mesh = world.chunk_at(middle).surface(surface);
                    let top = |at: Vec2| quays::bank_top(terrain, &decks, (at, middle), inland);
                    let tops = (top(pair[0]), top(pair[1]));
                    let ends = (a.distance(pair[0]), a.distance(pair[1]));
                    let tile = surface.tile_metres();
                    // The foot is dark up to where the water comes and goes.
                    let weed = seen.map_or(0.0, |bank| bank.wear().weed);
                    let foot = level + weed;
                    if weed > 0.0 && foot < tops.0.min(tops.1) {
                        wall.sloped(mesh, tile, ends, (bed, bed), (foot, foot), WEEDY);
                        wall.sloped(mesh, tile, ends, (foot, foot), tops, tint);
                    } else {
                        wall.sloped(mesh, tile, ends, (bed, bed), tops, tint);
                    }
                }
                offset += length;
            }
        }
        waters.push((stretch.clone(), level));
    }
    Waters(waters)
}

/// The roadways of the stone bridges: each from one end of its bridge to
/// the other, as wide as the bridge lays it.
fn stone_roadways(city: &City) -> Vec<Region> {
    city.monuments()
        .iter()
        .filter_map(|monument| match monument {
            Monument::Bridge(bridge) => {
                let (from, to) = (bridge.from(), bridge.to());
                let along = (to - from).try_normalize()?;
                Some(bar(
                    from.midpoint(to),
                    along,
                    from.distance(to) * 0.5,
                    stone_bridge::roadway_half(bridge),
                ))
            }
            Monument::Arch(_)
            | Monument::Temple(_)
            | Monument::ClockTower(_)
            | Monument::Fountain(_)
            | Monument::Statue(_)
            | Monument::Castle(_) => None,
        })
        .collect()
}

/// The water that stands on a paving, a few centimetres of it: one sees the
/// stones through it and walks on them. Over a basin somebody measured (a
/// quay) it is level, as water is.
fn films(city: &City, world: &mut World) {
    let terrain = city.terrain();
    for area in city.areas() {
        let Some(deep) = area.film() else { continue };
        let middle = area.outline().centroid();
        let basin = terrain
            .quays()
            .iter()
            .find_map(|quay| quay.height_at(middle));
        lay(
            world,
            &[region_of(area.outline(), area.holes())],
            Laying {
                height: basin.unwrap_or(0.0) + deep,
                surface: Surface::Shallows,
                tint: [1.0, 1.0, 1.0, 1.0],
                grain: Vec2::X,
                walked: false,
            },
            basin.is_none().then_some(terrain),
        );
    }
}

/// Builds the ground of the whole city, and says where its water is and
/// how high.
pub(crate) fn ground(city: &City, world: &mut World) -> Waters {
    let water = union(
        &city
            .areas()
            .iter()
            .filter(|area| area.kind() == AreaKind::Water)
            .map(|area| region_of(area.outline(), area.holes()))
            .collect::<Vec<_>>(),
    );
    // Decks: where a bridge covers the water.
    let decks: Vec<Region> = city
        .streets()
        .iter()
        .filter(|street| street.is_bridge())
        .flat_map(crate::bridges::deck_of)
        .collect();
    let grains = Grains::of(city);
    let mut skin = Skin {
        taken: Taken::default(),
        world,
        terrain: city.terrain(),
    };
    skin.taken.take(&difference(&water, &union(&decks)));
    // A stone bridge lays its own roadway: nothing else is laid there.
    skin.taken.take(&union(&stone_roadways(city)));
    // The quays, lower than all the rest, which is cut around them.
    let bounds = city.bounds();
    let everything: Region = vec![vec![
        bounds.min.to_array(),
        [bounds.max.x, bounds.min.y],
        bounds.max.to_array(),
        [bounds.min.x, bounds.max.y],
    ]];
    quays::lay(city, &everything, &mut skin);
    // Nor under a platform, which hides it.
    tracks::platforms(city, &mut skin);
    covers::lay(city, Where::Paving, &grains, &mut skin);
    inlays(city, &grains, false, &mut skin);
    stone_pavings(city, &grains, &mut skin);
    let lower = carriageways(city, &grains, &mut skin);
    kerbs(city, &lower, &grains, &mut skin);
    tracks::beds(city, &mut skin);
    paths_and_pavements(city, &grains, &mut skin);

    let plain = |surface: Surface, tint: Tint, height: f32| Laying {
        height,
        surface,
        tint,
        grain: grains.town,
        walked: false,
    };
    skin.claim(
        std::slice::from_ref(&everything),
        plain(LEFTOVER.0, LEFTOVER.1, 0.0),
    );
    // Beyond the map the land goes on: fields as far as the eye reaches,
    // so the town does not float on nothing.
    let wide = bounds.grown(COUNTRY);
    let country: Region = vec![vec![
        wide.min.to_array(),
        [wide.max.x, wide.min.y],
        wide.max.to_array(),
        [wide.min.x, wide.max.y],
    ]];
    // At the edge of the map the ground is level (the terrain sees to it):
    // the fields go on at that height.
    let rim = [wide.min, wide.max, Vec2::new(wide.min.x, wide.max.y)]
        .into_iter()
        .map(|corner| city.ground(corner))
        .fold(city.ground(Vec2::new(wide.max.x, wide.min.y)), f32::min);
    lay(
        skin.world,
        &difference(&[country], &[everything]),
        plain(Surface::Grass, FIELDS, rim - 0.02),
        None,
    );
    films(city, skin.world);
    quays::walls(city, skin.world);
    let waters = water_and_banks(city, &water, skin.world);
    worn_banks(city, &waters, skin.world);
    waters
}

#[cfg(test)]
mod tests {
    use rimini_domain::bank::Bank;
    use rimini_domain::city::City;
    use rimini_domain::fixtures;

    use glam::Vec3;

    use rimini_domain::cover::Cover;

    use super::*;

    /// The area of the flat faces of a mesh, seen from above. With `within`,
    /// only what lies inside a rectangle of the plan: the town without the
    /// fields around it.
    fn flat_area_in(mesh: &MeshBuffer, within: Option<Aabb>) -> f32 {
        mesh.indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| {
                let [a, b, c] = [0, 1, 2].map(|i| Vec3::from_array(mesh.positions[t[i] as usize]));
                let middle = (a + b + c) / 3.0;
                let inside =
                    within.is_none_or(|bounds| bounds.contains(Vec2::new(middle.x, -middle.z)));
                if inside {
                    (b - a).cross(c - a).y * 0.5
                } else {
                    0.0
                }
            })
            .sum()
    }

    fn flat_area(mesh: &MeshBuffer) -> f32 {
        flat_area_in(mesh, None)
    }

    /// The triangle of a surface under a point of the plan: its corners in
    /// the world, their texture coordinates and their tints.
    fn under(world: &World, surface: Surface, at: Vec2) -> Option<[(Vec3, Vec2, Tint); 3]> {
        for (_, chunk) in world.chunks() {
            for (_, mesh) in chunk.surfaces().filter(|(found, _)| *found == surface) {
                for corner in mesh.indices.as_chunks::<3>().0 {
                    let [a, b, c] = corner.map(|index| {
                        let index = index as usize;
                        (
                            Vec3::from_array(mesh.positions[index]),
                            Vec2::from_array(mesh.uvs[index]),
                            mesh.colours[index],
                        )
                    });
                    let plan = |corner: Vec3| Vec2::new(corner.x, -corner.z);
                    let side =
                        |from: Vec3, to: Vec3| (plan(to) - plan(from)).perp_dot(at - plan(from));
                    let sides = [side(a.0, b.0), side(b.0, c.0), side(c.0, a.0)];
                    let flat = (b.0 - a.0).cross(c.0 - a.0).y.abs() > 1e-6;
                    if flat && (sides.iter().all(|s| *s >= 0.0) || sides.iter().all(|s| *s <= 0.0))
                    {
                        return Some([a, b, c]);
                    }
                }
            }
        }
        None
    }

    /// A point of the invented district, given as on its unturned layout.
    fn of_the_district(x: f32, y: f32) -> Vec2 {
        let (sin, cos) = sin_cos(0.66);
        Vec2::new(x * cos - y * sin, x * sin + y * cos)
    }

    fn district() -> (City, World) {
        let city = City::new(fixtures::district_parts()).expect("a city");
        let mut world = World::default();
        ground(&city, &mut world);
        (city, world)
    }

    #[test]
    fn a_square_of_gravel_is_laid_in_the_colour_it_was_seen_in() {
        let grey = gravel_seen_as(Tone::FromTheGround(Colour([170, 166, 155])));
        assert!(grey.iter().all(|channel| (channel - 1.0).abs() < 1e-6));
        // As pale as the photograph at most, and then it keeps its hue.
        let pale = gravel_seen_as(Tone::FromTheGround(Colour([191, 174, 159])));
        assert!((pale[0] - 1.0).abs() < 1e-6 && pale[2] < pale[1] && pale[1] < 0.9);
    }

    #[test]
    fn a_film_of_water_lies_over_its_paving_and_takes_nothing_from_it() {
        let paved = |world: &World, surface: Surface| -> f32 {
            let chunks = world.chunks().flat_map(|(_, chunk)| chunk.surfaces());
            let found = chunks.filter(|(found, _)| *found == surface);
            found.map(|(_, mesh)| flat_area(mesh)).sum()
        };
        let mut parts = fixtures::district_parts();
        let square = parts
            .areas
            .iter_mut()
            .find(|area| matches!(area.kind(), AreaKind::Square(paving) if paving.is_stone()))
            .expect("a square");
        let size = square.outline().area();
        *square = square.clone().under_water(0.05);
        let city = City::new(parts).expect("a city");
        let mut wet = World::default();
        ground(&city, &mut wet);
        let (_, dry) = district();
        assert!((paved(&wet, Surface::Shallows) - size).abs() < 1.0);
        assert_eq!(paved(&dry, Surface::Shallows), 0.0);
        for surface in [Surface::Slabs, Surface::Sett, Surface::Porphyry] {
            assert!((paved(&wet, surface) - paved(&dry, surface)).abs() < 0.5);
        }
        // It is as high over the stones as it was told.
        let film = wet.chunks().flat_map(|(_, chunk)| chunk.surfaces());
        let film = film.filter(|(surface, _)| *surface == Surface::Shallows);
        for (_, mesh) in film {
            assert!(mesh.positions.iter().all(|at| {
                let ground = city.ground(Vec2::new(at[0], -at[2]));
                (at[1] - ground - 0.05).abs() < 1e-3
            }));
        }
    }

    #[test]
    fn the_ground_is_one_skin_without_gaps_or_overlaps() {
        let (city, world) = district();
        let mut dry = 0.0;
        let mut wet = 0.0;
        let mut seen = std::collections::BTreeSet::new();
        for (_, chunk) in world.chunks() {
            for (surface, mesh) in chunk.surfaces() {
                seen.insert(surface);
                match surface {
                    Surface::Water => wet += flat_area(mesh),
                    // Stone is what stands upright, the banks; the stones
                    // of the kerbs lie flat and their faces stand.
                    Surface::Stone | Surface::Kerb => {
                        dry += flat_area_in(mesh, Some(city.bounds()));
                    }
                    // Every flat face looks up: a negative area would be upside down.
                    _ => {
                        assert!(mesh.normals.iter().all(|normal| normal[1] > 0.999));
                        dry += flat_area_in(mesh, Some(city.bounds()));
                    }
                }
            }
        }
        for expected in [
            Surface::Slabs,
            Surface::Sett,
            Surface::Asphalt,
            Surface::Gravel,
            Surface::Grass,
            Surface::Water,
            Surface::Stone,
            Surface::Kerb,
            Surface::Paint,
        ] {
            assert!(seen.contains(&expected), "no {expected:?}");
        }
        // Land plus open water is the whole map; the bridge deck covers part
        // of the river, but the bridge lays its own roadway (43 m by 8,
        // five of them on the banks): the ground leaves that to it.
        let size = city.bounds().size();
        let river: f32 = city
            .areas()
            .iter()
            .filter(|a| a.kind() == AreaKind::Water)
            .map(|a| a.outline().area())
            .sum();
        assert!((wet - river).abs() < 1.0, "{wet} vs {river}");
        let (deck, roadway) = (8.0 * 38.0, 8.0 * 43.0);
        assert!(
            (dry - (size.x * size.y - river + deck - roadway)).abs() < 25.0,
            "{dry} m² of land"
        );
    }

    #[test]
    fn a_carriageway_lies_a_kerb_lower_than_the_pavements_beside_it() {
        let (_, world) = district();
        // The ring road, nine metres wide, runs along y = -140 of the layout.
        let on_the_road = of_the_district(80.0, -142.0);
        let road = under(&world, Surface::Asphalt, on_the_road).expect("asphalt");
        assert!(
            road.iter()
                .all(|(corner, ..)| (corner.y + KERB).abs() < 1e-5)
        );
        // Half a metre beyond its edge, the pavement: level with the doorsteps.
        let beside = of_the_district(80.0, -140.0 - 4.5 - 0.9);
        let pavement = under(&world, Surface::Slabs, beside).expect("a pavement");
        assert!(pavement.iter().all(|(corner, ..)| corner.y.abs() < 1e-5));
        // Between the two, the kerb: a row of stones, and a face going down.
        let on_the_kerb = of_the_district(80.0, -140.0 - 4.5 - 0.12);
        let stone = under(&world, Surface::Kerb, on_the_kerb).expect("a kerb stone");
        assert!(stone.iter().all(|(corner, ..)| corner.y.abs() < 1e-5));
        let faces = world
            .chunks()
            .flat_map(|(_, chunk)| chunk.surfaces().collect::<Vec<_>>())
            .filter(|(surface, _)| *surface == Surface::Kerb)
            .flat_map(|(_, mesh)| mesh.positions.iter().zip(&mesh.normals))
            .filter(|(position, normal)| normal[1].abs() < 1e-3 && position[1] > -KERB - 1e-4)
            .count();
        assert!(faces > 100, "{faces} corners of kerb faces");
        // A stone street of the old town is level from wall to wall.
        let corso = under(&world, Surface::Sett, of_the_district(100.0, 0.0)).expect("sett");
        assert!(corso.iter().all(|(corner, ..)| corner.y.abs() < 1e-5));
    }

    #[test]
    fn lane_lines_are_dashes_between_the_lanes_that_have_lines() {
        let road = |lanes: Option<u8>, one_way: bool| {
            Street::new(
                rimini_domain::city::ElementId(7),
                vec![Vec2::ZERO, Vec2::new(60.0, 0.0)],
                StreetKind::Local,
                Some(7.0),
                Some(Paving::Asphalt),
                None,
                false,
            )
            .expect("a street")
            .with_traffic(lanes, one_way)
        };
        // Two ways on seven metres: dashes of three metres down the middle,
        // none within seven metres of either end.
        let dashes = lane_lines(&road(None, false));
        assert_eq!(dashes.len(), 6);
        for dash in &dashes {
            let ring = &dash[0];
            assert!(ring.iter().all(|corner| corner[1].abs() < 0.07), "{ring:?}");
            assert!(ring.iter().all(|corner| (7.0..=53.0).contains(&corner[0])));
            assert!((area(std::slice::from_ref(dash)) - 3.0 * 0.12).abs() < 1e-3);
        }
        // One way and nobody counted two lanes: no line. Three counted: two lines.
        assert_eq!(lane_lines(&road(None, true)).len(), 0);
        assert_eq!(lane_lines(&road(Some(3), true)).len(), 12);
        // No lines where the map says there are none.
        assert_eq!(lane_lines(&road(Some(2), false).unlined()).len(), 0);
    }

    #[test]
    fn a_crossing_is_painted_in_stripes_from_kerb_to_kerb() {
        let (_, world) = district();
        // The crossing of the ring road is at (35, -140) of the layout.
        let (middle, along) = (of_the_district(35.0, -140.0), of_the_district(1.0, 0.0));
        let near = |position: &[f32; 3]| {
            let offset = Vec2::new(position[0], -position[2]) - middle;
            offset.dot(along).abs() < 2.0 && offset.dot(along.perp()).abs() < 5.0
        };
        let mut painted = 0.0;
        for (_, chunk) in world.chunks() {
            for (_, mesh) in chunk
                .surfaces()
                .filter(|(surface, _)| *surface == Surface::Paint)
            {
                for corner in mesh.indices.as_chunks::<3>().0 {
                    let [a, b, c] = corner.map(|index| mesh.positions[index as usize]);
                    if [a, b, c].iter().all(near) {
                        let [a, b, c] = [a, b, c].map(Vec3::from_array);
                        // Cut into the asphalt, at its level: not laid over it.
                        assert!((a.y + KERB).abs() < 1e-5);
                        painted += (b - a).cross(c - a).length() * 0.5;
                    }
                }
            }
        }
        // Eight stripes of three metres by half a metre, and a bit of lane line between them.
        assert!((11.9..12.9).contains(&painted), "{painted} m² of paint");
        // On a stripe there is paint and no asphalt; between two stripes, asphalt.
        let stripe = middle + along.perp() * 0.5;
        assert!(under(&world, Surface::Paint, stripe).is_some());
        assert!(under(&world, Surface::Asphalt, stripe).is_none());
        assert!(under(&world, Surface::Asphalt, middle + along.perp() * 1.0).is_some());
    }

    #[test]
    fn boards_of_grating_lie_flush_in_the_lawn_each_in_its_frame() {
        let mut parts = fixtures::hilly_district_parts();
        let lawn = parts
            .areas
            .iter()
            .find(|area| area.kind() == AreaKind::Green)
            .map(|area| area.outline().interior_point())
            .expect("a lawn");
        let line = rimini_domain::shape::Polyline::new([lawn - Vec2::X, lawn + Vec2::X]);
        parts.inlays = Inlay::boards(&line.expect("a line"), (0.6, 1.4), 1.0).expect("boards");
        let city = City::new(parts).expect("a district");
        let mut world = World::default();
        ground(&city, &mut world);
        for board in [-0.5, 0.5] {
            let middle = lawn + Vec2::X * board;
            let [a, b, c] = under(&world, Surface::Grating, middle).expect("a grating");
            // It lies on the ground, it is no step.
            for corner in [a, b, c] {
                let at = Vec2::new(corner.0.x, -corner.0.z);
                assert!((corner.0.y - city.ground(at)).abs() < 0.01, "{at}");
            }
            // The frame, three centimetres of steel, and then grass.
            let frame = middle + Vec2::Y * 0.685;
            assert!(under(&world, Surface::Corten, frame).is_some());
            assert!(under(&world, Surface::Grating, frame).is_none());
            assert!(under(&world, Surface::Grass, frame).is_none());
        }
        assert!(under(&world, Surface::Grass, lawn).is_some(), "between two");
    }

    #[test]
    fn what_is_drawn_into_a_square_is_laid_in_its_own_stone_and_the_paving_goes_around() {
        let (city, world) = district();
        let stone = |at: Vec2| under(&world, INLAY.0, at).is_some();
        let slabs = |at: Vec2| under(&world, Surface::Slabs, at).is_some();
        let mut seen = [false; 3];
        for inlay in city.inlays() {
            match *inlay {
                Inlay::Stripe {
                    from, to, width, ..
                } => {
                    seen[0] = true;
                    // Near one end, far from whatever crosses it in the middle.
                    let (on, beside) = (from.lerp(to, 0.1), (to - from).normalize().perp());
                    assert!(stone(on) && !slabs(on), "on the stripe at {on}");
                    let off = on + beside * (width * 0.5 + 0.5);
                    assert!(slabs(off) && !stone(off), "beside the stripe at {off}");
                    // The stone runs along the stripe.
                    let [a, b, c] = under(&world, INLAY.0, on).expect("stone");
                    let plan = |corner: Vec3| Vec2::new(corner.x, -corner.z);
                    let (ab, ac) = (plan(b.0) - plan(a.0), plan(c.0) - plan(a.0));
                    let (du_ab, du_ac) = (b.1.x - a.1.x, c.1.x - a.1.x);
                    let slope = Vec2::new(du_ab * ac.y - du_ac * ab.y, du_ac * ab.x - du_ab * ac.x)
                        / ab.perp_dot(ac);
                    assert!(slope.dot(beside).abs() < 1e-3, "{slope}");
                }
                Inlay::Ring {
                    centre,
                    radius,
                    width,
                    ..
                } => {
                    seen[1] = true;
                    // Halfway between the two stripes that cross in the middle.
                    let out = of_the_district(1.0, 1.0).normalize();
                    assert!(stone(centre + out * radius), "on the ring");
                    let inside = centre + out * (radius - width);
                    assert!(slabs(inside) && !stone(inside), "inside the ring");
                    assert!(slabs(centre + out * (radius + width)), "outside the ring");
                }
                Inlay::Sun {
                    centre,
                    disc,
                    tips,
                    rays,
                    towards,
                } => {
                    seen[2] = true;
                    let stone = |at: Vec2| under(&world, Surface::Limestone, at).is_some();
                    // Between the two stripes that cross the disc, of another stone.
                    let aside = (towards + towards.perp()) * disc * 0.4;
                    assert!(stone(centre + aside), "on the disc");
                    // The second ray, and the gap between it and the third,
                    // halfway out: where a flame crosses its own middle line.
                    let turned = |rays_round: f32| {
                        let (sin, cos) = sin_cos(TAU * rays_round / f32::from(rays));
                        Vec2::new(
                            towards.x * cos - towards.y * sin,
                            towards.x * sin + towards.y * cos,
                        )
                    };
                    let halfway = disc * 0.8 + (tips - disc * 0.8) * 0.5;
                    let on = centre + turned(1.0) * halfway;
                    assert!(stone(on) && !slabs(on), "on a flame at {on}");
                    let between = centre + turned(1.5) * halfway;
                    assert!(slabs(between) && !stone(between), "between two flames");
                    assert!(
                        slabs(centre + turned(1.0) * (tips + 0.3)),
                        "beyond the tips"
                    );
                }
            }
        }
        assert_eq!(
            seen, [true; 3],
            "the district has a stripe, a ring and a sun"
        );
    }

    #[test]
    fn the_colours_of_the_painted_pavings_are_those_they_are_painted_in() {
        // If a painter changes, the tints made from these colours go wrong.
        let painted = [
            Surface::Porphyry,
            Surface::Flagstone,
            Surface::Granite,
            Surface::Pebbles,
            Surface::SawnSlabs,
            Surface::Cubes,
            Surface::SplitSlabs,
            Surface::TwoToneCubes,
        ];
        for (surface, written) in painted.into_iter().zip(PAINTED) {
            let texture = rimini_materials::paint(surface, 256);
            let pixels = (texture.albedo.len() / 4) as f32;
            for (channel, wanted) in written.into_iter().enumerate() {
                let mean = texture
                    .albedo
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|pixel| f32::from(pixel[channel]))
                    .sum::<f32>()
                    / pixels;
                assert!(
                    (mean - wanted).abs() < 3.0,
                    "{surface:?}: {mean} for {wanted}"
                );
            }
            assert!(
                AS_LAID
                    .iter()
                    .any(|(known, colour)| *known == surface && *colour == written)
            );
        }
        // Every stone paving has its colour (boards take that of old timber).
        for (_, surface) in STONE.into_iter().filter(|(paving, _)| paving.is_stone()) {
            assert!(
                AS_LAID.iter().any(|(known, _)| *known == surface),
                "{surface:?}"
            );
        }
    }

    #[test]
    fn a_square_somebody_saw_from_above_is_laid_in_that_colour() {
        // Darker than the photograph of the slabs: exactly the part of it that colour is.
        let dark = toned(Surface::Slabs, Colour([95, 86, 76]));
        assert!(
            dark[..3].iter().all(|part| (part - 0.6).abs() < 0.01),
            "{dark:?}"
        );
        // Never soot.
        let black = toned(Surface::Slabs, Colour([10, 10, 10]));
        assert_eq!(black, [DARKEST_TONE, DARKEST_TONE, DARKEST_TONE, 1.0]);
        // Brown planks stay brown: more red than blue, by far.
        let deck = toned(Surface::Wood, Colour([125, 89, 56]));
        assert!(deck[0] > deck[2] * 2.0 && deck[0] < DARKEST_TONE);
        // Lighter and greyer than the photograph: as grey, and no lighter than it can be.
        let grey = toned(Surface::Slabs, Colour([199, 200, 192]));
        let laid = [0, 1, 2].map(|channel| grey[channel] * AS_LAID[0].1[channel]);
        let (low, high) = (
            laid.iter().copied().fold(f32::MAX, f32::min),
            laid.iter().copied().fold(0.0, f32::max),
        );
        assert!(high - low < 6.0, "{laid:?} is grey");
        assert!(
            grey[..3].iter().all(|part| *part <= 1.0) && grey[2] > 0.999,
            "{grey:?}"
        );
        // In the district the square has no colour of its own; given one, its slabs take it.
        let mut parts = fixtures::district_parts();
        let seen = Colour([120, 118, 110]);
        parts.areas = parts
            .areas
            .into_iter()
            .map(|area| match area.kind() {
                AreaKind::Square(Paving::Slabs) => area.with_tone(Tone::FromTheAir(seen)),
                _ => area,
            })
            .collect();
        let city = City::new(parts).expect("a city");
        let mut world = World::default();
        ground(&city, &mut world);
        let square = city
            .areas()
            .iter()
            .find(|area| area.tone().is_some())
            .expect("the square");
        // Away from the design in its middle.
        let at = square.outline().points()[0].lerp(square.outline().bounds().centre(), 0.3);
        let [corner, _, _] = under(&world, Surface::Slabs, at).expect("slabs");
        let wanted = toned(Surface::Slabs, seen);
        for channel in 0..3 {
            // Mottled a little darker here and there, never lighter.
            let part = corner.2[channel] / wanted[channel];
            assert!(
                (1.0 - MOTTLING - 1e-3..=1.0 + 1e-3).contains(&part),
                "{part}"
            );
        }
    }

    #[test]
    fn a_square_seen_from_the_ground_comes_out_in_the_colour_of_its_stone() {
        // The cubes before the Arch of Augustus, in full sun.
        let stone = Colour([157, 135, 114]);
        let laid = AS_LAID[1].1;
        assert_eq!(AS_LAID[1].0, Surface::Sett);
        // What the eye sees: the light of the picture, the part of it the tint leaves.
        let shown = |tint: Tint| {
            [0, 1, 2].map(|channel| {
                255.0 * ((laid[channel] / 255.0).powf(GAMMA) * tint[channel]).powf(GAMMA.recip())
            })
        };
        let warmth = |[red, _, blue]: [f32; 3]| red / blue;
        let wanted = 157.0 / 114.0;
        let from_the_ground = shown(seen_as(Surface::Sett, Tone::FromTheGround(stone)));
        assert!(
            (warmth(from_the_ground) - wanted).abs() < 0.01,
            "{from_the_ground:?}"
        );
        // From the air the same colour is a hint: half of the way, as it always was.
        let hint = seen_as(Surface::Sett, Tone::FromTheAir(stone));
        assert_eq!(hint, toned(Surface::Sett, stone));
        assert!(warmth(shown(hint)) < wanted - 0.1, "{hint:?}");
    }

    #[test]
    fn a_paving_is_laid_along_its_street_and_mottled() {
        let (_, world) = district();
        // The Corso runs along the x of the layout, which is turned on the plan.
        let (along, tile) = (of_the_district(1.0, 0.0), Surface::Sett.tile_metres());
        let [a, b, c] = under(&world, Surface::Sett, of_the_district(100.0, 0.5)).expect("sett");
        let plan = |corner: Vec3| Vec2::new(corner.x, -corner.z);
        // How the first texture coordinate changes over the plan.
        let (ab, ac) = (plan(b.0) - plan(a.0), plan(c.0) - plan(a.0));
        let (du_ab, du_ac) = (b.1.x - a.1.x, c.1.x - a.1.x);
        let turn = ab.perp_dot(ac);
        let slope = Vec2::new(du_ab * ac.y - du_ac * ab.y, du_ac * ab.x - du_ab * ac.x) / turn;
        assert!((slope.dot(along) - 1.0 / tile).abs() < 1e-3, "{slope}");
        assert!(slope.dot(along.perp()).abs() < 1e-3, "{slope}");
        // No corner of what is walked on is far from the next, and the tints differ from place to place.
        let mut tints = std::collections::BTreeSet::new();
        let mut longest = 0.0_f32;
        for (_, chunk) in world.chunks() {
            for (_, mesh) in chunk
                .surfaces()
                .filter(|(surface, _)| *surface == Surface::Sett)
            {
                for corner in mesh.indices.as_chunks::<3>().0 {
                    let [a, b, c] =
                        corner.map(|index| Vec3::from_array(mesh.positions[index as usize]));
                    longest = longest
                        .max(a.distance(b))
                        .max(b.distance(c))
                        .max(c.distance(a));
                }
                tints.extend(mesh.colours.iter().map(|tint| (tint[0] * 200.0) as u32));
            }
        }
        assert!(longest <= FINEST * 2.0, "a side of {longest} m");
        assert!(tints.len() > 12, "{} shades", tints.len());
    }

    #[test]
    fn flagstones_are_laid_from_the_middle_of_their_street() {
        // Via dei Fabbri of the district is of flagstones: it runs north
        // along x = -70 of the layout.
        let (_, world) = district();
        let tile = Surface::Flagstone.tile_metres();
        let v_at = |x: f32, y: f32| {
            let at = of_the_district(x, y);
            let [a, b, c] = under(&world, Surface::Flagstone, at).expect("flagstones");
            // The texture coordinate at the point itself, from the corners.
            let plan = |corner: Vec3| Vec2::new(corner.x, -corner.z);
            let (ab, ac, ap) = (plan(b.0) - plan(a.0), plan(c.0) - plan(a.0), at - plan(a.0));
            let turn = ab.perp_dot(ac);
            let (s, t) = (ap.perp_dot(ac) / turn, ab.perp_dot(ap) / turn);
            a.1 + (b.1 - a.1) * s + (c.1 - a.1) * t
        };
        let x = -70.0;
        // On the middle line the texture is at its top edge (the points of
        // the herringbone); a metre to either side it is a metre down or up: mirrored.
        let (on, left, right) = (v_at(x, 40.0), v_at(x - 1.0, 40.0), v_at(x + 1.0, 40.0));
        assert!(on.y.abs() < 0.02, "{on}");
        assert!((left.y.abs() - 1.0 / tile).abs() < 1e-3, "{left}");
        assert!((left.y + right.y).abs() < 1e-3, "{left} {right}");
        // Along the street the texture runs with it.
        let further = v_at(x, 43.0);
        assert!(((further.x - on.x).abs() - 3.0 / tile).abs() < 1e-3);
    }

    #[test]
    fn a_street_is_paved_to_the_houses_in_what_was_seen_beside_it_or_in_its_own_stone() {
        let (city, world) = district();
        let there = |x: f32, y: f32| -> Vec<Surface> {
            let at = of_the_district(x, y);
            let is = |surface: &Surface| under(&world, *surface, at).is_some();
            Surface::ALL.into_iter().filter(is).collect()
        };
        // Via dei Fabbri (x = -70, 5.5 m wide): flagstones, then on either
        // side a course of long stones, a band of cubes, and sawn slabs.
        for side in [-1.0, 1.0] {
            for (out, surface) in [
                (0.0, Surface::Flagstone),
                (2.7, Surface::Flagstone),
                (2.95, Surface::Kerb),
                (3.4, Surface::Cubes),
                (3.8, Surface::SawnSlabs),
                (8.0, Surface::SawnSlabs),
            ] {
                assert_eq!(there(-70.0 + side * out, 40.0), [surface], "{out} m");
            }
        }
        // Vicolo dei Tintori (x = -140) is of porphyry and nobody said what
        // is beside it: porphyry to the houses, and not beyond its reach.
        assert_eq!(there(-140.0, 40.0), [Surface::Porphyry]);
        assert_eq!(there(-144.0, 40.0), [Surface::Porphyry]);
        assert_ne!(there(-140.0 - 5.5 * 0.5 - 4.0, 40.0), [Surface::Porphyry]);
        // It takes nothing from what has a shape of its own.
        let lawn = city
            .areas()
            .iter()
            .find(|area| area.kind() == AreaKind::Green)
            .expect("a park");
        let inside = lawn.outline().interior_point();
        assert!(under(&world, Surface::Grass, inside).is_some());
    }

    #[test]
    fn the_strips_of_a_street_go_on_from_stretch_to_stretch_and_stop_at_its_end() {
        // The lane of flagstones drawn in two stretches with a bend between
        // them, as the map draws a street; it ends in the middle of nowhere.
        let mut parts = fixtures::district_parts();
        let lane = parts
            .streets
            .iter()
            .position(|street| street.paving() == Paving::Flagstone)
            .map(|index| parts.streets.remove(index))
            .expect("the lane");
        let [bend, south, north] =
            [(-70.0, 30.0), (-70.0, 5.0), (-68.0, 55.0)].map(|(x, y)| of_the_district(x, y));
        for (number, line) in [(9001, vec![south, bend]), (9002, vec![bend, north])] {
            let stretch = Street::new(
                rimini_domain::city::ElementId(number),
                line,
                lane.kind(),
                Some(lane.width()),
                Some(lane.paving()),
                lane.name().map(str::to_owned),
                false,
            )
            .expect("a stretch")
            .with_beside(lane.beside().cloned());
            parts.streets.push(stretch);
        }
        let city = City::new(parts).expect("a city");
        let mut world = World::default();
        ground(&city, &mut world);
        let is = |surface: Surface, at: Vec2| under(&world, surface, at).is_some();
        // Where they meet: flagstones all along the middle, and at the side
        // the band of cubes goes round the bend without a gap.
        let out = lane.width() * 0.5 + 0.65;
        for step in -20..=20_i8 {
            let along = f32::from(step) * 0.25;
            let line = if step < 0 { bend - south } else { north - bend };
            let way = line.normalize();
            assert!(is(Surface::Flagstone, bend + way * along), "at {along}");
            // (Beyond the bend: on the inside the two bands share a corner.)
            if along.abs() > 0.3 {
                for side in [-1.0, 1.0] {
                    let at = bend + way * along + way.perp() * side * out;
                    assert!(is(Surface::Cubes, at), "beside it, at {along}");
                }
            }
        }
        // At the end of the lane they stop: they do not turn round it.
        let way = (north - bend).normalize();
        assert!(is(Surface::Cubes, north - way + way.perp() * out));
        for turn in -4..=4_i8 {
            let across = way.perp() * (f32::from(turn) * 0.7);
            assert!(!is(Surface::Cubes, north + way * out + across), "{turn}");
        }
    }

    /// The surfaces of the ground at a place, and how high each lies there.
    fn lying(world: &World, at: Vec2) -> Vec<(Surface, f32)> {
        Surface::ALL
            .into_iter()
            .filter_map(|surface| Some((surface, under(world, surface, at)?[0].0.y)))
            .collect()
    }

    /// A street of a test: its line, its width, its paving and what is
    /// beside it.
    type Drawn<'a> = (&'a [(f32, f32)], f32, Paving, Option<Beside>);

    /// A town of a few streets, and whatever else a test adds.
    fn few_streets(
        streets: &[Drawn],
        more: impl FnOnce(&mut rimini_domain::city::CityParts),
    ) -> World {
        let mut parts = fixtures::district_parts();
        parts.streets.clear();
        parts.areas.clear();
        parts.buildings.clear();
        parts.barriers.clear();
        parts.monuments.clear();
        parts.marks.clear();
        parts.inlays.clear();
        for (number, (line, width, paving, beside)) in streets.iter().enumerate() {
            let street = Street::new(
                rimini_domain::city::ElementId(number as u64 + 1),
                line.iter().map(|(x, y)| Vec2::new(*x, *y)).collect(),
                StreetKind::Local,
                Some(*width),
                Some(*paving),
                None,
                false,
            )
            .expect("a street");
            parts.streets.push(street.with_beside(beside.clone()));
        }
        more(&mut parts);
        let mut world = World::default();
        ground(&City::new(parts).expect("a city"), &mut world);
        world
    }

    #[test]
    fn a_lane_of_stone_stops_at_the_edge_of_the_road_it_ends_on() {
        let road: &[(f32, f32)] = &[(-40.0, 0.0), (0.0, 0.0), (40.0, 0.0)];
        let lane: &[(f32, f32)] = &[(0.0, 0.0), (0.0, 40.0)];
        let world = few_streets(
            &[
                (road, 6.0, Paving::Asphalt, None),
                (lane, 4.0, Paving::Sett, None),
            ],
            |_| {},
        );
        // The road runs on past the mouth of the lane, all of its width...
        for y in [-2.5, 0.0, 1.0, 2.8] {
            assert_eq!(
                lying(&world, Vec2::new(0.2, y)),
                [(Surface::Asphalt, -KERB)]
            );
        }
        // ...and the lane begins there, a kerb higher.
        assert_eq!(lying(&world, Vec2::new(0.2, 3.5)), [(Surface::Sett, 0.0)]);
        // Where the road itself ends at the lane, one is paved to the end.
        let half: &[(f32, f32)] = &[(0.0, -40.0), (0.0, 0.0)];
        let world = few_streets(
            &[
                (half, 6.0, Paving::Asphalt, None),
                (lane, 4.0, Paving::Sett, None),
            ],
            |_| {},
        );
        assert_eq!(lying(&world, Vec2::new(0.2, 0.5)), [(Surface::Sett, 0.0)]);
    }

    #[test]
    fn a_road_with_asphalt_to_the_walls_has_no_pavement() {
        let road: &[(f32, f32)] = &[(-40.0, 0.0), (40.0, 0.0)];
        let pavement_at = |beside: Option<Beside>| {
            let world = few_streets(&[(road, 4.0, Paving::Asphalt, beside)], |_| {});
            [2.1, 2.6, 3.4].map(|y| lying(&world, Vec2::new(5.0, y))[0].0)
        };
        assert_eq!(
            pavement_at(None),
            [Surface::Kerb, Surface::Slabs, Surface::Slabs]
        );
        let bare = Beside::new(Vec::new(), Some(Paving::Asphalt)).ok();
        let seen = pavement_at(bare);
        assert_eq!(seen[..2], [Surface::Asphalt, Surface::Asphalt]);
    }

    #[test]
    fn a_lane_of_the_borgo_has_its_chevron_a_guide_and_rows_across_to_the_walls() {
        use rimini_domain::city::{Building, BuildingKind, BuildingSpec, ElementId};
        use rimini_domain::strip::{Make, Strip};
        use rimini_materials::chevron::{ACROSS, ACROSS_PERIOD, HALF};
        let lane: &[(f32, f32)] = &[(-40.0, 0.0), (40.0, 0.0)];
        let guide = Strip::new(Make::Course(Stone::Brown), 0.1).expect("a guide");
        let beside = Beside::new(vec![guide], Some(Paving::Chevron)).ok();
        let world = few_streets(&[(lane, 2.8, Paving::Chevron, beside)], |parts| {
            let corners = [(0.0, 1.8), (12.0, 1.8), (12.0, 9.8), (0.0, 9.8)];
            let spec = BuildingSpec::new(
                ElementId(77),
                corners.map(|(x, y)| Vec2::new(x, y)).to_vec(),
                BuildingKind::House,
            );
            parts.buildings.push(Building::new(spec).expect("a house"));
        });
        let there = |y: f32| -> Vec<Surface> {
            let found = lying(&world, Vec2::new(5.0, y));
            found.into_iter().map(|(surface, _)| surface).collect()
        };
        for (y, surface) in [
            (0.0, Surface::Chevron),
            (1.35, Surface::Chevron),
            (1.45, Surface::Kerb),
            (1.55, Surface::Chevron),
            (-1.45, Surface::Kerb),
            (-3.0, Surface::Chevron),
            // As far as the threshold of a door goes into the wall.
            (2.05, Surface::Chevron),
        ] {
            assert_eq!(there(y), [surface], "{y}");
        }
        // Nothing is laid where nobody can see it.
        assert!(!there(2.4).contains(&Surface::Chevron));
        // Which part of the picture lies there: the chevron in the lane, the
        // rows across it beyond the guide.
        let tile = Surface::Chevron.tile_metres();
        let picture = |y: f32| {
            let corners = under(&world, Surface::Chevron, Vec2::new(5.0, y)).expect("laid");
            corners.map(|(_, uv, _)| (uv.y * tile).rem_euclid(tile))
        };
        let from_the_axis = |v: f32| v.min(tile - v);
        for y in [0.4, 1.2, -0.7] {
            for v in picture(y) {
                assert!(from_the_axis(v) < HALF, "{y}: {v}");
            }
        }
        for y in [1.6, -1.7, -2.4, -3.3] {
            for v in picture(y) {
                let over = from_the_axis(v) - ACROSS;
                assert!((-1e-2..ACROSS_PERIOD + 1e-2).contains(&over), "{y}: {v}");
            }
        }
    }

    #[test]
    fn a_line_is_painted_on_whatever_lies_there() {
        let lane: &[(f32, f32)] = &[(-40.0, 0.0), (0.0, 0.0)];
        let road: &[(f32, f32)] = &[(0.0, 0.0), (40.0, 0.0)];
        let world = few_streets(
            &[
                (lane, 5.0, Paving::Sett, None),
                (road, 5.0, Paving::Asphalt, None),
            ],
            |parts| {
                for x in [-30.0, 10.0] {
                    let line = Inlay::stripe(Vec2::new(x, 1.0), Vec2::new(x + 20.0, 1.0), 0.12);
                    parts
                        .inlays
                        .push(line.expect("a line").in_stone(Stone::Paint));
                }
                // A stop of the buses on a square of asphalt.
                let stop = [(-10.0, 30.0), (10.0, 30.0), (10.0, 50.0), (-10.0, 50.0)];
                let stop = Area::new(
                    rimini_domain::city::ElementId(77),
                    AreaKind::Square(Paving::Asphalt),
                    stop.map(|(x, y)| Vec2::new(x, y)).to_vec(),
                    Vec::new(),
                    None,
                );
                parts.areas.push(stop.expect("a square"));
                let line = Inlay::stripe(Vec2::new(-5.0, 40.0), Vec2::new(5.0, 40.0), 0.12);
                parts
                    .inlays
                    .push(line.expect("a line").in_stone(Stone::YellowPaint));
            },
        );
        assert_eq!(
            lying(&world, Vec2::new(0.1, 40.0)),
            [(Surface::Paint, -KERB)]
        );
        let [corner, ..] = under(&world, Surface::Paint, Vec2::new(0.1, 40.0)).expect("the line");
        assert!(corner.2[2] < 0.3 * corner.2[0], "it is yellow: {corner:?}");
        assert_eq!(
            lying(&world, Vec2::new(-20.0, 1.0)),
            [(Surface::Paint, 0.0)]
        );
        assert_eq!(
            lying(&world, Vec2::new(20.0, 1.0)),
            [(Surface::Paint, -KERB)]
        );
        assert_eq!(
            lying(&world, Vec2::new(20.0, 1.3)),
            [(Surface::Asphalt, -KERB)]
        );
    }

    #[test]
    fn a_sunken_lane_of_stone_lies_a_kerb_lower_between_kerbs_of_the_stone_seen() {
        let square = |id: u64, x: (f32, f32), y: (f32, f32), paving: Paving| {
            let corners = [(x.0, y.0), (x.1, y.0), (x.1, y.1), (x.0, y.1)];
            Area::new(
                rimini_domain::city::ElementId(id),
                AreaKind::Square(paving),
                corners.map(|(x, y)| Vec2::new(x, y)).to_vec(),
                Vec::new(),
                None,
            )
            .expect("a square")
        };
        let brown = Colour([120, 60, 40]);
        // No city without a street: one far from here.
        let far: &[(f32, f32)] = &[(-40.0, 60.0), (40.0, 60.0)];
        let world = few_streets(&[(far, 4.0, Paving::Asphalt, None)], |parts| {
            let garden = square(70, (-20.0, 20.0), (-20.0, 20.0), Paving::Slabs);
            parts.areas.push(garden.with_kerbs_of(brown));
            let lane = square(71, (-20.0, 20.0), (-2.0, 2.0), Paving::Sett);
            parts.areas.push(lane.sunken());
            // A course of other stones across it lies as low as it does.
            let course = Inlay::stripe(Vec2::new(12.0, -1.5), Vec2::new(12.0, 1.5), 0.6);
            parts
                .inlays
                .push(course.expect("a course").in_stone(Stone::Grey));
            // A line of red on it is painted where its stones are.
            let line = Inlay::stripe(Vec2::new(-5.0, 1.0), Vec2::new(5.0, 1.0), 0.4);
            parts
                .inlays
                .push(line.expect("a line").in_stone(Stone::RedPaint));
        });
        assert_eq!(
            lying(&world, Vec2::new(0.3, -0.4)),
            [(Surface::Sett, -KERB)]
        );
        assert_eq!(
            lying(&world, Vec2::new(0.3, 1.0)),
            [(Surface::Paint, -KERB)]
        );
        assert_eq!(
            lying(&world, Vec2::new(12.1, 0.3)),
            [(Surface::Kerb, -KERB)]
        );
        assert_eq!(lying(&world, Vec2::new(0.3, 9.0)), [(Surface::Slabs, 0.0)]);
        let [stone, ..] = under(&world, Surface::Kerb, Vec2::new(0.3, 2.1)).expect("a kerb");
        assert!(stone.2[0] > 2.0 * stone.2[2], "it is brown: {stone:?}");
        assert!(under(&world, Surface::Kerb, Vec2::new(0.3, 3.0)).is_none());
    }

    #[test]
    fn no_two_streets_are_of_the_same_grey_and_a_patch_is_darker_than_its_road() {
        let [first, second]: [&[(f32, f32)]; 2] =
            [&[(-40.0, 0.0), (40.0, 0.0)], &[(-40.0, 40.0), (40.0, 40.0)]];
        let streets = [
            (first, 6.0, Paving::Asphalt, None),
            (second, 6.0, Paving::Asphalt, None),
        ];
        let world = few_streets(&streets, |parts| {
            let trench = Inlay::stripe(Vec2::new(10.0, -1.0), Vec2::new(14.0, -1.0), 0.8);
            parts
                .inlays
                .push(trench.expect("a trench").in_stone(Stone::FreshAsphalt));
        });
        let grey = |at: Vec2| {
            let [asphalt, ..] = under(&world, Surface::Asphalt, at).expect("asphalt");
            asphalt.2[1]
        };
        let (road, other) = (grey(Vec2::new(-20.0, 0.3)), grey(Vec2::new(-20.0, 40.3)));
        assert!((road / other - 1.0).abs() > 0.03, "{road} and {other}");
        assert!(grey(Vec2::new(12.0, -1.1)) < 0.8 * road);
    }

    #[test]
    fn a_lid_in_a_road_lies_in_the_asphalt_without_a_kerb_round_it() {
        let road: &[(f32, f32)] = &[(-40.0, 0.0), (40.0, 0.0)];
        let with = |covers: Vec<Cover>| {
            few_streets(&[(road, 6.0, Paving::Asphalt, None)], |parts| {
                parts.covers = covers;
            })
        };
        let at = Vec2::new(5.0, 1.0);
        let (bare, lid) = (
            with(Vec::new()),
            with(vec![Cover::round(at, 0.6).expect("a lid")]),
        );
        assert_eq!(lying(&lid, at), [(Surface::Metal, -KERB)]);
        assert_eq!(lying(&lid, at + Vec2::X * 0.5), [(Surface::Asphalt, -KERB)]);
        let kerbs = |world: &World| -> usize {
            let all = world.chunks().flat_map(|(_, chunk)| chunk.surfaces());
            all.filter(|(surface, _)| *surface == Surface::Kerb)
                .map(|(_, mesh)| mesh.indices.len())
                .sum()
        };
        assert_eq!(kerbs(&lid), kerbs(&bare));
    }

    #[test]
    fn a_square_of_slabs_is_laid_part_by_part_as_somebody_saw_it() {
        let corners = |x: f32| [(x, 0.0), (x + 10.0, 0.0), (x + 10.0, 8.0), (x, 8.0)];
        let ring = |corners: [(f32, f32); 4]| corners.map(|(x, y)| Vec2::new(x, y)).to_vec();
        let turned = Vec2::new(0.6, 0.8);
        let world = few_streets(
            &[(&[(-40.0, -30.0), (40.0, -30.0)], 5.0, Paving::Sett, None)],
            |parts| {
                let mut outline = ring(corners(0.0));
                outline[1].x = 20.0;
                outline[2].x = 20.0;
                let square = Area::new(
                    rimini_domain::city::ElementId(77),
                    AreaKind::Square(Paving::SawnSlabs),
                    outline,
                    Vec::new(),
                    None,
                );
                parts.areas.push(square.expect("a square"));
                parts.beds = vec![Bed::turned(ring(corners(0.0)), turned).expect("a part")];
            },
        );
        // How the picture runs at a place: the direction it goes along.
        let runs = |at: Vec2| {
            let [a, b, c] = under(&world, Surface::SawnSlabs, at).expect("slabs");
            let plan = |corner: Vec3| Vec2::new(corner.x, -corner.z);
            let (ab, ac) = (plan(b.0) - plan(a.0), plan(c.0) - plan(a.0));
            let (du_ab, du_ac) = (b.1.x - a.1.x, c.1.x - a.1.x);
            let turn = ab.perp_dot(ac);
            Vec2::new(du_ab * ac.y - du_ac * ab.y, du_ac * ab.x - du_ab * ac.x) / turn
        };
        assert!(runs(Vec2::new(5.0, 4.0)).normalize().dot(turned) > 0.999);
        assert!(runs(Vec2::new(15.0, 4.0)).normalize().dot(Vec2::X).abs() > 0.999);
    }

    #[test]
    fn a_field_of_another_stone_inside_a_square_is_laid_in_its_own() {
        let world = few_streets(
            &[(&[(-40.0, -30.0), (40.0, -30.0)], 5.0, Paving::Sett, None)],
            |parts| {
                let mut square = |id: u64, (low, high): (f32, f32), paving: Paving| {
                    let ring = [(low, low), (high, low), (high, high), (low, high)];
                    let square = Area::new(
                        rimini_domain::city::ElementId(id),
                        AreaKind::Square(paving),
                        ring.map(|(x, y)| Vec2::new(x, y)).to_vec(),
                        Vec::new(),
                        None,
                    );
                    parts.areas.push(square.expect("a square"));
                };
                // The slabs, larger stones, are laid before the cubes.
                square(77, (0.0, 20.0), Paving::SawnSlabs);
                square(78, (6.0, 12.0), Paving::Cubes);
                // One that only runs over the edge of it gives way.
                square(79, (18.0, 23.0), Paving::Cubes);
            },
        );
        let at = |x: f32| lying(&world, Vec2::new(x, x + 0.3));
        assert_eq!(at(3.0), [(Surface::SawnSlabs, 0.0)]);
        assert_eq!(at(9.0), [(Surface::Cubes, 0.0)]);
        assert_eq!(at(19.0), [(Surface::SawnSlabs, 0.0)]);
        assert_eq!(at(21.5), [(Surface::Cubes, 0.0)]);
    }

    #[test]
    fn a_bank_somebody_saw_is_faced_as_he_saw_it() {
        let mut parts = fixtures::district_parts();
        let water = parts
            .areas
            .iter()
            .find(|area| area.kind() == AreaKind::Water)
            .expect("the river");
        let edge = water.outline().edges().next().expect("a side");
        let plain = {
            let mut world = World::default();
            ground(&City::new(parts.clone()).expect("a city"), &mut world);
            world
        };
        parts.banks = vec![Bank::new(vec![edge.0, edge.1], Masonry::Brick, None).expect("a bank")];
        let mut seen = World::default();
        ground(&City::new(parts).expect("a city"), &mut seen);
        let bricks = |world: &World| {
            let mut all = world.chunks().flat_map(|(_, chunk)| chunk.surfaces());
            all.any(|(surface, _)| surface == Surface::Brick)
        };
        assert!(bricks(&seen) && !bricks(&plain));
    }

    #[test]
    fn what_grows_on_a_bank_hangs_over_the_water_and_its_foot_is_black() {
        use rimini_domain::bank::{Growth, Stump, Wear};

        let mut parts = fixtures::district_parts();
        let river = |area: &&Area| area.kind() == AreaKind::Water;
        let water = parts.areas.iter().find(river).expect("the river").clone();
        let edge = water.outline().edges().next().expect("a side");
        let middle = edge.0.distance(edge.1) * 0.5;
        let wear = Wear {
            growth: vec![Growth {
                along: middle,
                height: -0.5,
                wide: 1.2,
                tall: 0.9,
            }],
            stumps: vec![Stump {
                along: middle + 4.0,
                wide: 1.0,
                out: 0.8,
                top: -0.6,
            }],
            blocked: vec![Blocked {
                along: middle - 5.0,
                wide: 2.0,
                springing: -1.2,
                crown: -0.7,
            }],
            weed: 0.4,
        };
        let bank = Bank::new(vec![edge.0, edge.1], Masonry::Brick, None).expect("a bank");
        parts.banks = vec![bank.worn(wear).expect("on the bank")];
        let mut world = World::default();
        ground(&City::new(parts).expect("a city"), &mut world);
        let leaves: Vec<Vec3> = world
            .chunks()
            .flat_map(|(_, chunk)| chunk.surfaces())
            .filter(|(surface, _)| *surface == Surface::Fronds)
            .flat_map(|(_, mesh)| mesh.positions.iter().map(|p| Vec3::from_array(*p)))
            .collect();
        assert!(leaves.len() >= 12, "{}", leaves.len());
        let at = edge.0.lerp(edge.1, 0.5);
        assert!(
            leaves
                .iter()
                .all(|leaf| rimini_domain::math::to_plan(*leaf).distance(at) < 1.6)
        );
        let weedy = world
            .chunks()
            .flat_map(|(_, chunk)| chunk.surfaces())
            .flat_map(|(_, mesh)| &mesh.colours)
            .any(|colour| *colour == WEEDY);
        assert!(weedy);
    }

    #[test]
    fn a_lawn_is_green_and_worn_in_patches_with_no_edge_between_them() {
        let along: Vec<Tint> = (0..400).map(|step| lawn(Vec2::X * step as f32)).collect();
        let red = |tint: &Tint| tint[0];
        let least = along.iter().map(red).fold(9.0, f32::min);
        let most = along.iter().map(red).fold(0.0, f32::max);
        // From the well grass to the worn, nearly all the way both ends.
        let (well, worn) = (LAWN.0[0], LAWN.1[0]);
        assert!(least < well + 0.06 && most > worn - 0.07, "{least}..{most}");
        for pair in along.windows(2) {
            assert!((pair[1][0] - pair[0][0]).abs() < 0.3 * (worn - well));
            // Green everywhere, the worn patches too: more green than red,
            // more red than blue.
            assert!(pair[0][1] > pair[0][0] && pair[0][0] > pair[0][2]);
        }
    }

    #[test]
    fn the_same_place_is_always_mottled_the_same_way() {
        let places = [
            Vec2::new(3.5, -8.25),
            Vec2::new(-412.0, 96.5),
            Vec2::new(0.0, 0.0),
        ];
        for place in places {
            let value = mottle(place);
            assert!((0.0..=1.0).contains(&value));
            assert_eq!(value.to_bits(), mottle(place).to_bits());
        }
        // Smooth: a step of a hand does not change it much; a block away it is another thing.
        let here = mottle(Vec2::new(10.0, 10.0));
        assert!((here - mottle(Vec2::new(10.1, 10.0))).abs() < 0.03);
        let far: Vec<f32> = (0..40)
            .map(|step| mottle(Vec2::new(step as f32 * 17.3, 5.0)))
            .collect();
        let (low, high) = far.iter().fold((1.0_f32, 0.0_f32), |(low, high), v| {
            (low.min(*v), high.max(*v))
        });
        assert!(high - low > 0.4, "{low} to {high}");
    }

    #[test]
    fn the_water_lies_below_the_streets_between_stone_banks() {
        let city = City::new(fixtures::district_parts()).expect("a city");
        assert!((water_drop(&city) - 2.6).abs() < 1e-6);
        let mut world = World::default();
        ground(&city, &mut world);
        let water_heights: Vec<f32> = world
            .chunks()
            .flat_map(|(_, chunk)| {
                chunk
                    .surfaces()
                    .filter(|(s, _)| *s == Surface::Water)
                    .flat_map(|(_, m)| m.positions.iter().map(|p| p[1]))
                    .collect::<Vec<_>>()
            })
            .collect();
        assert!(!water_heights.is_empty() && water_heights.iter().all(|y| (*y + 2.6).abs() < 1e-5));
    }

    /// The district on its hills: the city, its ground, and where its water is.
    fn hilly_district() -> (City, World, Waters) {
        let city = City::new(fixtures::hilly_district_parts()).expect("a city");
        let mut world = World::default();
        let waters = ground(&city, &mut world);
        (city, world, waters)
    }

    #[test]
    fn on_hills_the_ground_is_still_one_skin_and_lies_on_the_terrain() {
        let (city, world, _) = hilly_district();
        let bounds = city.bounds();
        let (mut dry, mut corners) = (0.0, 0_usize);
        for (_, chunk) in world.chunks() {
            for (surface, mesh) in chunk.surfaces() {
                if surface == Surface::Water {
                    continue;
                }
                dry += flat_area_in(mesh, Some(bounds));
                // What is laid, not what stands (kerb faces, banks): flat faces only.
                let laid = matches!(
                    surface,
                    Surface::Slabs | Surface::Sett | Surface::Asphalt | Surface::Paint
                );
                if !laid {
                    continue;
                }
                for corner in mesh.indices.as_chunks::<3>().0 {
                    let [a, b, c] =
                        corner.map(|index| Vec3::from_array(mesh.positions[index as usize]));
                    let plan = |corner: Vec3| Vec2::new(corner.x, -corner.z);
                    // Each corner is on the ground, or a kerb below it...
                    let below = [a, b, c].map(|corner| city.ground(plan(corner)) - corner.y);
                    for depth in below {
                        assert!(
                            depth.abs() < 2e-3 || (depth - KERB).abs() < 2e-3,
                            "{surface:?} {depth} m below the ground"
                        );
                    }
                    // ...and so is the middle of each side: the piece does
                    // not cut a corner of the ground, nor bridge a hollow.
                    for (from, to, depth) in [(a, b, below[0]), (b, c, below[1]), (c, a, below[2])]
                    {
                        let middle = (from + to) * 0.5;
                        let found = city.ground(plan(middle)) - middle.y;
                        assert!(
                            (found - depth).abs() < 4e-3
                                || (below[0] - below[1]).abs() > 1e-3
                                || (below[1] - below[2]).abs() > 1e-3
                        );
                    }
                    corners += 3;
                }
            }
        }
        assert!(corners > 10_000, "{corners} corners of ground");
        // The same land as on flat ground: nothing missing, nothing laid twice.
        let size = bounds.size();
        let river: f32 = city
            .areas()
            .iter()
            .filter(|a| a.kind() == AreaKind::Water)
            .map(|a| a.outline().area())
            .sum();
        let (deck, roadway) = (8.0 * 38.0, 8.0 * 43.0);
        assert!(
            (dry - (size.x * size.y - river + deck - roadway)).abs() < 25.0,
            "{dry} m² of land"
        );
        // And the same world every time.
        let (_, again, _) = hilly_district();
        assert_eq!(world, again);
    }

    #[test]
    fn measured_water_lies_at_its_level_between_banks_that_reach_the_ground() {
        let (city, world, waters) = hilly_district();
        let river = city
            .areas()
            .iter()
            .find(|area| area.kind() == AreaKind::Water)
            .expect("a river");
        // Half a metre above the sea was measured; the banks are higher.
        let in_the_river = river.outline().interior_point();
        assert_eq!(waters.level_at(in_the_river), Some(0.5));
        assert_eq!(waters.level_at(city.arrival_point(0.3)), None);
        let mut banks = 0;
        for (_, chunk) in world.chunks() {
            for (surface, mesh) in chunk.surfaces() {
                match surface {
                    Surface::Water => {
                        assert!(
                            mesh.positions
                                .iter()
                                .all(|corner| (corner[1] - 0.5).abs() < 1e-5)
                        );
                    }
                    Surface::Stone => {
                        // A bank is a wall: its foot on the bed, its top on the ground.
                        for position in &mesh.positions {
                            let on_the_bed = (position[1] - (0.5 - BANK_DEPTH)).abs() < 1e-4;
                            banks += usize::from(on_the_bed);
                        }
                    }
                    _ => {}
                }
            }
        }
        assert!(banks > 8, "{banks} corners of bank on the bed");
        // Water that was measured above its banks stays below them all the same.
        let mut parts = fixtures::hilly_district_parts();
        parts.areas = parts
            .areas
            .into_iter()
            .map(|area| area.with_level(90.0))
            .collect();
        let flooded = City::new(parts).expect("a city");
        let mut drowned = World::default();
        let level = ground(&flooded, &mut drowned)
            .level_at(in_the_river)
            .expect("water");
        let lowest_bank = river
            .outline()
            .points()
            .iter()
            .map(|point| flooded.ground(*point))
            .fold(f32::INFINITY, f32::min);
        assert!(
            level < lowest_bank && level > lowest_bank - 1.0,
            "{level} under {lowest_bank}"
        );
    }
}
