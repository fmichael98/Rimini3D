//! A ready-made district: *Borgo di prova*.
//!
//! An invented quarter with a bit of everything a real old town has — rows
//! of houses around courtyards, a main street from an arch to a bridge, a
//! square with a church, a castle, a river, town walls, a park — laid out on
//! a grid turned by 38°, like the Roman grid of Rimini. Tests use it, and
//! the game shows it when no real map data is available.
//!
//! It is **not** Rimini: nothing here is where it is in the real city.

use glam::Vec2;

use crate::bed::Bed;
use crate::city::{
    Arch, ArchBridge, Area, AreaKind, Barrier, BarrierKind, Building, BuildingKind, BuildingSpec,
    CityParts, Colour, ElementId, Monument, Paving, Place, PlaceKind, Prop, PropKind, RoadMark,
    RoadMarkKind, RoofShape, Street, StreetKind, WallFinish,
};
use crate::geo::LatLon;
use crate::hung::{Block, Facing, Hung, Rustic};
use crate::inlay::{Inlay, Stone};
use crate::lot::{HouseLook, Lot, LotSpec};
use crate::math::sin_cos;
use crate::on_roof::Known;
use crate::patina::{Beneath, MarkSpec, Patina, Subject, Wear};
use crate::rng::DetRng;
use crate::seen::{OpeningKind, OpeningSpec, SeenWallsSpec, Side};
use crate::shape::Polygon;
use crate::shrubs::{ShrubHabit, Shrubs, ShrubsSpec};
use crate::statue::{Pose, Statue, StatueSpec};
use crate::strip::{Beside, Make, Strip};
use crate::terrain::Terrain;
use crate::tree::{Source, Tree, TreeForm, TreeSpec};

/// How much the whole district is turned, in radians.
const TURN: f32 = 0.66;
/// East–west streets (y) and north–south streets (x) of the grid, with widths.
const ROWS: [(f32, f32); 5] = [
    (-140.0, 9.0),
    (-70.0, 5.5),
    (0.0, 9.0),
    (70.0, 5.5),
    (140.0, 9.0),
];
const COLUMNS: [(f32, f32); 7] = [
    (-205.0, 6.0),
    (-140.0, 5.5),
    (-70.0, 5.5),
    (0.0, 7.0),
    (70.0, 5.5),
    (140.0, 5.5),
    (210.0, 9.0),
];

struct Maker {
    parts: CityParts,
    rng: DetRng,
    next_id: u64,
    turn: (f32, f32),
}

impl Maker {
    fn id(&mut self) -> ElementId {
        self.next_id += 1;
        ElementId(self.next_id)
    }

    /// A point of the unturned layout, on the plan.
    fn at(&self, x: f32, y: f32) -> Vec2 {
        let (sin, cos) = self.turn;
        Vec2::new(x * cos - y * sin, x * sin + y * cos)
    }

    fn ring(&self, points: &[(f32, f32)]) -> Vec<Vec2> {
        points.iter().map(|&(x, y)| self.at(x, y)).collect()
    }

    fn rectangle(&self, x0: f32, y0: f32, x1: f32, y1: f32) -> Vec<Vec2> {
        self.ring(&[(x0, y0), (x1, y0), (x1, y1), (x0, y1)])
    }

    fn building(
        &mut self,
        outline: Vec<Vec2>,
        kind: BuildingKind,
        tweak: impl FnOnce(&mut BuildingSpec),
    ) {
        let mut spec = BuildingSpec::new(self.id(), outline, kind);
        tweak(&mut spec);
        self.parts.buildings.extend(Building::new(spec));
    }

    fn street(
        &mut self,
        points: &[(f32, f32)],
        kind: StreetKind,
        width: f32,
        paving: Paving,
        name: &str,
        bridge: bool,
    ) {
        let (id, line) = (self.id(), self.ring(points));
        let name = (!name.is_empty()).then(|| name.to_owned());
        self.parts.streets.extend(Street::new(
            id,
            line,
            kind,
            Some(width),
            Some(paving),
            name,
            bridge,
        ));
    }

    /// Paint across a street: where (unturned layout), which way the street
    /// runs there, how wide.
    fn mark(&mut self, kind: RoadMarkKind, at: (f32, f32), along: (f32, f32), width: f32) {
        let (at, along) = (self.at(at.0, at.1), self.at(along.0, along.1));
        self.parts
            .marks
            .extend(RoadMark::new(kind, at, along, width));
    }

    fn area(&mut self, kind: AreaKind, outline: Vec<Vec2>, name: &str) {
        let id = self.id();
        let name = (!name.is_empty()).then(|| name.to_owned());
        self.parts
            .areas
            .extend(Area::new(id, kind, outline, Vec::new(), name));
    }

    fn prop(&mut self, kind: PropKind, x: f32, y: f32) {
        let (id, at) = (self.id(), self.at(x, y));
        self.parts.props.push(Prop { id, kind, at });
    }

    /// A tree of a form the map names: its size is the usual one.
    fn tree(&mut self, form: TreeForm, x: f32, y: f32) {
        let (id, at) = (self.id(), self.at(x, y));
        let spec = TreeSpec {
            form: Some((form, Source::Map)),
            ..TreeSpec::default()
        };
        let tree = Tree::new(spec, id.0).unwrap_or(Tree::guessed(id.0));
        let kind = PropKind::Tree(tree);
        self.parts.props.push(Prop { id, kind, at });
    }

    fn place(&mut self, name: &str, kind: PlaceKind, x: f32, y: f32) {
        let at = self.at(x, y);
        self.parts.places.push(Place {
            name: name.to_owned(),
            kind,
            at,
        });
    }

