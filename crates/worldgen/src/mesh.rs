//! Triangles, grouped by what they are made of.
//!
//! The generators describe geometry as flat faces; this module turns each
//! face into vertices with everything a renderer needs: normal, texture
//! coordinates, tangent (for normal maps) and a tint.
//!
//! Texture coordinates follow image conventions: `u` grows to the right,
//! `v` grows **downwards**. Tangents follow glTF: the bitangent
//! `cross(normal, tangent) * w` points up in the image.

mod cut;
mod face;

use std::collections::BTreeMap;

use glam::{Vec2, Vec3};
use rimini_domain::city::Colour;
use rimini_domain::matter::Matter;
use rimini_domain::shape::Aabb;
pub use rimini_materials::Surface;

use crate::grove::Grove;
pub(crate) use face::{Corner, Face};

/// A tint: linear red, green, blue and opacity, multiplied with the texture.
pub type Tint = [f32; 4];

/// No tint: the texture as painted.
pub const PLAIN: Tint = [1.0, 1.0, 1.0, 1.0];

/// A colour from the map data as a tint.
pub fn tint(colour: Colour) -> Tint {
    let linear = |channel: u8| {
        let value = f32::from(channel) / 255.0;
        if value <= 0.04045 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    };
    [
        linear(colour.0[0]),
        linear(colour.0[1]),
        linear(colour.0[2]),
        1.0,
    ]
}

/// A tint made darker (factor below 1) or lighter.
pub fn shade(tint: Tint, factor: f32) -> Tint {
    [
        tint[0] * factor,
        tint[1] * factor,
        tint[2] * factor,
        tint[3],
    ]
}

/// Vertices and triangles of one surface.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MeshBuffer {
    /// Positions, world coordinates.
    pub positions: Vec<[f32; 3]>,
    /// Unit normals.
    pub normals: Vec<[f32; 3]>,
    /// Texture coordinates.
    pub uvs: Vec<[f32; 2]>,
    /// Tangents with handedness.
    pub tangents: Vec<[f32; 4]>,
    /// Tints.
    pub colours: Vec<Tint>,
    /// Three indices per triangle, counter-clockwise seen from the front.
    pub indices: Vec<u32>,
}

impl MeshBuffer {
    /// Number of triangles.
    pub fn triangle_count(&self) -> usize {
        self.indices.len() / 3
    }

    /// A triangle, corners counter-clockwise seen from the front.
    pub fn triangle(&mut self, corners: [Vec3; 3], uvs: [Vec2; 3], tint: Tint) {
        let Some((normal, tangent)) = frame(corners, uvs) else {
            return;
        };
        let first = self.positions.len() as u32;
        for (corner, uv) in corners.into_iter().zip(uvs) {
            self.push(corner, normal, uv, tangent, tint);
        }
        self.indices.extend([first, first + 1, first + 2]);
    }

    /// A triangle whose corners each have a tint of their own: the colour
    /// flows from one to the next.
    pub fn triangle_tinted(&mut self, corners: [Vec3; 3], uvs: [Vec2; 3], tints: [Tint; 3]) {
        let Some((normal, tangent)) = frame(corners, uvs) else {
            return;
        };
        let first = self.positions.len() as u32;
        for ((corner, uv), tint) in corners.into_iter().zip(uvs).zip(tints) {
            self.push(corner, normal, uv, tangent, tint);
        }
        self.indices.extend([first, first + 1, first + 2]);
    }

    /// A flat convex face with as many corners as there are,
    /// counter-clockwise seen from the front, each with its tint.
    pub(crate) fn fan(&mut self, corners: &[Vec3], uvs: &[Vec2], tints: &[Tint]) {
        // The first three corners that are not in a line tell how it lies.
        let found = (2..corners.len().min(uvs.len())).find_map(|at| {
            frame(
                [0, at - 1, at].map(|i| corners[i]),
                [0, at - 1, at].map(|i| uvs[i]),
            )
        });
        let Some((normal, tangent)) = found else {
            return;
        };
        let first = self.positions.len() as u32;
        for ((corner, uv), tint) in corners.iter().zip(uvs).zip(tints) {
            self.push(*corner, normal, *uv, tangent, *tint);
        }
        let count = self.positions.len() as u32 - first;
        self.indices
            .extend((2..count).flat_map(|at| [first, first + at - 1, first + at]));
    }

