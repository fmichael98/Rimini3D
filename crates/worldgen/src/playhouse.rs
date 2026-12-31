//! A theatre built as it was measured (`rimini_domain::playhouse`): the
//! two orders of columns before the portico and the loggia, the flanks
//! with a blind arch in every bay, bodies of different widths, and the
//! nave that rises out of their roofs with its gable, its clock and its
//! figures of stone.
//!
//! The low roofs round the nave are those every building has
//! (`crate::roof`): they rise from all the walls at the same pitch, and the
//! nave comes out of them. Everything else is here.
//!
//! In here heights are above the floor of the portico, as they were
//! measured: the frames start there.

mod figures;
mod flank;
mod front;
mod nave;
mod orders;
mod portico;
mod rear;

use glam::{Vec2, Vec3};
use rimini_domain::city::{Building, Colour};
use rimini_domain::matter::Matter;
use rimini_domain::playhouse::{Playhouse, PlayhouseSpec};

use crate::arcade::moulding::{Bed, sweep};
use crate::mesh::{Chunk, MeshBuffer, Surface, Tint, shade, tint};
use crate::monuments::{Frame, curve, facing};

/// The bricks of the walls: how large a piece of wall their picture is.
pub(crate) fn brick_tile() -> f32 {
    Surface::PaleBrick.tile_metres()
}

/// How far a corbel under the eaves reaches, how wide and how high it is,
/// and the distance from one to the next.
const CORBEL: (f32, f32, f32, f32) = (0.36, 0.2, 0.2, 0.6);
/// Dark iron: gutters, downpipes, gratings.
const IRON: Tint = [0.07, 0.065, 0.06, 1.0];
/// The brown wood of the windows.
const JOINERY: Tint = [0.2, 0.1, 0.065, 1.0];
/// The dark brown of the doors.
const DOORS: Tint = [0.12, 0.055, 0.04, 1.0];
/// Glass with a dark room behind it.
const GLASS: Tint = [0.42, 0.5, 0.56, 1.0];
/// The rosy plaster at the back of the blind lunettes.
const LUNETTE: Colour = Colour([200, 170, 156]);
/// The warm plaster of the vaults of the portico.
const VAULT: Colour = Colour([226, 200, 160]);

/// A stretch from one number to another.
pub(crate) type Span = (f32, f32);

/// What the theatre is made of, each for its material.
#[derive(Default)]
struct Parts {
    brick: MeshBuffer,
    stone: MeshBuffer,
    plaster: MeshBuffer,
    glass: MeshBuffer,
    wood: MeshBuffer,
    joinery: MeshBuffer,
    iron: MeshBuffer,
    paving: MeshBuffer,
    tiles: MeshBuffer,
}

/// The theatre, where it stands, and its colours.
struct Site<'a> {
    house: &'a Playhouse,
    /// How high the ground is at a point of the plan.
    land: &'a crate::arcade::Land<'a>,
    measures: &'a PlayhouseSpec,
    /// Along the front from its middle, up from the floor, into the building.
    frame: Frame,
    brick: Tint,
    column: Tint,
    stone: Tint,
    tiles: Tint,
}

impl Site<'_> {
    /// Half the width of the front.
    fn half(&self) -> f32 {
        self.house.width_at(0.0) * 0.5
    }

    /// The colour of the wall of a body above the string course.
    fn upper_brick(&self, body: usize) -> Tint {
        self.measures
            .bodies
            .get(body)
            .and_then(|body| body.upper)
            .map_or(self.brick, tint)
    }

    /// Under the lowest ground at some places of the plan (along the front,
    /// into the building), over the floor: where what stands there starts.
    fn lowest(&self, x: [f32; 2], depth: [f32; 2]) -> f32 {
        let corners = x.into_iter().flat_map(|x| depth.map(|z| (x, z)));
        let ground = corners.map(|(x, z)| (self.land)(self.house.at(x, z)));
        ground.fold(0.0, f32::min) - self.measures.floor - crate::DUG_IN
    }

    /// A height above the floor as one above the ground at the front.
    fn up(&self, height: f32) -> f32 {
        self.measures.floor + height
    }
}