    /// Rows of houses along the four sides of a block, around a courtyard.
    fn rows(&mut self, x0: f32, y0: f32, x1: f32, y1: f32) {
        let depth = ((x1 - x0).min(y1 - y0) * 0.5 - 3.0).clamp(5.0, 12.0);
        let mut count = 0_u32;
        let mut lot = |maker: &mut Self, corners: [f32; 4]| {
            count += 1;
            let outline = maker.rectangle(corners[0], corners[1], corners[2], corners[3]);
            // Most houses say nothing about themselves, as in real map data.
            let levels = count.is_multiple_of(5).then(|| 2 + (count % 3) as u8);
            let height = count
                .is_multiple_of(7)
                .then_some(9.0 + (count % 4) as f32 * 1.8);
            let finish = (count % 6 == 1).then_some(WallFinish::Brick);
            maker.building(outline, BuildingKind::House, |spec| {
                spec.levels = levels;
                spec.height = height;
                spec.finish = finish;
            });
        };
        for north in [false, true] {
            let mut x = x0;
            while x < x1 - 0.1 {
                let mut width = self.rng.range(5.5, 11.0);
                if x1 - (x + width) < 5.0 {
                    width = x1 - x;
                }
                // Back walls are not aligned: every house has its own depth.
                let deep = depth - self.rng.range(0.0, 2.5);
                let (ya, yb) = if north {
                    (y1 - deep, y1)
                } else {
                    (y0, y0 + deep)
                };
                lot(self, [x, ya, x + width, yb]);
                x += width;
            }
        }
        for east in [false, true] {
            let mut y = y0 + depth;
            while y < y1 - depth - 0.1 {
                let mut width = self.rng.range(5.5, 11.0);
                if (y1 - depth) - (y + width) < 5.0 {
                    width = y1 - depth - y;
                }
                let deep = depth - self.rng.range(0.0, 2.5);
                let (xa, xb) = if east {
                    (x1 - deep, x1)
                } else {
                    (x0, x0 + deep)
                };
                lot(self, [xa, y, xb, y + width]);
                y += width;
            }
        }
    }
}

/// Ground for the district that is not flat: it rises to the north-east,
/// with a mound on the way. A few metres in all, on a lattice of six: every
/// slope a town on a plain has.
pub fn hills() -> Terrain {
    const NODES: usize = 161;
    let heights = (0..NODES * NODES)
        .map(|index| {
            let at = Vec2::new((index % NODES) as f32, (index / NODES) as f32) * 6.0 - 480.0;
            let from_the_mound = (at - Vec2::new(40.0, -30.0)).length_squared() / (90.0 * 90.0);
            let mound = (1.0 - from_the_mound).max(0.0);
            7.0 + 0.012 * at.x + 0.008 * at.y + 2.5 * mound * mound
        })
        .collect();
    Terrain::new(Vec2::splat(-480.0), 6.0, NODES, heights).unwrap_or_default()
}

/// The parts of the district on ground that is not flat (see [`hills`]),
/// with the water of its river measured half a metre above the sea.
pub fn hilly_district_parts() -> CityParts {
    let mut parts = district_parts();
    parts.terrain = hills();
    parts.areas = parts
        .areas
        .into_iter()
        .map(|area| {
            if area.kind() == AreaKind::Water {
                area.with_level(0.5)
            } else {
                area
            }
        })
        .collect();
    parts
}

/// The parts of the district; `City::new` turns them into a city.
pub fn district_parts() -> CityParts {
    let mut maker = Maker {
        parts: CityParts {
            name: "Borgo di prova".to_owned(),
            origin: LatLon::RIMINI,
            buildings: Vec::new(),
            streets: Vec::new(),
            areas: Vec::new(),
            barriers: Vec::new(),
            shrubs: Vec::new(),
            props: Vec::new(),
            places: Vec::new(),
            monuments: Vec::new(),
            marks: Vec::new(),
            inlays: Vec::new(),
            beds: Vec::new(),
            banks: Vec::new(),
            covers: Vec::new(),
            lights: Vec::new(),
            cables: Vec::new(),
            murals: Vec::new(),
            signs: Vec::new(),
            walkways: Vec::new(),
            tracks: Vec::new(),
            platforms: Vec::new(),
            terrain: Terrain::flat(),
            patinas: Vec::new(),
        },
        rng: DetRng::new(1986),
        next_id: 0,
        turn: sin_cos(TURN),
    };
    streets(&mut maker);
    road_marks(&mut maker);
    blocks(&mut maker);
    river_and_walls(&mut maker);
    bare_arch(&mut maker);
    maker.parts.patinas = worn(&maker.parts.buildings);
    maker.parts
}

/// The first house of the district is an old one nobody painted lately:
/// every kind of mark is on it.
fn worn(houses: &[Building]) -> Vec<(Subject, Patina)> {
    let mark = |wear, strength| MarkSpec::new(wear, strength, Known::Seen);
    let marks = [
        mark(
            Wear::Flaked {
                beneath: Beneath::Coat,
            },
            0.4,
        ),
        mark(Wear::Blotches, 0.5),
        mark(Wear::Damp { up: 1.2 }, 0.6),
        mark(Wear::Moss { up: 0.4 }, 0.5),
        mark(Wear::Runs { down: 0.9 }, 0.7),
        mark(Wear::Crust { down: 0.2 }, 0.6),
    ];
    let first = houses.first().map(|house| Subject::Element(house.id()));
    first.zip(Patina::new(marks).ok()).into_iter().collect()
}

/// Paint on the ring road: a crossing between two blocks, and the lines
/// where the avenues meet it (traffic keeps to the right).
fn road_marks(maker: &mut Maker) {
    let (west, east) = (COLUMNS[0].0, COLUMNS[6].0);
    let (south, north) = (ROWS[0].0, ROWS[4].0);
    maker.mark(RoadMarkKind::Crossing, (35.0, south), (1.0, 0.0), ROWS[0].1);
    maker.mark(
        RoadMarkKind::Stop,
        (west - 1.5, south + 9.0),
        (0.0, -1.0),
        3.0,
    );
    maker.mark(
        RoadMarkKind::GiveWay,
        (east + 2.25, north - 9.0),
        (0.0, 1.0),
        4.5,
    );
}

/// The lane of flagstones, the last street laid, is measured from its edge
/// to the houses: a course of long stones, a band of cubes, sawn slabs.
fn measured_sides(maker: &mut Maker) {
    let strips = [
        (Make::Course(Stone::Grey), 0.4),
        (Make::Paved(Paving::Cubes), 0.5),
    ]
    .into_iter()
    .filter_map(|(make, width)| Strip::new(make, width).ok())
    .collect();
    let beside = Beside::new(strips, Some(Paving::SawnSlabs)).ok();
    if let Some(lane) = maker.parts.streets.pop() {
        maker.parts.streets.push(lane.with_beside(beside));
    }
}