    /// A flat four-sided face, corners counter-clockwise seen from the front.
    pub fn quad(&mut self, corners: [Vec3; 4], uvs: [Vec2; 4], tint: Tint) {
        let found = frame(
            [corners[0], corners[1], corners[2]],
            [uvs[0], uvs[1], uvs[2]],
        )
        .or_else(|| {
            frame(
                [corners[0], corners[2], corners[3]],
                [uvs[0], uvs[2], uvs[3]],
            )
        });
        let Some((normal, tangent)) = found else {
            return;
        };
        let first = self.positions.len() as u32;
        for (corner, uv) in corners.into_iter().zip(uvs) {
            self.push(corner, normal, uv, tangent, tint);
        }
        self.indices
            .extend([first, first + 1, first + 2, first, first + 2, first + 3]);
    }

    /// A flat four-sided face whose texture follows the world: `along` and
    /// `down` are the directions in which `u` and `v` grow, and the texture
    /// repeats every `tile` metres.
    pub fn quad_mapped(
        &mut self,
        corners: [Vec3; 4],
        along: Vec3,
        down: Vec3,
        tile: f32,
        tint: Tint,
    ) {
        let uvs = corners.map(|corner| Vec2::new(corner.dot(along), corner.dot(down)) / tile);
        self.quad(corners, uvs, tint);
    }

    /// A triangle whose texture follows the world (see [`Self::quad_mapped`]).
    pub fn triangle_mapped(
        &mut self,
        corners: [Vec3; 3],
        along: Vec3,
        down: Vec3,
        tile: f32,
        tint: Tint,
    ) {
        let uvs = corners.map(|corner| Vec2::new(corner.dot(along), corner.dot(down)) / tile);
        self.triangle(corners, uvs, tint);
    }

    /// A box standing on `base` (its bottom centre), with the given unit
    /// direction of its length; five faces (no bottom), texture following
    /// the world.
    pub fn block(&mut self, base: Vec3, along: Vec3, size: Vec3, tile: f32, tint: Tint) {
        let along = along.normalize_or(Vec3::X);
        let across = along.cross(Vec3::Y).normalize_or(Vec3::Z);
        let (dx, dz) = (along * (size.x * 0.5), across * (size.z * 0.5));
        let up = Vec3::Y * size.y;
        let low = [
            base - dx - dz,
            base + dx - dz,
            base + dx + dz,
            base - dx + dz,
        ];
        // The sides, each seen from outside.
        for index in 0..4 {
            let (a, b) = (low[(index + 1) % 4], low[index]);
            let side = (b - a).normalize_or(Vec3::X);
            self.quad_mapped([a, b, b + up, a + up], side, -Vec3::Y, tile, tint);
        }
        self.quad_mapped(
            [low[3] + up, low[2] + up, low[1] + up, low[0] + up],
            along,
            across,
            tile,
            tint,
        );
    }

    /// Adds all the triangles of another buffer.
    pub fn append(&mut self, other: &Self) {
        let first = self.positions.len() as u32;
        self.positions.extend_from_slice(&other.positions);
        self.normals.extend_from_slice(&other.normals);
        self.uvs.extend_from_slice(&other.uvs);
        self.tangents.extend_from_slice(&other.tangents);
        self.colours.extend_from_slice(&other.colours);
        self.indices
            .extend(other.indices.iter().map(|index| index + first));
    }

    /// The same box with its underside as well: for things seen from below.
    pub fn slab(&mut self, base: Vec3, along: Vec3, size: Vec3, tile: f32, tint: Tint) {
        self.block(base, along, size, tile, tint);
        let along = along.normalize_or(Vec3::X);
        let across = along.cross(Vec3::Y).normalize_or(Vec3::Z);
        let (dx, dz) = (along * (size.x * 0.5), across * (size.z * 0.5));
        self.quad_mapped(
            [
                base - dx - dz,
                base + dx - dz,
                base + dx + dz,
                base - dx + dz,
            ],
            along,
            across,
            tile,
            tint,
        );
    }

    /// A vertex of a rounded shape, with its own normal; returns its index
    /// for [`Self::face`].
    pub fn vertex(&mut self, position: Vec3, normal: Vec3, uv: Vec2, tint: Tint) -> u32 {
        let normal = normal.normalize_or(Vec3::Y);
        // Around the shape, level with the ground.
        let tangent = Vec3::Y.cross(normal).try_normalize().unwrap_or(Vec3::X);
        self.push(
            position,
            normal,
            uv,
            [tangent.x, tangent.y, tangent.z, 1.0],
            tint,
        );
        self.positions.len() as u32 - 1
    }

