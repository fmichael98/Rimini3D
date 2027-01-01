//! From the elements of the map to the parts of the city.
//!
//! The rules follow what the tags mean on the OpenStreetMap wiki; where the
//! map says nothing the domain decides (and marks the result as estimated).

mod flanks;
mod walls;

use std::collections::{BTreeSet, HashMap, HashSet};

use glam::Vec2;
use rimini_domain::bank::{Bank, Blocked, Growth, Stump, Wear};
use rimini_domain::barrier::{BarrierMake, BarrierMakeSpec, Coping, Masonry, Railing};
use rimini_domain::bollard::{Bollard, BollardShape};
use rimini_domain::bridge::{
    Aedicule, BridgeSurveySpec, Broken, Cornice, Cutwater, Paleness, Parapet, Raised, Ruin,
    Sidewalk,
};
use rimini_domain::city::{
    Arch, ArchBridge, Area, AreaKind, Barrier, BarrierKind, BridgeSide, Building, BuildingKind,
    BuildingSpec, City, CityParts, Colour, ElementError, ElementId, ElementSource, HEADROOM, Mast,
    Monument, PORTICO, Paving, Place, PlaceKind, Prop, PropKind, RoadMark, RoadMarkKind, RoofShape,
    Street, StreetKind, UPPER_FLOOR, WallFinish,
};
use rimini_domain::clock_tower::{ClockTower, ClockTowerSpec};
use rimini_domain::fountain::{
    Basin, Bollards, Drum, Finial, Fountain, FountainSpec, Plan, Spouts,
};
use rimini_domain::front::{
    ArcadeFrontSpec, ArchShape, BackOpening, Battlements, Ceiling, CommonFoot, CornerColumn, Crown,
    Downpipe, Eaves, Merlon, Niche, Opening, Order, Relief, Respond, SideRow, Sides, Stair,
    StoneRow, Terrace, WindowRow,
};
use rimini_domain::geo::{LatLon, Projection};
use rimini_domain::inlay::Inlay;
use rimini_domain::math::{TAU, atan2, right_of, sin_cos};
use rimini_domain::patina::{Patina, Subject};
use rimini_domain::railway::{Platform, Track, Use};
use rimini_domain::shape::{Aabb, Polygon, Polyline};
use rimini_domain::shrubs::Shrubs;
use rimini_domain::statue::{Pose, Statue, StatueSpec};
use rimini_domain::temple::{Temple, TempleSpec};
use rimini_domain::terrain::Terrain;
use rimini_domain::tone::Tone;

use crate::added::Drawn;
use crate::eaves::{self, Said, Standing};
use crate::geometry::{area, centroid, clip_line, clip_ring, crossings, inside, open_gaps, stitch};
use crate::heights::Heights;
use crate::houses::{self, Houses};
use crate::measures::{LEVEL_TOP, Measures};
use crate::on_roofs::OnRoofs;
use crate::passages::{self, Passage};
use crate::pavings::Pavings;
use crate::photo::{self, Covering, Photo};
use crate::raw::{Corrections, Document, Element, Node, Point, Relation, Tags, Way};
use crate::report::Report;
use crate::sections::Sections;
use crate::seen_roofs::SeenRoofs;
use crate::surface::{street_paving, surface_paving, surface_tone};
use crate::tags::{self, get, has, is, length};
use crate::{
    Import, ImportError, canopy, decks, gate, lights, patina, railway, shrubs, street_things,
    terrain, trees, volumes,
};

/// Metres of map kept around the outermost buildings.
const MARGIN: f32 = 25.0;
/// Metres between the trees of a row nobody counted.
const TREE_SPACING: f32 = 8.0;
/// A tree seen from the air this close to one of the map, in metres, is the
/// same tree.
const TREE_APART: f32 = 1.5;
/// How far below the streets the water of a harbour canal lies.
const WATER_DROP: f32 = 3.2;
/// How far the head of an old bridge goes on as high as its end, in metres.
const HEADS: f32 = 8.0;
/// The parapets of an old bridge nobody measured: how high, how thick.
const BRIDGE_PARAPET: (f32, f32) = (1.0, 0.45);
/// The usual span of an arch of an old stone bridge, to guess how many it has.
const USUAL_SPAN: f32 = 13.5;

/// A closed shape of the map, with its holes.
struct Outline<'a> {
    id: ElementId,
    label: String,
    ring: Vec<Vec2>,
    holes: Vec<Vec<Vec2>>,
    tags: &'a Tags,
}

/// A line of the map.
struct Line<'a> {
    id: ElementId,
    label: String,
    points: Vec<Vec2>,
    /// The ids of its points, when they are known for each of them.
    nodes: &'a [u64],
    closed: bool,
    tags: &'a Tags,
}

/// Somewhere worth a name in the list of places, before choosing among them.
struct Candidate {
    rank: u8,
    notable: bool,
    size: f32,
    place: Place,
}

/// What people wrote down beside the map.
#[derive(Clone, Copy)]
pub(crate) struct Written<'a> {
    /// Corrections, in the words of the map: they go on top of it.
    pub(crate) corrections: &'a Corrections,
    /// What is drawn into the pavings.
    pub(crate) pavings: &'a Pavings,
    /// What was measured of the trees, and the trees the map does not have.
    pub(crate) trees: &'a trees::Survey,
    /// The houses somebody told from the rest of their block.
    pub(crate) houses: &'a Houses,
    /// What the map does not have, and the lines it draws elsewhere.
    pub(crate) drawn: &'a Drawn,
    /// Steps and platforms somebody wrote down.
    pub(crate) walkways: &'a crate::walkways::Walkways,
    /// The roofs somebody saw on the picture from the air.
    pub(crate) roofs: &'a SeenRoofs,
    /// What somebody saw standing on the roofs.
    pub(crate) on_roofs: &'a OnRoofs,
    /// The signs of the shops and the plates of the streets.
    pub(crate) signs: &'a crate::signs::Signs,
    /// The shores that are no walls.
    pub(crate) shores: &'a crate::shores::Shores,
}

/// The elements of the map, each with those of its kind.
fn by_kind(elements: Vec<Element>) -> (Vec<Node>, Vec<Way>, Vec<Relation>) {
    let (mut nodes, mut ways, mut relations) = (Vec::new(), Vec::new(), Vec::new());
    for element in elements {
        match element {
            Element::Node(node) => nodes.push(node),
            Element::Way(way) => ways.push(way),
            Element::Relation(relation) => relations.push(relation),
            Element::Other => {}
        }
    }
    (nodes, ways, relations)
}

/// The lowest and the highest ground of the map, in decimetres above the
/// sea, for the report; nothing to say where no terrain was measured.
fn ground_range(terrain: &Terrain) -> Option<(i32, i32)> {
    if terrain.is_flat() {
        return None;
    }
    let decimetres = |height: f32| (height * 10.0).round() as i32;
    let heights = terrain.heights().iter().copied();
    Some((
        decimetres(heights.clone().fold(f32::INFINITY, f32::min)),
        decimetres(heights.fold(f32::NEG_INFINITY, f32::max)),
    ))
}

/// The origin of the map, in the middle of its buildings, and how far around
/// them it goes.
fn frame(ways: &[Way], relations: &[Relation]) -> Result<(LatLon, Aabb), ImportError> {
    let built: Vec<Point> = building_points(ways, relations).collect();
    let (south, north) =
        extent(built.iter().map(|point| point.lat)).ok_or(ImportError::NoBuildings)?;
    let (west, east) =
        extent(built.iter().map(|point| point.lon)).ok_or(ImportError::NoBuildings)?;
    let origin = LatLon::new(f64::midpoint(south, north), f64::midpoint(west, east))
        .map_err(|_| ImportError::NoBuildings)?;
    let projection = Projection::around(origin);
    let corners = built
        .iter()
        .filter_map(|point| LatLon::new(point.lat, point.lon).ok())
        .map(|place| projection.to_plan(place));
    let window = Aabb::around(corners).ok_or(ImportError::NoBuildings)?;
    Ok((origin, window.grown(MARGIN)))
}

pub(crate) fn convert(
    document: Document,
    written: Written,
    measures: &Measures,
    air: Air,
) -> Result<Import, ImportError> {
    let mut report = Report {
        data_date: document.osm3s.timestamp_osm_base,
        ..Report::default()
    };
    let (mut nodes, mut ways, mut relations) = by_kind(document.elements);
    report.read = [nodes.len(), ways.len(), relations.len()];
    // What somebody wrote by hand goes on top of the map; what an aeroplane
    // measured fills in where, after that, nothing says how high a building is.
    report.corrections = correct(&mut nodes, &mut ways, &mut relations, written.corrections);
    report.drawn.0 = written.drawn.redraw(&mut ways) + written.drawn.redraw_rings(&mut relations);
    let from_the_air = measure(&mut ways, &mut relations, measures);
    report.measured = from_the_air.len();

    let (origin, window) = frame(&ways, &relations)?;
    let projection = Projection::around(origin);
    let plan = |point: Point| {
        LatLon::new(point.lat, point.lon)
            .ok()
            .map(|place| projection.to_plan(place))
    };
    // What the map does not have, as far as it lies on this extract.
    let inside = |place: Point| plan(place).is_some_and(|at| window.contains(at));
    report.drawn.1 = written.drawn.add(&mut nodes, &mut ways, &inside);

    let (outlines, lines) = shapes(&ways, &relations, &plan, &mut report);
    let mut found = Found::default();
    bridges(&outlines, &lines, &mut found, &mut report);
    standing(&outlines, window, &mut found, &mut report);
    found.vaults = vaults(&lines, air.ground, &projection);
    let passages = passages_of(&lines, &outlines, &found.vaults);
    let survey = Survey {
        air,
        projection: &projection,
        from_the_air: &from_the_air,
        passages: &passages,
        houses: written.houses,
        roofs: written.roofs,
        on_roofs: written.on_roofs,
        shores: written.shores,
    };
    let buildings = with_open_porticoes(&outlines, &lines, &survey, &mut found, &mut report);
    std::mem::take(&mut found.houses).close(written.houses, &mut report);
    let sections = written.pavings.sections(&mut report);
    let streets = streets(&lines, window, (&found, &sections), &mut report);
    let marks = marks(&nodes, &lines, &streets, &plan);
    let areas = areas(&outlines, window, &mut found, &mut report);
    let railway = railway_of(&nodes, (&outlines, &lines), window, &mut report);
    let ((areas, terrain), railway) = levelled(
        (areas, railway),
        (&found.roadways, &buildings),
        (&survey, window),
        &mut report,
    );
    let areas = seen_from_above(areas, &buildings, &survey);
    report.ground = ground_range(&terrain);
    let barriers = barriers(&lines, &nodes, &streets, window, &mut report);
    let mut props = props(&nodes, &outlines, &buildings, window, &plan, &mut found);
    let site = (&buildings[..], window);
    let trees = planted(&nodes, &lines, site, &plan, written, &mut report);
    props.extend(trees::above_the_walls(trees, &terrain));
    // A pier carries floors that begin above the heads: where what is over
    // it was not opened after all (a scrap too small, the end of the path),
    // there is nothing for it to carry.
    props.extend(piers(&lines, &outlines).into_iter().filter(|pier| {
        buildings.iter().any(|building| {
            building.base() > HEADROOM
                && building.outline().bounds().contains(pier.at)
                && building.outline().contains(pier.at)
        })
    }));
    let (inlays, beds) = written.pavings.laid(&projection, window, &mut report);
    let standing = patina::standing(&buildings, &barriers, &found.monuments);
    let patinas = patinas((&outlines, &lines), written.houses, &standing, &mut report);
    let signs = written.signs.hang(&buildings, &projection, &mut report);
    let parts = CityParts {
        signs,
        walkways: walkways((&lines, &streets), &survey, written, &terrain, &mut report),
        inlays: [inlays, grates(&lines, &streets, &terrain)].concat(),
        name: town_name(&nodes),
        origin,
        buildings,
        streets,
        areas,
        barriers,
        shrubs: shrubs(&outlines, window, &mut report),
        props,
        places: chosen(found.candidates),
        monuments: found.monuments,
        terrain,
        marks,
        beds,
        banks: banks(&lines),
        covers: written.pavings.covers(&projection, window, &mut report),
        lights: lights::read(&nodes, &plan, &mut report),
        cables: street_things::cables(as_tagged(&lines), &mut report),
        murals: street_things::murals(as_tagged(&lines), &mut report),
        tracks: railway.tracks,
        platforms: railway.platforms,
        patinas,
    };
    Ok(Import {
        city: City::new(parts)?,
        report,
    })
}

/// What the years left on whatever stands in the city and on its ground,
/// from what is written on its elements and on the houses of its blocks.
fn patinas(
    (outlines, lines): (&[Outline], &[Line]),
    houses: &Houses,
    standing: &BTreeSet<ElementId>,
    report: &mut Report,
) -> Vec<(Subject, Patina)> {
    let of_houses = (outlines.iter())
        .flat_map(|outline| houses.worn(&outline.label, outline.id))
        .collect();
    let with_rings = outlines.iter().map(|outline| patina::Worn {
        id: outline.id,
        label: &outline.label,
        ring: &outline.ring,
        tags: outline.tags,
    });
    let with_none = lines.iter().map(|line| patina::Worn {
        id: line.id,
        label: &line.label,
        ring: &[],
        tags: line.tags,
    });
    patina::gathered(with_rings.chain(with_none), of_houses, standing, report)
}

/// The buildings of the map, with the porticoes open at the ends beyond
/// which one walks on.
fn with_open_porticoes(
    outlines: &[Outline],
    lines: &[Line],
    survey: &Survey,
    found: &mut Found,
    report: &mut Report,
) -> Vec<Building> {
    let mut buildings = buildings(outlines, lines, survey, found, report);
    crate::portico_ends::open(&mut buildings, report);
    buildings
}

/// What the map says of each of its streets.
fn tags_of_streets<'a>(lines: &[Line<'a>]) -> HashMap<ElementId, &'a Tags> {
    lines
        .iter()
        .filter(|line| street_kind(line.tags).is_some())
        .map(|line| (line.id, line.tags))
        .collect()
}

/// The boards of iron grating of the paths that are made of them.
fn grates(lines: &[Line], streets: &[Street], terrain: &Terrain) -> Vec<Inlay> {
    let tags = tags_of_streets(lines);
    crate::stairs::boards(streets, &|street| tags.get(&street.id()).copied(), terrain)
}

/// What stands on its own to be walked on: the steps and the floors somebody
/// wrote down, and the steps of the stairs among the streets, with what the
/// map says of them.
fn walkways(
    (lines, streets): (&[Line], &[Street]),
    survey: &Survey,
    written: Written,
    terrain: &Terrain,
    report: &mut Report,
) -> Vec<rimini_domain::floor::Walkway> {
    let tags = tags_of_streets(lines);
    let of_the_map = |street: &Street| tags.get(&street.id()).copied();
    let ground = |at: Vec2| terrain.height_at(at);
    let surveyed: Option<&dyn Fn(Vec2) -> f32> = (!terrain.is_flat()).then_some(&ground);
    let mut walkways = (written.walkways).on_the_plan(survey.projection, surveyed, report);
    walkways.extend(crate::stairs::steps(streets, &of_the_map, terrain, report));
    let railings = written.walkways;
    railings.rail(&mut walkways, survey.projection, report);
    walkways
}

/// What the town is called: the name of the point that stands for it.
fn town_name(nodes: &[Node]) -> String {
    nodes
        .iter()
        .filter(|node| is(&node.tags, "place", &["city", "town", "village"]))
        .find_map(|node| get(&node.tags, "name"))
        .unwrap_or("Città")
        .to_owned()
}

/// The railway of the map: its tracks, and its platforms as it draws them.
fn railway_of(
    nodes: &[Node],
    (outlines, lines): (&[Outline], &[Line]),
    window: Aabb,
    report: &mut Report,
) -> railway::Railway {
    let crossings: HashSet<u64> = nodes
        .iter()
        .filter(|node| is(&node.tags, "railway", &["level_crossing", "crossing"]))
        .map(|node| node.id)
        .collect();
    let areas = outlines.iter().map(|area| railway::Drawn {
        id: area.id,
        label: &area.label,
        points: &area.ring,
        tags: area.tags,
        crossings: Vec::new(),
    });
    // One that closes is an outline already.
    let open = lines.iter().filter(|line| !line.closed);
    let lines = open.map(|line| railway::Drawn {
        id: line.id,
        label: &line.label,
        points: &line.points,
        tags: line.tags,
        crossings: (0..line.nodes.len())
            .filter(|index| crossings.contains(&line.nodes[*index]))
            .collect(),
    });
    railway::read(areas, lines, window, report)
}

/// The ground as it was surveyed, with the water at its level, and the
/// railway on it: its tracks shape the ground, its platforms are no part of
/// it and take their height from the same survey.
fn levelled(
    (areas, railway): (Vec<Area>, railway::Railway),
    (roadways, buildings): (&[terrain::Roadway], &[Building]),
    (survey, window): (&Survey, Aabb),
    report: &mut Report,
) -> ((Vec<Area>, Terrain), railway::Railway) {
    let platforms: Vec<&Polygon> = railway.platforms.iter().map(Platform::outline).collect();
    let tracks: Vec<&Polyline> = railway.tracks.iter().map(Track::line).collect();
    let shores = survey.shores.on_the_plan(survey.projection, report);
    let quays = &survey.shores.quays;
    let plans = quays.plans(survey.projection);
    let built = terrain::Built {
        roadways,
        shores: &shores,
        quays: &plans,
        platforms: &platforms,
        tracks: &tracks,
    };
    let (areas, lattice) = grounded(areas, survey.air.ground, survey.projection, window, built);
    let ground = (
        areas,
        quays.dug_in(lattice, survey.projection, window, report),
    );
    let platforms = seen_platforms(railway.platforms, buildings, survey);
    let count =
        |which: &dyn Fn(&Platform) -> bool| platforms.iter().filter(|one| which(one)).count();
    report.railway = [
        railway.tracks.len(),
        count(&|one| one.used() == Use::Platform),
        count(&Platform::is_surveyed),
        count(&|one| one.used() == Use::Crossing),
    ];
    let railway = railway::Railway {
        platforms,
        ..railway
    };
    (ground, railway)
}

/// The platforms as high as the survey of the ground saw them, wherever no
/// roof was in its way.
fn seen_platforms(
    platforms: Vec<Platform>,
    buildings: &[Building],
    survey: &Survey,
) -> Vec<Platform> {
    let Some(ground) = survey.air.ground else {
        return platforms;
    };
    let near = |roof: &&Building| {
        let bounds = roof.outline().bounds();
        platforms
            .iter()
            .any(|one| one.outline().bounds().overlaps(&bounds))
    };
    let roofs: Vec<&Polygon> = buildings
        .iter()
        .filter(near)
        .map(Building::outline)
        .collect();
    let height = |at: Vec2| ground.at(survey.projection.to_geo(at));
    railway::measured(platforms, &height, &roofs)
}

/// What is found along the way and belongs to no single kind of element.
#[derive(Default)]
struct Found {
    /// Places worth a name in the list, before choosing among them.
    candidates: Vec<Candidate>,
    /// What became of the houses somebody told from their blocks.
    houses: houses::Tally,
    /// Arches and bridges.
    monuments: Vec<Monument>,
    /// Streets carried by a bridge that is a monument.
    carried: HashSet<ElementId>,
    /// The roadways of the bridges that rise above their banks.
    roadways: Vec<terrain::Roadway>,
    /// The bridges of today the map draws whole.
    decks: Vec<decks::Drawn>,
    /// Streets the map calls tunnels that are on the ground: vaults.
    vaults: HashSet<ElementId>,
}

fn bridges(outlines: &[Outline], lines: &[Line], found: &mut Found, report: &mut Report) {
    // Old stone bridges are found by their outline. The street on them then
    // is an ordinary street: the monument carries it over the water.
    for outline in outlines
        .iter()
        .filter(|outline| is(outline.tags, "man_made", &["bridge"]))
    {
        let old = has(outline.tags, "historic")
            || is(outline.tags, "bridge:structure", &["arch", "humpback"]);
        if !old {
            if let Some((deck, roadway)) = decks::drawn(&outline.ring, outline.tags) {
                found.decks.push(deck);
                found.roadways.extend(roadway);
            }
            continue;
        }
        let deck = lines.iter().find(|line| {
            has(line.tags, "bridge")
                && has(line.tags, "highway")
                && line
                    .points
                    .first()
                    .zip(line.points.last())
                    .is_some_and(|(a, b)| inside(&outline.ring, (*a + *b) * 0.5))
        });
        let Some((deck, from, to)) =
            deck.and_then(|deck| Some((deck, *deck.points.first()?, *deck.points.last()?)))
        else {
            report.leave_out("ponte senza strada sopra", &outline.label);
            continue;
        };
        let (from, to) = read_along(outline.tags, from, to);
        let span = from.distance(to);
        let width = length(outline.tags, "width")
            .unwrap_or(area(&outline.ring) / span.max(1.0))
            .clamp(3.0, 20.0);
        found.roadways.extend(
            numbers(outline.tags, "bridge:roadway:ele")
                .and_then(|heights| terrain::Roadway::new(from, to, heights))
                .map(|roadway| roadway.ashore(HEADS).wide(width)),
        );
        let arches = get(outline.tags, "bridge:spans")
            .and_then(|spans| spans.parse::<u8>().ok())
            .unwrap_or((span / USUAL_SPAN).round().clamp(1.0, 12.0) as u8);
        let name = get(outline.tags, "name").map(str::to_owned);
        let plain = ArchBridge::new(
            outline.id,
            name.clone(),
            from,
            to,
            width,
            arches,
            WATER_DROP,
        );
        // Arches measured one by one that do not fit the bridge do not
        // take the bridge away: it keeps the arches it had.
        let surveyed = plain.map(|plain| match survey_of(outline.tags) {
            Some(spec) => plain.clone().surveyed(&spec).unwrap_or_else(|_| {
                report.leave_out("ponte con misure che non stanno insieme", &outline.label);
                plain
            }),
            None => plain,
        });
        match surveyed {
            Ok(bridge) => {
                found.monuments.push(Monument::Bridge(bridge));
                found.carried.insert(deck.id);
                if let Some(name) = name {
                    found.candidates.push(Candidate {
                        rank: 1,
                        notable: true,
                        size: 0.0,
                        place: Place {
                            name,
                            kind: PlaceKind::Monument,
                            at: from,
                        },
                    });
                }
            }
            Err(_) => report.leave_out("ponte non valido", &outline.label),
        }
    }
}

/// The two ends of a bridge in the order its measures are read in:
/// `bridge:direction` says towards where, in degrees from north. Without
/// it, as the street on the bridge is drawn.
fn read_along(tags: &Tags, from: Vec2, to: Vec2) -> (Vec2, Vec2) {
    let Some(bearing) = get(tags, "bridge:direction").and_then(|text| text.trim().parse().ok())
    else {
        return (from, to);
    };
    let bearing: f32 = bearing;
    let (east, north) = sin_cos(bearing.to_radians());
    if (to - from).dot(Vec2::new(east, north)) < 0.0 {
        (to, from)
    } else {
        (from, to)
    }
}

/// Numbers written one after the other: `8.3;8.7;10.6`.
fn numbers(tags: &Tags, key: &str) -> Option<Vec<f32>> {
    get(tags, key)?
        .split(';')
        .map(|number| number.trim().replace(',', ".").parse().ok())
        .collect()
}

/// Two measures written as `first x second`: `1.05x0.65`.
fn pair(text: &str) -> Option<(f32, f32)> {
    let (first, second) = text.split_once('x')?;
    Some((tags::metres(first)?, tags::metres(second)?))
}