/// The streets that run from south to north, every one of its own stone.
fn lanes(maker: &mut Maker, (south, north): (f32, f32)) {
    let names = [
        "Lungofiume",
        "Vicolo dei Tintori",
        "Via dei Fabbri",
        "Via del Cardo",
        "Via degli Orti",
        "Vicolo del Forno",
        "Viale dei Bastioni",
    ];
    for (index, &(x, width)) in COLUMNS.iter().enumerate() {
        // Every lane has its own stone, as in a real town.
        let (kind, paving) = match index {
            0 | 6 => (StreetKind::Main, Paving::Asphalt),
            3 => (StreetKind::Pedestrian, Paving::Sett),
            1 => (StreetKind::Local, Paving::Porphyry),
            2 => (StreetKind::Local, Paving::Flagstone),
            4 => (StreetKind::Local, Paving::Pebbles),
            _ => (StreetKind::Local, Paving::Chevron),
        };
        // The Cardo leaves the town through a gate in the south wall.
        let from = if index == 3 { south - 40.0 } else { south };
        maker.street(
            &[(x, from), (x, north)],
            kind,
            width,
            paving,
            names[index],
            false,
        );
        if paving == Paving::Flagstone {
            measured_sides(maker);
        }
    }
    // The lane laid in arcs was dug up for a pipe once, and closed with
    // mortar in its joints.
    let (lane, _) = COLUMNS[1];
    let trench =
        [(-0.8, 28.0), (0.9, 28.0), (0.9, 31.0), (-0.8, 31.0)].map(|(x, y)| maker.at(lane + x, y));
    maker.parts.beds.extend(Bed::pointed(trench));
}

fn streets(maker: &mut Maker) {
    let (west, east) = (COLUMNS[0].0, COLUMNS[6].0);
    let (south, north) = (ROWS[0].0, ROWS[4].0);
    for (index, &(y, width)) in ROWS.iter().enumerate() {
        match index {
            0 | 4 => maker.street(
                &[(west, y), (east, y)],
                StreetKind::Main,
                width,
                Paving::Asphalt,
                "Circonvallazione",
                false,
            ),
            2 => {
                maker.street(
                    &[(-212.0, 0.0), (0.0, 0.0), (250.0, 0.0)],
                    StreetKind::Pedestrian,
                    width,
                    Paving::Sett,
                    "Corso di Prova",
                    false,
                );
            }
            _ => {
                let name = if y < 0.0 {
                    "Via Meridiana"
                } else {
                    "Via Tramontana"
                };
                maker.street(
                    &[(west, y), (east, y)],
                    StreetKind::Local,
                    width,
                    Paving::Sett,
                    name,
                    false,
                );
            }
        }
    }
    lanes(maker, (south, north));
    // Over the river and into the hamlet on the other bank.
    maker.street(
        &[(-255.0, 0.0), (-212.0, 0.0)],
        StreetKind::Pedestrian,
        8.0,
        Paving::Slabs,
        "Ponte di Prova",
        true,
    );
    maker.street(
        &[(-292.0, 0.0), (-255.0, 0.0)],
        StreetKind::Local,
        6.0,
        Paving::Granite,
        "Via del Borgo",
        false,
    );
    for &(y0, y1) in &[(4.0, 15.0), (-15.0, -4.0)] {
        let mut x = -291.0;
        while x < -262.0 {
            let width = maker.rng.range(6.0, 9.0);
            let outline = maker.rectangle(x, y0, (x + width).min(-258.0), y1);
            maker.building(outline, BuildingKind::House, |spec| spec.levels = Some(2));
            x += width;
        }
    }
    for step in 0..18 {
        let x = -196.0 + step as f32 * 24.0;
        maker.prop(PropKind::Lamp, x, if step % 2 == 0 { 4.1 } else { -4.1 });
    }
}

fn blocks(maker: &mut Maker) {
    for column in 0..COLUMNS.len() - 1 {
        for row in 0..ROWS.len() - 1 {
            // The block between four streets, set back from their middle lines.
            let x0 = COLUMNS[column].0 + COLUMNS[column].1 * 0.5 + 0.4;
            let x1 = COLUMNS[column + 1].0 - COLUMNS[column + 1].1 * 0.5 - 0.4;
            let y0 = ROWS[row].0 + ROWS[row].1 * 0.5 + 0.4;
            let y1 = ROWS[row + 1].0 - ROWS[row + 1].1 * 0.5 - 0.4;
            match (column, row) {
                (3, 2) => square(maker, x0, y0, x1, y1),
                (4, 2) => church(maker, x0, y0, x1, y1),
                (0, 3) => castle(maker, x0, y0, x1, y1),
                (5, 0) => park(maker, x0, y0, x1, y1),
                (4, 0) => modern(maker, x0, y0, x1, y1),
                (2, 1) => palace(maker, x0, y0, x1, y1),
                (1, 1) => odd_shapes(maker, x0, y0, x1, y1),
                _ => maker.rows(x0, y0, x1, y1),
            }
        }
    }
}

fn square(maker: &mut Maker, x0: f32, y0: f32, x1: f32, y1: f32) {
    let outline = maker.rectangle(x0 - 0.4, y0 - 0.4, x1 + 0.4, y1 + 0.4);
    maker.area(AreaKind::Square(Paving::Slabs), outline, "Piazza Grande");
    let (cx, cy) = (f32::midpoint(x0, x1), f32::midpoint(y0, y1));
    maker.prop(PropKind::Fountain, cx, cy);
    // A statue on its pedestal, looking at the fountain.
    let (id, centre) = (maker.id(), maker.at(cx, cy + 12.0));
    maker.parts.monuments.extend(
        Statue::new(StatueSpec {
            id,
            name: Some("Monumento di Prova".to_owned()),
            centre,
            towards: -Vec2::Y,
            plinth: (3.0, 0.9),
            shaft: 1.9,
            cut: 0.5,
            cornice: (2.8, 0.9),
            pedestal: 4.6,
            figure: 3.0,
            pose: Pose::Seated,
            stone: Colour([236, 234, 226]),
            metal: Colour([70, 80, 66]),
        })
        .map(Monument::Statue),
    );
    for step in 0..5 {
        let offset = 8.0 + step as f32 * 11.0;
        maker.tree(TreeForm::Plane, x0 + offset, y1 - 5.0);
        maker.tree(TreeForm::Linden, x0 + 5.0, y0 + offset);
    }
    for side in [-1.0, 1.0] {
        maker.prop(PropKind::Bench, cx + side * 9.0, cy);
        maker.prop(PropKind::Lamp, cx + side * 24.0, cy - 24.0);
        maker.prop(PropKind::Lamp, cx + side * 24.0, cy + 24.0);
    }
    maker.place("Piazza Grande", PlaceKind::Square, cx, y0 + 12.0);
    // The paving is ruled by two pale stripes that cross in the middle,
    // under a sun inside a ring (the fountain stands on its disc).
    let (middle, east, north) = (maker.at(cx, cy), maker.at(1.0, 0.0), maker.at(0.0, 1.0));
    let (half_wide, half_long) = ((x1 - x0) * 0.5 - 2.0, (y1 - y0) * 0.5 - 2.0);
    maker.parts.inlays.extend(
        [
            Inlay::stripe(middle - east * half_wide, middle + east * half_wide, 0.5),
            Inlay::stripe(middle - north * half_long, middle + north * half_long, 0.5),
            Inlay::ring(middle, 9.0, 0.5),
            Inlay::sun(middle, 2.5, 8.0, 12, north),
        ]
        .into_iter()
        .flatten(),
    );
}