    /// A vertex with its own normal and with the direction `u` grows in:
    /// for a card with a picture on it. Returns its index for
    /// [`Self::face`].
    pub(crate) fn vertex_along(
        &mut self,
        position: Vec3,
        (normal, along): (Vec3, Vec3),
        uv: Vec2,
        tint: Tint,
    ) -> u32 {
        let normal = normal.normalize_or(Vec3::Y);
        let tangent = (along - normal * normal.dot(along))
            .try_normalize()
            .unwrap_or_else(|| normal.any_orthonormal_vector());
        self.push(
            position,
            normal,
            uv,
            [tangent.x, tangent.y, tangent.z, 1.0],
            tint,
        );
        self.positions.len() as u32 - 1
    }

    /// A triangle between three vertices made with [`Self::vertex`].
    pub fn face(&mut self, a: u32, b: u32, c: u32) {
        self.indices.extend([a, b, c]);
    }

    /// An upright post with `sides` faces, `radii` at its foot and at its
    /// top, rounded by its normals. No ends.
    pub fn post(
        &mut self,
        foot: Vec3,
        radii: (f32, f32),
        height: f32,
        sides: u32,
        tile: f32,
        tint: Tint,
    ) {
        let sides = sides.max(3);
        let slope = (radii.0 - radii.1) / height.max(1e-3);
        let mut ring = Vec::with_capacity(sides as usize + 1);
        for step in 0..=sides {
            let turn = step as f32 / sides as f32;
            let (sin, cos) = (turn * core::f32::consts::TAU).sin_cos();
            let out = Vec3::new(cos, 0.0, sin);
            let normal = out + Vec3::Y * slope;
            let u = turn * core::f32::consts::TAU * radii.0.max(radii.1) / tile;
            let low = self.vertex(foot + out * radii.0, normal, Vec2::new(u, 0.0), tint);
            let high = self.vertex(
                foot + out * radii.1 + Vec3::Y * height,
                normal,
                Vec2::new(u, -height / tile),
                tint,
            );
            ring.push((low, high));
        }
        for pair in ring.windows(2) {
            let ((low, high), (next_low, next_high)) = (pair[0], pair[1]);
            // Seen from outside the turn runs clockwise from above.
            self.face(low, high, next_high);
            self.face(low, next_high, next_low);
        }
    }

    /// A rounded lump (an ellipsoid): crowns of trees, finials. `shade_below`
    /// darkens its underside, where less light gets.
    pub fn blob(&mut self, centre: Vec3, radii: Vec3, tile: f32, tint: Tint, shade_below: f32) {
        const AROUND: u32 = 10;
        const UP: u32 = 6;
        let mut grid = Vec::with_capacity(((AROUND + 1) * (UP + 1)) as usize);
        for row in 0..=UP {
            let (sin_up, cos_up) =
                ((row as f32 / UP as f32 - 0.5) * core::f32::consts::PI).sin_cos();
            for column in 0..=AROUND {
                let turn = column as f32 / AROUND as f32;
                let (sin, cos) = (turn * core::f32::consts::TAU).sin_cos();
                let unit = Vec3::new(cos * cos_up, sin_up, sin * cos_up);
                let light = 1.0 - (1.0 - shade_below) * (0.5 - 0.5 * unit.y);
                let uv =
                    Vec2::new(turn * core::f32::consts::TAU * radii.x, -unit.y * radii.y) / tile;
                grid.push(self.vertex(centre + unit * radii, unit / radii, uv, shade(tint, light)));
            }
        }
        for row in 0..UP {
            for column in 0..AROUND {
                let at = |row: u32, column: u32| grid[(row * (AROUND + 1) + column) as usize];
                let (a, b, c, d) = (
                    at(row, column),
                    at(row, column + 1),
                    at(row + 1, column + 1),
                    at(row + 1, column),
                );
                self.face(a, d, c);
                self.face(a, c, b);
            }
        }
    }

    fn push(&mut self, position: Vec3, normal: Vec3, uv: Vec2, tangent: [f32; 4], tint: Tint) {
        self.positions.push(position.to_array());
        self.normals.push(normal.to_array());
        self.uvs.push(uv.to_array());
        self.tangents.push(tangent);
        self.colours.push(tint);
    }
}

/// Normal and tangent of a triangle; `None` if it has no area.
fn frame(corners: [Vec3; 3], uvs: [Vec2; 3]) -> Option<(Vec3, [f32; 4])> {
    let (edge1, edge2) = (corners[1] - corners[0], corners[2] - corners[0]);
    let normal = edge1.cross(edge2).try_normalize()?;
    let (uv1, uv2) = (uvs[1] - uvs[0], uvs[2] - uvs[0]);
    let determinant = uv1.x * uv2.y - uv2.x * uv1.y;
    if determinant.abs() < 1e-12 {
        // No usable texture coordinates: any tangent will do.
        let tangent = normal.any_orthonormal_vector();
        return Some((normal, [tangent.x, tangent.y, tangent.z, 1.0]));
    }
    // Directions in which u and v grow across the face.
    let along_u = (edge1 * uv2.y - edge2 * uv1.y) / determinant;
    let along_v = (edge2 * uv1.x - edge1 * uv2.x) / determinant;
    let tangent = (along_u - normal * normal.dot(along_u))
        .try_normalize()
        .unwrap_or_else(|| normal.any_orthonormal_vector());
    // "Up" in the image is where v shrinks.
    let handedness = if normal.cross(tangent).dot(-along_v) < 0.0 {
        -1.0
    } else {
        1.0
    };
    Some((normal, [tangent.x, tangent.y, tangent.z, handedness]))
}