/// The arches of an old bridge measured one by one, and what is carved on
/// it, if the corrections say so (`bridge:spans:width` switches it on): see
/// `docs/DATI.md`. Everything from the roadway down, along the bridge in
/// the direction of `bridge:direction`.
fn survey_of(tags: &Tags) -> Option<BridgeSurveySpec> {
    let spans = numbers(tags, "bridge:spans:width")?;
    let both = |key: &str| get(tags, key).and_then(pair);
    let (height, thickness) = both("bridge:parapet").unwrap_or(BRIDGE_PARAPET);
    let raised = get(tags, "bridge:parapet:raised").and_then(|text| {
        let (stretch, height) = text.split_once('x')?;
        let (from, to) = stretch.split_once('-')?;
        Some(Raised {
            from: from.trim().parse().ok()?,
            to: to.trim().parse().ok()?,
            height: tags::metres(height)?,
        })
    });
    let cornice = both("bridge:cornice").and_then(|(projection, height)| {
        Some(Cornice {
            projection,
            height,
            pitch: length(tags, "bridge:cornice:pitch")?,
        })
    });
    let aedicule = both("bridge:aedicules").and_then(|(width, height)| {
        Some(Aedicule {
            width,
            height,
            top: length(tags, "bridge:aedicules:top")?,
        })
    });
    Some(BridgeSurveySpec {
        abutment: length(tags, "bridge:abutment").unwrap_or(0.0),
        spans,
        piers: numbers(tags, "bridge:piers:width").unwrap_or_default(),
        crowns: numbers(tags, "bridge:spans:crown")?,
        rises: numbers(tags, "bridge:spans:rise")?,
        skew: get(tags, "bridge:skew")
            .and_then(|degrees| degrees.trim().parse::<f32>().ok())
            .unwrap_or(0.0)
            .to_radians(),
        parapet: Parapet { height, thickness },
        raised,
        sidewalk: both("bridge:sidewalk").map(|(width, height)| Sidewalk { width, height }),
        cornice,
        aedicule,
        archivolt: length(tags, "bridge:archivolt"),
        cutwater: both("bridge:cutwaters").map(|(length, top)| Cutwater {
            length,
            top,
            on_the_left: is(tags, "bridge:cutwaters:side", &["left"]),
        }),
        ruins: get(tags, "bridge:cutwaters:ruins")
            .map(|text| {
                text.split(';')
                    .filter_map(|ruin| {
                        let (pier, top) = ruin.trim().split_once('x')?;
                        Some(Ruin {
                            pier: pier.trim().parse().ok()?,
                            top: tags::metres(top)?,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default(),
        broken: ["left", "right"].into_iter().find_map(|side| {
            let stretch = get(tags, &format!("bridge:parapet:broken:{side}"))?;
            let (from, to) = stretch.split_once('-')?;
            Some(Broken {
                from: from.trim().parse().ok()?,
                to: to.trim().parse().ok()?,
                on_the_left: side == "left",
            })
        }),
        paleness: Paleness {
            left: numbers(tags, "bridge:parapet:paleness:left").unwrap_or_default(),
            right: numbers(tags, "bridge:parapet:paleness:right").unwrap_or_default(),
        },
    })
}

/// What was seen of the town from the air, besides the map.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Air<'a> {
    /// How high the first thing an aeroplane sees is, cell by cell.
    pub heights: Option<&'a Heights>,
    /// What colour it is.
    pub photo: Option<&'a Photo>,
    /// How high the bare ground is.
    pub ground: Option<&'a terrain::Survey>,
    /// How the roofs lie, where the heights told.
    pub roofs: Option<&'a crate::roofs::Roofs>,
    /// The bodies somebody drew on the picture, for the heights to raise.
    pub bodies: Option<&'a crate::drawn_bodies::DrawnBodies>,
}

/// What was seen from the air, and what is needed to read it where a
/// building stands.
pub(crate) struct Survey<'a> {
    pub(crate) air: Air<'a>,
    pub(crate) projection: &'a Projection,
    /// The buildings (`way/123`) whose height comes from the air, not from
    /// the map or from a correction.
    pub(crate) from_the_air: &'a HashSet<String>,
    /// The lanes that go through buildings.
    passages: &'a [Passage],
    /// The houses somebody told from the rest of their block.
    pub(crate) houses: &'a Houses,
    /// The roofs somebody saw on the picture from the air.
    roofs: &'a SeenRoofs,
    /// What somebody saw standing on them.
    on_roofs: &'a OnRoofs,
    /// The shores that are no walls.
    shores: &'a crate::shores::Shores,
}

/// A vault is no longer than this, in metres: longer, it is a tunnel.
const LONGEST_VAULT: f32 = 30.0;
/// Where nobody surveyed the ground, only something this short is a vault.
const SHORTEST_TUNNEL: f32 = 15.0;
/// Along a vault the ground stays this close, in metres, to the straight
/// line from the ground at one end to the ground at the other: under an
/// embankment it rises above it, and that is a tunnel.
const LEVEL_WITHIN: f32 = 1.0;

/// The streets the map calls tunnels that are vaults: one walks through
/// them on the ground, under an arch, a gate or a house, as through the
/// streets at their two ends. Short, joined at both ends to streets that
/// are on the ground, and with no rise of the ground over them. A subway
/// (stairs down at its ends) or a path under a road on an embankment is
/// neither, and stays out.
fn vaults(
    lines: &[Line],
    ground: Option<&terrain::Survey>,
    projection: &Projection,
) -> HashSet<ElementId> {
    // Where stairs lead to it, a tunnel is on another level: stairs do not count.
    let on_the_ground: HashSet<u64> = lines
        .iter()
        .filter(|line| {
            street_kind(line.tags).is_some_and(|kind| kind != StreetKind::Steps)
                && street_hidden(line.tags).is_none()
        })
        .flat_map(|line| line.nodes.iter().copied())
        .collect();
    lines
        .iter()
        .filter(|line| {
            let tags = line.tags;
            let a_tunnel = has(tags, "tunnel")
                && !is(tags, "tunnel", &["building_passage"])
                && !is(tags, "indoor", &["yes"])
                && street_kind(tags).is_some();
            let (Some(first), Some(last)) = (line.nodes.first(), line.nodes.last()) else {
                return false;
            };
            if !a_tunnel || !on_the_ground.contains(first) || !on_the_ground.contains(last) {
                return false;
            }
            let Ok(path) = Polyline::new(line.points.iter().copied()) else {
                return false;
            };
            let Some(survey) = ground else {
                return path.length() <= SHORTEST_TUNNEL;
            };
            if path.length() > LONGEST_VAULT {
                return false;
            }
            let height = |along: f32| survey.at(projection.to_geo(path.point_at(along).0));
            let (Some(from), Some(to)) = (height(0.0), height(path.length())) else {
                return false;
            };
            let steps = (path.length() / 2.0).ceil().max(1.0);
            (0..=steps as usize).all(|step| {
                let share = step as f32 / steps;
                height(path.length() * share)
                    .is_none_or(|found| (found - (from + (to - from) * share)).abs() < LEVEL_WITHIN)
            })
        })
        .map(|line| line.id)
        .collect()
}

/// How deep a portico is, from the wall at the back to the piers, where
/// the map draws only the path under it; and how far apart its piers stand.
const PORTICO_DEPTH: f32 = 3.4;
const BETWEEN_PIERS: f32 = 3.6;
/// How far from the path the front may be on the side the map says is open,
/// in metres: where a front steps out into the street its portico goes with
/// it, and no strip of closed house is left before it.
const TO_THE_FRONT: f32 = 6.0;
/// How wide a passage for people is, where the map does not say.
const PASSAGE_WIDTH: f32 = 2.4;

/// The piers of the porticoes: along each path the map calls a colonnade
/// or an arcade, on the side it says is open (`colonnade:right=open`, or
/// `left`), wherever a building stands above. Where the map does not say
/// which side is open, or only that the path goes through the building, a
/// path close under a front takes its wall away all the same, and piers
/// stand there: what is above it is not left hanging in the air.
fn piers(lines: &[Line], outlines: &[Outline]) -> Vec<Prop> {
    let above = |at: Vec2| under_a_building(outlines, at);
    let mut all = Vec::new();
    for line in lines {
        let tags = line.tags;
        let Some(kind) = street_kind(tags) else {
            continue;
        };
        let called_so = is(tags, "covered", &["colonnade", "arcade"]);
        let through = is(tags, "tunnel", &["building_passage"]) && street_hidden(tags).is_none();
        if !called_so && !through {
            continue;
        }
        let Ok(path) = Polyline::new(line.points.iter().copied()) else {
            continue;
        };
        let depth = if called_so {
            street_width(tags, StreetKind::Footpath)
                .unwrap_or(0.0)
                .max(PORTICO_DEPTH)
        } else {
            street_width(tags, kind).unwrap_or(PASSAGE_WIDTH)
        };
        let rows = match open_side(tags).filter(|_| called_so) {
            Some(hand) => vec![row(&path, hand, TO_THE_FRONT, &above)],
            None => [1.0, -1.0]
                .into_iter()
                .map(|hand| row(&path, hand, depth * 0.5, &above))
                // A lane that crosses the wall is near it for a step or two,
                // one that goes along it bay after bay.
                .filter(|row| runs_on(row))
                .collect(),
        };
        // The second row, if both sides are open, has numbers of its own.
        for (row, first) in rows.into_iter().zip([0, 128]) {
            all.extend(
                row.into_iter()
                    .map(|(pier, at)| pillar(line.id, first + pier, at)),
            );
        }
    }
    all
}

/// Whether a place of the plan is inside a building the map draws.
fn under_a_building(outlines: &[Outline], at: Vec2) -> bool {
    outlines
        .iter()
        .any(|outline| building_kind(outline.tags).is_some() && inside(&outline.ring, at))
}

/// The side a portico is open on, where the map says one and one only: 1 to
/// the right of who walks along the line, −1 to the left.
fn open_side(tags: &Tags) -> Option<f32> {
    let open = |side: &str| {
        is(tags, &format!("colonnade:{side}"), &["open"])
            || is(tags, &format!("arcade:{side}"), &["open"])
    };
    match (open("right"), open("left")) {
        (true, false) => Some(1.0),
        (false, true) => Some(-1.0),
        _ => None,
    }
}

/// How far from a place under a building its front is, going `out`: nothing
/// if the place is not under one, or if the building goes on for `reach`
/// metres and more.
fn front_from(at: Vec2, out: Vec2, reach: f32, above: &dyn Fn(Vec2) -> bool) -> Option<f32> {
    let edge = (0..=(reach * 10.0).ceil() as u32 + 5)
        .map(|step| step as f32 * 0.1)
        .take_while(|there| above(at + out * *there))
        .last()?;
    (edge - 0.3 < reach).then_some(edge)
}

/// The piers on one side of a path (`hand` is 1 for its right, −1 for its
/// left), each with its place in the row: only where the building above ends
/// within `reach` metres of the path. Further out the building goes on.
fn row(
    path: &Polyline,
    hand: f32,
    reach: f32,
    above: &dyn Fn(Vec2) -> bool,
) -> Vec<(u32, (Vec2, Vec2))> {
    let count = (path.length() / BETWEEN_PIERS).round().max(1.0) as u32;
    (0..=count)
        .filter_map(|pier| {
            let (on_the_path, along) = path.point_at(path.length() * pier as f32 / count as f32);
            // The pier stands just inside the edge, so that it carries it.
            let out = right_of(along) * hand;
            let edge = front_from(on_the_path, out, reach, above)?;
            Some((pier, (on_the_path + out * (edge - 0.3).max(0.0), along)))
        })
        .collect()
}

/// What lies between the path of a portico and the front on its open side:
/// one ring for every stretch of the path that has the front within reach.
fn up_to_the_front(path: &Polyline, hand: f32, above: &dyn Fn(Vec2) -> bool) -> Vec<Vec<Vec2>> {
    /// How far apart one looks for the front, in metres.
    const STEP: f32 = 0.5;
    /// How far past the wall one cuts, so that nothing of it is left.
    const PAST: f32 = 0.3;
    let count = (path.length() / STEP).ceil().max(2.0) as usize;
    let looked: Vec<(Vec2, Vec2, Option<f32>)> = (0..count)
        .map(|step| {
            let share = (step as f32 + 0.5) / count as f32;
            let (at, along) = path.point_at(path.length() * share);
            let edge = front_from(at, right_of(along) * hand, TO_THE_FRONT, above);
            (at, along, edge)
        })
        .collect();
    let mut stretches: Vec<Vec<(Vec2, Vec2)>> = vec![Vec::new()];
    for (step, (at, along, edge)) in looked.iter().enumerate() {
        if edge.is_none() {
            stretches.push(Vec::new());
            continue;
        }
        // As far as the farthest of its neighbours: where the front steps
        // out, up to its very corner. Over the street there is nothing to cut.
        let around = &looked[step.saturating_sub(1)..(step + 2).min(count)];
        let edge = around
            .iter()
            .filter_map(|(_, _, edge)| *edge)
            .fold(0.0, f32::max);
        // To the very ends of the building, where the line stops at its walls.
        let on = *along
            * match step {
                0 => -STEP - PAST,
                last if last + 1 == count => STEP + PAST,
                _ => 0.0,
            };
        let front = *at + right_of(*along) * hand * (edge + PAST);
        if let Some(stretch) = stretches.last_mut() {
            stretch.push((*at + on, front + on));
        }
    }
    stretches
        .into_iter()
        .filter(|stretch| stretch.len() > 1)
        .map(|stretch| {
            let inner = stretch.iter().map(|(inner, _)| *inner);
            inner
                .chain(stretch.iter().rev().map(|(_, front)| *front))
                .collect()
        })
        .collect()
}

/// Whether a row has three piers one after the other.
fn runs_on(row: &[(u32, (Vec2, Vec2))]) -> bool {
    row.windows(3).any(|three| three[2].0 - three[0].0 == 2)
}

/// Where a direction points, in whole degrees from north turning east.
fn way(along: Vec2) -> u16 {
    let degrees = atan2(along.x, along.y).to_degrees().rem_euclid(360.0);
    degrees.round().clamp(0.0, 359.0) as u16
}

/// A pier of the row along a path that goes `along`.
fn pillar(line: ElementId, pier: u32, (at, along): (Vec2, Vec2)) -> Prop {
    const PIER: u64 = 1 << 58;
    let number = PIER | ((line.number() & ((1 << 40) - 1)) << 8) | u64::from(pier & 0xFF);
    Prop {
        id: ElementId::of(ElementSource::Derived, number),
        kind: PropKind::Pillar(way(along)),
        at,
    }
}

/// The passages through buildings the map draws: the streets marked so
/// that are on the ground, and the vaults, each as wide as it is (or as its
/// kind usually is) and as high as the map says.
fn passages_of(lines: &[Line], outlines: &[Outline], vaults: &HashSet<ElementId>) -> Vec<Passage> {
    lines
        .iter()
        .filter_map(|line| {
            let tags = line.tags;
            let kind = street_kind(tags)?;
            let through_a_building =
                is(tags, "tunnel", &["building_passage"]) && street_hidden(tags).is_none();
            // A portico: the ground floor of a building open towards the street.
            let under_a_portico = is(tags, "covered", &["colonnade", "arcade"]);
            if !through_a_building && !under_a_portico && !vaults.contains(&line.id) {
                return None;
            }
            let width = street_width(tags, kind).unwrap_or(match kind {
                StreetKind::Footpath | StreetKind::Steps | StreetKind::Cycleway => PASSAGE_WIDTH,
                StreetKind::Service => 3.5,
                StreetKind::Main | StreetKind::Local | StreetKind::Pedestrian => 4.5,
            });
            if under_a_portico {
                // As deep as porticoes are, and as high, where the map gives a path and no more.
                let headroom = length(tags, "maxheight").unwrap_or(PORTICO);
                let portico = Passage::new(&line.points, width.max(PORTICO_DEPTH), Some(headroom))?;
                let path = Polyline::new(line.points.iter().copied()).ok();
                let front = open_side(tags).zip(path).map(|(hand, path)| {
                    up_to_the_front(&path, hand, &|at| under_a_building(outlines, at))
                });
                return Some(portico.and(&front.unwrap_or_default()));
            }
            Passage::new(&line.points, width, length(tags, "maxheight"))
        })
        .collect()
}

/// The id of an outer ring of a relation: the first is the relation itself,
/// the others (a relation can draw several separate buildings) get an id of
/// their own, so that no two buildings share one.
fn ring_id(relation: u64, ring: usize) -> ElementId {
    const FURTHER_RING: u64 = 1 << 59;
    if ring == 0 {
        return ElementId::of(ElementSource::Relation, relation);
    }
    ElementId::of(
        ElementSource::Derived,
        FURTHER_RING | ((relation & ((1 << 51) - 1)) << 8) | (ring as u64 & 0xFF),
    )
}

/// The id of one of the bodies a building is cut into: nothing of the map
/// has it, and no body of another building.
fn body_id(building: ElementId, index: usize) -> ElementId {
    const BODY: u64 = 1 << 61;
    let (kind, key) = match building.source() {
        ElementSource::Way | ElementSource::Node => (0, building.number()),
        ElementSource::Relation => (1, building.number()),
        // A further ring of a relation: the relation and its place among the rings.
        ElementSource::Derived => (2, building.number() & ((1 << 59) - 1)),
    };
    ElementId::of(
        ElementSource::Derived,
        BODY | (kind << 59) | ((key & ((1 << 47) - 1)) << 12) | (index as u64 & 0xFFF),
    )
}

/// The bodies of a building whose height nobody wrote, as the heights
/// measured over it tell them apart. Nothing if it is one body, or if any of
/// them would not stand as a building: then it stays whole. With the
/// bodies, how many of their roofs the picture from the air showed.
pub(crate) fn bodies_of(
    spec: &BuildingSpec,
    survey: &Survey,
) -> Option<(Vec<BuildingSpec>, RoofsSeen)> {
    let heights = survey.air.heights?;
    let outline = Polygon::new(spec.outline.iter().copied()).ok()?;
    let yards = yards_of(spec, &outline);
    let measured = |at: Vec2| heights.at(survey.projection.to_geo(at));
    let mut seen = RoofsSeen::default();
    // Those somebody drew, or else those the heights tell apart.
    let bodies = survey
        .air
        .bodies
        .and_then(|drawn| drawn.on(&outline, &yards, &measured, survey.projection))
        .or_else(|| volumes::bodies(&outline, &yards, &measured))?
        .into_iter()
        .enumerate()
        .map(|(index, body)| {
            let mut part = BuildingSpec::new(body_id(spec.id, index), body.ring, spec.kind);
            part.courtyards = body.holes;
            part.name.clone_from(&spec.name);
            part.height = Some(body.height);
            // What the map says of the roof holds for every body.
            part.roof = spec.roof;
            part.finish = spec.finish;
            part.wall_colour = spec.wall_colour;
            part.roof_colour = spec.roof_colour;
            // The roof measured on this body, where the script measured one.
            crate::roofs::lay(
                &mut part,
                survey.air.roofs,
                survey.projection,
                spec.roof,
                true,
            );
            let covering = look_from_above(&mut part, survey);
            level_top(&mut part, body.level, covering);
            seen.count(covering);
            Building::new(part.clone()).is_ok().then_some(part)
        })
        .collect::<Option<Vec<BuildingSpec>>>()?;
    Some((bodies, seen))
}

/// The courtyards of a building that lie inside its outline.
fn yards_of(spec: &BuildingSpec, outline: &Polygon) -> Vec<Polygon> {
    spec.courtyards
        .iter()
        .filter_map(|ring| Polygon::new(ring.iter().copied()).ok())
        .filter(|yard| outline.contains(yard.interior_point()))
        .collect()
}

/// How many roofs the picture from the air showed: of tiles, and of
/// anything else.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct RoofsSeen(pub(crate) usize, pub(crate) usize);

impl RoofsSeen {
    /// Counts the roofs seen on the parts of a building.
    pub(crate) fn add(&mut self, parts: Self) {
        self.0 += parts.0;
        self.1 += parts.1;
    }

    /// What the picture showed of one roof.
    fn of(seen: Option<Covering>) -> Self {
        let mut roofs = Self::default();
        roofs.count(seen);
        roofs
    }

    pub(crate) fn count(&mut self, seen: Option<Covering>) {
        match seen {
            Some(Covering::Tiles) => self.0 += 1,
            Some(Covering::Other) => self.1 += 1,
            None => {}
        }
    }
}

/// Gives a building the roof the picture from the air shows, where the map
/// does not say its colour: the colour, and a terrace instead of a pitched
/// roof where a house or a palace shows no tiles and the map does not say
/// its shape either.
pub(crate) fn look_from_above(spec: &mut BuildingSpec, survey: &Survey) -> Option<Covering> {
    let photo = survey.air.photo?;
    if spec.roof_colour.is_some() {
        return None;
    }
    let outline = Polygon::new(spec.outline.iter().copied()).ok()?;
    let yards = yards_of(spec, &outline);
    let colour_at = |at: Vec2| photo.at(survey.projection.to_geo(at));
    let seen = photo::roof(&outline, &yards, &colour_at)?;
    spec.roof_colour = Some(seen.colour);
    // A terrace is not tiled: where the picture shows tiles, a roof the
    // heights found level is several small roofs they could not tell apart.
    if seen.covering == Covering::Tiles
        && spec
            .roof_survey
            .is_some_and(|survey| survey.shape() == RoofShape::Flat)
    {
        spec.roof_survey = None;
    }
    let plain = matches!(spec.kind, BuildingKind::House | BuildingKind::Civic);
    // A roof whose slopes were measured is no terrace, whatever covers it.
    if plain
        && spec.roof.is_none()
        && spec.roof_survey.is_none()
        && seen.covering == Covering::Other
    {
        spec.roof = Some(RoofShape::Flat);
    }
    Some(seen.covering)
}

/// A terrace on a building whose top the heights found level, where nobody
/// knows better: the slopes of a narrow house rise so little that a survey
/// takes them for a terrace, and then the tiles in the picture tell.
pub(crate) fn level_top(spec: &mut BuildingSpec, level: bool, seen: Option<Covering>) {
    let unknown = spec.roof.is_none() && spec.roof_survey.is_none();
    if level && unknown && seen != Some(Covering::Tiles) {
        spec.roof = Some(RoofShape::Flat);
    }
}

/// What the map says of a building, as far as the domain asks.
fn described(outline: &Outline, kind: BuildingKind) -> BuildingSpec {
    let tags = outline.tags;
    let mut spec = BuildingSpec::new(outline.id, outline.ring.clone(), kind);
    spec.courtyards.clone_from(&outline.holes);
    spec.name = get(tags, "name").map(str::to_owned);
    spec.height = length(tags, "height").or_else(|| length(tags, "building:height"));
    spec.base = length(tags, "min_height")
        .or_else(|| {
            get(tags, "building:min_level")
                .and_then(tags::levels)
                .map(|floors| f32::from(floors) * UPPER_FLOOR)
        })
        .unwrap_or(0.0);
    // Eaves measured on a photograph, as for a house of a block.
    spec.eaves = length(tags, "gronda");
    spec.levels = get(tags, "building:levels").and_then(tags::levels);
    spec.roof = roof_shape(tags);
    spec.roof_survey = crate::roofs::written(tags, spec.roof);
    spec.roof_height = length(tags, "roof:height");
    spec.finish = finish(tags);
    spec.wall_colour = get(tags, "building:colour")
        .or_else(|| get(tags, "building:color"))
        .and_then(tags::colour);
    spec.roof_colour = get(tags, "roof:colour")
        .or_else(|| get(tags, "roof:color"))
        .and_then(tags::colour);
    spec.front = front_of(tags);
    spec
}

/// A front that does not fit its building is left out: the building stays.
pub(crate) fn fit_front(spec: &mut BuildingSpec, label: &str, report: &mut Report) {
    let misfit = spec.front.is_some()
        && matches!(Building::new(spec.clone()), Err(ElementError::Front { .. }));
    if misfit {
        report.leave_out("facciata che non entra nel suo edificio", label);
        spec.front = None;
    }
}

/// The theatre somebody measured in place of what the map draws; one that
/// does not hold together is left out, and the building stays.
fn theatre(
    spec: BuildingSpec,
    outline: &Outline,
    survey: &Survey,
    report: &mut Report,
) -> BuildingSpec {
    let Some(written) = crate::playhouse::written(outline.tags, survey.projection) else {
        // Or the market hall, or the church with its lantern.
        let told = (outline.tags, outline.label.as_str());
        let spec = crate::loggia::measured(spec, told, survey.projection, report);
        let spec = crate::church::measured(spec, told, survey.projection, report);
        return crate::basilica::measured(spec, told, survey.projection, report);
    };
    if let Ok(measures) = written {
        let mut measured = spec.clone();
        measured.playhouse = Some(measures);
        if let Ok(building) = Building::new(measured.clone()) {
            // Whoever looks at its footprint from now on looks at the real one.
            measured.outline = building.outline().points().to_vec();
            measured.courtyards.clear();
            return measured;
        }
    }
    report.leave_out("teatro con misure che non stanno insieme", &outline.label);
    spec
}

/// A building in the pieces the lanes that go through it leave.
fn pierced(spec: BuildingSpec, survey: &Survey, report: &mut Report) -> Vec<BuildingSpec> {
    // The path under a portico somebody measured is that portico: the house
    // opens there by itself, pier by pier.
    // So does a hall that is open on every side.
    let portico = spec
        .seen
        .as_ref()
        .is_some_and(|seen| seen.portico.is_some());
    if portico || spec.loggia.is_some() {
        report.opened += 1;
        return vec![spec];
    }
    let measured = spec.elevation.clone();
    let mut pieces = passages::pierced(spec, survey.passages);
    report.opened += usize::from(pieces.len() > 1);
    if pieces.len() > 1 {
        // A front belongs to the whole wall, not to its pieces.
        for piece in &mut pieces {
            piece.front = None;
            // A measured elevation stays with the pieces, as far as it still fits them.
            piece.elevation.clone_from(&measured);
            crate::elevation::on_a_piece(piece);
        }
    }
    pieces
}

/// The stone and the blinds of a front nobody gave a colour to.
const FRONT_COLOURS: (Colour, Colour) = (Colour([236, 234, 224]), Colour([150, 44, 58]));

/// How far behind the face a blind hangs, when nobody measured it.
const RECESS: f32 = 0.1;

/// `from-to` as two numbers.
fn span(text: &str) -> Option<(f32, f32)> {
    let (from, to) = text.trim().split_once('-')?;
    Some((
        from.trim().parse::<f32>().ok()?,
        to.trim().parse::<f32>().ok()?,
    ))
}

/// `from-to x width` as three numbers: the way openings are written.
fn opening(text: &str) -> Option<(f32, f32, f32)> {
    let (heights, width) = text.split_once('x')?;
    let (from, to) = span(heights)?;
    Some((from, to, width.trim().parse().ok()?))
}

/// What is written of a front on an arcade (`front:arcade` = how many
/// arches), measured from the floor of its portico: see `docs/DATI.md`.
pub(crate) fn front_of(tags: &Tags) -> Option<ArcadeFrontSpec> {
    let bays = get(tags, "front:arcade")?.trim().parse::<u8>().ok()?;
    let bearing = get(tags, "front:direction")?.trim().parse::<f32>().ok()?;
    let (east, north) = sin_cos(bearing.to_radians());
    if bays == 0 {
        // No arcade: whether that is a front at all is for the domain to say.
        return Some(walls::walled(tags, Vec2::new(east, north)));
    }
    let hooded = get(tags, "front:hooded")
        .and_then(|rows| rows.trim().parse::<usize>().ok())
        .unwrap_or(0);
    let recesses: Vec<f32> = get(tags, "front:recess")
        .map(|rows| {
            rows.split(';')
                .map(|row| row.trim().parse().unwrap_or(RECESS))
                .collect()
        })
        .unwrap_or_default();
    // Each row: where the opening starts - where it ends x how wide it is.
    let rows = get(tags, "front:windows")
        .map(|rows| {
            rows.split(';')
                .enumerate()
                .filter_map(|(row, text)| {
                    let (sill, lintel, width) = opening(text)?;
                    Some(WindowRow {
                        sill,
                        lintel,
                        width,
                        hooded: row < hooded,
                        recess: recesses.get(row).copied().unwrap_or(RECESS),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let colour = |key: &str| get(tags, key).and_then(tags::colour);
    Some(ArcadeFrontSpec {
        towards: Vec2::new(east, north),
        bays,
        floor: length(tags, "front:floor").unwrap_or(0.0),
        steps: get(tags, "front:steps")
            .and_then(|steps| steps.trim().parse().ok())
            .unwrap_or(0),
        stair: match (
            get(tags, "front:stair").map(str::trim),
            length(tags, "front:tread"),
        ) {
            (Some("along"), Some(tread)) => Stair::Along { tread },
            (Some("ramps"), _) => walls::ramps_of(tags).map_or(Stair::Between, Stair::Ramps),
            _ => Stair::Between,
        },
        arch: match (
            get(tags, "front:arch").map(str::trim),
            length(tags, "front:arch:rise"),
        ) {
            (Some("pointed"), Some(rise)) => ArchShape::Pointed { rise },
            _ => ArchShape::Round,
        },
        springing: length(tags, "front:springing")?,
        pier: length(tags, "front:pier")?,
        corners: corners_of(tags)?,
        order: match figures(get(tags, "front:responds").unwrap_or_default())[..] {
            [diameter, plinth, capital] => Order::Responds(Respond {
                diameter,
                plinth,
                capital,
            }),
            _ => Order::Pilasters,
        },
        thick: length(tags, "front:thick")?,
        depth: length(tags, "front:depth")?,
        cornice: length(tags, "front:cornice")?,
        rows,
        polifore: list_of(tags, "front:polifore")
            .filter_map(walls::polifora)
            .collect(),
        course: get(tags, "front:course").and_then(span),
        stone: colour("front:stone").unwrap_or(FRONT_COLOURS.0),
        blinds: colour("front:blinds").unwrap_or(FRONT_COLOURS.1),
        relief: relief_of(tags),
    })
}

/// What is written of the relief of a front: its cornice, its vaults, the
/// piers at its ends, a niche, the downpipes, the wall at the back. A piece
/// nobody can read is left out; whether the rest fits is for the front to say.
fn relief_of(tags: &Tags) -> Relief {
    let number = |key: &str| get(tags, key).and_then(|text| text.trim().parse::<f32>().ok());
    let pair = |key: &str| {
        let (first, second) = get(tags, key)?.split_once('x')?;
        Some((
            first.trim().parse::<f32>().ok()?,
            second.trim().parse::<f32>().ok()?,
        ))
    };
    let tied = get(tags, "front:ties").is_some_and(|ties| ties.trim() == "yes");
    let ceiling = match get(tags, "front:vault").map(str::trim) {
        Some("groin") => Ceiling::Vaults { tied },
        _ => Ceiling::Flat,
    };
    // `from-to x width @ middle`.
    let niche = get(tags, "front:niche").and_then(|text| {
        let (shape, axis) = text.split_once('@')?;
        let (sill, head, width) = opening(shape)?;
        Some(Niche {
            axis: axis.trim().parse().ok()?,
            sill,
            head,
            width,
            canopy: number("front:niche:canopy"),
        })
    });
    let column = get(tags, "front:column").and_then(|text| {
        let (foot, head, diameter) = opening(text)?;
        Some(CornerColumn {
            diameter,
            foot,
            head,
        })
    });
    let crown = match (battlements_of(tags), pair("front:eaves")) {
        (Some(battlements), _) => Crown::Battlements(battlements),
        (None, Some((foot, reach))) => Crown::Cornice(Eaves { foot, reach }),
        (None, None) => Crown::Unmeasured,
    };
    Relief {
        crown,
        archivolt: number("front:archivolt"),
        stones: list_of(tags, "front:stones")
            .filter_map(|text| match figures(text)[..] {
                [foot, count, width, height, reach, first, pitch] => Some(StoneRow {
                    foot,
                    count: whole(count)?,
                    width,
                    height,
                    reach,
                    first,
                    pitch,
                }),
                _ => None,
            })
            .collect(),
        ceiling,
        rustic: number("front:rustic"),
        column,
        niche,
        downpipes: list_of(tags, "front:downpipes")
            .filter_map(downpipe)
            .collect(),
        back: list_of(tags, "front:back")
            .filter_map(back_opening)
            .collect(),
        sides: sides_of(tags),
        walls: walls::walls_of(tags),
        terrace: get(tags, "front:terrace").and_then(terrace),
        common_foot: get(tags, "front:foot").and_then(|text| {
            let (out, (from, _), (to, _)) = before_the_front(text)?;
            Some(CommonFoot { out, from, to })
        }),
        flanks: flanks::flanks_of(tags),
        gothic: walls::gothic_of(tags),
    }
}

/// The terrace before a front: `depth @ from : to`, along the front from
/// its left end; an `r` after an end that turns back to the wall round.
fn terrace(text: &str) -> Option<Terrace> {
    let (depth, (from, left), (to, right)) = before_the_front(text)?;
    Some(Terrace {
        depth,
        from,
        to,
        round: (left, right),
    })
}

/// An end of a terrace, along the front: where it is, whether it is round.
type End = (f32, bool);

/// `out @ from : to`, each end with whether an `r` follows it.
fn before_the_front(text: &str) -> Option<(f32, End, End)> {
    let (out, ends) = text.split_once('@')?;
    let (from, to) = ends.split_once(':')?;
    let end = |text: &str| {
        let text = text.trim();
        let (number, round) = text
            .strip_suffix('r')
            .map_or((text, false), |rest| (rest, true));
        Some((number.trim().parse::<f32>().ok()?, round))
    };
    Some((out.trim().parse().ok()?, end(from)?, end(to)?))
}

/// How the walls that are not the front are made. `front:sides=like`: like
/// the front above its arcade (the same wall, string course and crown
/// going round the building), with the rows of windows of
/// `front:sides:windows`: `sill-lintel x width @ pitch` for each row, with
/// `;` between them and `r` at the end of a row of round-headed ones.
/// A row nobody can read is left out; anything else than `like`: plain.
fn sides_of(tags: &Tags) -> Sides {
    if !is(tags, "front:sides", &["like"]) {
        return Sides::Unmeasured;
    }
    let row = |text: &str| {
        let text = text.trim();
        let (text, round) = match text.strip_suffix('r') {
            Some(rest) => (rest.trim_end(), true),
            None => (text, false),
        };
        let (window, pitch) = text.split_once('@')?;
        let (sill, lintel, width) = opening(window)?;
        Some(SideRow {
            sill,
            lintel,
            width,
            pitch: pitch.trim().parse().ok()?,
            round,
        })
    };
    Sides::Like(
        list_of(tags, "front:sides:windows")
            .filter_map(row)
            .collect(),
    )
}

/// The pieces of a list written with `;` between them.
fn list_of<'a>(tags: &'a Tags, key: &str) -> impl Iterator<Item = &'a str> + use<'a> {
    get(tags, key).into_iter().flat_map(|text| text.split(';'))
}

/// The numbers of a piece written with `:` between them; none, if one is not a number.
fn figures(text: &str) -> Vec<f32> {
    text.split(':')
        .map(|number| number.trim().parse::<f32>().ok())
        .collect::<Option<Vec<f32>>>()
        .unwrap_or_default()
}

/// A count written as a number: whole, and small.
fn whole(number: f32) -> Option<u8> {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "checked to be a whole number from 0 to 255 just before"
    )]
    (number.fract() == 0.0 && (0.0..=255.0).contains(&number)).then_some(number as u8)
}

/// How wide the piers at the two ends are: one width for both, or `left;right`.
fn corners_of(tags: &Tags) -> Option<(f32, f32)> {
    let Some(text) = get(tags, "front:corner") else {
        let pier = length(tags, "front:pier")?;
        return Some((pier, pier));
    };
    let mut widths = text
        .split(';')
        .map(|width| width.trim().parse::<f32>().ok());
    let left = widths.next()??;
    match widths.next() {
        Some(right) => Some((left, right?)),
        None => Some((left, left)),
    }
}

/// Merlons at the top of a front: `how many : sill : top : width : thickness`
/// and, for swallowtails, `: how deep the notch`; dentils under them `from-to`.
fn battlements_of(tags: &Tags) -> Option<Battlements> {
    let (merlons, sill, top, width, thick, notch) = match figures(get(tags, "front:battlements")?)[..]
    {
        [merlons, sill, top, width, thick] => (merlons, sill, top, width, thick, None),
        [merlons, sill, top, width, thick, notch] => {
            (merlons, sill, top, width, thick, Some(notch))
        }
        _ => return None,
    };
    Some(Battlements {
        merlons: whole(merlons)?,
        sill,
        top,
        width,
        shape: notch.map_or(Merlon::Square, |notch| Merlon::Swallowtail { notch }),
        thick,
        dentils: get(tags, "front:dentils").and_then(span),
    })
}

/// A downpipe: where it runs above the portico, and after a `>` where it
/// goes on down a pier, when it does.
fn downpipe(text: &str) -> Option<Downpipe> {
    let (at, foot) = match text.split_once('>') {
        Some((at, foot)) => (at, Some(foot.trim().parse().ok()?)),
        None => (text, None),
    };
    Some(Downpipe {
        at: at.trim().parse().ok()?,
        foot,
    })
}

/// An opening of the wall at the back: `kind @ middle : from-to x width`.
fn back_opening(text: &str) -> Option<BackOpening> {
    let (kind, rest) = text.split_once('@')?;
    let (axis, shape) = rest.split_once(':')?;
    let (sill, head, width) = opening(shape)?;
    let kind = match kind.trim() {
        "portal" => Opening::Portal,
        "door" => Opening::Door,
        "window" => Opening::Window,
        _ => return None,
    };
    Some(BackOpening {
        kind,
        axis: axis.trim().parse().ok()?,
        sill,
        head,
        width,
    })
}

/// The bodies of a building whose elevation somebody measured and wrote
/// down, each with the roof the picture from the air shows. Nothing, where
/// nobody wrote any or where what is written does not fit the building
/// (and then the report says so).
fn written_bodies(
    spec: &BuildingSpec,
    outline: &Outline,
    survey: &Survey,
    report: &mut Report,
) -> Option<(Vec<BuildingSpec>, RoofsSeen)> {
    let id_of = |index: usize| body_id(spec.id, index);
    let Ok(mut parts) = crate::elevation::bodies(spec, outline.tags, &id_of)? else {
        report.leave_out("prospetto che non entra nel suo edificio", &outline.label);
        return None;
    };
    for part in &mut parts {
        look_from_above(part, survey);
    }
    Some((parts, RoofsSeen::default()))
}

/// Gives a building the roof measured on its whole outline, where it is
/// one roof; with the roof its top, if its height came from the air too.
fn roof_from_the_air(
    spec: &mut BuildingSpec,
    written: Option<RoofShape>,
    label: &str,
    survey: &Survey,
) {
    let from_the_air = spec.height.is_none() || survey.from_the_air.contains(label);
    crate::roofs::lay(
        spec,
        survey.air.roofs,
        survey.projection,
        written,
        from_the_air,
    );
}

fn buildings(
    outlines: &[Outline],
    lines: &[Line],
    survey: &Survey,
    found: &mut Found,
    report: &mut Report,
) -> Vec<Building> {
    // Buildings, and the gates that are arches.
    let mut standing: Vec<Standing> = Vec::new();
    for outline in outlines {
        let tags = outline.tags;
        let Some(kind) = building_kind(tags) else {
            if has(tags, "building:part") {
                report.leave_out("parte di edificio (non ancora modellata)", &outline.label);
            }
            continue;
        };
        if is(tags, "location", &["underground"]) {
            report.leave_out("sotterraneo", &outline.label);
            continue;
        }
        let name = get(tags, "name").map(str::to_owned);
        let middle = centroid(&outline.ring);
        let monument = monument_of(outline, lines, survey.projection, report);
        if let Some(monument) = monument {
            found.monuments.push(monument);
            if let Some(name) = name {
                found.candidates.push(Candidate {
                    rank: 1,
                    notable: true,
                    size: 0.0,
                    place: Place {
                        name,
                        kind: PlaceKind::Monument,
                        at: middle,
                    },
                });
            }
            continue;
        }
        let mut spec = theatre(described(outline, kind), outline, survey, report);
        let as_written = spec.clone();
        // A house or a palace whose height nobody wrote is looked at from
        // the air: it may be several bodies.
        let silent = spec.levels.is_none()
            && spec.eaves.is_none()
            && spec.front.is_none()
            && spec.playhouse.is_none()
            && spec.base == 0.0
            && (spec.height.is_none() || survey.from_the_air.contains(&outline.label));
        let bodies = (silent && matches!(kind, BuildingKind::House | BuildingKind::Civic))
            .then(|| bodies_of(&spec, survey))
            .flatten();
        // Bodies somebody measured come before those seen from the air.
        let written = written_bodies(&spec, outline, survey, report);
        let height = match (&written, &bodies) {
            (None, Some(_)) => Said::CutByTheAir,
            (None, None) if survey.from_the_air.contains(&outline.label) => Said::ByTheAir,
            _ => Said::ByHand,
        };
        let bodies = written.or(bodies);
        roof_from_the_air(&mut spec, as_written.roof, &outline.label, survey);
        let seen = look_from_above(&mut spec, survey);
        level_top(&mut spec, has(tags, LEVEL_TOP), seen);
        fit_front(&mut spec, &outline.label, report);
        canopy::on_piers(&mut spec, outline.tags, &outline.label, report);
        let whole = spec.clone();
        match Building::new(spec) {
            Ok(building) => {
                if let Some(name) = name {
                    found
                        .candidates
                        .extend(worth_a_name(name, tags, &building, middle));
                }
                // The houses somebody described stand on their own.
                let block = houses::Block::of(&as_written, &outline.label, &building, silent);
                let settled = houses::settle(&block, survey, &mut found.houses, report);
                let stands = |spec| Standing { spec, height };
                let (parts, roofs) = match (settled, bodies) {
                    (Some(parts), _) => (parts, RoofsSeen::default()),
                    (None, Some((bodies, seen))) => {
                        report.split.0 += 1;
                        report.split.1 += bodies.len();
                        (bodies.into_iter().map(stands).collect(), seen)
                    }
                    (None, None) => (vec![stands(whole)], RoofsSeen::of(seen)),
                };
                report.roofs_seen.0 += roofs.0;
                report.roofs_seen.1 += roofs.1;
                standing.extend(parts);
            }
            Err(_) => report.leave_out("edificio dalla forma non valida", &outline.label),
        }
    }
    settled(standing, survey, report)
}

/// A building with a name as a place of the list, if it is one people look for.
fn worth_a_name(name: String, tags: &Tags, building: &Building, at: Vec2) -> Option<Candidate> {
    let landmark = has(tags, "historic") || is(tags, "tourism", &["attraction", "museum"]);
    let (rank, kind) = match building.kind() {
        _ if landmark => (1, PlaceKind::Monument),
        BuildingKind::Church => (2, PlaceKind::Church),
        BuildingKind::Civic | BuildingKind::Fortification | BuildingKind::Tower => {
            (3, PlaceKind::Other)
        }
        _ => return None,
    };
    Some(Candidate {
        rank,
        notable: has(tags, "wikidata") || has(tags, "wikipedia"),
        size: building.outline().area(),
        place: Place { name, kind, at },
    })
}

/// The buildings as they stand in the city: each with its eaves where they
/// were seen, if nobody measured them, and open where a lane goes through.
fn settled(mut standing: Vec<Standing>, survey: &Survey, report: &mut Report) -> Vec<Building> {
    survey.roofs.lay(&mut standing, survey.projection, report);
    if let Some(heights) = survey.air.heights {
        let settled = eaves::settle(&mut standing, heights, survey.projection);
        report.settled = settled.seen;
        report.as_their_neighbours = settled.as_their_neighbours;
        report.yards = settled.yards;
    }
    // Where a lane goes through, the building opens over it.
    let mut buildings: Vec<Building> = standing
        .into_iter()
        .flat_map(|one| pierced(one.spec, survey, report))
        .filter_map(|piece| Building::new(piece).ok())
        .collect();
    survey
        .on_roofs
        .lay(&mut buildings, survey.projection, report);
    buildings
}

fn streets(
    lines: &[Line],
    window: Aabb,
    (found, sections): (&Found, &Sections),
    report: &mut Report,
) -> Vec<Street> {
    // Streets.
    let mut streets = Vec::new();
    for line in lines {
        let tags = line.tags;
        let Some(kind) = street_kind(tags) else {
            continue;
        };
        if line.closed && is(tags, "area", &["yes"]) {
            // A square drawn as a street: laid with the areas.
            continue;
        }
        if is(tags, "footway", &["crossing"]) || is(tags, "cycleway", &["crossing"]) {
            // Zebra crossings: the street they cross is already there.
            continue;
        }
        if let Some(reason) = street_hidden(tags)
            && !found.vaults.contains(&line.id)
        {
            report.leave_out(reason, &line.label);
            continue;
        }
        let bridge = has(tags, "bridge") && !found.carried.contains(&line.id);
        let name = get(tags, "name").map(str::to_owned);
        let lanes = get(tags, "lanes").and_then(|lanes| lanes.trim().parse::<u8>().ok());
        // Round a roundabout everybody goes the same way.
        let one_way = is(tags, "oneway", &["yes", "true", "1", "-1"])
            || is(tags, "junction", &["roundabout", "circular"]);
        for piece in clip_line(&line.points, window) {
            match Street::new(
                line.id,
                piece,
                kind,
                street_width(tags, kind),
                street_paving(tags),
                name.clone(),
                bridge,
            ) {
                Ok(street) => {
                    let street = street
                        .with_traffic(lanes, one_way)
                        .with_beside(sections.beside(&line.label, tags))
                        .with_tone(get(tags, "surface:colour").and_then(tags::colour))
                        .with_side(if is(tags, "bridge:sides", &["railing"]) {
                            BridgeSide::Railing
                        } else {
                            BridgeSide::Parapet
                        });
                    streets.push(if is(tags, "lane_markings", &["no"]) {
                        street.unlined()
                    } else {
                        street
                    });
                }
                Err(_) => report.leave_out("strada troppo corta", &line.label),
            }
        }
    }
    decks::carried(&streets, &found.decks)
}

/// How far from the kerb the paint of a stop line stays, in metres.
const BESIDE_THE_KERB: f32 = 0.3;

/// What is painted across the carriageways: the points of the map that are
/// crossings, stop signs and give-way signs, each on the street it belongs to.
fn marks(
    nodes: &[Node],
    lines: &[Line],
    streets: &[Street],
    plan: &impl Fn(Point) -> Option<Vec2>,
) -> Vec<RoadMark> {
    // Only where vehicles run; a street clipped in pieces is still one street.
    let carriageways: HashMap<ElementId, &Street> = streets
        .iter()
        .filter(|street| street.is_carriageway())
        .map(|street| (street.id(), street))
        .collect();
    // Each point of those streets: which line, and where along it.
    let mut where_on: HashMap<u64, (usize, usize)> = HashMap::new();
    for (index, line) in lines.iter().enumerate() {
        if carriageways.contains_key(&line.id) {
            for (place, node) in line.nodes.iter().enumerate() {
                where_on.entry(*node).or_insert((index, place));
            }
        }
    }
    let mut marks = Vec::new();
    for node in nodes {
        let kind = match get(&node.tags, "highway") {
            Some("crossing")
                if !is(&node.tags, "crossing", &["unmarked", "no"])
                    && !is(&node.tags, "crossing:markings", &["no"]) =>
            {
                RoadMarkKind::Crossing
            }
            Some("stop") => RoadMarkKind::Stop,
            Some("give_way") => RoadMarkKind::GiveWay,
            _ => continue,
        };
        let Some(&(index, place)) = where_on.get(&node.id) else {
            continue;
        };
        let (line, last) = (&lines[index], lines[index].points.len() - 1);
        let Some(street) = carriageways.get(&line.id) else {
            continue;
        };
        let (Some(at), Some(before), Some(after)) = (
            plan(Point {
                lat: node.lat,
                lon: node.lon,
            }),
            line.points.get(place.saturating_sub(1)),
            line.points.get((place + 1).min(last)),
        ) else {
            continue;
        };
        let forward = *after - *before;
        let mark = if kind == RoadMarkKind::Crossing {
            RoadMark::new(kind, at, forward, street.width())
        } else {
            // A sign stops who is coming to the junction: the end of the
            // street it stands nearer to, unless the map says which way.
            let towards = match get(&node.tags, "direction") {
                Some("forward") => forward,
                Some("backward") => -forward,
                _ if place * 2 >= last => forward,
                _ => -forward,
            };
            let Some(heading) = towards.try_normalize() else {
                continue;
            };
            // One-way: the line goes from kerb to kerb. Else it stops the
            // right-hand half, where that traffic keeps.
            if street.is_one_way() {
                RoadMark::new(kind, at, heading, street.width() - 2.0 * BESIDE_THE_KERB)
            } else {
                let half = street.width() * 0.5;
                RoadMark::new(
                    kind,
                    at + right_of(heading) * (half * 0.5),
                    heading,
                    half - BESIDE_THE_KERB,
                )
            }
        };
        marks.extend(mark);
    }
    marks
}

/// Gives each square paved in stone the colour its open ground shows in the
/// picture from the air: not what lies under a roof, not its holes.
fn seen_from_above(areas: Vec<Area>, buildings: &[Building], survey: &Survey) -> Vec<Area> {
    let Some(photo) = survey.air.photo else {
        return areas;
    };
    let colour_at = |at: Vec2| photo.at(survey.projection.to_geo(at));
    areas
        .into_iter()
        .map(|area| {
            let stone = matches!(area.kind(), AreaKind::Square(paving) if paving.is_stone());
            if !stone || area.tone().is_some() {
                return area;
            }
            let bounds = area.outline().bounds();
            let roofs: Vec<&Building> = buildings
                .iter()
                .filter(|building| building.outline().bounds().overlaps(&bounds))
                .collect();
            let open =
                |at: Vec2| area.covers(at) && !roofs.iter().any(|roof| roof.outline().contains(at));
            match photo::ground(area.outline(), &open, &colour_at) {
                Some(tone) => area.with_tone(Tone::FromTheAir(tone)),
                None => area,
            }
        })
        .collect()
}

/// The ground the map lies on, as surveyed, and the areas of water with the
/// level it found them at; the roadways of the bridges somebody measured
/// are part of the ground. Without a survey the ground is flat.
fn grounded(
    areas: Vec<Area>,
    survey: Option<&terrain::Survey>,
    projection: &Projection,
    window: Aabb,
    built: terrain::Built,
) -> (Vec<Area>, Terrain) {
    let Some(survey) = survey else {
        return (areas, Terrain::flat());
    };
    let water = |area: &&Area| area.kind() == AreaKind::Water;
    let lattice = {
        let wet_areas: Vec<&Area> = areas.iter().filter(water).collect();
        let wet = |at: Vec2| {
            wet_areas
                .iter()
                .any(|area| area.outline().bounds().contains(at) && area.covers(at))
        };
        terrain::lattice(survey, projection, window, &wet, built).unwrap_or_default()
    };
    let areas = areas
        .into_iter()
        .map(|area| {
            if area.kind() != AreaKind::Water {
                return area;
            }
            let inside = |at: Vec2| area.covers(at);
            match terrain::water_level(survey, projection, area.outline().bounds(), &inside) {
                Some(level) => area.with_level(level),
                None => area,
            }
        })
        .collect();
    (areas, lattice)
}

fn areas(outlines: &[Outline], window: Aabb, found: &mut Found, report: &mut Report) -> Vec<Area> {
    // Squares, lawns, water.
    let mut areas = Vec::new();
    for outline in outlines {
        let tags = outline.tags;
        if building_kind(tags).is_some() {
            continue;
        }
        let Some(kind) = area_kind(tags) else {
            continue;
        };
        let ring = clip_ring(&outline.ring, window);
        if ring.len() < 3 || area(&ring) < 2.0 {
            continue;
        }
        let holes: Vec<Vec<Vec2>> = outline
            .holes
            .iter()
            .map(|hole| clip_ring(hole, window))
            .filter(|hole| hole.len() >= 3)
            .collect();
        let name = get(tags, "name").map(str::to_owned);
        let size = area(&ring);
        let middle = centroid(&ring);
        match Area::new(outline.id, kind, ring, holes, name.clone()) {
            Ok(shape) => {
                if let Some(name) = name {
                    let square = has(tags, "place") || has(tags, "highway");
                    let landmark = has(tags, "historic") || is(tags, "tourism", &["attraction"]);
                    let rank = match kind {
                        AreaKind::Square(_) if square => Some((0, PlaceKind::Square)),
                        _ if landmark => Some((1, PlaceKind::Monument)),
                        AreaKind::Green if is(tags, "leisure", &["park", "garden"]) => {
                            Some((3, PlaceKind::Other))
                        }
                        _ => None,
                    };
                    if let Some((rank, place_kind)) = rank {
                        // A square is entered where it is open: not on a hole.
                        let at = if shape.covers(middle) {
                            middle
                        } else {
                            shape.outline().interior_point()
                        };
                        let notable = has(tags, "wikidata") || has(tags, "wikipedia");
                        found.candidates.push(Candidate {
                            rank,
                            notable,
                            size,
                            place: Place {
                                name,
                                kind: place_kind,
                                at,
                            },
                        });
                    }
                }
                // The colour somebody measured counts more than the picture.
                let shape = match surface_tone(tags) {
                    Some(tone) => shape.with_tone(tone),
                    None => shape,
                };
                // Between two pavements, a kerb lower: nobody maps that.
                let shape = if is(tags, "sunken", &["yes"]) {
                    shape.sunken()
                } else {
                    shape
                };
                let shape = match get(tags, "kerb:colour").and_then(tags::colour) {
                    Some(tone) => shape.with_kerbs_of(tone),
                    None => shape,
                };
                areas.push(if is(tags, "water", &["reflection_pool"]) {
                    shape.under_water(length(tags, "depth").unwrap_or(USUAL_FILM))
                } else {
                    shape
                });
            }
            Err(_) => report.leave_out("area dalla forma non valida", &outline.label),
        }
    }
    areas
}

/// The lines of the map, each as its label, its points and its tags.
fn as_tagged<'a>(lines: &'a [Line]) -> impl Iterator<Item = (&'a str, &'a [Vec2], &'a Tags)> {
    (lines.iter()).map(|line| (&*line.label, &line.points[..], line.tags))
}

/// The banks somebody looked at: `man_made=quay` with the `material` and the
/// `colour` of the wall that holds the water.
fn banks(lines: &[Line]) -> Vec<Bank> {
    lines
        .iter()
        .filter(|line| is(line.tags, "man_made", &["quay"]))
        .filter_map(|line| {
            let colour = get(line.tags, "colour").and_then(tags::colour);
            let bank = Bank::new(line.points.clone(), masonry(line.tags)?, colour).ok()?;
            let plain = bank.clone();
            Some(bank.worn(wear(line.tags)).unwrap_or(plain))
        })
        .collect()
}

/// What time did to a bank: `quay:growth` and `quay:stumps` are lists of
/// four numbers (`along/height/wide/tall` and `along/wide/out/top`), as
/// `quay:arches` is (`along/wide/springing/crown`),
/// `quay:weed` how far above the water it is dark.
fn wear(tags: &Tags) -> Wear {
    let fours = |key: &str| -> Vec<[f32; 4]> {
        let read = |text: &str| -> Option<[f32; 4]> {
            let numbers: Option<Vec<f32>> =
                text.split('/').map(|it| it.trim().parse().ok()).collect();
            numbers?.try_into().ok()
        };
        get(tags, key)
            .map(|text| text.split(';').filter_map(read).collect())
            .unwrap_or_default()
    };
    Wear {
        growth: fours("quay:growth")
            .into_iter()
            .map(|[along, height, wide, tall]| Growth {
                along,
                height,
                wide,
                tall,
            })
            .collect(),
        stumps: fours("quay:stumps")
            .into_iter()
            .map(|[along, wide, out, top]| Stump {
                along,
                wide,
                out,
                top,
            })
            .collect(),
        blocked: fours("quay:arches")
            .into_iter()
            .map(|[along, wide, springing, crown]| Blocked {
                along,
                wide,
                springing,
                crown,
            })
            .collect(),
        weed: length(tags, "quay:weed").unwrap_or(0.0),
    }
}

/// What a wall is made of, if the map says.
fn masonry(tags: &Tags) -> Option<Masonry> {
    match get(tags, "material")? {
        "brick" => Some(Masonry::Brick),
        "old_brick" => Some(Masonry::OldBrick),
        "stone" => Some(Masonry::Stone),
        "marble" => Some(Masonry::Marble),
        "concrete" => Some(Masonry::Concrete),
        "plaster" => Some(Masonry::Plaster),
        "metal_sheet" | "metal" => Some(Masonry::Sheet),
        "corten" => Some(Masonry::Corten),
        _ => None,
    }
}

fn barriers(
    lines: &[Line],
    nodes: &[Node],
    streets: &[Street],
    window: Aabb,
    report: &mut Report,
) -> Vec<Barrier> {
    // Walls, fences, hedges: open at their gates and where a street crosses.
    let gates: HashMap<u64, f32> = nodes
        .iter()
        .filter_map(|node| Some((node.id, gate_width(&node.tags)?)))
        .collect();
    let mut barriers = Vec::new();
    for line in lines {
        let tags = line.tags;
        let Some(kind) = barrier_kind(tags) else {
            continue;
        };
        // A hedge drawn as an area is a mass of leaves, not its outline.
        let filled = kind == BarrierKind::Hedge && line.closed && is(tags, "area", &["yes"]);
        if building_kind(tags).is_some() || filled {
            continue;
        }
        let mut gaps = Vec::new();
        let mut walked = 0.0;
        for (index, point) in line.points.iter().enumerate() {
            if let Some(before) = index
                .checked_sub(1)
                .and_then(|before| line.points.get(before))
            {
                walked += before.distance(*point);
            }
            if let Some(width) = line.nodes.get(index).and_then(|node| gates.get(node)) {
                gaps.push((walked, *width));
            }
        }
        if let Some(bounds) = Aabb::around(line.points.iter().copied()) {
            for street in streets {
                if street.line().bounds().grown(1.0).overlaps(&bounds) {
                    let gap = street.width() + 1.0;
                    gaps.extend(
                        crossings(&line.points, street.line().points())
                            .into_iter()
                            .map(|at| (at, gap)),
                    );
                }
            }
        }
        let height = length(tags, "height");
        let make = made_of(tags, kind, &line.label, report);
        for piece in open_gaps(&line.points, &gaps) {
            for inside in clip_line(&piece, window) {
                match Barrier::new(line.id, kind, inside, height) {
                    Ok(barrier) => barriers.push(match make {
                        Some(make) => barrier.made(make),
                        None => barrier,
                    }),
                    Err(_) => report.leave_out("barriera troppo corta", &line.label),
                }
            }
        }
    }
    barriers
}

/// The masses of shrubs: hedges drawn as areas, `natural=shrubbery`.
fn shrubs(outlines: &[Outline], window: Aabb, report: &mut Report) -> Vec<Shrubs> {
    let mut masses = Vec::new();
    for outline in outlines {
        let Some(habit) = shrubs::habit(outline.tags) else {
            continue;
        };
        let ring = clip_ring(&outline.ring, window);
        if ring.len() < 3 {
            continue;
        }
        match shrubs::mass(outline.id, ring, habit, outline.tags) {
            Ok(mass) => masses.push(mass),
            Err(_) => report.leave_out("arbusti con misure impossibili", &outline.label),
        }
    }
    masses
}

/// What a wall or a fence is made of, where its tags say: `width` (how
/// thick), `material`, `colour`, `fence_type`, and in our words `coping`
/// (how thick the slab on top is, or `no`) and `height:end` (how high it is
/// at the end of its line).
fn made_of(
    tags: &Tags,
    kind: BarrierKind,
    label: &str,
    report: &mut Report,
) -> Option<BarrierMake> {
    if kind == BarrierKind::CityWall {
        return None;
    }
    let coping = match get(tags, "coping") {
        Some("no") => Coping::None,
        Some(thick) => tags::metres(thick).map_or(Coping::Usual, Coping::Slab),
        None => Coping::Usual,
    };
    let apart = length(tags, "post:spacing");
    let railing = if is(tags, "post:material", &["stone"]) {
        Railing::Crossed(apart.unwrap_or(4.0))
    } else if is(tags, "post:shape", &["blade"]) {
        Railing::Bladed(apart.unwrap_or(1.5))
    } else if is(tags, "fence_type", &["railing"]) {
        Railing::Posts(apart.unwrap_or(1.25))
    } else {
        Railing::Bars
    };
    let spec = BarrierMakeSpec {
        thickness: length(tags, "width"),
        masonry: masonry(tags),
        coping,
        railing,
        colour: get(tags, "colour").and_then(tags::colour),
        end_height: length(tags, "height:end"),
        worn: length(tags, "wall:worn").unwrap_or(0.0),
        growth: length(tags, "wall:growth").unwrap_or(0.0),
    };
    if spec == BarrierMakeSpec::default() {
        return None;
    }
    let make = BarrierMake::new(spec);
    if make.is_err() {
        report.leave_out("muro o ringhiera con misure impossibili", label);
    }
    make.ok()
}

fn props(
    nodes: &[Node],
    outlines: &[Outline],
    buildings: &[Building],
    window: Aabb,
    plan: &impl Fn(Point) -> Option<Vec2>,
    found: &mut Found,
) -> Vec<Prop> {
    // Lamps, fountains, benches: where one can see them.
    let free = |at: Vec2| {
        window.contains(at)
            && !buildings
                .iter()
                .any(|building| building.outline().bounds().contains(at) && building.covers(at))
    };
    let mut props = Vec::new();
    for node in nodes {
        let Some(at) = plan(Point {
            lat: node.lat,
            lon: node.lon,
        }) else {
            continue;
        };
        if let Some(kind) = prop_kind(&node.tags)
            && free(at)
        {
            props.push(Prop {
                id: ElementId::of(ElementSource::Node, node.id),
                kind,
                at,
            });
        }
        if let (Some(name), true) = (get(&node.tags, "name"), is_landmark_point(&node.tags))
            && window.contains(at)
        {
            found.candidates.push(Candidate {
                rank: 1,
                notable: has(&node.tags, "wikidata") || has(&node.tags, "wikipedia"),
                size: 0.0,
                place: Place {
                    name: name.to_owned(),
                    kind: PlaceKind::Monument,
                    at,
                },
            });
        }
    }
    for outline in outlines
        .iter()
        .filter(|outline| is(outline.tags, "amenity", &["fountain"]))
        // Jets that spring from the paving, level with it: there is no basin,
        // and one walks across them.
        .filter(|outline| !is(outline.tags, "fountain", &["splash_pad"]))
    {
        // One whose measures are written stands as a monument already.
        let measured = found.monuments.iter().any(
            |monument| matches!(monument, Monument::Fountain(made) if made.id() == outline.id),
        );
        let at = centroid(&outline.ring);
        if free(at) && !measured {
            props.push(Prop {
                id: outline.id,
                kind: PropKind::Fountain,
                at,
            });
        }
    }
    props
}

/// The trees: those of the map, one by one and along its rows, each with
/// what was measured of it, and those the map does not have, seen from the
/// air. One under a building is not planted; one of the survey that stands
/// on a tree of the map, or is listed twice, is left out and counted.
fn planted(
    nodes: &[Node],
    lines: &[Line],
    (buildings, window): (&[Building], Aabb),
    plan: &impl Fn(Point) -> Option<Vec2>,
    written: Written,
    report: &mut Report,
) -> Vec<Prop> {
    let survey = written.trees;
    let free = |at: Vec2| {
        window.contains(at)
            && !buildings
                .iter()
                .any(|building| building.outline().bounds().contains(at) && building.covers(at))
    };
    let mut count = trees::TreeCount::default();
    let mut props = Vec::new();
    let trees = nodes
        .iter()
        .filter(|node| is(&node.tags, "natural", &["tree"]));
    for node in trees {
        let at = plan(Point {
            lat: node.lat,
            lon: node.lon,
        });
        let Some(at) = at.filter(|at| free(*at)) else {
            continue;
        };
        let id = ElementId::of(ElementSource::Node, node.id);
        let tree = survey.tree(&node.tags, &format!("node/{}", node.id), id.0, &mut count);
        let kind = PropKind::Tree(tree);
        props.push(Prop { id, kind, at });
        count.mapped += 1;
    }
    for line in lines
        .iter()
        .filter(|line| is(line.tags, "natural", &["tree_row"]))
    {
        let Ok(row) = Polyline::new(line.points.iter().copied()) else {
            continue;
        };
        let measured = survey.measured(&line.label);
        let trees::Row::Spaced {
            count: trees,
            start,
            spacing,
        } = trees::row(measured, row.length(), TREE_SPACING)
        else {
            continue;
        };
        for index in 0..trees {
            let at = row.point_at(start + index as f32 * spacing).0;
            if free(at) {
                let number = line.id.number().wrapping_mul(1024).wrapping_add(index);
                let id = ElementId::of(ElementSource::Derived, number);
                let tree = trees::tree_of(Some(line.tags), measured, id.0, &mut count);
                let kind = PropKind::Tree(tree);
                props.push(Prop { id, kind, at });
                count.in_rows += 1;
            }
        }
    }
    let on_the_map = props.len();
    let mut listed = HashSet::new();
    for seen in survey.seen() {
        let at = plan(Point {
            lat: seen.lat,
            lon: seen.lon,
        });
        // Outside this map is no fault: the list is of the whole town.
        let Some(at) = at.filter(|at| window.contains(*at)) else {
            continue;
        };
        let id = ElementId::of(ElementSource::Derived, seen.number());
        let taken = props
            .iter()
            .take(on_the_map)
            .any(|tree| tree.at.distance(at) < TREE_APART);
        if taken || !free(at) || !listed.insert(id) {
            count.left_out += 1;
            continue;
        }
        let tree = trees::tree_of(None, Some(&seen.tags), id.0, &mut count);
        let kind = PropKind::Tree(tree);
        props.push(Prop { id, kind, at });
        count.seen += 1;
    }
    count.left_out += survey.unread();
    report.trees = count;
    props
}

/// Puts the heights measured from the air under the tags of the map (and of
/// the corrections, already applied): a building keeps whatever is written
/// of its height and of its roof. Returns the buildings (`way/123`) that
/// got their height this way.
fn measure(ways: &mut [Way], relations: &mut [Relation], measures: &Measures) -> HashSet<String> {
    let mut touched = HashSet::new();
    let mut apply = |kind: &str, id: u64, tags: &mut Tags| {
        let label = format!("{kind}/{id}");
        let Some(extra) = measures
            .get(&label)
            .filter(|_| tags.contains_key("building"))
        else {
            return;
        };
        let silent = !["height", "building:height"]
            .iter()
            .any(|key| tags.contains_key(*key));
        for (key, value) in extra {
            // A height of the map goes with the roof of the map.
            if silent || !key.starts_with("roof") {
                tags.entry(key.clone()).or_insert_with(|| value.clone());
            }
        }
        if silent {
            touched.insert(label);
        }
    };
    for way in ways {
        apply("way", way.id, &mut way.tags);
    }
    for relation in relations {
        apply("relation", relation.id, &mut relation.tags);
    }
    touched
}

/// Puts the corrections on top of the tags of the map. Returns how many
/// elements were touched.
fn correct(
    nodes: &mut [Node],
    ways: &mut [Way],
    relations: &mut [Relation],
    corrections: &Corrections,
) -> usize {
    if corrections.is_empty() {
        return 0;
    }
    let mut touched = 0;
    let mut apply = |kind: &str, id: u64, tags: &mut Tags| {
        if let Some(extra) = corrections.get(&format!("{kind}/{id}")) {
            tags.extend(
                extra
                    .iter()
                    .map(|(key, value)| (key.clone(), value.clone())),
            );
            touched += 1;
        }
    };
    for node in nodes {
        apply("node", node.id, &mut node.tags);
    }
    for way in ways {
        apply("way", way.id, &mut way.tags);
    }
    for relation in relations {
        apply("relation", relation.id, &mut relation.tags);
    }
    touched
}

/// Every point of every building, wherever it is drawn.
fn building_points<'a>(
    ways: &'a [Way],
    relations: &'a [Relation],
) -> impl Iterator<Item = Point> + 'a {
    let of_ways = ways
        .iter()
        .filter(|way| has(&way.tags, "building"))
        .flat_map(|way| way.geometry.iter().flatten().copied());
    let of_relations = relations
        .iter()
        .filter(|relation| has(&relation.tags, "building"))
        .flat_map(|relation| relation.members.iter())
        .flat_map(|member| member.geometry.iter().flatten().copied());
    of_ways.chain(of_relations)
}

/// The smallest and the largest of some numbers.
fn extent(values: impl Iterator<Item = f64>) -> Option<(f64, f64)> {
    values
        .filter(|value| value.is_finite())
        .fold(None, |range, value| match range {
            None => Some((value, value)),
            Some((low, high)) => Some((low.min(value), high.max(value))),
        })
}

/// Sorts the ways and relations of the map into closed shapes and lines, on
/// the plane.
fn shapes<'a>(
    ways: &'a [Way],
    relations: &'a [Relation],
    plan: &impl Fn(Point) -> Option<Vec2>,
    report: &mut Report,
) -> (Vec<Outline<'a>>, Vec<Line<'a>>) {
    let mut outlines = Vec::new();
    let mut lines = Vec::new();
    for way in ways {
        let points: Vec<Vec2> = way
            .geometry
            .iter()
            .flatten()
            .filter_map(|point| plan(*point))
            .collect();
        if points.len() < 2 {
            continue;
        }
        let id = ElementId::of(ElementSource::Way, way.id);
        let label = way.ours.as_ref().map_or_else(
            || format!("way/{}", way.id),
            |name| format!("{}{name}", crate::added::NEW),
        );
        let closed = points.len() >= 4
            && points
                .first()
                .zip(points.last())
                .is_some_and(|(a, b)| a.distance(*b) < 0.01);
        if closed {
            outlines.push(Outline {
                id,
                label: label.clone(),
                ring: points[..points.len() - 1].to_vec(),
                holes: Vec::new(),
                tags: &way.tags,
            });
        }
        // The ids are in step with the points only when none was left out.
        let nodes: &[u64] = if way.nodes.len() == points.len() {
            &way.nodes
        } else {
            &[]
        };
        lines.push(Line {
            id,
            label,
            points,
            nodes,
            closed,
            tags: &way.tags,
        });
    }
    for relation in relations {
        rings(relation, plan, report, &mut outlines);
    }
    (outlines, lines)
}

/// The outlines a relation describes: its pieces joined into rings, each
/// outer ring with the holes that fall inside it.
fn rings<'a>(
    relation: &'a Relation,
    plan: &impl Fn(Point) -> Option<Vec2>,
    report: &mut Report,
    outlines: &mut Vec<Outline<'a>>,
) {
    let label = format!("relation/{}", relation.id);
    if !is(&relation.tags, "type", &["multipolygon"]) {
        if is(&relation.tags, "type", &["building"]) {
            report.leave_out("edificio descritto in parti (non ancora modellato)", &label);
        }
        return;
    }
    // Positions are compared exactly: shared points are the same numbers.
    let pieces = |wanted: &[&str]| -> Vec<Vec<(u64, u64)>> {
        relation
            .members
            .iter()
            .filter(|member| wanted.contains(&member.role.as_str()))
            .map(|member| {
                member
                    .geometry
                    .iter()
                    .flatten()
                    .map(|p| (p.lat.to_bits(), p.lon.to_bits()))
                    .collect()
            })
            .collect()
    };
    let on_plan = |ring: Vec<(u64, u64)>| -> Vec<Vec2> {
        ring.into_iter()
            .filter_map(|(lat, lon)| {
                plan(Point {
                    lat: f64::from_bits(lat),
                    lon: f64::from_bits(lon),
                })
            })
            .collect()
    };
    let (outers, open_outers) = stitch(pieces(&["outer", ""]));
    let (inners, open_inners) = stitch(pieces(&["inner"]));
    if open_outers + open_inners > 0 {
        report.leave_out("contorno che non si chiude", &label);
    }
    let inners: Vec<Vec<Vec2>> = inners
        .into_iter()
        .map(on_plan)
        .filter(|ring| ring.len() >= 3)
        .collect();
    let mut count = 0;
    for outer in outers {
        let ring = on_plan(outer);
        if ring.len() < 3 {
            continue;
        }
        let id = ring_id(relation.id, count);
        count += 1;
        let holes = inners
            .iter()
            .filter(|hole| hole.first().is_some_and(|point| inside(&ring, *point)))
            .cloned()
            .collect();
        outlines.push(Outline {
            id,
            label: label.clone(),
            ring,
            holes,
            tags: &relation.tags,
        });
    }
}

/// What a building is, if the element is one.
#[expect(
    clippy::too_many_lines,
    reason = "a table of what the tags of the map mean, best read in one piece"
)]
pub(crate) fn building_kind(tags: &Tags) -> Option<BuildingKind> {
    let tower = is(tags, "man_made", &["tower", "campanile"]);
    let building = match get(tags, "building") {
        Some("no") => return None,
        Some(building) => building,
        None if tower => "tower",
        None => return None,
    };
    let fortified = is(
        tags,
        "historic",
        &["castle", "fort", "fortress", "city_gate", "citywalls"],
    ) || has(tags, "castle_type")
        || [
            "castle",
            "fortress",
            "city_gate",
            "triumphal_arch",
            "bastion",
        ]
        .contains(&building);
    let church = is(tags, "amenity", &["place_of_worship"])
        || [
            "church",
            "cathedral",
            "chapel",
            "basilica",
            "temple",
            "mosque",
            "synagogue",
            "religious",
            "shrine",
            "baptistery",
        ]
        .contains(&building);
    let civic = is(
        tags,
        "amenity",
        &[
            "townhall",
            "theatre",
            "library",
            "courthouse",
            "school",
            "university",
            "college",
            "hospital",
            "arts_centre",
            "community_centre",
        ],
    ) || is(tags, "tourism", &["museum"])
        || is(tags, "historic", &["palace", "building", "manor"])
        || [
            "public",
            "government",
            "civic",
            "school",
            "university",
            "college",
            "kindergarten",
            "hospital",
            "museum",
            "train_station",
            "station",
            "theatre",
            "library",
            "townhall",
            "palace",
            "fire_station",
            "courthouse",
            "sports_hall",
            "stadium",
            "grandstand",
            "transportation",
        ]
        .contains(&building);
    let utility = has(tags, "power")
        || is(
            tags,
            "man_made",
            &["storage_tank", "pumping_station", "street_cabinet"],
        )
        || [
            "service",
            "transformer_tower",
            "garage",
            "garages",
            "shed",
            "hut",
            "kiosk",
            "toilets",
            "greenhouse",
            "cabin",
            "container",
            "storage_tank",
            "silo",
            "bicycle_shed",
            "boathouse",
        ]
        .contains(&building);
    Some(if fortified {
        BuildingKind::Fortification
    } else if tower || ["tower", "bell_tower", "campanile"].contains(&building) {
        BuildingKind::Tower
    } else if church {
        BuildingKind::Church
    } else if ["roof", "carport", "canopy"].contains(&building) {
        BuildingKind::Canopy
    } else if utility {
        BuildingKind::Utility
    } else if civic {
        BuildingKind::Civic
    } else {
        BuildingKind::House
    })
}