fn church(maker: &mut Maker, x0: f32, y0: f32, x1: f32, y1: f32) {
    let nave = maker.rectangle(x0, y0 + 6.0, x0 + 20.0, y1 - 4.0);
    maker.building(nave, BuildingKind::Church, |spec| {
        spec.name = Some("Chiesa di Prova".to_owned());
        spec.finish = Some(WallFinish::Brick);
        // A rosy brick somebody saw: not the red of the scan.
        spec.wall_colour = Some(Colour([206, 168, 132]));
        spec.height = Some(21.0);
    });
    let tower = maker.rectangle(x0 + 21.0, y1 - 12.0, x0 + 28.0, y1 - 5.0);
    maker.building(tower, BuildingKind::Tower, |spec| {
        spec.name = Some("Campanile".to_owned());
    });
    maker.rows(x0 + 33.0, y0, x1, y1);
    maker.place(
        "Chiesa di Prova",
        PlaceKind::Church,
        x0 - 6.0,
        f32::midpoint(y0, y1),
    );
}

fn castle(maker: &mut Maker, x0: f32, y0: f32, x1: f32, y1: f32) {
    let lawn = maker.rectangle(x0, y0, x1, y1);
    maker.area(AreaKind::Green, lawn, "Giardino del Castello");
    let keep = maker.ring(&[
        (x0 + 12.0, y0 + 14.0),
        (x1 - 16.0, y0 + 11.0),
        (x1 - 11.0, y0 + 34.0),
        (x1 - 20.0, y1 - 12.0),
        (x0 + 15.0, y1 - 14.0),
        (x0 + 9.0, y0 + 36.0),
    ]);
    maker.building(keep, BuildingKind::Fortification, |spec| {
        spec.name = Some("Castello di Prova".to_owned());
        spec.height = Some(13.0);
    });
    for &(x, y) in &[
        (x0 + 7.0, y0 + 9.0),
        (x1 - 21.0, y0 + 6.0),
        (x1 - 25.0, y1 - 17.0),
        (x0 + 10.0, y1 - 19.0),
    ] {
        let tower = maker.rectangle(x, y, x + 10.0, y + 10.0);
        maker.building(tower, BuildingKind::Fortification, |spec| {
            spec.height = Some(17.0);
        });
    }
    maker.place(
        "Castello di Prova",
        PlaceKind::Monument,
        f32::midpoint(x0, x1),
        y0 + 4.0,
    );
}

fn park(maker: &mut Maker, x0: f32, y0: f32, x1: f32, y1: f32) {
    let lawn = maker.rectangle(x0, y0, x1, y1);
    maker.area(AreaKind::Green, lawn, "Parco di Prova");
    maker.street(
        &[(x0, y0), (x1, y1)],
        StreetKind::Footpath,
        2.4,
        Paving::Gravel,
        "",
        false,
    );
    let mut y = y0 + 5.0;
    while y < y1 - 3.0 {
        let mut x = x0 + 5.0;
        while x < x1 - 3.0 {
            let (dx, dy) = (maker.rng.range(-2.5, 2.5), maker.rng.range(-2.5, 2.5));
            // Keep the path clear.
            if ((x + dx - x0) - (y + dy - y0)).abs() > 4.5 {
                // A park has a little of everything.
                let form = TreeForm::ALL[maker.parts.props.len() % TreeForm::ALL.len()];
                maker.tree(form, x + dx, y + dy);
            }
            x += 9.5;
        }
        y += 9.5;
    }
    maker.prop(PropKind::Bench, x0 + 22.0, y0 + 17.0);
    maker.place("Parco di Prova", PlaceKind::Other, x0 + 6.0, y0 + 2.0);
}

fn modern(maker: &mut Maker, x0: f32, y0: f32, x1: f32, y1: f32) {
    let hall = maker.rectangle(x0 + 2.0, y0 + 2.0, x1 - 2.0, y0 + 30.0);
    maker.building(hall, BuildingKind::House, |spec| {
        spec.roof = Some(RoofShape::Flat);
        spec.levels = Some(2);
    });
    let parking = maker.rectangle(x0, y0 + 34.0, x1, y1);
    maker.area(AreaKind::Square(Paving::Asphalt), parking, "");
    let kiosk = maker.rectangle(x0 + 3.0, y1 - 7.0, x0 + 7.0, y1 - 3.0);
    maker.building(kiosk, BuildingKind::Utility, |_| {});
}

fn palace(maker: &mut Maker, x0: f32, y0: f32, x1: f32, y1: f32) {
    let outline = maker.rectangle(x0, y0, x1, y1);
    let yard = maker.rectangle(x0 + 15.0, y0 + 15.0, x1 - 15.0, y1 - 15.0);
    maker.building(outline, BuildingKind::Civic, |spec| {
        spec.name = Some("Palazzo di Prova".to_owned());
        spec.courtyards = vec![yard];
        spec.levels = Some(3);
    });
}