/// A frame whose heights start at the floor of the portico.
fn raised(origin: Vec2, along: Vec2, floor: f32) -> Frame {
    let mut frame = Frame::new(origin, along);
    frame.origin.y += floor;
    frame
}

/// A flat face with a convex outline, seen from where `toward` points,
/// its texture repeated every `tile` metres.
pub(crate) fn sheet(
    mesh: &mut MeshBuffer,
    corners: &[Vec3],
    (toward, along): (Vec3, Vec3),
    tile: f32,
    colour: Tint,
) {
    let Some((&first, rest)) = corners.split_first() else {
        return;
    };
    for pair in rest.windows(2) {
        facing(mesh, [first, pair[0], pair[1]], toward, along, tile, colour);
    }
}

/// An upright rectangle at depth `z` of a frame, looking out of the wall.
pub(crate) fn wall(mesh: &mut MeshBuffer, frame: &Frame, x: Span, y: Span, z: f32, colour: Tint) {
    if x.1 - x.0 < 2e-3 || y.1 - y.0 < 2e-3 {
        return;
    }
    let corners = [(x.0, y.0), (x.1, y.0), (x.1, y.1), (x.0, y.1)];
    let corners = corners.map(|(x, y)| frame.at(x, y, z));
    sheet(mesh, &corners, (-frame.z, frame.x), brick_tile(), colour);
}

/// A level rectangle: seen from above, or from below.
pub(crate) fn floor(
    mesh: &mut MeshBuffer,
    frame: &Frame,
    (x, z): (Span, Span),
    y: f32,
    (above, tile): (bool, f32),
    colour: Tint,
) {
    let corners = [(x.0, z.0), (x.1, z.0), (x.1, z.1), (x.0, z.1)];
    let corners = corners.map(|(x, z)| frame.at(x, y, z));
    let toward = if above { Vec3::Y } else { -Vec3::Y };
    sheet(mesh, &corners, (toward, frame.x), tile, colour);
}

/// A box between two distances along a frame, two heights, two depths.
pub(crate) fn block(
    mesh: &mut MeshBuffer,
    frame: &Frame,
    [x, y, z]: [Span; 3],
    tile: f32,
    colour: Tint,
) {
    let low = frame.at(f32::midpoint(x.0, x.1), y.0, f32::midpoint(z.0, z.1));
    let size = Vec3::new(x.1 - x.0, y.1 - y.0, z.1 - z.0);
    if size.min_element() > 1e-3 {
        mesh.slab(low, frame.x, size, tile, colour);
    }
}

/// An opening of a wall: its sides, where it starts, where it ends; a
/// `round` one ends in a half circle as wide as it is.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Hole {
    pub(crate) x: Span,
    pub(crate) y: Span,
    pub(crate) round: bool,
}

impl Hole {
    /// An opening with a round head over `springing`.
    pub(crate) fn arched(axis: f32, radius: f32, sill: f32, springing: f32) -> Self {
        Self {
            x: (axis - radius, axis + radius),
            y: (sill, springing + radius),
            round: true,
        }
    }

    /// An opening with a level head.
    pub(crate) fn square(axis: f32, width: f32, y: Span) -> Self {
        Self {
            x: (axis - width * 0.5, axis + width * 0.5),
            y,
            round: false,
        }
    }

    fn radius(&self) -> f32 {
        (self.x.1 - self.x.0) * 0.5
    }

    /// Where the half circle starts, or the head of a square one.
    fn springing(&self) -> f32 {
        if self.round {
            self.y.1 - self.radius()
        } else {
            self.y.1
        }
    }

    /// Its outline from the left foot, over the head, to the right foot.
    fn line(&self) -> Vec<(f32, f32)> {
        let mut line = vec![(self.x.0, self.y.0)];
        if self.round {
            let axis = f32::midpoint(self.x.0, self.x.1);
            let radius = self.radius();
            line.extend(curve(axis, radius, self.springing(), radius));
        } else {
            line.extend([(self.x.0, self.y.1), (self.x.1, self.y.1)]);
        }
        line.push((self.x.1, self.y.0));
        line.dedup_by(|a, b| (a.0 - b.0).abs() + (a.1 - b.1).abs() < 1e-4);
        line
    }
}