/// Side of the square cells the world is cut into, in metres.
pub const CHUNK_METRES: f32 = 80.0;

/// The geometry of one square cell of the city.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Chunk {
    surfaces: BTreeMap<(Surface, Matter), MeshBuffer>,
}

/// What a thing drawn with a surface is made of, unless whoever builds it
/// says otherwise ([`Chunk::made_of`]).
pub fn matter_of(surface: Surface) -> Matter {
    match surface {
        Surface::Plaster | Surface::Roughcast | Surface::Mural => Matter::Plaster,
        Surface::Brick
        | Surface::PaleBrick
        | Surface::JointedBrick
        | Surface::OldBrick
        | Surface::WornBrick
        | Surface::PatchedBrick => Matter::Brick,
        Surface::Ashlar
        | Surface::Sandstone
        | Surface::Stone
        | Surface::Carving
        | Surface::Travertine => Matter::Stone,
        Surface::Marble => Matter::Marble,
        Surface::RoofTiles => Matter::Terracotta,
        Surface::Glass | Surface::Window => Matter::Glass,
        Surface::Shutter | Surface::Door | Surface::Wood | Surface::Bark | Surface::PaleBark => {
            Matter::Wood
        }
        // Of a sign: sheet metal; letters go with what they are on.
        Surface::Metal
        | Surface::Grating
        | Surface::Corten
        | Surface::Lettering
        | Surface::LitLettering
        | Surface::Board
        | Surface::LitBoard => Matter::Iron,
        Surface::Sett
        | Surface::Slabs
        | Surface::Cubes
        | Surface::Porphyry
        | Surface::PorphyryPointed
        | Surface::Flagstone
        | Surface::Chevron
        | Surface::SawnSlabs
        | Surface::SplitSlabs
        | Surface::TwoToneCubes
        | Surface::Limestone
        | Surface::Granite
        | Surface::Pebbles
        | Surface::Concrete
        | Surface::Kerb => Matter::Paving,
        // Road paint lies on the asphalt and goes with it.
        Surface::Asphalt | Surface::Paint => Matter::Asphalt,
        Surface::Gravel | Surface::Track => Matter::Gravel,
        // Dirt too: but whoever lays a film says what it lies on, and it is
        // that which breaks.
        Surface::Grass | Surface::Stains => Matter::Earth,
        Surface::Water | Surface::Shallows => Matter::Water,
        Surface::Foliage | Surface::Fronds => Matter::Foliage,
    }
}

impl Chunk {
    /// The buffer of a surface, created on first use: for things made of
    /// what the surface shows ([`matter_of`]).
    pub fn surface(&mut self, surface: Surface) -> &mut MeshBuffer {
        self.made_of(surface, matter_of(surface))
    }

    /// The buffer of what is drawn with a surface but made of something
    /// else: a cornice of stone under a coat of paint, a statue of bronze
    /// drawn as metal.
    pub fn made_of(&mut self, surface: Surface, matter: Matter) -> &mut MeshBuffer {
        self.surfaces.entry((surface, matter)).or_default()
    }

    /// The buffers that have triangles, each with its surface. A surface
    /// comes more than once where things of different matters are drawn
    /// with it ([`Self::pieces`] says which).
    pub fn surfaces(&self) -> impl Iterator<Item = (Surface, &MeshBuffer)> {
        self.pieces().map(|(surface, _, mesh)| (surface, mesh))
    }

    /// The buffers that have triangles, each with the surface it is drawn
    /// with and the matter it is made of.
    pub fn pieces(&self) -> impl Iterator<Item = (Surface, Matter, &MeshBuffer)> {
        self.surfaces
            .iter()
            .filter(|(_, mesh)| !mesh.indices.is_empty())
            .map(|((surface, matter), mesh)| (*surface, *matter, mesh))
    }

    /// Gives the buffers away, surface by surface: a renderer takes them
    /// without copying.
    pub fn into_surfaces(self) -> impl Iterator<Item = (Surface, MeshBuffer)> {
        self.into_pieces().map(|(surface, _, mesh)| (surface, mesh))
    }