fn odd_shapes(maker: &mut Maker, x0: f32, y0: f32, x1: f32, y1: f32) {
    let (mx, my) = (f32::midpoint(x0, x1), f32::midpoint(y0, y1));
    // An L, a T, a house with a hipped roof, a shed.
    let bent = maker.ring(&[
        (x0, y0),
        (mx - 3.0, y0),
        (mx - 3.0, y0 + 11.0),
        (x0 + 12.0, y0 + 11.0),
        (x0 + 12.0, my - 3.0),
        (x0, my - 3.0),
    ]);
    maker.building(bent, BuildingKind::House, |spec| spec.levels = Some(3));
    let tee = maker.ring(&[
        (mx + 3.0, y0),
        (x1, y0),
        (x1, y0 + 10.0),
        (x1 - 9.0, y0 + 10.0),
        (x1 - 9.0, my - 3.0),
        (x1 - 19.0, my - 3.0),
        (x1 - 19.0, y0 + 10.0),
        (mx + 3.0, y0 + 10.0),
    ]);
    maker.building(tee, BuildingKind::House, |spec| spec.levels = Some(2));
    let villa = maker.rectangle(x0 + 4.0, my + 6.0, x0 + 22.0, y1 - 4.0);
    maker.building(villa.clone(), BuildingKind::House, |spec| {
        spec.roof = Some(RoofShape::Hipped);
        spec.finish = Some(WallFinish::Stone);
        front_of_a_villa(spec, &villa);
    });
    let shed = maker.rectangle(x1 - 6.0, y1 - 5.0, x1 - 2.0, y1 - 1.0);
    maker.building(shed, BuildingKind::Utility, |_| {});
    let garden = maker.rectangle(x0 + 25.0, my + 3.0, x1 - 8.0, y1 - 1.0);
    maker.area(AreaKind::Green, garden, "");
    for step in 0..3 {
        maker.tree(TreeForm::HolmOak, x0 + 30.0 + step as f32 * 8.0, y1 - 9.0);
    }
}

/// The front of a villa somebody looked at: a door between two stones of
/// travertine, and a piece of wall in rough blocks beside it.
fn front_of_a_villa(spec: &mut BuildingSpec, corners: &[Vec2]) {
    let (Ok(outline), [from, to, ..]) = (Polygon::new(corners.to_vec()), corners) else {
        return;
    };
    let lot = LotSpec {
        from: *from,
        to: *to,
        depth: None,
        look: HouseLook::default(),
    };
    let stone = |axis| {
        Hung::Block(Block {
            axis,
            heights: (0.0, 2.6),
            width: 0.4,
            out: (0.0, 0.1),
            facing: Facing::Travertine,
            colour: Colour([214, 204, 184]),
        })
    };
    let rough = Hung::Rustic(Rustic {
        axis: 14.0,
        heights: (0.3, 2.7),
        width: 5.0,
        course: 0.4,
        block: 0.8,
        facing: Facing::Roughcast,
        colour: Colour([196, 178, 150]),
    });
    let door = OpeningSpec::plain(OpeningKind::Door, 9.0, (0.0, 2.5), 1.4);
    spec.lot = Lot::new(lot, &outline, &[]).ok();
    spec.seen = Some(SeenWallsSpec {
        walls: vec![(Side::Front, vec![door])],
        hung: [stone(8.0), stone(10.0), rough]
            .map(|thing| (Side::Front, thing))
            .into(),
        ..SeenWallsSpec::default()
    });
}

fn river_and_walls(maker: &mut Maker) {
    let river = maker.ring(&[
        (-252.0, -200.0),
        (-215.0, -200.0),
        (-213.0, -60.0),
        (-214.5, 0.0),
        (-216.0, 70.0),
        (-214.0, 200.0),
        (-251.0, 200.0),
        (-254.0, 60.0),
        (-252.5, 0.0),
        (-250.0, -70.0),
    ]);
    maker.area(AreaKind::Water, river, "Fiume di Prova");
    let (id, from, to) = (maker.id(), maker.at(-255.0, 0.0), maker.at(-212.0, 0.0));
    maker.parts.monuments.extend(
        ArchBridge::new(id, Some("Ponte di Prova".to_owned()), from, to, 8.0, 5, 2.6)
            .map(Monument::Bridge),
    );
    maker.place("Ponte di Prova", PlaceKind::Monument, -205.0, 0.0);
    for step in 0..9 {
        maker.tree(
            TreeForm::Poplar,
            -209.5,
            -130.0 + step as f32 * 30.0 + if step > 3 { 15.0 } else { 0.0 },
        );
    }

    // The gate at the east end of the Corso, set in the town wall.
    let (id, centre, across) = (maker.id(), maker.at(236.0, 0.0), maker.at(0.0, 1.0));
    maker.parts.monuments.extend(
        Arch::new(
            id,
            Some("Arco di Prova".to_owned()),
            centre,
            across,
            15.0,
            4.2,
            17.5,
            8.8,
            10.2,
        )
        .map(Monument::Arch),
    );
    maker.place("Arco di Prova", PlaceKind::Monument, 222.0, 0.0);
    let walls: [&[(f32, f32)]; 4] = [
        &[(236.0, 7.5), (236.0, 158.0), (-205.0, 158.0)],
        &[(236.0, -7.5), (236.0, -162.0), (6.0, -162.0)],
        &[(-6.0, -162.0), (-209.0, -162.0)],
        &[(-262.0, 22.0), (-296.0, 22.0)],
    ];
    for wall in walls {
        let (id, line) = (maker.id(), maker.ring(wall));
        maker
            .parts
            .barriers
            .extend(Barrier::new(id, BarrierKind::CityWall, line, None));
    }
    let (id, hedge) = (maker.id(), maker.ring(&[(-262.0, -22.0), (-296.0, -22.0)]));
    maker
        .parts
        .barriers
        .extend(Barrier::new(id, BarrierKind::Hedge, hedge, None));
    // Behind the hedge, a bed of bushes and one of lavender.
    for (from, habit) in [(-272.0, ShrubHabit::Loose), (-286.0, ShrubHabit::Tufts)] {
        let (east, south, north) = (from - 6.0, -31.0, -28.0);
        let outline = maker.ring(&[(from, south), (from, north), (east, north), (east, south)]);
        let id = maker.id();
        maker.parts.shrubs.extend(Shrubs::new(ShrubsSpec {
            id,
            outline,
            habit,
            height: None,
            colour: None,
        }));
    }
}

/// An arch that lost the wall around it, in the south gap of the town wall:
/// last, so that nothing else changes its number.
fn bare_arch(maker: &mut Maker) {
    let (id, centre, across) = (
        maker.id(),
        maker.at(0.0, -162.0),
        maker.at(1.0, 0.0) - maker.at(0.0, 0.0),
    );
    maker.parts.monuments.extend(
        Arch::new(id, None, centre, across, 8.4, 2.15, 5.7, 3.45, 4.7)
            .and_then(|arch| arch.of_blocks(&bare_gate()))
            .map(Monument::Arch),
    );
}