/// The wall `x` by `y` at depth `z`, open at its holes. `side` is -1 for
/// the face that looks out, 1 for the one that looks in.
pub(crate) fn pierced(
    mesh: &mut MeshBuffer,
    frame: &Frame,
    (side, z): (f32, f32),
    (x, y): (Span, Span),
    holes: &[Hole],
    colour: Tint,
) {
    let mut cuts: Vec<f32> = holes
        .iter()
        .flat_map(|hole| [hole.x.0, hole.x.1])
        .filter(|cut| *cut > x.0 + 1e-3 && *cut < x.1 - 1e-3)
        .chain([x.0, x.1])
        .collect();
    cuts.sort_by(f32::total_cmp);
    let (toward, along) = (frame.z * side, frame.x * -side);
    let mut piece = |outline: &[(f32, f32)]| {
        let corners: Vec<Vec3> = outline.iter().map(|&(x, y)| frame.at(x, y, z)).collect();
        sheet(mesh, &corners, (toward, along), brick_tile(), colour);
    };
    for across in cuts.windows(2) {
        let middle = f32::midpoint(across[0], across[1]);
        if across[1] - across[0] < 1e-3 {
            continue;
        }
        let mut open: Vec<Span> = holes
            .iter()
            .filter(|hole| hole.x.0 < middle && hole.x.1 > middle)
            .map(|hole| hole.y)
            .collect();
        open.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut low = y.0;
        for (sill, head) in open.into_iter().chain([(y.1, y.1)]) {
            if sill.min(y.1) - low > 1e-3 {
                let (left, right) = (across[0], across[1]);
                piece(&[(left, low), (right, low), (right, sill), (left, sill)]);
            }
            low = low.max(head);
        }
    }
    // Beside a round head: from the corners of its square to the half circle.
    for hole in holes.iter().filter(|hole| hole.round) {
        let axis = f32::midpoint(hole.x.0, hole.x.1);
        let arch = curve(axis, hole.radius(), hole.springing(), hole.radius());
        let half = arch.len() / 2;
        for (corner, points) in [(hole.x.0, &arch[..=half]), (hole.x.1, &arch[half..])] {
            for pair in points.windows(2) {
                piece(&[(corner, hole.y.1), pair[0], pair[1]]);
            }
        }
    }
}

/// What lines an opening between two depths: jambs and head.
pub(crate) fn lining(mesh: &mut MeshBuffer, frame: &Frame, hole: &Hole, z: Span, colour: Tint) {
    let heart = (f32::midpoint(hole.x.0, hole.x.1), hole.y.0);
    for pair in hole.line().windows(2) {
        let ((x0, y0), (x1, y1)) = (pair[0], pair[1]);
        let corners = [
            frame.at(x0, y0, z.0),
            frame.at(x1, y1, z.0),
            frame.at(x1, y1, z.1),
            frame.at(x0, y0, z.1),
        ];
        let toward = frame.x * (heart.0 - f32::midpoint(x0, x1))
            + Vec3::Y * (heart.1 - f32::midpoint(y0, y1)).min(0.0);
        // The bricks run into the wall along the jambs, along the head too.
        sheet(mesh, &corners, (toward, frame.z), brick_tile(), colour);
    }
}

/// The whole opening closed at depth `z`: glass, plaster, a leaf of wood.
pub(crate) fn filled(mesh: &mut MeshBuffer, frame: &Frame, hole: &Hole, z: f32, look: (f32, Tint)) {
    let mut corners = vec![frame.at(f32::midpoint(hole.x.0, hole.x.1), hole.y.0, z)];
    corners.extend(hole.line().iter().map(|&(x, y)| frame.at(x, y, z)));
    sheet(mesh, &corners, (-frame.z, frame.x), look.0, look.1);
}