    /// Gives the buffers away, each with its surface and its matter.
    pub fn into_pieces(self) -> impl Iterator<Item = (Surface, Matter, MeshBuffer)> {
        self.surfaces
            .into_iter()
            .filter(|(_, mesh)| !mesh.indices.is_empty())
            .map(|((surface, matter), mesh)| (surface, matter, mesh))
    }

    /// Puts what is in another chunk into this one.
    pub(crate) fn take(&mut self, other: Self) {
        for (piece, mesh) in other.surfaces {
            self.surfaces.entry(piece).or_default().append(&mesh);
        }
    }

    /// Moves everything by as much. The textures stay where they are on it.
    pub(crate) fn shift(&mut self, by: Vec3) {
        for mesh in self.surfaces.values_mut() {
            for position in &mut mesh.positions {
                *position = (Vec3::from_array(*position) + by).to_array();
            }
        }
    }

    /// Number of triangles.
    pub fn triangle_count(&self) -> usize {
        self.surfaces.values().map(MeshBuffer::triangle_count).sum()
    }

    /// Where the chunk has got to: what is added from now on can be told
    /// from what is already there.
    pub fn mark(&self) -> Mark {
        Mark(
            self.surfaces
                .iter()
                .map(|(piece, mesh)| (*piece, (mesh.positions.len(), mesh.indices.len())))
                .collect(),
        )
    }

    /// The faces added since a mark, whatever they are made of.
    pub(crate) fn triangles_since(&self, mark: &Mark) -> impl Iterator<Item = [Vec3; 3]> {
        self.surfaces.iter().flat_map(|(piece, mesh)| {
            let already = mark.0.get(piece).map_or(0, |(_, indices)| *indices);
            let added = mesh.indices.get(already..).unwrap_or_default();
            added.as_chunks::<3>().0.iter().filter_map(|corners| {
                let at = |index: u32| mesh.positions.get(index as usize).copied();
                let [a, b, c] = corners.map(|index| at(index).map(Vec3::from_array));
                Some([a?, b?, c?])
            })
        })
    }

    /// The faces added between two marks and drawn with some surfaces, each
    /// whole: a four-sided one comes once, with its four corners.
    pub(crate) fn faces_between(
        &self,
        (from, to): (&Mark, &Mark),
        which: &dyn Fn(Surface) -> bool,
    ) -> Vec<Face> {
        let mut faces = Vec::new();
        for ((surface, matter), mesh) in &self.surfaces {
            if !which(*surface) {
                continue;
            }
            let reached = |mark: &Mark| {
                mark.0
                    .get(&(*surface, *matter))
                    .map(|(_, indices)| *indices)
            };
            let (first, last) = (reached(from).unwrap_or(0), reached(to).unwrap_or(0));
            let added = mesh.indices.get(first..last).unwrap_or_default();
            face::read(mesh, added, (*surface, *matter), &mut faces);
        }
        faces
    }

    /// Changes the tints of what was added between two marks, of some of its
    /// pieces, corner by corner: `tint` is told where the corner
    /// is, which way its face looks, and the tint it has.
    pub(crate) fn tint_between(
        &mut self,
        (from, to): (&Mark, &Mark),
        which: &dyn Fn(Surface, Matter) -> bool,
        tint: &dyn Fn(Vec3, Vec3, Tint) -> Tint,
    ) {
        for (piece, mesh) in self
            .surfaces
            .iter_mut()
            .filter(|(piece, _)| which(piece.0, piece.1))
        {
            let reached = |mark: &Mark| mark.0.get(piece).map_or(0, |(corners, _)| *corners);
            let (first, last) = (reached(from), reached(to));
            let corners = mesh
                .positions
                .iter()
                .zip(&mesh.normals)
                .zip(&mut mesh.colours);
            for ((at, normal), colour) in corners.take(last).skip(first) {
                *colour = tint(Vec3::from_array(*at), Vec3::from_array(*normal), *colour);
            }
        }
    }

    /// Takes away what was added with a surface since a mark over a part of
    /// the plan with four corners, counter-clockwise: the faces that cross
    /// its edge are cut along it.
    pub(crate) fn cut_since(&mut self, mark: &Mark, surface: Surface, hole: &[Vec2; 4]) {
        for (piece, mesh) in &mut self.surfaces {
            if piece.0 == surface {
                let already = mark.0.get(piece).map_or(0, |(_, indices)| *indices);
                cut::cut(mesh, already, hole);
            }
        }
    }