/// The front of [`small_theatre`]: two orders of four columns, three arches.
fn small_front() -> crate::playhouse::Facade {
    use crate::playhouse::{Arches, Doors, Facade, Storey};
    Facade {
        bays: 3,
        margin: 0.6,
        wall: 1.5,
        thick: 0.7,
        back: 6.0,
        arches: Arches {
            width: 3.0,
            sill: 0.0,
            springing: 4.0,
        },
        windows: Arches {
            width: 3.0,
            sill: 8.0,
            springing: 11.4,
        },
        doors: Doors {
            size: (1.4, 2.8),
            middle: (2.0, 3.2),
            light: (0.9, 3.8),
        },
        lower: Storey {
            diameter: 0.7,
            foot: 0.0,
            capital: 5.4,
            head: 5.8,
            beam: 6.0,
            cornice: 6.6,
            top: 6.9,
        },
        upper: Storey {
            diameter: 0.6,
            foot: 8.0,
            capital: 13.0,
            head: 13.8,
            beam: 14.0,
            cornice: 14.6,
            top: 14.9,
        },
        attic: (0.5, 15.0, 16.0),
    }
}

/// A small theatre with three bodies, the middle one wider, whose front
/// looks south: three bays of columns, a portico open at both ends.
pub fn small_theatre() -> crate::playhouse::PlayhouseSpec {
    use crate::playhouse::{Above, Bay, Body, Flanks, Gable, Ground, Nave, PlayhouseSpec};
    let bay = |at: f32, ground: Ground, above: Above| Bay { at, ground, above };
    PlayhouseSpec {
        foot: Vec2::ZERO,
        towards: Vec2::new(0.0, -1.0),
        floor: 0.6,
        steps: (4, 0.35),
        bodies: vec![
            Body {
                to: 16.0,
                width: 16.0,
                upper: None,
            },
            Body {
                to: 30.0,
                width: 19.0,
                upper: Some(Colour([173, 95, 69])),
            },
            Body {
                to: 40.0,
                width: 16.0,
                upper: None,
            },
        ],
        naves: vec![
            Nave {
                along: (6.0, 16.0),
                width: 9.0,
                eaves: 19.0,
                ridge: 21.4,
            },
            Nave {
                along: (16.0, 36.0),
                width: 11.0,
                eaves: 18.6,
                ridge: 21.4,
            },
        ],
        facade: small_front(),
        gable: Gable {
            lunettes: 1,
            pitch: 3.0,
            radius: 0.8,
            crown: 18.2,
            clock: (1.0, 20.0),
            figures: 1.2,
        },
        flanks: Flanks {
            width: 2.8,
            impost: 4.0,
            sill: 7.6,
            upper_impost: 11.4,
            left: vec![
                bay(4.0, Ground::Open, Above::Window),
                bay(11.0, Ground::Blank, Above::Blank),
                bay(20.0, Ground::DoorAndSmall, Above::Walled),
            ],
            right: vec![
                bay(4.0, Ground::Open, Above::Window),
                bay(11.0, Ground::Window, Above::Window),
                bay(20.0, Ground::Door, Above::Window),
                bay(26.0, Ground::Small, Above::Window),
            ],
        },
        rear: Vec::new(),
        stone: Colour([226, 220, 204]),
        columns: Colour([206, 150, 116]),
    }
}

/// The blocks of a gate like Porta Montanara, simpler than the true one: for
/// an arch 8.4 m wide, 2.15 m thick and 5.7 m high with an opening 3.45 m
/// wide and 4.7 m high. Two piers of six courses that end in steps, and a
/// double ring of blocks.
pub fn bare_gate() -> crate::blockwork::BlockworkSpec {
    use crate::blockwork::{Block, BlockworkSpec, Guard, Slab};
    use crate::math::sin_cos;
    const RADIUS: f32 = 1.725;
    const SPRINGING: f32 = 2.975;
    let block = |corners: [(f32, f32); 4], tone: f32| Block {
        corners: corners.map(|(x, y)| Vec2::new(x, y)),
        tones: [tone, tone, tone * 1.1, tone * 0.9],
        warm: 1.0,
    };
    let mut face = Vec::new();
    // Where each course of the two piers ends, from the ground up.
    let ends = [
        (3.5, 4.2),
        (3.4, 4.15),
        (3.35, 4.15),
        (3.2, 4.1),
        (3.1, 3.7),
        (3.0, 3.0),
    ];
    let high = SPRINGING / 6.0;
    for (course, (left, right)) in (0_u8..).zip(ends) {
        let (low, top) = (f32::from(course) * high, (f32::from(course) + 1.0) * high);
        for (side, end) in [(-1.0, left), (1.0, right)] {
            let middle = f32::midpoint(RADIUS, end);
            for (near, far) in [(RADIUS, middle - 0.02), (middle, end)] {
                let corners = [
                    (near * side, low),
                    (far * side, low),
                    (far * side, top - 0.02),
                    (near * side, top - 0.02),
                ];
                face.push(block(corners, if course % 2 == 0 { 1.2 } else { 0.8 }));
            }
        }
    }
    for (inner, outer, pieces) in [(RADIUS, 2.2, 14_u8), (2.23, 2.72, 16)] {
        for piece in 0..pieces {
            let turn = |part: f32| {
                let (sin, cos) = sin_cos(core::f32::consts::PI * part / f32::from(pieces));
                (cos, sin)
            };
            let (from, to) = (turn(f32::from(piece)), turn(f32::from(piece) + 0.96));
            let at = |(cos, sin): (f32, f32), reach: f32| (cos * reach, SPRINGING + sin * reach);
            let corners = [
                at(from, inner),
                at(from, outer),
                at(to, outer),
                at(to, inner),
            ];
            face.push(block(corners, 0.9));
        }
    }
    BlockworkSpec {
        outer: face.clone(),
        inner: face,
        guards: vec![Guard {
            across: (-1.72, -1.5),
            out: (0.75, 1.05),
            height: 0.38,
        }],
        slabs: vec![Slab {
            outline: [
                (-0.8, -1.0),
                (0.9, -1.1),
                (1.0, 0.6),
                (0.1, 0.8),
                (-0.9, 0.5),
            ]
            .map(|(across, out)| Vec2::new(across, out))
            .to_vec(),
            height: 0.09,
            tilt: Vec2::new(0.01, -0.02),
            tone: 1.0,
            warm: 1.0,
        }],
    }
}