/// Whether a building is a gate one walks through.
fn is_gate(tags: &Tags) -> bool {
    is(tags, "historic", &["city_gate"]) || is(tags, "building", &["triumphal_arch", "city_gate"])
}

/// The monument an outline is, if it is one with a shape of its own: a
/// gate, a small temple, a clock tower.
fn monument_of(
    outline: &Outline,
    lines: &[Line],
    projection: &Projection,
    report: &mut Report,
) -> Option<Monument> {
    if is_gate(outline.tags) {
        let arch = arch_of(outline, lines, projection)?;
        // Measures that were written and did not fit left it a plain arch.
        if gate::misfit(&arch, outline.tags) {
            report.leave_out("porta con misure che non stanno insieme", &outline.label);
        }
        return Some(Monument::Arch(arch));
    }
    match crate::castle::castle_of(outline.tags, outline.id, projection) {
        Some(Ok(castle)) => return Some(Monument::Castle(castle)),
        Some(Err(why)) => {
            let label = format!("{} ({why})", outline.label);
            report.leave_out("castello con misure che non stanno insieme", &label);
        }
        None => {}
    }
    temple_of(outline)
        .map(Monument::Temple)
        .or_else(|| clock_tower_of(outline).map(Monument::ClockTower))
}

/// The colours of a fountain or of a pedestal nobody described, and of the
/// metal of a figure: pale stone, dark bronze gone green.
const STANDING_COLOURS: (Colour, Colour) = (Colour([232, 229, 220]), Colour([70, 80, 66]));