/// A ring of masonry around the head of an arch, `wide` metres of it,
/// standing `proud` of the wall at depth `z`. Its inner edge is not built:
/// what one sees under it is the same wall.
pub(crate) fn archivolt(
    mesh: &mut MeshBuffer,
    frame: &Frame,
    hole: &Hole,
    (wide, proud): (f32, f32),
    z: f32,
    colour: Tint,
) {
    let axis = f32::midpoint(hole.x.0, hole.x.1);
    let (near, far) = (hole.radius(), hole.radius() + wide);
    let inner = curve(axis, near, hole.springing(), near);
    let outer = curve(axis, far, hole.springing(), far);
    let face = z - proud;
    for step in 1..inner.len() {
        let (a, b, c, d) = (inner[step - 1], inner[step], outer[step], outer[step - 1]);
        let at = |(x, y): (f32, f32), z: f32| frame.at(x, y, z);
        let ring = [a, b, c, d].map(|point| at(point, face));
        sheet(mesh, &ring, (-frame.z, frame.x), brick_tile(), colour);
        let out = frame.x * (f32::midpoint(c.0, d.0) - axis)
            + Vec3::Y * (f32::midpoint(c.1, d.1) - hole.springing());
        let edge = [at(d, face), at(c, face), at(c, z), at(d, z)];
        sheet(
            mesh,
            &edge,
            (out, frame.x),
            brick_tile(),
            shade(colour, 0.9),
        );
    }
}

/// The footprint as a path for a moulding, along the front and into the
/// building, with the outside on the right of who walks it.
fn all_round(site: &Site) -> Vec<(f32, f32)> {
    let bodies = &site.measures.bodies;
    let right: Vec<(f32, f32)> = bodies
        .iter()
        .enumerate()
        .flat_map(|(index, body)| {
            let half = body.width * 0.5;
            [(half, site.house.start_of(index)), (half, body.to)]
        })
        .collect();
    let left = right.iter().rev().map(|&(x, depth)| (-x, depth));
    let mut path: Vec<(f32, f32)> = right.iter().copied().chain(left).collect();
    path.dedup_by(|a, b| (a.0 - b.0).abs() + (a.1 - b.1).abs() < 1e-3);
    path
}

/// Corbels in a row on the right of the way from `a` to `b`, their tops at
/// `top`, evenly set and clear of both ends.
fn corbels(mesh: &mut MeshBuffer, frame: &Frame, ends: [(f32, f32); 2], top: f32, colour: Tint) {
    let (reach, wide, high, pitch) = CORBEL;
    let [a, b] = ends.map(|(x, depth)| Vec2::new(x, depth));
    let length = a.distance(b);
    let along = (b - a).normalize_or(Vec2::X);
    let out = Vec2::new(along.y, -along.x);
    let count = ((length - wide) / pitch).floor().max(0.0) as usize;
    let way = frame.x * along.x + frame.z * along.y;
    let ahead = frame.x * out.x + frame.z * out.y;
    for corbel in 0..=count {
        let at = length * (corbel as f32 + 0.5) / (count as f32 + 1.0);
        let middle = a + along * at;
        let foot = frame.at(middle.x, top - high, middle.y);
        // Its face, its two sides, its underside: its top is in the eaves.
        let corner = |side: f32, up: f32, forth: f32| {
            foot + way * (wide * 0.5 * side) + Vec3::Y * (high * up) + ahead * (reach * forth)
        };
        let faces = [
            (
                [
                    (-1.0, 0.0, 1.0),
                    (1.0, 0.0, 1.0),
                    (1.0, 1.0, 1.0),
                    (-1.0, 1.0, 1.0),
                ],
                ahead,
            ),
            (
                [
                    (1.0, 0.0, 0.0),
                    (1.0, 0.0, 1.0),
                    (1.0, 1.0, 1.0),
                    (1.0, 1.0, 0.0),
                ],
                way,
            ),
            (
                [
                    (-1.0, 0.0, 0.0),
                    (-1.0, 0.0, 1.0),
                    (-1.0, 1.0, 1.0),
                    (-1.0, 1.0, 0.0),
                ],
                -way,
            ),
            (
                [
                    (-1.0, 0.0, 0.0),
                    (1.0, 0.0, 0.0),
                    (1.0, 0.0, 1.0),
                    (-1.0, 0.0, 1.0),
                ],
                -Vec3::Y,
            ),
        ];
        for (corners, toward) in faces {
            let corners = corners.map(|(side, up, forth)| corner(side, up, forth));
            sheet(mesh, &corners, (toward, way), 1.0, colour);
        }
    }
}