/// What was measured on a gate like the Arch of Augustus: for an arch
/// 15.2 m wide, 4.1 m thick and 17.2 m high with an opening 8.84 m wide and
/// 10 m high.
pub fn roman_gate() -> crate::gate::ArchSurveySpec {
    use crate::gate::{
        ArchSurveySpec, BlindArch, Columns, Crown, Entablature, Face, Order, Podium, Remain,
        Shields, Slab, Stump, Surround,
    };
    ArchSurveySpec {
        podium: Podium {
            height: 1.65,
            cap: 0.5,
            reach: 0.3,
        },
        columns: Columns {
            axis: 5.95,
            diameter: 0.92,
            base: 0.45,
            capital: 1.2,
            flutes: 12,
        },
        entablature: Entablature {
            foot: 11.6,
            architrave: 12.2,
            frieze: 12.75,
            top: 13.25,
            reach: 0.55,
            pediment: 4.8,
            apex: 14.85,
        },
        shields: Some(Shields {
            axis: 4.7,
            height: 10.87,
            radius: 0.52,
        }),
        surround: Surround {
            archivolt: 0.65,
            keystone: (0.7, 1.0),
            impost: (5.6, 0.3),
        },
        crown: Crown {
            lean_from: 9.8,
            top_width: 14.55,
            outer_back: 0.9,
            inner_back: 0.7,
            merlons: 7,
            merlon: 1.21,
            top: 18.63,
            notch: 0.38,
        },
        outer: Face {
            stone: 15.1,
            order: Order::Whole,
            slabs: vec![Slab {
                across: (-3.4, 0.5),
                up: (16.45, 16.93),
            }],
        },
        inner: Face {
            stone: 9.7,
            order: Order::Broken(8.2),
            slabs: Vec::new(),
        },
        stumps: vec![
            Stump {
                on_the_right: true,
                back: 1.0,
                thick: 1.1,
                steps: vec![(1.8, 9.7), (1.0, 8.1), (2.5, 9.5)],
                arch: None,
                ruin: None,
            },
            Stump {
                on_the_right: false,
                back: 1.0,
                thick: 1.1,
                steps: vec![(0.8, 9.1), (2.2, 8.0), (2.0, 9.2)],
                arch: Some(BlindArch {
                    along: (0.8, 4.3),
                    springing: 2.45,
                    crown: 3.15,
                }),
                ruin: Some((3.1, 6.2)),
            },
        ],
        remains: vec![Remain {
            across: (7.7, 8.9),
            front: (0.5, 5.0),
            height: 0.7,
        }],
        ruin: None,
    }
}

/// A piece of the ruined gate.
fn part(
    make: crate::ruin::Make,
    corners: &[(f32, f32)],
    depth: (f32, f32),
    tone: f32,
) -> crate::ruin::Piece {
    crate::ruin::Piece {
        make,
        outline: corners.iter().map(|&(x, y)| Vec2::new(x, y)).collect(),
        depth,
        shade: crate::ruin::Shade { tone, warm: 1.0 },
    }
}

/// A piece with four square corners.
fn block(
    make: crate::ruin::Make,
    x: (f32, f32),
    y: (f32, f32),
    depth: (f32, f32),
    tone: f32,
) -> crate::ruin::Piece {
    let corners = [(x.0, y.0), (x.1, y.0), (x.1, y.1), (x.0, y.1)];
    part(make, &corners, depth, tone)
}

/// The ring of the ruined gate, one of its stones worn.
fn ring_but(lost: usize) -> Vec<crate::ruin::Voussoir> {
    let ends = [20.0, 45.0, 70.0, 95.0, 120.0, 150.0, 180.0];
    let stone = |(at, until): (usize, f32)| crate::ruin::Voussoir {
        until,
        carved: at != lost,
        shade: crate::ruin::Shade::PLAIN,
    };
    ends.into_iter().enumerate().map(stone).collect()
}

/// The colours of its bricks where somebody read them.
fn brick_samples() -> Vec<crate::ruin::Sample> {
    [(-7.0, 16.0, 1.0), (0.0, 17.0, 0.8), (7.0, 12.0, 1.1)]
        .into_iter()
        .map(|(x, y, tone)| crate::ruin::Sample {
            at: Vec2::new(x, y),
            shade: crate::ruin::Shade { tone, warm: 1.0 },
        })
        .collect()
}