/// Fountains and statues whose measures somebody wrote (the map does not:
/// they come from the corrections). Each stands as a monument with a shape
/// of its own; one whose measures do not fit together stays what it was (a
/// plain fountain, nothing at all) and the report says so.
fn standing(outlines: &[Outline], window: Aabb, found: &mut Found, report: &mut Report) {
    for outline in outlines {
        let tags = outline.tags;
        let monument = if has(tags, "fountain:basins") {
            fountain_of(outline).map(Monument::Fountain)
        } else if has(tags, "statue:pedestal") {
            statue_of(outline).map(Monument::Statue)
        } else {
            continue;
        };
        let at = centroid(&outline.ring);
        if !window.contains(at) {
            continue;
        }
        let Some(monument) = monument else {
            report.leave_out(
                "fontana o statua con misure che non stanno insieme (resta com'era)",
                &outline.label,
            );
            continue;
        };
        found.monuments.push(monument);
        if let Some(name) = get(tags, "name") {
            found.candidates.push(Candidate {
                rank: 1,
                notable: has(tags, "wikidata") || has(tags, "wikipedia"),
                size: 0.0,
                place: Place {
                    name: name.to_owned(),
                    kind: PlaceKind::Monument,
                    at,
                },
            });
        }
    }
}

/// A plan written as a number of sides; `0` or `round` is a circle.
fn plan_of(text: &str) -> Option<Plan> {
    match text.trim() {
        "0" | "round" => Some(Plan::Round),
        sides => sides.parse().ok().map(Plan::Sided),
    }
}

/// A fountain in tiers, from what the corrections write on its outline.
/// Heights above the paving, in metres:
///
/// - `fountain:basins`: `radius:wall:rim` for each basin, from the outermost
///   in, with `;` between them;
/// - `fountain:sides`: how many sides the basins have (round without it);
///   the middle of one side looks where `direction` says;
/// - `fountain:drums`: `sides:radius:top` for each drum in the middle, from
///   the lowest up (`0` sides: round);
/// - `fountain:pinecone`: `cap:neck:neck radius:top:radius`, the dome, the
///   neck and the cone on the last drum;
/// - `fountain:spouts`: `count:height`; `fountain:bollards`:
///   `count:ring:height:radius`; `fountain:colour`.
///
/// The middle is that of the outline. A piece nobody can read makes no
/// fountain at all: half a fountain would be a wrong one.
fn fountain_of(outline: &Outline) -> Option<Fountain> {
    let tags = outline.tags;
    let basins = list_of(tags, "fountain:basins")
        .map(|piece| match figures(piece)[..] {
            [radius, wall, rim] => Some(Basin { radius, wall, rim }),
            _ => None,
        })
        .collect::<Option<Vec<Basin>>>()?;
    let drums = list_of(tags, "fountain:drums")
        .map(|piece| {
            let (plan, rest) = piece.split_once(':')?;
            match figures(rest)[..] {
                [radius, top] => Some(Drum {
                    plan: plan_of(plan)?,
                    radius,
                    top,
                }),
                _ => None,
            }
        })
        .collect::<Option<Vec<Drum>>>()?;
    let written = |key: &str| get(tags, key).map(figures);
    let finial = match written("fountain:pinecone").as_deref() {
        None => Finial::Bare,
        Some(&[cap, neck, neck_radius, top, radius]) => Finial::PineCone {
            cap,
            neck,
            neck_radius,
            top,
            radius,
        },
        Some(_) => return None,
    };
    let spouts = match written("fountain:spouts").as_deref() {
        None => None,
        Some(&[count, height]) => Some(Spouts {
            count: whole(count)?,
            height,
        }),
        Some(_) => return None,
    };
    let bollards = match written("fountain:bollards").as_deref() {
        None => None,
        Some(&[count, ring, height, radius]) => Some(Bollards {
            count: whole(count)?,
            ring,
            height,
            radius,
        }),
        Some(_) => return None,
    };
    let plan = match get(tags, "fountain:sides") {
        None => Plan::Round,
        Some(sides) => plan_of(sides)?,
    };
    Fountain::new(FountainSpec {
        id: outline.id,
        name: get(tags, "name").map(str::to_owned),
        centre: centroid(&outline.ring),
        towards: looking(tags),
        plan,
        basins,
        drums,
        finial,
        spouts,
        bollards,
        colour: get(tags, "fountain:colour")
            .and_then(tags::colour)
            .unwrap_or(STANDING_COLOURS.0),
    })
    .ok()
}

/// A statue on its pedestal, from what the corrections write on its
/// outline. Metres:
///
/// - `statue:pedestal`: how high the whole pedestal is;
/// - `statue:plinth` and `statue:cornice`: `width:height` of the foot and of
///   the top of the pedestal;
/// - `statue:shaft`: `width:cut`, the shaft between them and how much of
///   each side a cut corner takes at each end (`width` alone: square);
/// - `statue:figure`: how tall the figure is; `statue:pose`: `seated` or
///   `standing` (standing without it); it looks where `direction` says;
/// - `statue:stone` and `statue:metal`: the two colours.
///
/// The middle is that of the outline. The figure is nobody's portrait.
fn statue_of(outline: &Outline) -> Option<Statue> {
    let tags = outline.tags;
    let pair = |key: &str| match figures(get(tags, key)?)[..] {
        [first, second] => Some((first, second)),
        _ => None,
    };
    let (shaft, cut) = match figures(get(tags, "statue:shaft")?)[..] {
        [width] => (width, 0.0),
        [width, cut] => (width, cut),
        _ => return None,
    };
    let pose = match get(tags, "statue:pose") {
        None | Some("standing") => Pose::Standing,
        Some("seated") => Pose::Seated,
        Some(_) => return None,
    };
    let colour = |key: &str| get(tags, key).and_then(tags::colour);
    Statue::new(StatueSpec {
        id: outline.id,
        name: get(tags, "name").map(str::to_owned),
        centre: centroid(&outline.ring),
        towards: looking(tags),
        plinth: pair("statue:plinth")?,
        shaft,
        cut,
        cornice: pair("statue:cornice")?,
        pedestal: length(tags, "statue:pedestal")?,
        figure: length(tags, "statue:figure")?,
        pose,
        stone: colour("statue:stone").unwrap_or(STANDING_COLOURS.0),
        metal: colour("statue:metal").unwrap_or(STANDING_COLOURS.1),
    })
    .ok()
}