/// The string course between the storeys and the cornice under the eaves,
/// round the whole building.
fn girdles(site: &Site, parts: &mut Parts) {
    let facade = &site.measures.facade;
    let path = all_round(site);
    let (low, top) = (facade.lower.cornice, facade.lower.top);
    let high = top - low;
    let profile = [
        (0.0, 0.0),
        (0.08, 0.0),
        (0.08, high * 0.3),
        (0.18, high * 0.45),
        (0.4, high * 0.6),
        (0.4, high * 0.85),
        (0.0, high),
    ];
    let bed = Bed::level(&site.frame, low);
    let brick = shade(site.brick, 0.86);
    sweep(&mut parts.brick, &bed, &path, &profile, true, brick);
    // Under the eaves a fillet of brick, and the corbels that carry them.
    let under = facade.upper.cornice;
    let fillet = [(0.0, 0.0), (0.06, 0.0), (0.1, 0.12), (0.1, 0.2), (0.0, 0.2)];
    let bed = Bed::level(&site.frame, under - 0.42);
    sweep(&mut parts.brick, &bed, &path, &fillet, true, brick);
    let pale = shade(site.stone, 0.8);
    for index in 0..path.len() {
        let ends = [path[index], path[(index + 1) % path.len()]];
        corbels(&mut parts.stone, &site.frame, ends, under + 0.01, pale);
    }
}

/// The walls that close a body where the next one is narrower, or the one
/// before was: bare brick, with the courses of the flanks turning onto it.
/// The wall at the back is told piece by piece (`rear`).
fn heads(site: &Site, parts: &mut Parts) {
    let bodies = &site.measures.bodies;
    for (index, pair) in bodies.windows(2).enumerate() {
        let (near, far) = (pair[0].width * 0.5, pair[1].width * 0.5);
        let (inner, outer) = (near.min(far), near.max(far));
        // The wider one shows its head: towards the piazza, or away from it.
        let wider = if far > near { index + 1 } else { index };
        let upper = site.upper_brick(wider);
        for x in [(inner, outer), (-outer, -inner)] {
            let face = head(site, x, (pair[0].to, near > far), upper, parts);
            flank::courses(site, &face, x, upper, parts);
        }
    }
}

/// A wall across the building at a depth, looking towards the piazza or
/// back, from the ground to the eaves; returns the frame it lies in.
fn head(
    site: &Site,
    x: Span,
    (depth, looks_back): (f32, bool),
    upper: Tint,
    parts: &mut Parts,
) -> Frame {
    let (facade, floor) = (&site.measures.facade, site.measures.floor);
    let along = if looks_back {
        -site.house.along()
    } else {
        site.house.along()
    };
    let foot = site.lowest([x.0, x.1], [depth, depth]);
    let face = raised(site.house.at(0.0, depth), along, floor);
    let storeys = [
        ((foot, facade.lower.cornice), site.brick),
        ((facade.lower.top, facade.upper.cornice), upper),
    ];
    for (y, colour) in storeys {
        wall(&mut parts.brick, &face, x, y, 0.0, colour);
    }
    face
}