    /// Lifts everything added since a mark: each corner by what `lift` says
    /// for its place on the plan. The same lift everywhere moves a thing
    /// whole; the height of the ground lays it on the ground.
    pub fn lift_since(&mut self, mark: &Mark, lift: &dyn Fn(Vec2) -> f32) {
        for (piece, mesh) in &mut self.surfaces {
            let already = mark.0.get(piece).map_or(0, |(corners, _)| *corners);
            for position in mesh.positions.iter_mut().skip(already) {
                position[1] += lift(Vec2::new(position[0], -position[2]));
            }
        }
    }

    /// Lets everything added since a mark, already lifted by `lift`, go down
    /// into the ground: the corners at the very foot of what stands move
    /// `deep` lower. Beside a carriageway the asphalt is a kerb lower than
    /// the ground the thing was lifted to, and on a slope so is the ground
    /// at its lower side: without roots one would see light under it.
    pub fn root_since(&mut self, mark: &Mark, lift: &dyn Fn(Vec2) -> f32, deep: f32) {
        self.root_some(mark, lift, deep, &|_| true);
    }

    /// The same for what is drawn with some surfaces only: of a house whose
    /// walls have their own footing, the frames and pilasters on them.
    pub fn root_some(
        &mut self,
        mark: &Mark,
        lift: &dyn Fn(Vec2) -> f32,
        deep: f32,
        which: &dyn Fn(Surface) -> bool,
    ) {
        for (piece, mesh) in self.surfaces.iter_mut().filter(|(piece, _)| which(piece.0)) {
            let already = mark.0.get(piece).map_or(0, |(corners, _)| *corners);
            let corners = mesh.positions.iter_mut().zip(&mesh.normals);
            for (position, normal) in corners.skip(already) {
                let level = lift(Vec2::new(position[0], -position[2]));
                // What lies on the ground stays there.
                if (position[1] - level).abs() < 1e-3 && normal[1] < 0.7 {
                    position[1] -= deep;
                }
            }
        }
    }
}

/// How many corners and how many indices each buffer of a chunk had at some
/// moment.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mark(BTreeMap<(Surface, Matter), (usize, usize)>);

/// Where every chunk of a world had got to at some moment.
pub(crate) type Marks = BTreeMap<(i32, i32), Mark>;

/// The geometry of a whole city, cut into cells, and the crowns of its
/// trees, which are few models standing in many places.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct World {
    chunks: BTreeMap<(i32, i32), Chunk>,
    grove: Grove,
}

impl World {
    /// The cell a point of the plan falls in.
    pub fn cell_of(plan: Vec2) -> (i32, i32) {
        (
            (plan.x / CHUNK_METRES).floor() as i32,
            (plan.y / CHUNK_METRES).floor() as i32,
        )
    }

    /// The chunk of the cell a point of the plan falls in.
    pub fn chunk_at(&mut self, plan: Vec2) -> &mut Chunk {
        self.chunks.entry(Self::cell_of(plan)).or_default()
    }

    /// The chunks of the cells a part of the plan touches.
    pub(crate) fn chunks_near(&mut self, area: Aabb) -> impl Iterator<Item = &mut Chunk> {
        let (low, high) = (Self::cell_of(area.min), Self::cell_of(area.max));
        self.chunks
            .iter_mut()
            .filter(move |((column, row), _)| {
                (low.0..=high.0).contains(column) && (low.1..=high.1).contains(row)
            })
            .map(|(_, chunk)| chunk)
    }

    /// All the cells with their chunks.
    pub fn chunks(&self) -> impl Iterator<Item = ((i32, i32), &Chunk)> {
        self.chunks.iter().map(|(cell, chunk)| (*cell, chunk))
    }

    /// Gives the chunks away, cell by cell.
    pub fn into_chunks(self) -> impl Iterator<Item = ((i32, i32), Chunk)> {
        self.chunks.into_iter()
    }

    /// The crowns of the trees: in no chunk, for whoever draws a world must
    /// know they are there.
    pub fn grove(&self) -> &Grove {
        &self.grove
    }

    /// Takes the crowns out of the world, without copying.
    pub fn take_grove(&mut self) -> Grove {
        std::mem::take(&mut self.grove)
    }

    pub(crate) fn grove_mut(&mut self) -> &mut Grove {
        &mut self.grove
    }

    /// Number of triangles the world is made of. The crowns of the trees are
    /// counted as models, once each and not once a tree: how many are drawn
    /// is [`Grove::triangles_planted`].
    pub fn triangle_count(&self) -> usize {
        self.chunks
            .values()
            .map(Chunk::triangle_count)
            .sum::<usize>()
            + self.grove.triangle_count()
    }

    /// Where every chunk has got to (see [`Chunk::mark`]).
    pub fn mark(&self) -> BTreeMap<(i32, i32), Mark> {
        self.chunks
            .iter()
            .map(|(cell, chunk)| (*cell, chunk.mark()))
            .collect()
    }