/// Where a monument looks: the bearing of `direction`, in degrees from
/// north turning east; south if the map does not say.
fn looking(tags: &Tags) -> Vec2 {
    get(tags, "direction")
        .and_then(|bearing| bearing.parse::<f32>().ok())
        .map_or(-Vec2::Y, |bearing| {
            let (east, north) = sin_cos(bearing.to_radians());
            Vec2::new(east, north)
        })
}

/// A clock tower, if the map (or the corrections) says the building is a
/// tower for a clock or for bells (`man_made=tower`, `tower:type`) and how
/// it is made: `height` in all, of which `tower:base:height` of stone at the
/// foot (a loggia `tower:base:width` wide, if it is wider than the tower), `tower:belfry:height` for the cell of the bells and `roof:height`
/// for the spire; `tower:dials` on the face that looks where `direction`
/// says. Its plan is the square that covers as much ground as the outline.
fn clock_tower_of(outline: &Outline) -> Option<ClockTower> {
    let tags = outline.tags;
    if !is(tags, "man_made", &["tower"]) || !is(tags, "tower:type", &["clock", "bell_tower"]) {
        return None;
    }
    let belfry = length(tags, "tower:belfry:height")?;
    let height = length(tags, "height")?;
    let base = length(tags, "tower:base:height").unwrap_or(0.0);
    let spire = length(tags, "roof:height").unwrap_or(0.0);
    let tower = ClockTower::new(ClockTowerSpec {
        id: outline.id,
        name: get(tags, "name").map(str::to_owned),
        centre: centroid(&outline.ring),
        side: area(&outline.ring).sqrt(),
        towards: looking(tags),
        base,
        porch: length(tags, "tower:base:width").unwrap_or(0.0),
        shaft: height - base - belfry - spire,
        belfry,
        spire,
        dials: get(tags, "tower:dials")
            .and_then(|dials| dials.parse().ok())
            .unwrap_or(1),
        survey: crate::tower::survey(tags),
    })
    .ok()?;
    // What was seen of it, if it fits; or the tower as its parts say.
    let plain = tower.clone();
    match crate::tower::look(tags) {
        Some(look) => Some(tower.seen(look).unwrap_or(plain)),
        None => Some(tower),
    }
}

/// The pale marble a temple is clad in, and the weathered metal of its
/// dome, where nobody wrote their colours.
const TEMPLE_COLOURS: (Colour, Colour) = (Colour([226, 222, 212]), Colour([150, 156, 150]));

/// A small temple, if the map (or the corrections) says the building has a
/// regular plan (`building:shape`: `octagon`, `hexagon`, `square`, `round`)
/// under a dome (`roof:shape=dome`), and how high it is. It is as large as
/// the outline of the map; its door looks where `direction` says (a
/// bearing; south if nothing does); the dome is `roof:height` high.
fn temple_of(outline: &Outline) -> Option<Temple> {
    let tags = outline.tags;
    let sides: u8 = match get(tags, "building:shape")? {
        "square" => 4,
        "hexagon" | "hexagonal" => 6,
        "octagon" | "octagonal" => 8,
        "round" | "circular" => 16,
        _ => return None,
    };
    if !is(tags, "roof:shape", &["dome"]) {
        return None;
    }
    let height = length(tags, "height")?;
    // The regular plan that covers as much ground as the outline does.
    let wedge = sin_cos(TAU / f32::from(sides)).0 * 0.5;
    let radius = (area(&outline.ring) / (f32::from(sides) * wedge)).sqrt();
    let dome = length(tags, "roof:height").unwrap_or(radius * 0.7);
    let towards = looking(tags);
    let colour = |key: &str| get(tags, key).and_then(tags::colour);
    Temple::new(TempleSpec {
        id: outline.id,
        name: get(tags, "name").map(str::to_owned),
        centre: centroid(&outline.ring),
        sides,
        radius,
        towards,
        walls: height - dome,
        dome,
        wall_colour: colour("building:colour").unwrap_or(TEMPLE_COLOURS.0),
        dome_colour: colour("roof:colour").unwrap_or(TEMPLE_COLOURS.1),
        survey: crate::tower::temple(tags),
    })
    .ok()
}

/// The arch a gate is. Its measures come from the tags where the map (or
/// the corrections) give them: `width` and `height` of the monument,
/// `maxwidth:physical` and `maxheight:physical` for the opening. Without
/// them they are taken from the footprint, which is a poor guide: it often
/// includes the stumps of the walls at the sides.
///
/// The arch stands where the street goes through, not in the middle of the
/// footprint; or where somebody measured it to stand (`arch:position` and
/// `direction`, with `arch:depth` for its thickness), when the map draws
/// something else as its footprint.
fn arch_of(outline: &Outline, lines: &[Line], projection: &Projection) -> Option<Arch> {
    let around = Polygon::new(outline.ring.iter().copied())
        .ok()?
        .oriented_box();
    let footprint = around.half_length * 2.0;
    let ends = [
        around.centre - around.axis * around.half_length,
        around.centre + around.axis * around.half_length,
    ];
    let through = lines
        .iter()
        .filter(|line| street_kind(line.tags).is_some())
        .flat_map(|line| crossings(&ends, &line.points))
        .min_by(|a, b| {
            (a - around.half_length)
                .abs()
                .total_cmp(&(b - around.half_length).abs())
        });
    let placed = gate::placed(outline.tags, projection);
    // Within its footprint, unless somebody measured where it really is.
    let most = if placed.is_some() {
        f32::INFINITY
    } else {
        footprint
    };
    let width = length(outline.tags, "width").unwrap_or(footprint).min(most);
    // Wholly inside the footprint, as near to the street as that allows.
    let room = ((footprint - width) * 0.5).max(0.0);
    let along = through.map_or(0.0, |at| (at - around.half_length).clamp(-room, room));
    let (centre, axis) = placed.unwrap_or((around.centre + around.axis * along, around.axis));
    let depth = length(outline.tags, "arch:depth").unwrap_or((around.half_width * 2.0).max(1.5));
    let height = length(outline.tags, "height").unwrap_or((width * 1.1).clamp(6.0, 18.0));
    let opening_width = length(outline.tags, "maxwidth:physical")
        .unwrap_or(width * 0.55)
        .min(width - 1.2);
    let opening_height = length(outline.tags, "maxheight:physical")
        .unwrap_or(height * 0.6)
        .min(height - 1.0);
    let name = get(outline.tags, "name").map(str::to_owned);
    let plain = Arch::new(
        outline.id,
        name,
        centre,
        axis,
        width,
        depth,
        height,
        opening_width,
        opening_height,
    )
    .ok()?;
    Some(gate::dressed(plain, outline.tags))
}

pub(crate) fn roof_shape(tags: &Tags) -> Option<RoofShape> {
    Some(match get(tags, "roof:shape")? {
        // One slope, if the map says which way it comes down; else, as far
        // as anybody can tell, a terrace.
        "skillion" | "lean_to" if has(tags, "roof:direction") => RoofShape::Lean,
        "flat" | "skillion" | "lean_to" => RoofShape::Flat,
        "gabled" | "gambrel" | "saltbox" | "half-hipped" | "round" | "sawtooth" => {
            RoofShape::Gabled
        }
        "hipped" | "mansard" | "side_hipped" => RoofShape::Hipped,
        "pyramidal" | "dome" | "onion" | "cone" => RoofShape::Pyramidal,
        _ => return None,
    })
}

pub(crate) fn finish(tags: &Tags) -> Option<WallFinish> {
    let material =
        get(tags, "building:material").or_else(|| get(tags, "building:facade:material"))?;
    Some(match material {
        "brick" | "bricks" | "masonry" => WallFinish::Brick,
        "stone" | "sandstone" | "limestone" | "marble" | "granite" | "travertine" => {
            WallFinish::Stone
        }
        "plaster" | "plastered" | "stucco" | "render" | "concrete" | "cement_block" => {
            WallFinish::Plaster
        }
        _ => return None,
    })
}

fn street_kind(tags: &Tags) -> Option<StreetKind> {
    Some(match get(tags, "highway")? {
        "motorway" | "trunk" | "primary" | "secondary" | "tertiary" | "motorway_link"
        | "trunk_link" | "primary_link" | "secondary_link" | "tertiary_link" => StreetKind::Main,
        "residential" | "unclassified" | "living_street" | "busway" | "road" => StreetKind::Local,
        "pedestrian" => StreetKind::Pedestrian,
        "service" | "track" => StreetKind::Service,
        "footway" | "path" | "bridleway" => StreetKind::Footpath,
        "cycleway" => StreetKind::Cycleway,
        "steps" => StreetKind::Steps,
        _ => return None,
    })
}

/// Why a street is not on the ground one walks on, if it is not.
fn street_hidden(tags: &Tags) -> Option<&'static str> {
    let passage = is(tags, "tunnel", &["building_passage"]);
    if has(tags, "tunnel") && !passage {
        return Some("strada sotterranea");
    }
    if tags::whole(tags, "layer").is_some_and(|layer| layer < 0) && !has(tags, "bridge") {
        return Some("strada sotterranea");
    }
    if is(tags, "indoor", &["yes"]) || get(tags, "level").is_some_and(|level| level != "0") {
        return Some("percorso al chiuso");
    }
    None
}

fn street_width(tags: &Tags, kind: StreetKind) -> Option<f32> {
    length(tags, "width").or_else(|| match kind {
        StreetKind::Main => {
            let lanes = get(tags, "lanes").and_then(|lanes| lanes.parse::<f32>().ok())?;
            Some((lanes * 3.3 + 1.5).max(6.0))
        }
        StreetKind::Footpath if is(tags, "footway", &["sidewalk"]) => Some(2.0),
        _ => None,
    })
}

/// How deep the water of a reflecting pool is when nobody wrote it, in
/// metres: it covers the stones and not a shoe.
const USUAL_FILM: f32 = 0.04;

/// What an outline is on the ground, if anything one can see.
fn area_kind(tags: &Tags) -> Option<AreaKind> {
    if is(tags, "tunnel", &["culvert", "yes"]) || is(tags, "location", &["underground"]) {
        return None;
    }
    if is(tags, "natural", &["water"]) {
        // A film of water over the paving of a square: one walks on it.
        return Some(if is(tags, "water", &["reflection_pool"]) {
            AreaKind::Square(surface_paving(tags).unwrap_or(Paving::Slabs))
        } else {
            AreaKind::Water
        });
    }
    if is(tags, "waterway", &["riverbank", "dock"]) || is(tags, "landuse", &["basin", "reservoir"])
    {
        return Some(AreaKind::Water);
    }
    let paved = surface_paving(tags);
    if let Some(highway) = get(tags, "highway").or_else(|| get(tags, "area:highway")) {
        let walked = ["pedestrian", "footway", "path", "steps"].contains(&highway);
        return Some(AreaKind::Square(paved.unwrap_or(if walked {
            Paving::Slabs
        } else {
            Paving::Asphalt
        })));
    }
    if has(tags, "place") && is(tags, "place", &["square"]) {
        return Some(AreaKind::Square(paved.unwrap_or(Paving::Slabs)));
    }
    if is(
        tags,
        "amenity",
        &[
            "parking",
            "parking_space",
            "motorcycle_parking",
            "bicycle_parking",
            "taxi",
            "bus_station",
        ],
    ) {
        if is(tags, "parking", &["underground", "multi-storey"]) {
            return None;
        }
        return Some(AreaKind::Square(paved.unwrap_or(Paving::Asphalt)));
    }
    if is(tags, "landuse", &["railway"]) {
        return Some(AreaKind::Square(Paving::Gravel));
    }
    let green = is(
        tags,
        "leisure",
        &[
            "park",
            "garden",
            "playground",
            "dog_park",
            "common",
            "pitch",
        ],
    ) || is(
        tags,
        "landuse",
        &[
            "grass",
            "meadow",
            "forest",
            "flowerbed",
            "village_green",
            "recreation_ground",
            "greenfield",
            "orchard",
            "vineyard",
            "allotments",
            "cemetery",
            "plant_nursery",
        ],
    ) || is(
        tags,
        "natural",
        &[
            "grassland",
            "scrub",
            "wood",
            "heath",
            "shrubbery",
            "wetland",
        ],
    );
    if green {
        // A pitch may be of tarmac.
        return Some(match paved {
            Some(paving) if paving != Paving::Gravel && is(tags, "leisure", &["pitch"]) => {
                AreaKind::Square(paving)
            }
            _ => AreaKind::Green,
        });
    }
    None
}

fn barrier_kind(tags: &Tags) -> Option<BarrierKind> {
    if is(tags, "historic", &["citywalls"]) {
        return Some(BarrierKind::CityWall);
    }
    Some(match get(tags, "barrier")? {
        "city_wall" => BarrierKind::CityWall,
        "wall" | "retaining_wall" => BarrierKind::Wall,
        "fence" | "railing" | "guard_rail" | "handrail" => BarrierKind::Fence,
        "hedge" => BarrierKind::Hedge,
        "chain" => BarrierKind::Chain,
        _ => return None,
    })
}

/// How wide the way through is at a point of a wall, if there is one.
fn gate_width(tags: &Tags) -> Option<f32> {
    if has(tags, "entrance") {
        return Some(1.8);
    }
    Some(match get(tags, "barrier")? {
        "gate" | "swing_gate" | "sliding_gate" | "sally_port" => 3.2,
        "lift_gate" | "toll_booth" | "border_control" => 4.0,
        "bollard" | "block" | "cycle_barrier" | "chain" | "rope" => 3.0,
        "entrance" | "kissing_gate" | "turnstile" | "stile" | "door" | "wicket_gate" => 1.8,
        _ => return None,
    })
}

/// A street lamp, of the kind somebody saw: `lampione` says `due bracci`
/// or `un braccio` (with `height` and with `direction`, the bearing of the arms) or
/// `lanterna`; `lamp_mount=bent_mast` is a tall one, if somebody measured it
/// and saw where its arm points. The usual one otherwise.
fn lamp(tags: &Tags) -> PropKind {
    let bearing = get(tags, "direction").and_then(|text| text.trim().parse().ok());
    let tall = length(tags, "height")
        .zip(bearing)
        .filter(|_| is(tags, "lamp_mount", &["bent_mast"]))
        .and_then(|(height, bearing)| Mast::new(height, bearing));
    if let Some(mast) = tall {
        return PropKind::Mast(mast);
    }
    match get(tags, "lampione") {
        Some(arms @ ("due bracci" | "un braccio")) => {
            let bearing = length(tags, "direction").unwrap_or(0.0).rem_euclid(360.0);
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "clamped to what fits just before"
            )]
            let bearing = bearing.round().clamp(0.0, 359.0) as u16;
            let high = high(tags, 6.2);
            if arms == "due bracci" {
                PropKind::TwinLamp(high, bearing)
            } else {
                PropKind::HookLamp(high, bearing)
            }
        }
        Some("lanterna") => PropKind::Lantern(high(tags, 4.6)),
        Some("lanterna a vetri") => PropKind::CarriageLamp(high(tags, 4.1)),
        _ => PropKind::Lamp,
    }
}

/// How high a post is, in decimetres: what the tags say, or the usual.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "clamped to what fits just before"
)]
fn high(tags: &Tags, usual: f32) -> u8 {
    let metres = length(tags, "height").unwrap_or(usual);
    (metres * 10.0).round().clamp(20.0, 200.0) as u8
}

/// What a point of the map is, among the small things that are not trees
/// (those have their own reading: [`planted`]).
fn prop_kind(tags: &Tags) -> Option<PropKind> {
    if is(tags, "tower:type", &["lighting"]) {
        // The map says where such a mast is and not how high: this is what
        // the tall ones over a roundabout or a car park are.
        Some(PropKind::LightTower(high(tags, 15.0)))
    } else if is(tags, "lampione", &["palo dei proiettori"]) {
        // What hangs on it is told light by light (`lights`).
        Some(PropKind::Pole(high(tags, 6.0)))
    } else if is(tags, "highway", &["street_lamp"]) {
        Some(lamp(tags))
    } else if is(tags, "amenity", &["fountain"]) {
        Some(PropKind::Fountain)
    } else if is(tags, "amenity", &["bench"]) {
        Some(stone_bench(tags).unwrap_or(PropKind::Bench))
    } else if is(tags, "amenity", &["waste_basket"]) {
        Some(PropKind::Basket)
    } else {
        bollard_of(tags)
            .map(PropKind::Bollard)
            .or_else(|| street_things::planter(tags).map(PropKind::Planter))
    }
}

/// A bench of stone, if the map says that it is one and which way who sits on
/// it looks: it runs across that.
fn stone_bench(tags: &Tags) -> Option<PropKind> {
    if !is(tags, "material", &["stone", "concrete"]) {
        return None;
    }
    let looks: f32 = get(tags, "direction")?.parse().ok()?;
    if !looks.is_finite() {
        return None;
    }
    let looks = looks.rem_euclid(180.0);
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "between 90 and 270 degrees"
    )]
    let runs = (looks + 90.0).round() as u16;
    Some(PropKind::StoneBench(runs))
}

/// A bollard somebody looked at: `bollard:shape` says what it is (the map
/// alone does not, and a bollard of any shape would be made up), `height`
/// how high, `min_height` how far above the ground the floor under it is,
/// `bollard:diameter` how thick it is.
fn bollard_of(tags: &Tags) -> Option<Bollard> {
    let (shape, usual) = match get(tags, "bollard:shape")? {
        "post" => (BollardShape::Post, 0.85),
        "ball" => (BollardShape::Ball, 0.44),
        "stone" => (BollardShape::Stone, 0.95),
        "pile" => (BollardShape::Pile, 1.6),
        "pile_with_ring" => (BollardShape::PileWithRing, 1.6),
        _ => return None,
    };
    let height = length(tags, "height").unwrap_or(usual);
    let bollard = Bollard::new(shape, height, length(tags, "min_height").unwrap_or(0.0))?;
    match length(tags, "bollard:diameter") {
        Some(wide) => bollard.as_wide_as(wide),
        None => Some(bollard),
    }
}

/// Whether a named point is worth a line in the list of places.
fn is_landmark_point(tags: &Tags) -> bool {
    is(
        tags,
        "historic",
        &[
            "monument",
            "city_gate",
            "castle",
            "archaeological_site",
            "ruins",
        ],
    ) || is(tags, "tourism", &["attraction"])
}

/// The list of places: squares first (the known ones, then the large ones),
/// then monuments, churches and the rest by name. One line per name.
fn chosen(mut candidates: Vec<Candidate>) -> Vec<Place> {
    candidates.sort_by(|a, b| {
        a.rank
            .cmp(&b.rank)
            .then(b.notable.cmp(&a.notable))
            .then(if a.rank == 0 {
                b.size.total_cmp(&a.size)
            } else {
                core::cmp::Ordering::Equal
            })
            .then_with(|| a.place.name.cmp(&b.place.name))
            .then(b.size.total_cmp(&a.size))
    });
    let mut seen = HashSet::new();
    candidates
        .into_iter()
        .filter(|candidate| seen.insert(candidate.place.name.to_lowercase()))
        .map(|candidate| candidate.place)
        .collect()
}

#[cfg(test)]
mod tests {
    use rimini_domain::city::{Colour, HeightSource};

    use super::*;
    use crate::{ImportError, read};

    /// A map written by hand, in metres around a corner of Rimini.
    #[derive(Default)]
    struct Map {
        next: u64,
        elements: Vec<String>,
    }

    type Tagged<'a> = &'a [(&'a str, &'a str)];

    impl Map {
        fn id(&mut self) -> u64 {
            self.next += 1;
            self.next
        }

        fn point((x, y): (f64, f64)) -> String {
            format!(
                r#"{{"lat":{},"lon":{}}}"#,
                44.06 + y * 0.01 / 1111.13,
                12.56 + x * 0.01 / 801.26
            )
        }

        fn tags(tags: Tagged) -> String {
            let all: Vec<String> = tags
                .iter()
                .map(|(key, value)| format!(r#""{key}":"{value}""#))
                .collect();
            format!("{{{}}}", all.join(","))
        }

        fn node(&mut self, at: (f64, f64), tags: Tagged) -> u64 {
            let id = self.id();
            let point = Self::point(at);
            self.elements.push(format!(
                r#"{{"type":"node","id":{id},{},"tags":{}}}"#,
                &point[1..point.len() - 1],
                Self::tags(tags)
            ));
            id
        }

        /// A line. `shared` gives the id of some of its points (index, id).
        fn way(&mut self, points: &[(f64, f64)], shared: &[(usize, u64)], tags: Tagged) -> u64 {
            let id = self.id();
            let nodes: Vec<String> = (0..points.len())
                .map(|index| {
                    shared
                        .iter()
                        .find(|(at, _)| *at == index)
                        .map_or(1_000_000 + id * 1000 + index as u64, |(_, node)| *node)
                        .to_string()
                })
                .collect();
            let geometry: Vec<String> = points.iter().map(|point| Self::point(*point)).collect();
            self.elements.push(format!(
                r#"{{"type":"way","id":{id},"nodes":[{}],"geometry":[{}],"tags":{}}}"#,
                nodes.join(","),
                geometry.join(","),
                Self::tags(tags)
            ));
            id
        }

        fn closed(&mut self, points: &[(f64, f64)], tags: Tagged) -> u64 {
            let mut ring = points.to_vec();
            ring.push(points[0]);
            self.way(&ring, &[], tags)
        }

        fn rectangle(&mut self, (x0, y0, x1, y1): (f64, f64, f64, f64), tags: Tagged) -> u64 {
            self.closed(&[(x0, y0), (x1, y0), (x1, y1), (x0, y1)], tags)
        }

        /// A shape with holes; every ring is given in pieces to be joined.
        fn relation(
            &mut self,
            outers: &[&[(f64, f64)]],
            inners: &[&[(f64, f64)]],
            tags: Tagged,
        ) -> u64 {
            let id = self.id();
            let member = |role: &str, points: &[(f64, f64)]| {
                let geometry: Vec<String> =
                    points.iter().map(|point| Self::point(*point)).collect();
                format!(
                    r#"{{"type":"way","ref":1,"role":"{role}","geometry":[{}]}}"#,
                    geometry.join(",")
                )
            };
            let members: Vec<String> = outers
                .iter()
                .map(|ring| member("outer", ring))
                .chain(inners.iter().map(|ring| member("inner", ring)))
                .collect();
            self.elements.push(format!(
                r#"{{"type":"relation","id":{id},"members":[{}],"tags":{}}}"#,
                members.join(","),
                Self::tags(tags)
            ));
            id
        }

        fn import(&self) -> Import {
            let text = format!(
                r#"{{"osm3s":{{"timestamp_osm_base":"oggi"}},"elements":[{}]}}"#,
                self.elements.join(",")
            );
            read(text.as_bytes(), None).expect("a city")
        }

        /// The same, with a file of trees beside the map.
        fn import_with_trees(&self, trees: &str) -> Import {
            let text = format!(
                r#"{{"osm3s":{{"timestamp_osm_base":"oggi"}},"elements":[{}]}}"#,
                self.elements.join(",")
            );
            let known = crate::Known {
                trees: Some(trees.as_bytes()),
                ..crate::Known::default()
            };
            crate::read_with(text.as_bytes(), known).expect("a city")
        }
    }

    /// Two houses at the far corners and a street: a map 230 m wide and
    /// 260 m tall (the buildings plus the margin) to put things in.
    fn hamlet() -> Map {
        let mut map = Map::default();
        map.rectangle((-90.0, -120.0, -80.0, -110.0), &[("building", "yes")]);
        map.rectangle((80.0, 80.0, 90.0, 90.0), &[("building", "yes")]);
        map.way(
            &[(-80.0, 0.0), (80.0, 0.0)],
            &[],
            &[("highway", "residential"), ("name", "Via di Prova")],
        );
        map
    }

    #[test]
    fn a_bollard_is_drawn_only_where_somebody_said_what_it_looks_like() {
        let read = |pairs: &[(&str, &str)]| {
            let tags: Tags = pairs
                .iter()
                .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
                .collect();
            prop_kind(&tags)
        };
        assert_eq!(read(&[("barrier", "bollard")]), None);
        let ball = read(&[
            ("bollard:shape", "ball"),
            ("height", "0.42"),
            ("min_height", "0.23"),
        ]);
        assert_eq!(
            ball,
            Bollard::new(BollardShape::Ball, 0.42, 0.23).map(PropKind::Bollard)
        );
        assert_eq!(read(&[("bollard:shape", "post"), ("height", "9")]), None);
    }

    #[test]
    fn a_front_on_an_arcade_is_read_from_what_is_written_and_left_out_when_it_does_not_fit() {
        let front = |arches: &'static str| {
            [
                ("building", "civic"),
                ("height", "24.3"),
                ("roof:height", "4.9"),
                ("front:arcade", arches),
                ("front:direction", "180"),
                ("front:floor", "0.78"),
                ("front:steps", "4"),
                ("front:springing", "5.56"),
                ("front:pier", "1.77"),
                ("front:corner", "1.97"),
                ("front:thick", "1.4"),
                ("front:depth", "6.0"),
                ("front:cornice", "8.58"),
                ("front:windows", "9.79-12.89x1.46;16.68-17.94x1.27"),
                ("front:hooded", "1"),
                ("front:recess", "0.2"),
                ("front:course", "16.38-16.68"),
            ]
        };
        let mut map = hamlet();
        let (seven, sixty) = (front("7"), front("60"));
        map.rectangle(
            (60.0, 0.0, 101.7, 20.0),
            &[&seven[..], &[("name", "Palazzo")]].concat(),
        );
        map.rectangle(
            (60.0, 40.0, 101.7, 60.0),
            &[&sixty[..], &[("name", "Troppi")]].concat(),
        );
        let import = map.import();
        let named = |name: &str| {
            let found = import
                .city
                .buildings()
                .iter()
                .find(|b| b.name() == Some(name));
            found.expect("the building stays")
        };
        let palace = named("Palazzo").front().expect("its front");
        // It looks south: its left end, for who looks at it, is the western one.
        assert_eq!(palace.bays(), 7);
        assert!((palace.length() - 41.7).abs() < 0.05, "{}", palace.length());
        assert!(palace.from().x < palace.to().x && palace.towards().y < -0.99);
        assert_eq!(palace.rows().len(), 2);
        assert!(palace.rows()[0].hooded && !palace.rows()[1].hooded);
        // Only the first row says how far back its blind hangs.
        assert_eq!(
            (palace.rows()[0].recess, palace.rows()[1].recess),
            (0.2, RECESS)
        );
        assert_eq!(palace.course(), Some((16.38, 16.68)));
        // Sixty arches do not fit in 41.7 m: the building stays, without the front.
        assert!(named("Troppi").front().is_none());
        assert_eq!(
            import.report.left_out["facciata che non entra nel suo edificio"].len(),
            1
        );
    }