/// Builds the theatre, but for the low roofs round its nave.
/// `land` says how high the ground is above the level it stands at.
pub(crate) fn build(
    building: &Building,
    house: &Playhouse,
    brick: Tint,
    land: &crate::arcade::Land,
    chunk: &mut Chunk,
) {
    let measures = house.measures();
    let site = Site {
        house,
        land,
        measures,
        frame: raised(measures.foot, house.along(), measures.floor),
        brick,
        column: tint(measures.columns),
        stone: tint(measures.stone),
        tiles: tint(building.roof_colour().unwrap_or(Colour([186, 124, 96]))),
    };
    let mut parts = Parts::default();
    front::build(&site, &mut parts);
    portico::build(&site, &mut parts);
    flank::build(&site, &mut parts);
    girdles(&site, &mut parts);
    heads(&site, &mut parts);
    rear::build(&site, &mut parts);
    nave::build(&site, &mut parts);
    chunk.surface(Surface::PaleBrick).append(&parts.brick);
    // Carved stone, drawn with the grain of a marble without joints.
    chunk
        .made_of(Surface::Marble, Matter::Stone)
        .append(&parts.stone);
    chunk.surface(Surface::Plaster).append(&parts.plaster);
    chunk.surface(Surface::Glass).append(&parts.glass);
    chunk.surface(Surface::Wood).append(&parts.wood);
    // The bars of the windows lie on their glass: drawn with a surface that
    // renderers treat like glass (a finish, a hand in front of its wall),
    // they stay in front of it from afar.
    chunk.surface(Surface::Door).append(&parts.joinery);
    chunk.surface(Surface::Metal).append(&parts.iron);
    chunk.surface(Surface::Slabs).append(&parts.paving);
    chunk.surface(Surface::RoofTiles).append(&parts.tiles);
}

#[cfg(test)]
mod tests {
    use rimini_domain::city::{BuildingKind, BuildingSpec, ElementId};
    use rimini_domain::fixtures::small_theatre;

    use super::*;
    use crate::turned::tests::wound_like_its_normals;

    fn theatre(measures: PlayhouseSpec) -> Building {
        let drawn = [(-8.0, 0.0), (8.0, 0.0), (8.0, 40.0), (-8.0, 40.0)];
        let outline = drawn.map(|(x, y)| Vec2::new(x, y)).to_vec();
        let mut spec = BuildingSpec::new(ElementId(7), outline, BuildingKind::Civic);
        spec.playhouse = Some(measures);
        spec.wall_colour = Some(Colour([185, 139, 112]));
        Building::new(spec).expect("a theatre")
    }

    fn built(measures: PlayhouseSpec) -> Chunk {
        let building = theatre(measures);
        let house = building.playhouse().expect("measured");
        let mut chunk = Chunk::default();
        build(
            &building,
            house,
            tint(building.wall_colour()),
            &|_| 0.0,
            &mut chunk,
        );
        chunk
    }

    /// The corners of every triangle of a surface, in metres above the
    /// ground at the front: across it, up, into the building.
    fn triangles(chunk: &Chunk, wanted: &[Surface]) -> Vec<[Vec3; 3]> {
        chunk
            .pieces()
            .filter(|(surface, ..)| wanted.contains(surface))
            .flat_map(|(_, _, mesh)| {
                mesh.indices.chunks(3).map(|corners| {
                    [0, 1, 2].map(|corner| {
                        // The front of the small theatre looks south: into
                        // the building is north, away from the south of `z`.
                        let [x, y, z] = mesh.positions[corners[corner] as usize];
                        Vec3::new(x, y, -z)
                    })
                })
            })
            .collect()
    }

    /// How many times a ray from a point crosses some triangles.
    fn crossings(found: &[[Vec3; 3]], from: Vec3, way: Vec3) -> usize {
        found
            .iter()
            .filter(|[a, b, c]| {
                let (u, v) = (*b - *a, *c - *a);
                let across = way.cross(v);
                let volume = u.dot(across);
                if volume.abs() < 1e-7 {
                    return false;
                }
                let off = from - *a;
                let (s, over) = (off.dot(across) / volume, off.cross(u));
                let t = way.dot(over) / volume;
                s >= 0.0 && t >= 0.0 && s + t <= 1.0 && v.dot(over) / volume > 0.0
            })
            .count()
    }