/// What is left of the gate of [`roman_gate`], piece by piece: a few stones
/// of each face, one broken and one missing, half an architrave, a wall of
/// brick with a buttress and a lump of rubble beside it, a merlon.
pub fn ruined_gate() -> crate::ruin::RuinSpec {
    use crate::ruin::{Drum, FaceRuin, Make, RuinSpec, Stretch, Tuft};
    let stretch = |from: f32, to: f32, proud: f32| Stretch {
        along: (from, to),
        proud,
    };
    let whole = || {
        vec![
            (2.1, Drum::Base),
            (6.0, Drum::Fluted),
            (8.0, Drum::Worn),
            (10.4, Drum::Rough),
            (11.6, Drum::Capital),
        ]
    };
    let outer = FaceRuin {
        pieces: vec![
            block(Make::Brick, (-7.3, 7.3), (15.1, 17.2), (-0.25, -0.9), 1.0),
            block(Make::Mortar, (-7.6, -4.42), (0.0, 15.1), (-0.05, -0.1), 1.0),
            block(Make::Mortar, (4.42, 7.6), (0.0, 15.1), (-0.05, -0.1), 1.0),
            block(Make::Stone, (-7.6, -6.4), (1.7, 2.3), (0.0, -0.7), 0.9),
            block(Make::Broken, (-7.6, -6.4), (2.32, 2.9), (0.0, -0.7), 1.1),
            block(Make::Hole, (4.8, 5.1), (6.2, 6.5), (0.0, -0.4), 0.5),
        ],
        ring: ring_but(3),
        architrave: vec![stretch(-6.5, -5.5, 0.46), stretch(1.0, 3.0, 0.0)],
        cornice: vec![stretch(-4.9, 4.9, 0.0)],
        raking: vec![stretch(-4.5, 0.0, 0.0), stretch(0.0, 3.4, 0.0)],
        drums: [whole(), whole()],
        bricks: brick_samples(),
        tufts: vec![Tuft {
            at: Vec2::new(-5.0, 13.4),
            out: 0.2,
            wide: 0.5,
            dry: true,
        }],
        bare: [false; 2],
    };
    let inner = FaceRuin {
        pieces: vec![
            block(Make::Brick, (4.42, 7.6), (0.0, 9.0), (-0.35, -0.6), 1.0),
            block(Make::Stone, (5.3, 6.6), (0.6, 1.9), (0.3, -0.4), 1.0),
        ],
        ring: ring_but(9),
        drums: [
            vec![(2.0, Drum::Stump), (7.6, Drum::Fluted)],
            vec![(2.4, Drum::Base), (7.8, Drum::Fluted), (8.3, Drum::Rough)],
        ],
        bricks: brick_samples(),
        bare: [false, true],
        ..FaceRuin::default()
    };
    let slope = [
        (7.6, 0.0),
        (12.0, 0.0),
        (10.0, 8.0),
        (9.0, 8.1),
        (9.0, 9.7),
        (7.6, 9.8),
    ];
    let ruin = [(-15.0, 0.0), (-7.6, 0.0), (-7.6, 6.0), (-12.0, 5.0)];
    let merlon = [
        (0.0, 17.2),
        (1.2, 17.2),
        (1.2, 18.6),
        (0.6, 18.2),
        (0.0, 18.6),
    ];
    RuinSpec {
        outer,
        inner,
        masses: vec![
            part(Make::Brick, &slope, (-0.2, -2.1), 1.0),
            part(Make::Rubble, &ruin, (-0.2, -1.2), 1.0),
            part(Make::Brick, &merlon, (-0.25, -0.7), 0.9),
            block(Make::Sandstone, (12.5, 14.0), (0.0, 0.9), (0.8, 0.0), 1.0),
        ],
    }
}

/// A small market hall whose front looks south, a little askew of the hall:
/// four arches on each side, a counter along each.
pub fn small_hall() -> crate::loggia::LoggiaSpec {
    use crate::loggia::{Arch, Counters, Front, Hall, Heights, LoggiaSpec};
    let arch = |radius: f32, springing: f32| Arch { radius, springing };
    LoggiaSpec {
        foot: Vec2::ZERO,
        towards: Vec2::new(0.0, -1.0),
        axis: Vec2::new(0.05, 1.0),
        length: 21.0,
        front: Front {
            half: 6.5,
            thick: 0.65,
            forward: (3.2, 0.22),
            order: ((1.91, 2.94), 0.14),
            middle: arch(1.5, 4.8),
            side: (4.91, arch(1.33, 4.95)),
        },
        hall: Hall {
            half: 3.05,
            wall: 0.75,
            bays: 4,
            pier: 1.3,
            end: 2.17,
        },
        rear: (arch(1.6, 4.8), 0.85),
        heights: Heights {
            impost: 4.87,
            capital: (6.48, 6.78),
            cornice: (7.55, 8.12),
            eaves: (7.08, 7.42),
            ridge: 10.2,
            attic: (11.0, 11.3),
            top: 12.05,
        },
        counters: Some(Counters {
            across: (1.15, 1.85),
            height: (0.78, 0.72),
            ends: 3.2,
            gap: 0.0,
        }),
        stone: Colour([214, 204, 186]),
        bricks: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::City;
    use crate::walk::BODY_RADIUS;

    #[test]
    fn the_district_has_a_bit_of_everything() {
        let parts = district_parts();
        assert!(
            parts.buildings.len() > 150,
            "{} buildings",
            parts.buildings.len()
        );
        assert!(parts.streets.len() >= 14 && parts.props.len() > 60);
        assert_eq!(parts.monuments.len(), 4);
        assert_eq!(parts.barriers.len(), 5);
        let kinds: std::collections::HashSet<BuildingKind> =
            parts.buildings.iter().map(Building::kind).collect();
        assert!(kinds.len() >= 6, "{kinds:?}");
        assert!(
            parts
                .buildings
                .iter()
                .any(|building| !building.courtyards().is_empty())
        );
        assert!(
            parts
                .areas
                .iter()
                .any(|area| area.kind() == AreaKind::Water)
        );
    }

    #[test]
    fn it_is_the_same_every_time() {
        assert_eq!(district_parts(), district_parts());
    }

    #[test]
    fn buildings_do_not_stand_on_each_other_or_on_the_streets() {
        let city = City::new(district_parts()).expect("a city");
        for building in city.buildings() {
            // Half a metre inside the first wall (the middle may be a courtyard).
            let (a, b) = building.outline().edges().next().expect("a side");
            let inward = Vec2::new(-(b - a).y, (b - a).x).normalize();
            let inside = (a + b) * 0.5 + inward * 0.5;
            let others = city
                .buildings()
                .iter()
                .filter(|other| other.covers(inside))
                .count();
            // The castle towers stand on the corners of the keep on purpose.
            assert!(
                others == 1 || building.kind() == BuildingKind::Fortification,
                "{:?}",
                building.id()
            );
        }
        for street in city
            .streets()
            .iter()
            .filter(|street| street.name().is_some())
        {
            let length = street.line().length();
            for step in 1..20 {
                let (point, _) = street.line().point_at(length * step as f32 / 20.0);
                assert!(
                    city.building_at(point).is_none(),
                    "{:?} at {point}",
                    street.name()
                );
            }
        }
    }

    #[test]
    fn one_can_walk_from_the_square_over_the_bridge() {
        let city = City::new(district_parts()).expect("a city");
        let start = city.arrival_point(BODY_RADIUS);
        assert!(city.is_free(start, BODY_RADIUS));
        assert_eq!(
            city.place_near(start, 30.0)
                .map(|place| place.name.as_str()),
            Some("Piazza Grande")
        );
        // Along the middle of the Corso and of the bridge nothing is in the way.
        let (sin, cos) = sin_cos(TURN);
        for step in 0..=500 {
            let x = -290.0 + step as f32;
            let point = Vec2::new(x * cos, x * sin);
            assert!(city.is_free(point, BODY_RADIUS), "blocked at x = {x}");
        }
        // But the river is water, away from the bridge.
        assert!(city.is_water(Vec2::new(
            -233.0 * cos - 60.0 * sin,
            -233.0 * sin + 60.0 * cos
        )));
    }
}