    #[test]
    fn a_measured_theatre_takes_the_place_of_what_the_map_draws_or_is_left_out() {
        let measured = |columns: &'static str| {
            [
                ("building", "yes"),
                ("amenity", "theatre"),
                ("building:material", "brick"),
                ("playhouse:position", "44.0600;12.5600"),
                ("playhouse:direction", "180"),
                ("playhouse:floor", "0.6:4:0.35"),
                ("playhouse:bodies", "16x16;30x19:#c27b60;40x16"),
                ("playhouse:naves", "6-16x9:19:21.4;16-36x11:18.6:21.4"),
                ("playhouse:front", "3:0.6:1.5:0.7:6"),
                ("playhouse:arches", "3:0:4"),
                ("playhouse:windows", "3:8:11.4"),
                ("playhouse:doors", "1.4x2.8:2x3.2:0.9x3.8"),
                ("playhouse:lower", columns),
                ("playhouse:upper", "0.6:8:13:13.8:14:14.6:14.9"),
                ("playhouse:attic", "0.5:15:16"),
                ("playhouse:gable", "1:3:0.8:18.2:1:20:1.2"),
                ("playhouse:flanks", "2.8:4:7.6:11.4"),
                ("playhouse:left", "4:open:window;11:blank:blank"),
                ("playhouse:right", "4:open:window;20:door:window"),
            ]
        };
        let mut map = hamlet();
        let (whole, broken) = (
            measured("0.7:0:5.4:5.8:6:6.6:6.9"),
            // Capitals that start under the bases of their columns.
            measured("0.7:0:-1:5.8:6:6.6:6.9"),
        );
        map.rectangle(
            (-8.0, 2.0, 8.0, 44.0),
            &[&whole[..], &[("name", "Teatro")]].concat(),
        );
        map.rectangle(
            (40.0, 20.0, 60.0, 60.0),
            &[&broken[..], &[("name", "Rovina")]].concat(),
        );
        let import = map.import();
        let named = |name: &str| {
            let buildings = import.city.buildings().iter();
            let found: Vec<_> = buildings.filter(|b| b.name() == Some(name)).collect();
            assert_eq!(found.len(), 1, "{name}");
            found[0]
        };
        let theatre = named("Teatro");
        let house = theatre.playhouse().expect("measured");
        // Three bodies, the middle one wider: twelve corners, where the map
        // draws four, and as high as measured from the ground.
        assert_eq!(theatre.outline().points().len(), 12);
        assert!((theatre.eaves() - 15.5).abs() < 1e-3);
        assert!((house.depth() - 40.0).abs() < 1e-3);
        assert!(house.measures().towards.y < -0.99);
        // Measures that do not hold together leave the building as it was drawn.
        let ruin = named("Rovina");
        assert!(ruin.playhouse().is_none() && ruin.outline().points().len() == 4);
        assert_eq!(
            import.report.left_out["teatro con misure che non stanno insieme"].len(),
            1
        );
    }

    #[test]
    fn the_other_walls_are_like_the_front_only_where_somebody_says_so() {
        let tags = |pairs: &[(&str, &str)]| -> Tags {
            pairs
                .iter()
                .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
                .collect()
        };
        assert_eq!(sides_of(&tags(&[])), Sides::Unmeasured);
        assert_eq!(
            sides_of(&tags(&[("front:sides", "plain")])),
            Sides::Unmeasured
        );
        // Like the front, and no window anybody saw.
        assert_eq!(
            sides_of(&tags(&[("front:sides", "like")])),
            Sides::Like(Vec::new())
        );
        // Rows of windows at their pitch; `r`: round heads; an unreadable row is left out.
        let written = tags(&[
            ("front:sides", "like"),
            (
                "front:sides:windows",
                "1.2-3.4x1.1@4; 10.5-12.4x1.2@3.5 r; molte; 5-6x1",
            ),
        ]);
        let Sides::Like(rows) = sides_of(&written) else {
            panic!("sides like the front");
        };
        assert_eq!(rows.len(), 2);
        assert_eq!(
            rows[1],
            SideRow {
                sill: 10.5,
                lintel: 12.4,
                width: 1.2,
                pitch: 3.5,
                round: true
            }
        );
        assert!(!rows[0].round && (rows[0].pitch - 4.0).abs() < 1e-6);
    }

    #[test]
    fn a_loggia_is_read_from_what_is_written_and_a_piece_nobody_can_read_is_left_out() {
        let tags: Tags = [
            ("front:arcade", "6"),
            ("front:direction", "143"),
            ("front:floor", "1.0"),
            ("front:steps", "4"),
            ("front:stair", "along"),
            ("front:tread", "0.45"),
            ("front:arch", "pointed"),
            ("front:arch:rise", "2.6"),
            ("front:archivolt", "0.45"),
            ("front:springing", "3.55"),
            ("front:pier", "1.49"),
            ("front:corner", "2.55;2.9"),
            ("front:responds", "0.55:0.39:0.18"),
            ("front:thick", "1.0"),
            ("front:depth", "7.0"),
            ("front:cornice", "10.37"),
            (
                "front:polifore",
                "6.35:5:1.15:10.51:11.87:12.37:0.12; 14.63:6:1.15:10.51:11.87:12.37; due:luci; 9:2.5:1:1:1:1",
            ),
            ("front:stones", "17.7:13:0.46:0.33:0.25:2.80:2.79;18.54:tredici"),
            ("front:dentils", "20.05-20.34"),
            ("front:battlements", "17:20.9:22.42:1.43:0.6:0.45"),
        ]
        .into_iter()
        .map(|(key, value)| (key.to_owned(), value.to_owned()))
        .collect();
        let front = front_of(&tags).expect("a front");
        assert_eq!(front.arch, ArchShape::Pointed { rise: 2.6 });
        assert_eq!(front.stair, Stair::Along { tread: 0.45 });
        assert_eq!(front.corners, (2.55, 2.9));
        assert_eq!(
            front.order,
            Order::Responds(Respond {
                diameter: 0.55,
                plinth: 0.39,
                capital: 0.18
            })
        );
        // Two polifore can be read: one with its blind arch, one without.
        let lights: Vec<(u8, bool)> = front
            .polifore
            .iter()
            .map(|window| (window.lights, window.blind.is_some()))
            .collect();
        assert_eq!(lights, [(5, true), (6, false)]);
        assert_eq!(front.relief.archivolt, Some(0.45));
        assert_eq!(front.relief.stones.len(), 1);
        assert_eq!(front.relief.stones[0].count, 13);
        let Crown::Battlements(battlements) = front.relief.crown else {
            panic!("merlons were written");
        };
        assert_eq!(battlements.merlons, 17);
        assert_eq!(battlements.shape, Merlon::Swallowtail { notch: 0.45 });
        assert_eq!(battlements.dentils, Some((20.05, 20.34)));
        // One width for both ends, when one is written; the pier's, when none.
        let mut one = tags.clone();
        one.insert("front:corner".to_owned(), "3.1".to_owned());
        assert_eq!(front_of(&one).expect("a front").corners, (3.1, 3.1));
        one.remove("front:corner");
        assert_eq!(front_of(&one).expect("a front").corners, (1.49, 1.49));
    }

    #[test]
    fn the_relief_of_a_front_is_read_piece_by_piece_and_what_cannot_be_read_is_left_out() {
        let tags: Tags = [
            ("front:recess", "0.2;0.1"),
            ("front:eaves", "18.28x0.53"),
            ("front:vault", "groin"),
            ("front:ties", "yes"),
            ("front:rustic", "0.31"),
            ("front:column", "1.5-7.2x0.87"),
            ("front:niche", "10.6-12.6x1.05@39.93"),
            ("front:niche:canopy", "14.1"),
            ("front:downpipes", "12.18>12.9; 23.5;qui;34.89>là"),
            (
                "front:back",
                "portal@4.9:0-4.95x2.1;window@10.1:1.05-3.2x1.05;gate@1:0-2x1;door@15.2:0-3.95x2.6",
            ),
        ]
        .into_iter()
        .map(|(key, value)| (key.to_owned(), value.to_owned()))
        .collect();
        let relief = relief_of(&tags);
        assert_eq!(
            relief.crown,
            Crown::Cornice(Eaves {
                foot: 18.28,
                reach: 0.53
            })
        );
        assert_eq!(relief.ceiling, Ceiling::Vaults { tied: true });
        assert_eq!(relief.rustic, Some(0.31));
        let column = relief.column.expect("the column");
        assert_eq!(
            (column.foot, column.head, column.diameter),
            (1.5, 7.2, 0.87)
        );
        let niche = relief.niche.expect("the niche");
        assert_eq!((niche.axis, niche.sill, niche.head), (39.93, 10.6, 12.6));
        assert_eq!((niche.width, niche.canopy), (1.05, Some(14.1)));
        // A pipe and an opening nobody can read are left out; the others stay.
        let pipes: Vec<(f32, Option<f32>)> = relief
            .downpipes
            .iter()
            .map(|pipe| (pipe.at, pipe.foot))
            .collect();
        assert_eq!(pipes, vec![(12.18, Some(12.9)), (23.5, None)]);
        let kinds: Vec<Opening> = relief.back.iter().map(|opening| opening.kind).collect();
        assert_eq!(kinds, vec![Opening::Portal, Opening::Window, Opening::Door]);
        assert_eq!(relief.back[1].sill, 1.05);
        assert_eq!((relief.back[2].axis, relief.back[2].head), (15.2, 3.95));
        // Nothing written: a flat ceiling and nothing else.
        assert_eq!(relief_of(&Tags::new()), Relief::default());
    }

    #[test]
    fn a_small_town_becomes_a_city() {
        let mut map = hamlet();
        map.node((0.0, 5.0), &[("place", "town"), ("name", "Borgo")]);
        let tall = map.rectangle(
            (-10.0, 10.0, 10.0, 24.0),
            &[
                ("building", "apartments"),
                ("building:levels", "4"),
                ("building:colour", "#c8b090"),
            ],
        );
        map.rectangle(
            (-10.0, -40.0, 10.0, -12.0),
            &[
                ("building", "church"),
                ("name", "San Prova"),
                ("building:material", "brick"),
            ],
        );
        map.way(
            &[(0.0, -60.0), (0.0, 60.0)],
            &[],
            &[
                ("highway", "pedestrian"),
                ("surface", "sett"),
                ("name", "Corso"),
                ("width", "7"),
            ],
        );
        map.rectangle(
            (14.0, -30.0, 34.0, -8.0),
            &[
                ("place", "square"),
                ("name", "Piazza Grande"),
                ("surface", "paving_stones"),
            ],
        );
        map.way(
            &[(-30.0, 30.0), (30.0, 30.0)],
            &[],
            &[("highway", "footway")],
        );
        let import = map.import();
        let city = &import.city;
        assert_eq!(city.name(), "Borgo");
        assert_eq!(import.report.data_date, "oggi");
        assert_eq!(import.report.read, [1, 8, 0]);
        assert_eq!(city.buildings().len(), 4);

        let block = city
            .buildings()
            .iter()
            .find(|b| b.id() == ElementId::of(ElementSource::Way, tall))
            .expect("there");
        assert_eq!(
            (block.levels(), block.height_source()),
            (4, HeightSource::FromLevels)
        );
        assert_eq!(block.wall_colour().0, [200, 176, 144]);
        let church = city
            .buildings()
            .iter()
            .find(|b| b.name() == Some("San Prova"))
            .expect("there");
        assert_eq!(
            (church.kind(), church.finish()),
            (BuildingKind::Church, WallFinish::Brick)
        );
        assert_eq!(church.height_source(), HeightSource::Estimated);

        let corso = city
            .streets()
            .iter()
            .find(|s| s.name() == Some("Corso"))
            .expect("there");
        assert_eq!(
            (corso.kind(), corso.paving(), corso.width()),
            (StreetKind::Pedestrian, Paving::Sett, 7.0)
        );
        // A footway with no surface given is a pavement of slabs.
        assert!(
            city.streets()
                .iter()
                .any(|s| s.kind() == StreetKind::Footpath && s.paving() == Paving::Slabs)
        );
        assert!(
            city.areas()
                .iter()
                .any(|a| a.kind() == AreaKind::Square(Paving::Slabs)
                    && a.name() == Some("Piazza Grande"))
        );
        // Squares come first in the list of places, then churches.
        let names: Vec<&str> = city
            .places()
            .iter()
            .map(|place| place.name.as_str())
            .collect();
        assert_eq!(names, ["Piazza Grande", "San Prova"]);
        assert_eq!(city.places()[0].kind, PlaceKind::Square);
    }

    #[test]
    fn walls_open_at_their_gates_and_where_a_street_crosses() {
        let mut map = hamlet();
        let gate = map.node((20.0, -30.0), &[("barrier", "gate")]);
        // A wall 100 m long, crossed by a path at x = -20 and with a gate at x = 20.
        let wall = map.way(
            &[(-50.0, -30.0), (20.0, -30.0), (50.0, -30.0)],
            &[(1, gate)],
            &[("barrier", "wall"), ("height", "3")],
        );
        map.way(
            &[(-20.0, -50.0), (-20.0, 0.0)],
            &[],
            &[("highway", "path"), ("width", "2")],
        );
        let import = map.import();
        let pieces: Vec<&Barrier> = import
            .city
            .barriers()
            .iter()
            .filter(|b| b.id() == ElementId::of(ElementSource::Way, wall))
            .collect();
        assert_eq!(pieces.len(), 3);
        assert!(
            pieces
                .iter()
                .all(|piece| piece.kind() == BarrierKind::Wall && piece.height() == 3.0)
        );
        let mut lengths: Vec<f32> = pieces.iter().map(|piece| piece.line().length()).collect();
        lengths.sort_by(f32::total_cmp);
        // 100 m less a gap of 3 m for the path and one of 3.2 m for the gate.
        assert!(
            (lengths.iter().sum::<f32>() - 93.8).abs() < 0.1,
            "{lengths:?}"
        );
        assert!(
            (lengths[0] - 28.4).abs() < 0.1
                && (lengths[1] - 28.5).abs() < 0.1
                && (lengths[2] - 36.9).abs() < 0.1,
            "{lengths:?}"
        );
    }