    #[test]
    fn the_same_measures_build_the_same_theatre_and_every_face_looks_its_way() {
        let chunk = built(small_theatre());
        assert_eq!(chunk, built(small_theatre()));
        for (surface, _, mesh) in chunk.pieces() {
            assert!(wound_like_its_normals(mesh), "{surface:?}");
            let all = mesh.positions.iter().chain(&mesh.normals).flatten();
            assert!(all.copied().all(f32::is_finite), "{surface:?}");
        }
        // A palace costs some twenty thousand triangles, a theatre a few more.
        let count = chunk.triangle_count();
        assert!((8_000..30_000).contains(&count), "{count} triangles");
    }

    #[test]
    fn it_stands_from_the_ground_to_the_figure_on_its_ridge() {
        let measures = small_theatre();
        let (floor, ridge) = (measures.floor, measures.naves[0].ridge);
        let chunk = built(measures);
        let height = |surface: Surface| {
            let corners = triangles(&chunk, &[surface]).into_iter().flatten();
            corners.fold((f32::INFINITY, f32::NEG_INFINITY), |(low, high), corner| {
                (low.min(corner.y), high.max(corner.y))
            })
        };
        // Its walls start in the ground, under the floor of the portico.
        let foot = height(Surface::PaleBrick).0;
        assert!((foot + crate::DUG_IN).abs() < 1e-4, "{foot}");
        let (_, tiles) = height(Surface::RoofTiles);
        assert!((tiles - (floor + ridge)).abs() < 1e-3, "{tiles}");
        // The figure over the clock is the highest thing of all.
        let (_, stone) = height(Surface::Marble);
        assert!(stone > tiles + 1.0 && stone < tiles + 3.0, "{stone}");
    }

    #[test]
    fn capitals_and_copings_are_stone_whatever_they_are_drawn_with() {
        let chunk = built(small_theatre());
        for (surface, matter, _) in chunk.pieces() {
            let expected = match surface {
                Surface::Marble => Matter::Stone,
                Surface::PaleBrick => Matter::Brick,
                Surface::Door | Surface::Wood => Matter::Wood,
                _ => continue,
            };
            assert_eq!(matter, expected, "{surface:?}");
        }
        assert!(chunk.pieces().any(|(_, matter, _)| matter == Matter::Stone));
    }

    #[test]
    fn one_sees_through_the_portico_from_end_to_end_and_in_from_the_square() {
        let chunk = built(small_theatre());
        let all = triangles(&chunk, &Surface::ALL);
        let eye = 0.6 + 1.7;
        // The first arch of each flank is open, and so is all between them.
        let end = Vec3::new(-20.0, eye, 4.0);
        assert_eq!(crossings(&all, end, Vec3::X), 0);
        // In the next bay the flank is a wall, in front of whatever is behind it.
        let next = Vec3::new(-20.0, eye, 11.0);
        assert!(crossings(&all, next, Vec3::X) > 0);
        // From the square, through an arch: only the wall at the back stops
        // the eye, where the door is.
        let square = Vec3::new(0.0, eye, -10.0);
        let hits: Vec<f32> = all
            .iter()
            .filter(|triangle| crossings(std::slice::from_ref(*triangle), square, Vec3::Z) > 0)
            .map(|triangle| triangle[0].z)
            .collect();
        assert!(
            !hits.is_empty() && hits.iter().all(|z| *z >= 5.9),
            "{hits:?}"
        );
    }

    #[test]
    fn a_window_opens_only_where_somebody_saw_one() {
        let windows = |change: fn(&mut PlayhouseSpec)| {
            let mut measures = small_theatre();
            change(&mut measures);
            let chunk = built(measures);
            // On the flanks: behind the portico and beside the nave.
            let glass = triangles(&chunk, &[Surface::Glass]);
            let beside = |corner: &Vec3| corner.x.abs() > 6.5 && corner.z > 2.5;
            let on = |side: f32| {
                let there = |t: &&[Vec3; 3]| t.iter().all(|c| beside(c) && c.x * side > 0.0);
                glass.iter().filter(there).count()
            };
            (on(-1.0), on(1.0), glass)
        };
        // Two triangles each. On the left: the one over the open arch, and
        // the small one over a door (the frame above it is walled up). On
        // the right: four above, a tall one and a small one below.
        let (left, right, glass) = windows(|_| {});
        assert!(left > 0 && right == left * 3, "{left} {right}");
        // Nobody has seen the back of a theatre: nothing opens there.
        assert!(glass.iter().flatten().all(|corner| corner.z < 39.0));
        let (blind, _, _) = windows(|measures| {
            for bay in &mut measures.flanks.left {
                bay.above = rimini_domain::playhouse::Above::Blank;
                if bay.ground != rimini_domain::playhouse::Ground::Open {
                    bay.ground = rimini_domain::playhouse::Ground::Blank;
                }
            }
        });
        assert_eq!(blind, 0);
    }