    /// Hands over every chunk that got something between two marks, with its
    /// own share of them.
    pub(crate) fn each_between(
        &mut self,
        (from, to): (&Marks, &Marks),
        mut with: impl FnMut((&Mark, &Mark), &mut Chunk),
    ) {
        let nothing = Mark::default();
        for (cell, chunk) in &mut self.chunks {
            let marks = [from, to].map(|marks| marks.get(cell).unwrap_or(&nothing));
            if marks[0] != marks[1] {
                with((marks[0], marks[1]), chunk);
            }
        }
    }

    /// Lifts everything added to the world since a mark (see
    /// [`Chunk::lift_since`]).
    pub fn lift_since(&mut self, mark: &BTreeMap<(i32, i32), Mark>, lift: &dyn Fn(Vec2) -> f32) {
        let nothing = Mark::default();
        for (cell, chunk) in &mut self.chunks {
            chunk.lift_since(mark.get(cell).unwrap_or(&nothing), lift);
        }
    }

    /// Lets everything added to the world since a mark go down into the
    /// ground (see [`Chunk::root_since`]).
    pub fn root_since(
        &mut self,
        mark: &BTreeMap<(i32, i32), Mark>,
        lift: &dyn Fn(Vec2) -> f32,
        deep: f32,
    ) {
        let nothing = Mark::default();
        for (cell, chunk) in &mut self.chunks {
            chunk.root_since(mark.get(cell).unwrap_or(&nothing), lift, deep);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_piece_says_what_it_is_made_of_even_when_it_is_drawn_as_something_else() {
        // Every surface is made of something.
        for surface in Surface::ALL {
            let mut chunk = Chunk::default();
            chunk.surface(surface).quad_mapped(
                [Vec3::ZERO, Vec3::X, Vec3::X + Vec3::Y, Vec3::Y],
                Vec3::X,
                -Vec3::Y,
                1.0,
                PLAIN,
            );
            let pieces: Vec<(Surface, Matter)> = chunk.pieces().map(|(s, m, _)| (s, m)).collect();
            assert_eq!(pieces, vec![(surface, matter_of(surface))]);
        }
        assert_eq!(matter_of(Surface::PaleBrick), Matter::Brick);
        assert_eq!(matter_of(Surface::Window), Matter::Glass);
        assert_eq!(matter_of(Surface::Paint), Matter::Asphalt);
        // A cornice of stone drawn with the grain of plaster is stone, next
        // to a wall that is plaster: one surface, two pieces.
        let mut chunk = Chunk::default();
        let square = [Vec3::ZERO, Vec3::X, Vec3::X + Vec3::Y, Vec3::Y];
        chunk
            .surface(Surface::Plaster)
            .quad_mapped(square, Vec3::X, -Vec3::Y, 1.0, PLAIN);
        let mark = chunk.mark();
        chunk.made_of(Surface::Plaster, Matter::Stone).quad_mapped(
            square,
            Vec3::X,
            -Vec3::Y,
            1.0,
            PLAIN,
        );
        let pieces: Vec<(Surface, Matter, usize)> = chunk
            .pieces()
            .map(|(s, m, mesh)| (s, m, mesh.triangle_count()))
            .collect();
        assert_eq!(
            pieces,
            vec![
                (Surface::Plaster, Matter::Plaster, 2),
                (Surface::Plaster, Matter::Stone, 2)
            ]
        );
        assert_eq!(chunk.surfaces().count(), 2);
        assert_eq!(chunk.triangle_count(), 4);
        // What was added since the mark is lifted, whatever it is made of; the rest stays.
        chunk.lift_since(&mark, &|_| 3.0);
        for (_, matter, mesh) in chunk.pieces() {
            let lowest = mesh
                .positions
                .iter()
                .map(|p| p[1])
                .fold(f32::INFINITY, f32::min);
            let expected = if matter == Matter::Stone { 3.0 } else { 0.0 };
            assert!((lowest - expected).abs() < 1e-6, "{matter:?}: {lowest}");
        }
        assert_eq!(chunk.clone().into_pieces().count(), 2);
    }

    #[test]
    fn a_wall_face_gets_normal_tangent_and_handedness() {
        // A wall facing +Z (south): seen from outside, u runs to the right
        // (+X) and v runs down.
        let mut mesh = MeshBuffer::default();
        let corners = [
            Vec3::ZERO,
            Vec3::X * 2.0,
            Vec3::new(2.0, 3.0, 0.0),
            Vec3::Y * 3.0,
        ];
        mesh.quad_mapped(corners, Vec3::X, -Vec3::Y, 1.0, PLAIN);
        assert_eq!(mesh.triangle_count(), 2);
        assert_eq!(mesh.normals[0], [0.0, 0.0, 1.0]);
        assert_eq!(mesh.tangents[0], [1.0, 0.0, 0.0, 1.0]);
        assert_eq!(mesh.uvs[2], [2.0, -3.0]);
        // Mirrored texture coordinates flip the handedness, nothing else.
        let mut mirrored = MeshBuffer::default();
        mirrored.quad_mapped(corners, Vec3::X, Vec3::Y, 1.0, PLAIN);
        assert_eq!(mirrored.tangents[0], [1.0, 0.0, 0.0, -1.0]);
    }

    #[test]
    fn the_ground_faces_up_with_north_at_the_top_of_the_texture() {
        // East, north (-Z) and up; counter-clockwise seen from above.
        let mut mesh = MeshBuffer::default();
        mesh.triangle_mapped(
            [Vec3::ZERO, Vec3::X, -Vec3::Z],
            Vec3::X,
            Vec3::Z,
            1.0,
            PLAIN,
        );
        assert_eq!(mesh.normals[0], [0.0, 1.0, 0.0]);
        assert_eq!(mesh.tangents[0], [1.0, 0.0, 0.0, 1.0]);
    }

    #[test]
    fn faces_without_area_are_dropped_and_blocks_have_five_faces() {
        let mut mesh = MeshBuffer::default();
        mesh.triangle([Vec3::ZERO, Vec3::X, Vec3::X * 2.0], [Vec2::ZERO; 3], PLAIN);
        assert_eq!(mesh.triangle_count(), 0);
        mesh.block(Vec3::ZERO, Vec3::X, Vec3::new(2.0, 1.0, 0.5), 1.0, PLAIN);
        assert_eq!(mesh.triangle_count(), 10);
        // Every face looks away from the middle of the block.
        let centre = Vec3::new(0.0, 0.5, 0.0);
        for (position, normal) in mesh.positions.iter().zip(&mesh.normals) {
            assert!((Vec3::from_array(*position) - centre).dot(Vec3::from_array(*normal)) > 0.0);
        }
    }

    #[test]
    fn rounded_shapes_face_outwards() {
        let outward = |mesh: &MeshBuffer, centre: Vec3| {
            mesh.indices.as_chunks::<3>().0.iter().all(|t| {
                let [a, b, c] = [0, 1, 2].map(|i| Vec3::from_array(mesh.positions[t[i] as usize]));
                let normal = (b - a).cross(c - a);
                // Slivers at the poles have no area; the others look away from the centre.
                normal.length() < 1e-6 || normal.dot((a + b + c) / 3.0 - centre) > 0.0
            })
        };
        let mut post = MeshBuffer::default();
        post.post(Vec3::ZERO, (0.3, 0.2), 4.0, 8, 1.0, PLAIN);
        assert_eq!(post.triangle_count(), 16);
        assert!(outward(&post, Vec3::Y * 2.0));
        let mut blob = MeshBuffer::default();
        blob.blob(Vec3::Y * 5.0, Vec3::new(2.0, 1.5, 2.0), 1.0, PLAIN, 0.5);
        assert!(outward(&blob, Vec3::Y * 5.0));
        // Lit from above: the top keeps its tint, the underside is darker.
        let tints: Vec<f32> = blob.colours.iter().map(|c| c[0]).collect();
        assert!((tints[tints.len() - 1] - 1.0).abs() < 1e-5 && (tints[0] - 0.5).abs() < 1e-5);
        let mut slab = MeshBuffer::default();
        slab.slab(Vec3::Y, Vec3::X, Vec3::ONE, 1.0, PLAIN);
        assert_eq!(slab.triangle_count(), 12);
        assert!(outward(&slab, Vec3::Y * 1.5));
    }

    #[test]
    fn colours_become_linear_tints_and_chunks_follow_the_plan() {
        let white = tint(Colour::WHITE);
        assert!((white[0] - 1.0).abs() < 1e-6);
        let grey = tint(Colour([128, 128, 128]));
        assert!((grey[0] - 0.2158).abs() < 1e-3, "{}", grey[0]);
        assert_eq!(World::cell_of(Vec2::new(-1.0, 85.0)), (-1, 1));
        let mut world = World::default();
        world
            .chunk_at(Vec2::new(10.0, 10.0))
            .surface(Surface::Stone)
            .block(Vec3::ZERO, Vec3::X, Vec3::ONE, 1.0, PLAIN);
        assert_eq!(world.triangle_count(), 10);
        assert_eq!(world.chunks().count(), 1);
    }
}