    /// A hamlet with a pine and a plain tree, a row of lindens and a row
    /// whose trees are listed; and a survey that measures them and adds a
    /// plane, a cypress with a mad height, and four trees that cannot be.
    fn orchard() -> (Map, [u64; 2], String) {
        let mut map = hamlet();
        let pine = map.node(
            (0.0, -10.0),
            &[
                ("natural", "tree"),
                ("species", "Pinus pinea"),
                ("height", "17"),
            ],
        );
        let plain = map.node((30.0, -10.0), &[("natural", "tree")]);
        let row = map.way(
            &[(-70.0, -20.0), (-30.0, -20.0)],
            &[],
            &[("natural", "tree_row"), ("genus", "Tilia")],
        );
        let listed = map.way(
            &[(-70.0, -40.0), (-30.0, -40.0)],
            &[],
            &[("natural", "tree_row")],
        );
        let at = |x: f64, y: f64| {
            format!(
                r#""lat": {}, "lon": {}"#,
                44.06 + y * 0.01 / 1111.13,
                12.56 + x * 0.01 / 801.26
            )
        };
        let survey = format!(
            r#"{{
            "misure": {{
                "node/{pine}": {{"height": 12, "diameter_crown": 11.5}},
                "node/{plain}": {{"height": 9.5, "leaf_cycle": "evergreen"}},
                "way/{row}": {{"count": 5, "height": 13}},
                "way/{listed}": {{"trees": "listed"}}
            }},
            "alberi": [
                {{{}, "height": 21.5, "diameter_crown": 14, "form": "plane"}},
                {{{}, "height": 400, "form": "cypress"}},
                {{{}, "height": 8}},
                {{{}, "height": 8}},
                {{{}, "height": 8}},
                {{{}, "height": 8}}
            ]
        }}"#,
            at(50.0, -50.0),
            at(60.0, -50.0),
            // On the pine of the map, under a house, twice at the same place.
            at(0.5, -10.0),
            at(85.0, 85.0),
            at(60.0, -50.0),
            at(5000.0, 0.0),
        );
        (map, [pine, plain], survey)
    }

    #[test]
    fn a_tree_is_what_the_map_names_it_as_tall_as_measured_and_new_ones_come_from_the_survey() {
        use rimini_domain::tree::{Source, TreeForm};
        let (map, [pine, plain], survey) = orchard();
        let import = map.import_with_trees(&survey);
        let trees: Vec<_> = import
            .city
            .props()
            .iter()
            .filter_map(|prop| match prop.kind {
                PropKind::Tree(tree) => Some((prop.id, tree)),
                _ => None,
            })
            .collect();
        let of = |id: u64| {
            let id = ElementId::of(ElementSource::Node, id);
            trees
                .iter()
                .find(|(tree, _)| *tree == id)
                .expect("a tree")
                .1
        };
        // The map names the pine and says how tall: the survey adds the crown.
        let tree = of(pine);
        assert_eq!(
            (tree.form(), tree.height(), tree.crown()),
            (TreeForm::StonePine, 17.0, 11.5)
        );
        assert_eq!(
            (tree.height_source(), tree.crown_source()),
            (Source::Map, Source::Survey)
        );
        let tree = of(plain);
        assert_eq!(
            (tree.form(), tree.height(), tree.evergreen()),
            (TreeForm::HolmOak, 9.5, true)
        );
        // Five lindens were counted along the row, 13 m tall; the other row
        // has its trees in the list, and none is planted along it.
        let lindens: Vec<_> = trees
            .iter()
            .filter(|(_, tree)| tree.form() == TreeForm::Linden)
            .collect();
        assert_eq!(lindens.len(), 5);
        assert!(lindens.iter().all(|(_, tree)| tree.height() == 13.0));
        // Of the survey: the plane, and the cypress without its mad height.
        let count = import.report.trees;
        assert_eq!((count.mapped, count.in_rows, count.seen), (2, 5, 2));
        assert_eq!((count.left_out, count.bad_measures), (3, 1));
        assert_eq!(count.all(), trees.len());
        assert_eq!((count.with_height, count.with_form), (8, 9));
        let plane = trees
            .iter()
            .find(|(_, tree)| tree.form() == TreeForm::Plane)
            .expect("the plane of the survey");
        assert_eq!((plane.1.height(), plane.1.crown()), (21.5, 14.0));
        assert_eq!(plane.1.height_source(), Source::Survey);
        assert!(
            import
                .report
                .to_string()
                .contains("alberi: 9 (2 della mappa, 5 nei filari, 2 visti")
        );
        // The same file, the same trees.
        assert_eq!(import.city, map.import_with_trees(&survey).city);
    }

    #[test]
    fn trees_lamps_fountains_and_rows_of_trees_become_things_to_see() {
        let mut map = hamlet();
        map.node((0.0, -10.0), &[("natural", "tree")]);
        map.node((5.0, -10.0), &[("highway", "street_lamp")]);
        map.node((10.0, -10.0), &[("amenity", "bench")]);
        map.node((13.0, -10.0), &[("amenity", "waste_basket")]);
        let twin = [
            ("highway", "street_lamp"),
            ("lampione", "due bracci"),
            ("height", "6.3"),
            ("direction", "410"),
        ];
        map.node((6.0, -12.0), &twin);
        map.node((8.0, -12.0), &[("bollard:shape", "stone")]);
        // Inside a house: nobody would see it.
        map.node((85.0, 85.0), &[("natural", "tree")]);
        map.rectangle((20.0, -14.0, 24.0, -10.0), &[("amenity", "fountain")]);
        // Jets that spring from the ground of a square: nothing stands there.
        let jets = [("amenity", "fountain"), ("fountain", "splash_pad")];
        map.rectangle((26.0, -14.0, 30.0, -10.0), &jets);
        // 40 m of trees every 8 m: six of them.
        map.way(
            &[(-70.0, -20.0), (-30.0, -20.0)],
            &[],
            &[("natural", "tree_row")],
        );
        let city = map.import().city;
        let count = |kind: PropKind| city.props().iter().filter(|prop| prop.kind == kind).count();
        let trees = city
            .props()
            .iter()
            .filter(|prop| matches!(prop.kind, PropKind::Tree(_)))
            .count();
        let posts = (
            count(PropKind::TwinLamp(63, 50)),
            city.props()
                .iter()
                .filter(|prop| matches!(prop.kind, PropKind::Bollard(_)))
                .count(),
        );
        assert_eq!(posts, (1, 1));
        assert_eq!(
            (
                trees,
                count(PropKind::Lamp),
                count(PropKind::Bench),
                count(PropKind::Basket),
                count(PropKind::Fountain)
            ),
            (7, 1, 1, 1, 1)
        );
        let mut ids: Vec<ElementId> = city.props().iter().map(|prop| prop.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), city.props().len(), "every thing has its own id");
    }

    #[test]
    fn a_fountain_and_a_statue_somebody_measured_stand_as_monuments() {
        let fountain = [
            ("amenity", "fountain"),
            ("name", "Fontana"),
            ("fountain:sides", "12"),
            ("fountain:basins", "3.4:0.4:1.0;2.5:0.3:1.9"),
            ("fountain:drums", "9:1.0:2.9;round:0.4:3.4"),
            ("fountain:pinecone", "3.7:4.1:0.1:4.6:0.2"),
            ("fountain:spouts", "6:1.4"),
            ("fountain:bollards", "8:4.3:0.75:0.12"),
        ];
        let statue = [
            ("historic", "memorial"),
            ("name", "Monumento"),
            ("statue:pedestal", "4.7"),
            ("statue:plinth", "3.15:0.9"),
            ("statue:shaft", "1.9:0.56"),
            ("statue:cornice", "2.85:0.9"),
            ("statue:figure", "3.05"),
            ("statue:pose", "seated"),
            ("direction", "90"),
        ];
        let mut map = hamlet();
        map.rectangle((17.0, -15.0, 23.0, -9.0), &fountain);
        map.rectangle((38.5, -13.5, 41.5, -10.5), &statue);
        let import = map.import();
        let city = &import.city;
        let made = city.monuments().iter().find_map(|monument| match monument {
            Monument::Fountain(made) => Some(made),
            _ => None,
        });
        let made = made.expect("the fountain");
        assert_eq!(made.plan(), Plan::Sided(12));
        assert_eq!((made.basins().len(), made.drums().len()), (2, 2));
        assert_eq!(made.drums()[1].plan, Plan::Round);
        assert!((made.height() - 4.6).abs() < 1e-5);
        assert_eq!(made.spout_points().len(), 6);
        assert_eq!(made.bollard_points().len(), 8);
        // It is not a plain fountain as well.
        assert!(!city.props().iter().any(|p| p.kind == PropKind::Fountain));
        let figure = city.monuments().iter().find_map(|monument| match monument {
            Monument::Statue(made) => Some(made),
            _ => None,
        });
        let figure = figure.expect("the statue");
        // Each in the middle of its outline: twenty metres east of the fountain.
        let apart = figure.centre() - made.centre();
        assert!(apart.distance(Vec2::new(20.0, 0.0)) < 0.05, "{apart}");
        assert!(figure.towards().distance(Vec2::X) < 1e-4);
        assert_eq!(figure.pose(), Pose::Seated);
        assert!((figure.height() - 7.75).abs() < 1e-5);
        // Both have a name one can go to, and neither can be walked through.
        for name in ["Fontana", "Monumento"] {
            assert!(city.places().iter().any(|place| place.name == name));
        }
        // (On the rim of the basin and at the foot of the pedestal: walls stop, not what they hold.)
        assert!(!city.is_free(made.centre() + Vec2::X * 3.2, 0.3));
        assert!(!city.is_free(figure.centre() + Vec2::X * 1.4, 0.3));
        assert!(city.is_free(made.centre().midpoint(figure.centre()), 0.3));

        // A piece nobody can read: the fountain stays a plain one, the
        // statue is not there, and the report says so.
        let mut map = hamlet();
        let mut wrong = fountain;
        wrong[4] = ("fountain:drums", "9:1.0");
        map.rectangle((17.0, -15.0, 23.0, -9.0), &wrong);
        let mut wrong = statue;
        wrong[4] = ("statue:shaft", "wide");
        map.rectangle((38.5, -13.5, 41.5, -10.5), &wrong);
        let import = map.import();
        let standing =
            |monument: &Monument| matches!(monument, Monument::Fountain(_) | Monument::Statue(_));
        assert!(!import.city.monuments().iter().any(standing));
        let plain = |prop: &&Prop| prop.kind == PropKind::Fountain;
        assert_eq!(import.city.props().iter().filter(plain).count(), 1);
        let said: usize = import
            .report
            .left_out
            .iter()
            .filter(|(reason, _)| reason.starts_with("fontana o statua"))
            .map(|(_, elements)| elements.len())
            .sum();
        assert_eq!(said, 2);
    }

    #[test]
    fn a_shape_in_pieces_is_joined_and_keeps_its_courtyard() {
        let mut map = hamlet();
        let palace = map.relation(
            &[
                &[(-20.0, 30.0), (20.0, 30.0), (20.0, 70.0)],
                &[(-20.0, 30.0), (-20.0, 70.0), (20.0, 70.0)],
            ],
            &[&[
                (-8.0, 42.0),
                (8.0, 42.0),
                (8.0, 58.0),
                (-8.0, 58.0),
                (-8.0, 42.0),
            ]],
            &[
                ("type", "multipolygon"),
                ("building", "public"),
                ("name", "Palazzo"),
            ],
        );
        // A pond with an island, as two outers would be two ponds.
        map.relation(
            &[&[
                (-70.0, -60.0),
                (-40.0, -60.0),
                (-40.0, -40.0),
                (-70.0, -40.0),
                (-70.0, -60.0),
            ]],
            &[&[
                (-60.0, -55.0),
                (-50.0, -55.0),
                (-50.0, -45.0),
                (-60.0, -45.0),
                (-60.0, -55.0),
            ]],
            &[("type", "multipolygon"), ("natural", "water")],
        );
        // One that never closes is reported and left out.
        map.relation(
            &[&[(0.0, 0.0), (5.0, 0.0), (5.0, 5.0)]],
            &[],
            &[("type", "multipolygon"), ("leisure", "park")],
        );
        let import = map.import();
        let city = &import.city;
        let building = city
            .buildings()
            .iter()
            .find(|b| b.id() == ElementId::of(ElementSource::Relation, palace))
            .expect("there");
        assert_eq!(building.kind(), BuildingKind::Civic);
        assert_eq!(building.courtyards().len(), 1);
        assert!((building.outline().area() - 1600.0).abs() < 1.0);
        let pond = city
            .areas()
            .iter()
            .find(|a| a.kind() == AreaKind::Water)
            .expect("there");
        assert_eq!(pond.holes().len(), 1);
        assert_eq!(
            import.report.left_out["contorno che non si chiude"].len(),
            1
        );
    }

    /// A hamlet with a river and an old bridge over it, 44 m from south to
    /// north (the street on it is drawn northwards), with these tags more.
    fn bridge_with(tags: &[(&str, &str)]) -> Import {
        let mut map = hamlet();
        map.rectangle((-30.0, -100.0, 30.0, -60.0), &[("natural", "water")]);
        map.way(
            &[(0.0, -102.0), (0.0, -58.0)],
            &[],
            &[("highway", "pedestrian"), ("bridge", "yes")],
        );
        let mut all = vec![("man_made", "bridge"), ("historic", "yes"), ("width", "6")];
        all.extend_from_slice(tags);
        map.rectangle((-4.0, -102.0, 4.0, -58.0), &all);
        map.import()
    }

    fn the_bridge(import: &Import) -> &ArchBridge {
        import
            .city
            .monuments()
            .iter()
            .find_map(|monument| match monument {
                Monument::Bridge(bridge) => Some(bridge),
                _ => None,
            })
            .expect("a bridge")
    }

    #[test]
    fn the_arches_of_an_old_bridge_are_read_one_by_one_in_the_direction_given() {
        let measured = [
            ("bridge:direction", "180"),
            ("bridge:abutment", "3"),
            ("bridge:spans:width", "8;10;8"),
            ("bridge:piers:width", "4;4.5"),
            ("bridge:spans:crown", "2;2.2;2.5"),
            ("bridge:spans:rise", "4;4.2;3.5"),
            ("bridge:skew", "12"),
            ("bridge:parapet", "1.05x0.65"),
            ("bridge:parapet:raised", "14-24x1.45"),
            ("bridge:sidewalk", "0.6x0.25"),
            ("bridge:cornice", "0.65x1.05"),
            ("bridge:cornice:pitch", "0.92"),
            ("bridge:aedicules", "2.2x3.75"),
            ("bridge:aedicules:top", "1.45"),
            ("bridge:archivolt", "0.9"),
            ("bridge:cutwaters", "2.5x5.2"),
            ("bridge:cutwaters:side", "left"),
            ("bridge:parapet:paleness:right", "0.9;0.4"),
            ("bridge:parapet:broken:left", "15.5-19"),
            ("bridge:cutwaters:ruins", "2x4.2"),
        ];
        let import = bridge_with(&measured);
        let bridge = the_bridge(&import);
        // Read southwards: it begins at its northern end, though the street
        // on it is drawn the other way.
        assert!(bridge.from().y > bridge.to().y);
        assert_eq!(bridge.arches(), 3);
        assert!((bridge.width() - 6.0).abs() < 1e-3);
        let survey = bridge.survey().expect("measured");
        let places: Vec<(f32, f32)> = survey
            .openings()
            .iter()
            .map(|opening| (opening.start, opening.end))
            .collect();
        assert_eq!(places, [(3.0, 11.0), (15.0, 25.0), (29.5, 37.5)]);
        assert!((survey.openings()[2].springing() - 6.0).abs() < 1e-5);
        assert!((survey.shear() - 0.212_556_56).abs() < 1e-4);
        assert!((survey.parapet().height - 1.05).abs() < 1e-5);
        let raised = survey.raised().expect("slabs");
        assert!((raised.from - 14.0).abs() < 1e-5 && (raised.height - 1.45).abs() < 1e-5);
        assert!(survey.sidewalk().is_some() && survey.archivolt() == Some(0.9));
        assert!((survey.cornice().expect("a cornice").pitch - 0.92).abs() < 1e-5);
        assert!((survey.aedicule().expect("aedicules").top - 1.45).abs() < 1e-5);
        let cutwater = survey.cutwater().expect("cutwaters");
        assert!(cutwater.on_the_left && (cutwater.length - 2.5).abs() < 1e-5);
        assert_eq!(survey.paleness(false, 0.8), Some(0.4));
        assert_eq!(survey.paleness(true, 0.8), None);
        assert_eq!(survey.ruins(), [Ruin { pier: 2, top: 4.2 }]);
        let broken = survey.broken().expect("broken slabs");
        assert!(broken.on_the_left && broken.from == 15.5 && broken.to == 19.0);

        // Without a direction: as the street is drawn. Without measures:
        // arches all alike, as before.
        let plain = bridge_with(&[("bridge:spans", "3")]);
        let bridge = the_bridge(&plain);
        assert!(bridge.from().y < bridge.to().y);
        assert!(bridge.survey().is_none() && bridge.arches() == 3);
    }

    #[test]
    fn measures_that_do_not_fit_leave_the_bridge_as_it_was_and_are_reported() {
        // Arches 60 m long on a bridge of 44.
        let import = bridge_with(&[
            ("bridge:spans", "3"),
            ("bridge:spans:width", "20;20;20"),
            ("bridge:piers:width", "4;4"),
            ("bridge:spans:crown", "2;2;2"),
            ("bridge:spans:rise", "4;4;4"),
        ]);
        let bridge = the_bridge(&import);
        assert!(bridge.survey().is_none());
        assert_eq!(bridge.arches(), 3);
        assert_eq!(
            import.report.left_out["ponte con misure che non stanno insieme"].len(),
            1
        );
    }

    #[test]
    fn an_old_bridge_and_a_gate_become_monuments() {
        let mut map = hamlet();
        map.rectangle((-30.0, -100.0, 30.0, -60.0), &[("natural", "water")]);
        let deck = map.way(
            &[(0.0, -102.0), (0.0, -58.0)],
            &[],
            &[
                ("highway", "pedestrian"),
                ("bridge", "yes"),
                ("name", "Via del Ponte"),
            ],
        );
        map.rectangle(
            (-4.0, -102.0, 4.0, -58.0),
            &[
                ("man_made", "bridge"),
                ("historic", "yes"),
                ("name", "Ponte Vecchio"),
            ],
        );
        // A modern bridge has an outline too, but stays a street on a deck.
        let modern = map.way(
            &[(20.0, -102.0), (20.0, -58.0)],
            &[],
            &[("highway", "tertiary"), ("bridge", "yes")],
        );
        map.rectangle((16.0, -102.0, 24.0, -58.0), &[("man_made", "bridge")]);
        map.rectangle(
            (-8.0, 40.0, 8.0, 44.0),
            &[
                ("building", "yes"),
                ("historic", "city_gate"),
                ("name", "Porta"),
                ("height", "12"),
                ("maxwidth:physical", "6"),
            ],
        );
        let city = map.import().city;
        assert_eq!(city.monuments().len(), 2);
        let bridge = city
            .monuments()
            .iter()
            .find_map(|m| {
                if let Monument::Bridge(b) = m {
                    Some(b)
                } else {
                    None
                }
            })
            .expect("there");
        assert_eq!(bridge.name(), Some("Ponte Vecchio"));
        assert!((bridge.from().distance(bridge.to()) - 44.0).abs() < 0.05);
        assert!((bridge.width() - 8.0).abs() < 0.05);
        assert_eq!(bridge.arches(), 3);
        let arch = city
            .monuments()
            .iter()
            .find_map(|m| {
                if let Monument::Arch(a) = m {
                    Some(a)
                } else {
                    None
                }
            })
            .expect("there");
        assert!(
            (arch.width() - 16.0).abs() < 0.05
                && (arch.height() - 12.0).abs() < 1e-3
                && (arch.opening_width() - 6.0).abs() < 1e-3
        );
        // The gate is not also a house, and the street on the old bridge is not also a deck.
        assert_eq!(city.buildings().len(), 2);
        let on = |id: u64| {
            city.streets()
                .iter()
                .find(|s| s.id() == ElementId::of(ElementSource::Way, id))
                .expect("there")
                .is_bridge()
        };
        assert!(!on(deck) && on(modern));
        let names: Vec<&str> = city
            .places()
            .iter()
            .map(|place| place.name.as_str())
            .collect();
        assert_eq!(names, ["Ponte Vecchio", "Porta"]);
    }

    #[test]
    fn a_tower_with_its_measures_written_is_a_clock_tower() {
        let mut map = hamlet();
        let measured = [
            ("building", "yes"),
            ("man_made", "tower"),
            ("tower:type", "clock"),
            ("name", "Torre"),
            ("height", "23"),
            ("tower:base:height", "7"),
            ("tower:base:width", "9"),
            ("tower:belfry:height", "3.5"),
            ("roof:height", "2"),
            ("tower:dials", "2"),
            ("direction", "270"),
        ];
        map.rectangle((40.0, 40.0, 44.0, 44.0), &measured);
        // A tower nobody measured part by part stays a building.
        map.rectangle(
            (60.0, 40.0, 64.0, 44.0),
            &[
                ("building", "yes"),
                ("man_made", "tower"),
                ("tower:type", "bell_tower"),
                ("height", "20"),
            ],
        );
        let city = map.import().city;
        let towers: Vec<&ClockTower> = city
            .monuments()
            .iter()
            .filter_map(|monument| match monument {
                Monument::ClockTower(tower) => Some(tower),
                _ => None,
            })
            .collect();
        assert_eq!(towers.len(), 1);
        let tower = towers[0];
        assert!((tower.side() - 4.0).abs() < 0.01, "{}", tower.side());
        let levels = tower.levels();
        for (level, expected) in levels.iter().zip([7.0, 17.5, 21.0, 23.0]) {
            assert!((level - expected).abs() < 1e-3, "{levels:?}");
        }
        assert_eq!(tower.dials(), 2);
        assert!((tower.porch() - 9.0).abs() < 1e-4);
        // Bearing 270: the dials look west.
        assert!(tower.towards().distance(-Vec2::X) < 1e-4);
        assert!(city.building_at(tower.centre()).is_none());
        assert!(
            city.building_at(tower.centre() + Vec2::new(20.0, 0.0))
                .is_some()
        );
        assert!(city.places().iter().any(|place| place.name == "Torre"));
    }

    #[test]
    fn a_many_sided_building_under_a_dome_is_a_small_temple() {
        let mut map = hamlet();
        map.rectangle(
            (40.0, 40.0, 44.0, 44.0),
            &[
                ("building", "chapel"),
                ("name", "Tempietto"),
                ("building:shape", "octagon"),
                ("roof:shape", "dome"),
                ("height", "5.8"),
                ("roof:height", "1.8"),
                ("direction", "90"),
                ("roof:colour", "#a9b8a8"),
            ],
        );
        // Without a dome it is a chapel like any other.
        map.rectangle(
            (60.0, 40.0, 64.0, 44.0),
            &[
                ("building", "chapel"),
                ("building:shape", "octagon"),
                ("height", "5.8"),
            ],
        );
        let city = map.import().city;
        let temples: Vec<&Temple> = city
            .monuments()
            .iter()
            .filter_map(|monument| match monument {
                Monument::Temple(temple) => Some(temple),
                _ => None,
            })
            .collect();
        assert_eq!(temples.len(), 1);
        let temple = temples[0];
        assert_eq!(temple.sides(), 8);
        // An octagon that covers the 16 square metres of the outline.
        assert!(
            (temple.radius() - 2.378).abs() < 0.01,
            "{}",
            temple.radius()
        );
        assert!((temple.walls() - 4.0).abs() < 1e-4 && (temple.dome() - 1.8).abs() < 1e-4);
        // Bearing 90: the door looks east.
        assert!(temple.towards().distance(Vec2::X) < 1e-4);
        assert_eq!(temple.dome_colour(), Colour([0xa9, 0xb8, 0xa8]));
        // It is a monument with a name, not a building; its neighbour is one.
        assert!(city.building_at(temple.centre()).is_none());
        let neighbour = temple.centre() + Vec2::new(20.0, 0.0);
        assert!(city.building_at(neighbour).is_some());
        assert!(city.places().iter().any(|place| place.name == "Tempietto"));
    }

    #[test]
    fn a_gate_takes_its_measures_from_the_tags_and_stands_where_the_street_goes_through() {
        let mut map = hamlet();
        // The footprint is 30 m long because it includes the stumps of the
        // walls; the arch itself is 15 m wide and the street passes 5 m east
        // of the middle of the footprint.
        map.rectangle(
            (-15.0, 40.0, 15.0, 44.0),
            &[
                ("building", "yes"),
                ("historic", "city_gate"),
                ("name", "Arco"),
                ("width", "15"),
                ("height", "17.5"),
                ("maxwidth:physical", "8.8"),
                ("maxheight:physical", "10"),
            ],
        );
        map.way(
            &[(5.0, 20.0), (5.0, 60.0)],
            &[],
            &[("highway", "pedestrian")],
        );
        let city = map.import().city;
        let arch = city
            .monuments()
            .iter()
            .find_map(|m| {
                if let Monument::Arch(a) = m {
                    Some(a)
                } else {
                    None
                }
            })
            .expect("there");
        assert!((arch.width() - 15.0).abs() < 1e-3 && (arch.depth() - 4.0).abs() < 0.05);
        assert!(
            (arch.height() - 17.5).abs() < 1e-3
                && (arch.opening_width() - 8.8).abs() < 1e-3
                && (arch.opening_height() - 10.0).abs() < 1e-3
        );
        // 5 m east of the middle of the footprint, which is at x = 0.
        let footprint_middle = city
            .places()
            .iter()
            .find(|place| place.name == "Arco")
            .expect("there")
            .at;
        assert!(
            ((arch.centre() - footprint_middle).length() - 5.0).abs() < 0.1,
            "{}",
            arch.centre() - footprint_middle
        );
        // One walks through it along the street.
        assert!(city.is_free(arch.centre(), 0.3));
    }

    #[test]
    fn what_is_under_the_ground_or_indoors_is_left_out_and_said() {
        let mut map = hamlet();
        map.way(
            &[(-20.0, -20.0), (20.0, -20.0)],
            &[],
            &[("highway", "footway"), ("tunnel", "yes")],
        );
        map.way(
            &[(-20.0, -25.0), (20.0, -25.0)],
            &[],
            &[("highway", "footway"), ("layer", "-1")],
        );
        map.way(
            &[(-20.0, -30.0), (20.0, -30.0)],
            &[],
            &[("highway", "corridor"), ("indoor", "yes")],
        );
        map.way(
            &[(-20.0, -35.0), (20.0, -35.0)],
            &[],
            &[("highway", "footway"), ("level", "1")],
        );
        // A passage through a building is on the ground; a crossing is the street itself.
        map.way(
            &[(-20.0, -40.0), (20.0, -40.0)],
            &[],
            &[("highway", "footway"), ("tunnel", "building_passage")],
        );
        map.way(
            &[(0.0, -3.0), (0.0, 3.0)],
            &[],
            &[("highway", "footway"), ("footway", "crossing")],
        );
        map.rectangle(
            (0.0, 30.0, 10.0, 40.0),
            &[("building", "yes"), ("location", "underground")],
        );
        map.rectangle((20.0, 30.0, 24.0, 34.0), &[("building:part", "yes")]);
        let import = map.import();
        assert_eq!(import.city.streets().len(), 2);
        assert_eq!(import.city.buildings().len(), 2);
        assert_eq!(import.report.left_out["strada sotterranea"].len(), 2);
        assert_eq!(import.report.left_out["percorso al chiuso"].len(), 1);
        assert_eq!(import.report.left_out["sotterraneo"].len(), 1);
        assert_eq!(import.report.left_out_count(), 5);
        assert!(import.report.to_string().contains("lasciati fuori: 5"));
    }

    #[test]
    fn what_reaches_beyond_the_buildings_is_cut_at_the_edge() {
        let mut map = Map::default();
        // The houses span x = -60..60 and y = 10..22: the map ends 25 m beyond them.
        map.rectangle((-60.0, 10.0, -40.0, 22.0), &[("building", "yes")]);
        map.rectangle((40.0, 10.0, 60.0, 22.0), &[("building", "yes")]);
        map.way(
            &[(-500.0, 5.0), (500.0, 5.0)],
            &[],
            &[("highway", "secondary"), ("lanes", "2")],
        );
        map.rectangle((0.0, -500.0, 30.0, 0.0), &[("natural", "water")]);
        let city = map.import().city;
        let road = city
            .streets()
            .iter()
            .find(|s| s.kind() == StreetKind::Main)
            .expect("there");
        assert!(
            (road.line().length() - 170.0).abs() < 0.1,
            "{}",
            road.line().length()
        );
        assert!((road.width() - 8.1).abs() < 1e-3);
        let size = city.bounds().size();
        assert!(size.x < 260.0 && size.y < 160.0, "{size}");
        let water = city
            .areas()
            .iter()
            .find(|a| a.kind() == AreaKind::Water)
            .expect("there");
        assert!(water.outline().area() < 30.0 * 40.0);
    }

    #[test]
    fn walls_and_railings_are_made_as_their_tags_say() {
        let read = |kind: BarrierKind, words: &[(&str, &str)]| {
            let tags: Tags = words
                .iter()
                .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
                .collect();
            let mut report = Report::default();
            let make = made_of(&tags, kind, "way/1", &mut report);
            (make, report.left_out_count())
        };
        // Nothing said of it: a wall like any other.
        assert_eq!(read(BarrierKind::Wall, &[("barrier", "wall")]), (None, 0));
        let (parapet, _) = read(
            BarrierKind::Wall,
            &[
                ("material", "brick"),
                ("width", "0.8"),
                ("coping", "0.15"),
                ("height:end", "0.9 m"),
                ("colour", "#b9a585"),
            ],
        );
        let parapet = parapet.expect("a parapet");
        assert_eq!(parapet.masonry(), Masonry::Brick);
        assert_eq!(parapet.thickness(), Some(0.8));
        assert_eq!(parapet.coping(), Coping::Slab(0.15));
        assert_eq!(parapet.end_height(), Some(0.9));
        assert_eq!((parapet.worn(), parapet.growth()), (0.0, 0.0));
        let old = [
            ("material", "old_brick"),
            ("wall:worn", "0.16"),
            ("wall:growth", "2"),
        ];
        let old = read(BarrierKind::Wall, &old).0.expect("an old wall");
        assert_eq!(old.masonry(), Masonry::OldBrick);
        assert_eq!((old.worn(), old.growth()), (0.16, 2.0));
        let (railing, _) = read(BarrierKind::Fence, &[("fence_type", "railing")]);
        assert_eq!(
            railing.map(|make| make.railing()),
            Some(Railing::Posts(1.25))
        );
        // A wall five metres thick is a slip of the pen.
        // Of a hedge one can say how thick it is and which green.
        let (hedge, _) = read(BarrierKind::Hedge, &[("width", "0.8")]);
        assert_eq!(hedge.and_then(|make| make.thickness()), Some(0.8));
        assert_eq!(read(BarrierKind::Wall, &[("width", "5")]), (None, 1));
    }

    #[test]
    fn what_is_drawn_beside_the_map_is_in_the_city() {
        let mut map = Map::default();
        map.rectangle((0.0, 0.0, 20.0, 10.0), &[("building", "yes")]);
        let map = format!(r#"{{"elements":[{}]}}"#, map.elements.join(","));
        let plain = read(map.as_bytes(), None).expect("a city");
        let origin = plain.city.projection().origin();
        let (lat, lon) = (origin.lat(), origin.lon());
        let written = format!(
            r#"{{"nuovo/muretto": {{"barrier": "wall", "height": 1.2, "width": 0.8,
                "punti": [[{lat}, {lon}], [{lat}, {}]]}},
                "nuovo/altrove": {{"highway": "street_lamp", "punti": [[10.0, 10.0]]}}}}"#,
            lon + 0.000_05
        );
        let drawn = read(map.as_bytes(), Some(written.as_bytes())).expect("a city");
        assert_eq!(drawn.report.drawn, (0, 1));
        let walls = |import: &Import| import.city.barriers().len();
        assert_eq!(walls(&drawn), walls(&plain) + 1);
        assert_eq!(drawn.city.props().len(), plain.city.props().len());
    }

    #[test]
    fn corrections_say_what_the_map_does_not() {
        let map = hamlet();
        let text = format!(r#"{{"elements":[{}]}}"#, map.elements.join(","));
        let plain = read(text.as_bytes(), None).expect("a city");
        assert_eq!(plain.report.corrections, 0);
        assert!(
            plain
                .city
                .buildings()
                .iter()
                .all(|b| b.height_source() == HeightSource::Estimated)
        );
        let corrections = br#"{"_nota": "prova", "way/1": {"building:levels": 5, "building:material": "stone"}, "way/999": {"height": 3}}"#;
        let fixed = read(text.as_bytes(), Some(corrections)).expect("a city");
        assert_eq!(fixed.report.corrections, 1);
        let house = fixed
            .city
            .buildings()
            .iter()
            .find(|b| b.id() == ElementId(1))
            .expect("there");
        assert_eq!(
            (house.levels(), house.height_source(), house.finish()),
            (5, HeightSource::FromLevels, WallFinish::Stone)
        );
    }

    #[test]
    fn heights_measured_from_the_air_fill_in_where_nothing_else_says() {
        let mut map = hamlet();
        let told = map.rectangle(
            (0.0, 40.0, 12.0, 52.0),
            &[("building", "yes"), ("height", "7")],
        );
        let fixed = map.rectangle((30.0, 40.0, 42.0, 52.0), &[("building", "yes")]);
        let text = format!(r#"{{"elements":[{}]}}"#, map.elements.join(","));
        let measures = format!(
            r#"{{"modelli": [{{"cella_m": 1.0}}], "edifici": {{
                "way/1": {{"celle": 100, "modello": 0, "p50": 9.5, "p90": 12.0}},
                "way/2": {{"celle": 100, "modello": 0, "p50": 14.9, "p90": 15.0}},
                "way/{told}": {{"celle": 144, "modello": 0, "p50": 20.0, "p90": 20.2}},
                "way/{fixed}": {{"celle": 144, "modello": 0, "p50": 20.0, "p90": 20.2}},
                "way/999": {{"celle": 100, "modello": 0, "p50": 9.0, "p90": 9.5}}
            }}}}"#
        );
        let corrections = format!(r#"{{"way/{fixed}": {{"height": 30, "roof:shape": "gabled"}}}}"#);
        let seen = crate::read_with(
            text.as_bytes(),
            crate::Known {
                corrections: Some(corrections.as_bytes()),
                measures: Some(measures.as_bytes()),
                ..crate::Known::default()
            },
        )
        .expect("a city");
        // Two buildings had nothing written about their height; one had the map, one a correction.
        assert_eq!(seen.report.measured, 2);
        let building = |id: u64| {
            seen.city
                .buildings()
                .iter()
                .find(|b| b.id() == ElementId(id))
                .expect("there")
        };

        // A pitched roof: the measure is its top, the eaves are lower.
        let pitched = building(1);
        assert_eq!(pitched.height_source(), HeightSource::Measured);
        assert!(
            pitched.eaves() < 12.0 && pitched.eaves() >= 12.0 * 0.6 - 1e-3,
            "{}",
            pitched.eaves()
        );
        // A flat roof: the measure is the eaves.
        let flat = building(2);
        assert_eq!(
            (flat.height_source(), flat.roof()),
            (HeightSource::Measured, Some(RoofShape::Flat))
        );
        assert!((flat.eaves() - 15.0).abs() < 1e-3, "{}", flat.eaves());
        // The map knew: 7 metres, and the survey does not flatten its roof.
        let kept = building(told);
        assert!(
            kept.eaves() <= 7.0 && kept.roof() != Some(RoofShape::Flat),
            "{} {:?}",
            kept.eaves(),
            kept.roof()
        );
        // A correction knew better than the aeroplane.
        let corrected = building(fixed);
        assert!(
            corrected.eaves() > 20.2
                && corrected.eaves() <= 30.0
                && corrected.roof() == Some(RoofShape::Gabled),
            "{}",
            corrected.eaves()
        );

        // Without measures, as before.
        assert_eq!(
            read(text.as_bytes(), None).expect("a city").report.measured,
            0
        );
    }

    #[test]
    fn a_roof_is_what_the_picture_from_the_air_shows_unless_the_map_says() {
        const GREY: [u8; 3] = [150, 150, 148];
        const CLAY: [u8; 3] = [170, 120, 95];
        // Black and white at the ends keep the colours as they are; west of
        // the origin the town is grey from above, east of it clay red.
        let photo = Photo::painted(
            [12.56, 44.07, 12.58, 44.05],
            4,
            vec![[0; 3], GREY, CLAY, [255; 3]],
        );
        let projection = Projection::around(LatLon::new(44.06, 12.57).expect("a place"));
        let (nothing_measured, nobody_described) = (HashSet::new(), Houses::default());
        let survey = Survey {
            air: Air {
                photo: Some(&photo),
                ..Air::default()
            },
            projection: &projection,
            from_the_air: &nothing_measured,
            passages: &[],
            houses: &nobody_described,
            roofs: &SeenRoofs::default(),
            on_roofs: &OnRoofs::default(),
            shores: &crate::shores::Shores::default(),
        };
        let building = |x: f32, kind| {
            let outline = [(-5.0, -5.0), (5.0, -5.0), (5.0, 5.0), (-5.0, 5.0)]
                .map(|(dx, dy)| Vec2::new(x + dx, dy));
            BuildingSpec::new(ElementId::of(ElementSource::Way, 1), outline.to_vec(), kind)
        };

        // Tiles: the colour, and the roof stays what a house has.
        let mut red = building(50.0, BuildingKind::House);
        assert_eq!(look_from_above(&mut red, &survey), Some(Covering::Tiles));
        assert_eq!((red.roof, red.roof_colour), (None, Some(Colour(CLAY))));
        // No tiles on a house: a terrace of the colour seen.
        let mut grey = building(-50.0, BuildingKind::House);
        assert_eq!(look_from_above(&mut grey, &survey), Some(Covering::Other));
        assert_eq!(
            (grey.roof, grey.roof_colour),
            (Some(RoofShape::Flat), Some(Colour(GREY)))
        );
        // Slopes somebody measured under something grey are no terrace.
        let ridged = rimini_domain::roof::RoofSurvey::new(rimini_domain::roof::RoofForm::Ridged {
            ridge: Vec2::X,
            offset: 0.0,
            pitch: 0.3,
        })
        .ok();
        let mut shed = building(-50.0, BuildingKind::House);
        shed.roof_survey = ridged;
        assert_eq!(look_from_above(&mut shed, &survey), Some(Covering::Other));
        assert_eq!((shed.roof, shed.roof_survey), (None, ridged));
        // And a terrace the heights found where the picture shows tiles is
        // no terrace: several small roofs nobody could tell apart.
        let level = rimini_domain::roof::RoofSurvey::new(rimini_domain::roof::RoofForm::Level).ok();
        let mut tiled = building(50.0, BuildingKind::House);
        tiled.roof_survey = level;
        assert_eq!(look_from_above(&mut tiled, &survey), Some(Covering::Tiles));
        assert_eq!((tiled.roof, tiled.roof_survey), (None, None));
        let mut terrace = building(-50.0, BuildingKind::House);
        terrace.roof_survey = level;
        assert_eq!(
            look_from_above(&mut terrace, &survey),
            Some(Covering::Other)
        );
        assert_eq!(terrace.roof_survey, level);
        // A church under lead keeps the roof of a church.
        let mut church = building(-50.0, BuildingKind::Church);
        assert_eq!(look_from_above(&mut church, &survey), Some(Covering::Other));
        assert_eq!(
            (church.roof, church.roof_colour),
            (None, Some(Colour(GREY)))
        );
        // The map says the shape: the picture adds the colour alone.
        let mut gabled = building(-50.0, BuildingKind::House);
        gabled.roof = Some(RoofShape::Gabled);
        assert_eq!(look_from_above(&mut gabled, &survey), Some(Covering::Other));
        assert_eq!(gabled.roof, Some(RoofShape::Gabled));
        // The map says the colour: nobody looks.
        let mut painted = building(-50.0, BuildingKind::House);
        painted.roof_colour = Some(Colour([1, 2, 3]));
        assert_eq!(look_from_above(&mut painted, &survey), None);
        assert_eq!(
            (painted.roof, painted.roof_colour),
            (None, Some(Colour([1, 2, 3])))
        );
        // No picture, or a building it does not reach: nothing is known.
        let mut far = building(5000.0, BuildingKind::House);
        assert_eq!(look_from_above(&mut far, &survey), None);
        let blind = Survey {
            air: Air::default(),
            ..survey
        };
        let mut unseen = building(50.0, BuildingKind::House);
        assert_eq!(look_from_above(&mut unseen, &blind), None);
        assert_eq!((unseen.roof, unseen.roof_colour), (None, None));
    }

    #[test]
    fn a_level_top_is_a_terrace_unless_somebody_knows_better() {
        let house = || {
            let ring = [(0.0, 0.0), (6.0, 0.0), (6.0, 9.0), (0.0, 9.0)]
                .map(|(x, y)| Vec2::new(x, y))
                .to_vec();
            BuildingSpec::new(
                ElementId::of(ElementSource::Way, 1),
                ring,
                BuildingKind::House,
            )
        };
        let shape = |mut spec: BuildingSpec, level, seen| {
            level_top(&mut spec, level, seen);
            spec.roof
        };
        // Nobody looked, or the picture shows no tiles: the heights are believed.
        assert_eq!(shape(house(), true, None), Some(RoofShape::Flat));
        assert_eq!(
            shape(house(), true, Some(Covering::Other)),
            Some(RoofShape::Flat)
        );
        assert_eq!(shape(house(), false, None), None);
        // Tiles: slopes too slight to be told, not a terrace.
        assert_eq!(shape(house(), true, Some(Covering::Tiles)), None);
        // A shape the map writes, or slopes measured on the roof, stay.
        let mut written = house();
        written.roof = Some(RoofShape::Hipped);
        assert_eq!(shape(written, true, None), Some(RoofShape::Hipped));
        let mut measured = house();
        measured.roof_survey =
            rimini_domain::roof::RoofSurvey::new(rimini_domain::roof::RoofForm::Hipped {
                pitch: 0.3,
            })
            .ok();
        assert_eq!(shape(measured, true, None), None);
    }

    #[test]
    fn a_portico_opens_the_ground_floor_and_stands_on_piers_along_its_open_side() {
        let portico = |side: &[(&'static str, &'static str)]| {
            let mut map = Map::default();
            // A house thirty metres long; the path runs under it, 1.3 m from its south front.
            map.rectangle(
                (-15.0, -5.0, 15.0, 5.0),
                &[("building", "yes"), ("height", "12")],
            );
            let mut tags = vec![("highway", "path"), ("covered", "colonnade")];
            tags.extend_from_slice(side);
            map.way(&[(-15.0, -3.7), (15.0, -3.7)], &[], &tags);
            map.import()
        };
        // Walking east, the open side is on the right: south.
        let import = portico(&[("colonnade:right", "open")]);
        let city = &import.city;
        assert_eq!(import.report.opened, 1);
        // The floors over the portico begin as high as porticoes are, and one walks under them.
        let over: Vec<_> = city
            .buildings()
            .iter()
            .filter(|piece| piece.base() > 0.0)
            .collect();
        assert_eq!(over.len(), 1);
        assert!((over[0].base() - PORTICO).abs() < 1e-4);
        assert!(city.is_free(Vec2::new(1.8, -3.7), 0.3));
        assert!(
            !city.is_free(Vec2::new(1.8, 0.0), 0.3),
            "the house behind is still there"
        );
        // The piers: a row just inside the south front, some three and a half metres apart.
        let mut piers: Vec<Vec2> = city
            .props()
            .iter()
            .filter(|prop| matches!(prop.kind, PropKind::Pillar(_)))
            .map(|prop| prop.at)
            .collect();
        piers.sort_by(|a, b| a.x.total_cmp(&b.x));
        assert!((7..=9).contains(&piers.len()), "{} piers", piers.len());
        assert!(
            piers.iter().all(|pier| (-4.85..-4.5).contains(&pier.y)),
            "{piers:?}"
        );
        for pair in piers.windows(2) {
            assert!((pair[1].x - pair[0].x - 3.75).abs() < 0.01, "{piers:?}");
        }
        assert!(!city.is_free(piers[3], 0.3), "one walks around a pier");
        // Where the map does not say which side is open, the piers stand on
        // the side whose wall the portico takes away, and only there.
        let unsaid = portico(&[]);
        assert_eq!(unsaid.report.opened, 1);
        let piers = pillars(&unsaid);
        assert!((7..=9).contains(&piers.len()), "{} piers", piers.len());
        assert!(
            piers.iter().all(|pier| (-4.85..-4.5).contains(&pier.y)),
            "{piers:?}"
        );
    }

    #[test]
    fn a_portico_goes_with_a_front_that_steps_out_into_the_street() {
        let mut map = Map::default();
        // The eastern half of the front stands two metres and a half before
        // the other; the path under it goes straight on.
        map.closed(
            &[
                (-15.0, 5.0),
                (-15.0, -5.0),
                (0.0, -5.0),
                (0.0, -7.5),
                (15.0, -7.5),
                (15.0, 5.0),
            ],
            &[("building", "yes"), ("height", "12")],
        );
        let tags = [
            ("highway", "path"),
            ("covered", "colonnade"),
            ("colonnade:right", "open"),
        ];
        map.way(&[(-15.0, -3.7), (15.0, -3.7)], &[], &tags);
        let import = map.import();
        let city = &import.city;
        // The plan has its origin in the middle of what is drawn: here the
        // front that stands out is told by where it is.
        let lowest = |piece: &Building| {
            let points = piece.outline().points().iter();
            points.map(|point| point.y).fold(f32::INFINITY, f32::min)
        };
        let out = city
            .buildings()
            .iter()
            .map(lowest)
            .fold(f32::INFINITY, f32::min);
        let there = |x: f32, y: f32| Vec2::new(x, y + 7.5 + out);
        // From the path to the street nothing is left on the ground: no
        // strip of closed house before the portico, not even at the corner.
        for (x, y) in [
            (-7.0, -4.4),
            (0.1, -7.3),
            (3.6, -6.0),
            (9.1, -6.9),
            (14.7, -6.5),
        ] {
            let at = there(x, y);
            let over = city
                .building_at(at)
                .unwrap_or_else(|| panic!("nothing above {at}"));
            assert!(
                (over.base() - PORTICO).abs() < 1e-4,
                "{at}: {}",
                over.base()
            );
        }
        // The house behind is still there, all along.
        for x in [-7.0, 9.0] {
            assert!(!city.is_free(there(x, 0.0), 0.3));
        }
        // One comes in from the street between two piers.
        assert!(city.is_free(there(9.4, -7.2), 0.3));
        // Each pier stands just inside its own stretch of front, square with it.
        let piers = pillars(&import);
        assert!((7..=9).contains(&piers.len()), "{} piers", piers.len());
        for pier in &piers {
            let front = there(0.0, if pier.x < 0.0 { -5.0 } else { -7.5 });
            let inside = pier.y - front.y;
            assert!((0.15..0.5).contains(&inside), "{piers:?}");
        }
        let square = |prop: &Prop| matches!(prop.kind, PropKind::Pillar(90));
        assert_eq!(
            city.props().iter().filter(|prop| square(prop)).count(),
            piers.len()
        );
    }

    fn pillars(import: &Import) -> Vec<Vec2> {
        let props = import.city.props().iter();
        props
            .filter(|prop| matches!(prop.kind, PropKind::Pillar(_)))
            .map(|prop| prop.at)
            .collect()
    }

    #[test]
    fn a_passage_along_a_front_leaves_the_floors_above_on_piers() {
        let through = |line: &[(f64, f64)]| {
            let mut map = Map::default();
            map.rectangle(
                (-15.0, -5.0, 15.0, 5.0),
                &[("building", "yes"), ("height", "12")],
            );
            let tags = [("highway", "footway"), ("tunnel", "building_passage")];
            map.way(line, &[], &tags);
            map.import()
        };
        // The map draws the path under the front, says it is a passage and
        // no more: the wall over the street goes, and something must hold
        // what is above it.
        let along = through(&[(-15.0, -4.2), (15.0, -4.2)]);
        assert_eq!(along.report.opened, 1);
        let piers = pillars(&along);
        assert!((7..=9).contains(&piers.len()), "{} piers", piers.len());
        assert!(
            piers.iter().all(|pier| (-4.85..-4.5).contains(&pier.y)),
            "{piers:?}"
        );
        // One walks behind them.
        assert!(along.city.is_free(Vec2::new(1.8, -4.0), 0.3));
        // A lane that crosses the house, straight or askew, has two walls.
        for lane in [
            [(0.0, -5.0), (0.0, 5.0)],
            [(-4.0, -5.0), (4.0, 5.0)],
            [(-15.0, 0.0), (15.0, 0.0)],
        ] {
            let across = through(&lane);
            assert_eq!(across.report.opened, 1);
            assert!(pillars(&across).is_empty(), "{lane:?}");
        }
    }

    #[test]
    fn a_lane_through_a_building_can_be_walked() {
        let mut map = Map::default();
        // A house twenty metres long across a lane that goes through it.
        map.rectangle(
            (-10.0, -5.0, 10.0, 5.0),
            &[("building", "yes"), ("height", "9")],
        );
        map.way(&[(0.0, -20.0), (0.0, -5.0)], &[], &[("highway", "footway")]);
        map.way(
            &[(0.0, -5.0), (0.0, 5.0)],
            &[],
            &[
                ("highway", "footway"),
                ("tunnel", "building_passage"),
                ("maxheight", "2.8"),
            ],
        );
        map.way(&[(0.0, 5.0), (0.0, 20.0)], &[], &[("highway", "footway")]);
        let import = map.import();
        let city = &import.city;
        assert_eq!(import.report.opened, 1);
        assert!(
            import
                .report
                .to_string()
                .contains("edifici aperti da un passaggio: 1")
        );
        // Two pieces on the ground and the room over the lane, 2.8 m up.
        assert_eq!(city.buildings().len(), 3);
        let over: Vec<_> = city
            .buildings()
            .iter()
            .filter(|piece| piece.base() > 0.0)
            .collect();
        assert_eq!(over.len(), 1);
        assert!((over[0].base() - 2.8).abs() < 1e-4);
        // One walks through, and not through the walls beside the lane.
        let at = |x: f64, y: f64| {
            let point = city.projection().to_plan(
                LatLon::new(44.06 + y * 0.01 / 1111.13, 12.56 + x * 0.01 / 801.26)
                    .expect("a place"),
            );
            city.is_free(point, 0.3)
        };
        for north in [-8.0, -4.0, 0.0, 4.0, 8.0] {
            assert!(at(0.0, north), "the lane at {north}");
        }
        assert!(!at(-5.0, 0.0) && !at(5.0, 0.0));
    }

    #[test]
    fn a_tunnel_that_is_a_vault_is_a_street_on_the_ground() {
        let mut map = Map::default();
        // A lane from south to north through a gatehouse: the map calls the
        // stretch under it a tunnel.
        let (south, north) = (map.node((0.0, -5.0), &[]), map.node((0.0, 5.0), &[]));
        map.rectangle(
            (-10.0, -5.0, 10.0, 5.0),
            &[("building", "yes"), ("height", "9")],
        );
        map.way(
            &[(0.0, -30.0), (0.0, -5.0)],
            &[(1, south)],
            &[("highway", "footway")],
        );
        let vault = map.way(
            &[(0.0, -5.0), (0.0, 5.0)],
            &[(0, south), (1, north)],
            &[("highway", "footway"), ("tunnel", "yes"), ("layer", "-1")],
        );
        map.way(
            &[(0.0, 5.0), (0.0, 30.0)],
            &[(0, north)],
            &[("highway", "footway")],
        );
        // A subway: as short, but stairs lead down to it at one end, and
        // the other joins nothing.
        let down = map.node((25.0, -5.0), &[]);
        map.way(
            &[(25.0, -12.0), (25.0, -5.0)],
            &[(1, down)],
            &[("highway", "steps")],
        );
        map.way(
            &[(25.0, -5.0), (25.0, 5.0)],
            &[(0, down)],
            &[("highway", "footway"), ("tunnel", "yes"), ("layer", "-1")],
        );
        // A tunnel longer than any vault is a tunnel, wherever it ends.
        let (west, east) = (map.node((-20.0, -20.0), &[]), map.node((20.0, -20.0), &[]));
        map.way(
            &[(-30.0, -20.0), (-20.0, -20.0)],
            &[(1, west)],
            &[("highway", "footway")],
        );
        map.way(
            &[(-20.0, -20.0), (20.0, -20.0)],
            &[(0, west), (1, east)],
            &[("highway", "footway"), ("tunnel", "yes")],
        );
        map.way(
            &[(20.0, -20.0), (30.0, -20.0)],
            &[(0, east)],
            &[("highway", "footway")],
        );
        let import = map.import();
        let city = &import.city;
        // The vault is a street, the two tunnels are not.
        assert_eq!(city.streets().len(), 6);
        assert!(
            city.streets()
                .iter()
                .any(|street| street.id().number() == vault)
        );
        assert_eq!(import.report.left_out["strada sotterranea"].len(), 2);
        // And the gatehouse is open over it.
        assert_eq!(import.report.opened, 1);
        assert_eq!(city.buildings().len(), 3);
    }

    #[test]
    fn rings_and_bodies_have_ids_of_their_own() {
        let relation = ElementId::of(ElementSource::Relation, 2_970_661);
        assert_eq!(ring_id(2_970_661, 0), relation);
        let mut seen = HashSet::new();
        for parent in [
            ElementId::of(ElementSource::Way, 2_970_661),
            relation,
            ring_id(2_970_661, 1),
            ring_id(2_970_661, 2),
            ring_id(2_970_662, 1),
        ] {
            assert!(seen.insert(parent), "{parent:?}");
            for index in 0..40 {
                let body = body_id(parent, index);
                assert_eq!(body.source(), ElementSource::Derived);
                assert!(seen.insert(body), "{parent:?} body {index}");
            }
        }
        // A tree of a row (way number times 1024, plus its place) is none of them.
        for way in [1_u64, 2_970_661, 1_600_000_000] {
            let tree = ElementId::of(ElementSource::Derived, way * 1024 + 3);
            assert!(seen.insert(tree), "{tree:?}");
        }
    }

    #[test]
    fn a_map_without_buildings_is_not_a_city() {
        let mut map = Map::default();
        map.way(
            &[(-80.0, 0.0), (80.0, 0.0)],
            &[],
            &[("highway", "residential")],
        );
        let text = format!(r#"{{"elements":[{}]}}"#, map.elements.join(","));
        assert!(matches!(
            read(text.as_bytes(), None),
            Err(ImportError::NoBuildings)
        ));
        assert!(matches!(read(b"{}", None), Err(ImportError::NoBuildings)));
    }

    /// What changes the tags of the gate of the tests before it is read.
    type Change<'a> = &'a dyn Fn(&mut Vec<(&'static str, String)>);

    /// The tags of the Arch of Augustus on a gate whose footprint the map
    /// draws eight metres south of where it stands (and two west).
    fn measured_gate(change: Change) -> Import {
        let measured = [
            ("building", "yes"),
            ("historic", "city_gate"),
            ("name", "Arco"),
            ("direction", "180"),
            ("arch:depth", "4.1"),
            ("width", "15.2"),
            ("height", "17.2"),
            ("maxwidth:physical", "8.84"),
            ("maxheight:physical", "10.0"),
            ("arch:podium", "1.65:0.5:0.3"),
            ("arch:columns", "5.95:0.92:0.45:1.2:12"),
            ("arch:entablature", "11.6:12.2:12.75:13.25:0.55"),
            ("arch:pediment", "4.8:14.85"),
            ("arch:shields", "4.7:10.87:0.52"),
            ("arch:archivolt", "0.65"),
            ("arch:keystone", "0.7:1.0"),
            ("arch:impost", "5.6:0.3"),
            ("arch:crown", "9.8:14.55:0.9:0.7"),
            ("arch:battlements", "7:18.63:1.21:0.38"),
            ("arch:outer", "15.1:whole"),
            (
                "arch:outer:slabs",
                "-3.4:0.5:16.45:16.93;3.2:5.45:15.25:15.7",
            ),
            ("arch:inner", "9.7:8.2"),
            ("arch:wall:right", "1.0:1.1:1.8@9.7,1.0@8.07,2.5@9.5"),
            ("arch:wall:left", "1.0:1.1:0.8@9.1,2.2@8.0,2.0@9.2"),
            ("arch:wall:left:arch", "0.8:4.3:2.45:3.14"),
            ("arch:wall:left:ruin", "3.1:6.2"),
            ("arch:remains", "7.7:8.9:0.5:5.0:0.7"),
        ];
        let mut tags: Vec<(&'static str, String)> = measured
            .iter()
            .map(|(key, value)| (*key, (*value).to_owned()))
            .collect();
        let position = format!(
            "{};{}",
            44.06 + 50.0 * 0.01 / 1111.13,
            12.56 + 2.0 * 0.01 / 801.26
        );
        tags.push(("arch:position", position));
        change(&mut tags);
        let tags: Vec<(&str, &str)> = tags
            .iter()
            .map(|(key, value)| (*key, value.as_str()))
            .collect();
        let mut map = hamlet();
        map.rectangle((-15.0, 40.0, 15.0, 44.0), &tags);
        map.import()
    }

    /// The gate of an import, and how far it stands from the middle of the
    /// footprint the map draws.
    fn gate_of(import: &Import) -> (Arch, Vec2) {
        let arch = import
            .city
            .monuments()
            .iter()
            .find_map(|monument| match monument {
                Monument::Arch(arch) => Some(arch.clone()),
                _ => None,
            })
            .expect("the gate");
        let footprint = import
            .city
            .places()
            .iter()
            .find(|place| place.name == "Arco")
            .expect("a place")
            .at;
        let off = arch.centre() - footprint;
        (arch, off)
    }

    #[test]
    fn a_gate_somebody_measured_stands_where_it_was_measured_with_what_is_left_of_it() {
        use rimini_domain::gate::Order;

        let import = measured_gate(&|_| {});
        let (arch, off) = gate_of(&import);
        let survey = arch.survey().expect("measured");
        // Eight metres north of the middle of its footprint and two east,
        // its outer face looking south: the wall runs east, to the right of
        // who looks at that face, and one walks through it northwards.
        assert!(off.distance(Vec2::new(2.0, 8.0)) < 0.1, "{off}");
        assert!(arch.across().distance(Vec2::X) < 1e-4);
        assert!(arch.through().distance(Vec2::Y) < 1e-4);
        assert!((arch.depth() - 4.1).abs() < 1e-4 && (arch.width() - 15.2).abs() < 1e-4);
        // What is left of each face, the merlons, the stumps, the remains.
        assert_eq!(survey.outer().order, Order::Whole);
        assert_eq!(survey.inner().order, Order::Broken(8.2));
        assert_eq!(
            (survey.outer().slabs.len(), survey.inner().slabs.len()),
            (2, 0)
        );
        assert_eq!((survey.crown().merlons, survey.columns().flutes), (7, 12));
        assert_eq!((survey.stumps().len(), survey.remains().len()), (2, 1));
        let left = survey
            .stumps()
            .iter()
            .find(|stump| !stump.on_the_right)
            .expect("the left one");
        assert!(left.arch.is_some() && left.ruin == Some((3.1, 6.2)) && left.steps.len() == 3);
        // One walks under the arch, not into a pier, a stump or a remain
        // (what stops is their faces).
        let city = &import.city;
        let at = |across: f32, inwards: f32| {
            arch.centre() + arch.across() * across + arch.through() * inwards
        };
        assert!(city.is_free(at(0.0, 0.0), 0.3) && city.is_free(at(3.5, 0.0), 0.3));
        assert!(!city.is_free(at(6.0, 1.9), 0.3), "a pier");
        assert!(!city.is_free(at(10.0, -0.9), 0.3), "the stump on the right");
        assert!(!city.is_free(at(-14.0, -0.9), 0.3), "the ruin on the left");
        assert!(!city.is_free(at(7.8, -4.5), 0.3), "the remain of a tower");
        assert!(city.is_free(at(10.0, -6.0), 0.3) && city.is_free(at(10.0, 3.0), 0.3));
    }

    #[test]
    fn a_gate_whose_measures_do_not_fit_stays_a_plain_arch_and_the_report_says_so() {
        // Measures that do not fit, or a piece nobody can read, leave the
        // plain arch where it stands.
        for (key, value) in [
            ("arch:columns", "4.6:0.92:0.45:1.2:12"),
            ("arch:entablature", "11.6:12.2:12.75"),
            ("arch:wall:left", "1.0:1.1:tanto"),
            ("arch:inner", "9.7:alto"),
        ] {
            let import = measured_gate(&|tags| {
                for tag in tags.iter_mut().filter(|tag| tag.0 == key) {
                    tag.1 = value.to_owned();
                }
            });
            let (plain, off) = gate_of(&import);
            assert!(plain.survey().is_none(), "{key}");
            assert!(off.distance(Vec2::new(2.0, 8.0)) < 0.1, "{key}: {off}");
            assert!(
                format!("{:?}", import.report).contains("porta con misure"),
                "{key}"
            );
        }
        // Without the key that turns it on nobody looks at the rest.
        let import = measured_gate(&|tags| tags.retain(|tag| tag.0 != "arch:columns"));
        assert!(gate_of(&import).0.survey().is_none());
        assert!(!format!("{:?}", import.report).contains("porta con misure"));
    }

    #[test]
    fn a_terrace_says_which_of_its_ends_turns_round() {
        let read = terrace("4.0@-26.5r:36.5").expect("a terrace");
        assert_eq!(read.round, (true, false));
        assert!((read.from + 26.5).abs() < 1e-5 && (read.to - 36.5).abs() < 1e-5);
        assert_eq!(
            terrace("4.0@0:36.5").expect("a terrace").round,
            (false, false)
        );
        assert_eq!(terrace("4.0@0"), None);
        assert_eq!(terrace("r@0:3"), None);
    }

    #[test]
    fn what_grows_on_a_bank_is_read_in_fours_and_nonsense_is_left_out() {
        let tags: Tags = [
            ("quay:growth", "0.8/5.4/1.2/1; 3/5/0.8; 7.5/4.9/1/0.7"),
            ("quay:stumps", "12/2/1.5/2.1"),
            ("quay:arches", "2/3/1.2/2.1"),
            ("quay:weed", "0.5"),
        ]
        .into_iter()
        .map(|(key, value)| (key.to_owned(), value.to_owned()))
        .collect();
        let wear = wear(&tags);
        assert_eq!(wear.growth.len(), 2);
        assert_eq!(wear.growth[1].along, 7.5);
        assert_eq!(wear.stumps[0].top, 2.1);
        assert_eq!(wear.blocked[0].crown, 2.1);
        assert_eq!(wear.weed, 0.5);
    }

    #[test]
    fn a_tall_lamp_is_one_that_was_measured_and_seen() {
        let kind = |tags: &[(&str, &str)]| {
            let lamp = [("highway", "street_lamp")];
            let tags: Tags = lamp
                .iter()
                .chain(tags)
                .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
                .collect();
            prop_kind(&tags)
        };
        let seen = [
            ("lamp_mount", "bent_mast"),
            ("height", "12"),
            ("direction", "90"),
        ];
        let Some(PropKind::Mast(mast)) = kind(&seen) else {
            panic!("a tall lamp");
        };
        assert!((mast.height() - 12.0).abs() < 1e-4);
        assert!(mast.towards().distance(Vec2::X) < 1e-4);
        // Of the others nobody said how high they are or where they look.
        assert_eq!(kind(&[]), Some(PropKind::Lamp));
        assert_eq!(kind(&seen[..2]), Some(PropKind::Lamp));
        let absurd = [seen[0], ("height", "90"), seen[2]];
        assert_eq!(kind(&absurd), Some(PropKind::Lamp));
        // One that carries floodlights, if somebody says how high it is.
        let pole = [("lampione", "palo dei proiettori"), ("height", "6.5")];
        assert_eq!(kind(&pole), Some(PropKind::Pole(65)));
        // A tall mast of the map, which does not say how high it is.
        let tower = [("man_made", "mast"), ("tower:type", "lighting")];
        assert_eq!(kind(&tower), Some(PropKind::LightTower(150)));
    }
}