    #[test]
    fn the_wall_at_the_back_opens_where_somebody_saw_it() {
        use rimini_domain::playhouse::rear::{Behind, Pane};

        let mut measures = small_theatre();
        let row = |y: (f32, f32), pane: Pane, at: Vec<f32>| Behind::Windows {
            y,
            width: 1.0,
            pane,
            at,
        };
        measures.rear = vec![
            Behind::Door {
                at: 0.0,
                width: 3.0,
                y: (0.2, 4.0),
            },
            row((5.0, 6.0), Pane::Grated, vec![-4.0]),
            row((5.0, 6.0), Pane::Walled, vec![4.0]),
            Behind::Lunettes {
                sill: 10.0,
                radius: 1.4,
                at: vec![-4.0, 4.0],
            },
            Behind::Gable {
                sill: 16.0,
                radius: 1.2,
            },
            Behind::Band(8.0),
            Behind::Pipe(6.0),
        ];
        let chunk = built(measures);
        // Who stands behind it sees first, looking at a place of the wall:
        // to the right of the middle is west, the front looks south.
        let seen = |x: f32, up: f32| {
            let from = Vec3::new(-x, 0.6 + up, 60.0);
            let nearest = |surface: Surface| {
                triangles(&chunk, &[surface])
                    .into_iter()
                    .filter(|triangle| {
                        crossings(std::slice::from_ref(triangle), from, -Vec3::Z) > 0
                    })
                    .map(|triangle| triangle[0].z)
                    .fold(f32::MIN, f32::max)
            };
            Surface::ALL
                .into_iter()
                .max_by(|a, b| nearest(*a).total_cmp(&nearest(*b)))
                .expect("a surface")
        };
        // A window: its glass, or the bars before it.
        let window = |x: f32, up: f32| {
            let found = seen(x, up);
            matches!(found, Surface::Glass | Surface::Door | Surface::Metal)
        };
        assert_eq!(seen(0.3, 2.0), Surface::Wood);
        assert!(window(-4.2, 5.83));
        assert_eq!(seen(4.2, 5.6), Surface::Plaster);
        assert!(window(-3.78, 10.88) && window(0.2, 16.75));
        assert_eq!(seen(6.0, 7.0), Surface::Metal);
        assert_eq!(seen(2.0, 7.0), Surface::PaleBrick);
        // A theatre whose back nobody saw has a bare wall there.
        let bare = built(small_theatre());
        let glass = triangles(&bare, &[Surface::Glass]);
        assert!(glass.iter().flatten().all(|corner| corner.z < 39.0));
    }

    #[test]
    fn the_wall_built_again_has_its_own_brick_above_the_course() {
        let measures = small_theatre();
        let red = measures.bodies[1].upper.map(tint).expect("a colour");
        let chunk = built(measures);
        let mesh = chunk
            .pieces()
            .find(|(surface, ..)| *surface == Surface::PaleBrick)
            .map(|(.., mesh)| mesh)
            .expect("brick");
        let mut found = 0;
        for (position, colour) in mesh.positions.iter().zip(&mesh.colours) {
            // The same hue, lighter or darker: red against green.
            if (colour[0] / colour[1] - red[0] / red[1]).abs() < 1e-3 {
                // Above the string course, and only where that body is.
                assert!(position[1] > 0.6 + 6.8, "{position:?}");
                assert!((15.5..37.0).contains(&-position[2]), "{position:?}");
                found += 1;
            }
        }
        assert!(found > 100, "{found}");
    }
}
