//! The city as a glTF 2.0 document: plain enough for every engine.
//!
//! Nothing optional is used: no extensions, positions, normals and texture
//! coordinates as 32-bit floats, one primitive per mesh, one material per
//! surface. What an engine would have to be told (how many times a texture
//! repeats) is already in the numbers: the texture coordinates are scaled
//! here, so a repeating sampler is all it takes.
//!
//! The city is cut into square zones; inside a zone there is one mesh for
//! every surface and every matter, and one node for the crown of every tree,
//! which shows a mesh that other trees show as well ([`super::trees`]). Each
//! mesh says what it is drawn with and what it is made of twice: in its
//! `extras` and in its name (`zone_surface_matter`), because not every
//! importer keeps the extras. The contract is in `docs/PACCHETTO.md`.

use std::collections::BTreeMap;

use rimini_domain::matter::Matter;
use rimini_materials::Surface;
use rimini_worldgen::{CHUNK_METRES, Grove, MeshBuffer, World};
use serde_json::{Map, Value, json};

use super::material::Skin;
use super::slim::{Slim, slim};
use super::trees::{self, Seen};
use super::{Layout, Painter, Shape, Tangents};

/// Component types of glTF accessors.
pub(crate) const UNSIGNED_BYTE: u32 = 5121;
/// See [`UNSIGNED_BYTE`].
pub(crate) const UNSIGNED_SHORT: u32 = 5123;
/// See [`UNSIGNED_BYTE`].
pub(crate) const UNSIGNED_INT: u32 = 5125;
/// See [`UNSIGNED_BYTE`].
pub(crate) const FLOAT: u32 = 5126;
/// What a buffer view is for: corners.
const ARRAY_BUFFER: u32 = 34962;
/// What a buffer view is for: the corners of the triangles.
const ELEMENT_ARRAY_BUFFER: u32 = 34963;
/// Triangles, three corners each.
pub(crate) const TRIANGLES: u32 = 4;

/// What the document says about itself.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct About {
    /// The name of the city.
    pub name: String,
    /// Whose data it is, in one line.
    pub copyright: String,
    /// Which program wrote it.
    pub generator: String,
    /// The version of the format of the package.
    pub format: u32,
}

/// A square of cells of the world that travel together.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Zone {
    east: i32,
    north: i32,
}

impl Zone {
    /// The zone a cell of the world falls in, with zones `cells` cells wide.
    pub(crate) fn of(cell: (i32, i32), cells: i32) -> Self {
        let cells = cells.max(1);
        Self {
            east: cell.0.div_euclid(cells),
            north: cell.1.div_euclid(cells),
        }
    }

    /// Its name: how many zones east (`e`) or west (`o`, *ovest*) of the
    /// origin, then how many north (`n`) or south (`s`). Letters and digits
    /// only: no engine has to rename it.
    pub(crate) fn name(self) -> String {
        let east = if self.east >= 0 { 'e' } else { 'o' };
        let north = if self.north >= 0 { 'n' } else { 's' };
        format!(
            "{east}{:02}{north}{:02}",
            self.east.unsigned_abs(),
            self.north.unsigned_abs()
        )
    }

    /// The square it covers on the plan: west, south, east, north, in
    /// metres from the origin, with zones `cells` cells wide.
    pub(crate) fn square(self, cells: i32) -> [f32; 4] {
        let side = cells.max(1) as f32 * CHUNK_METRES;
        let (west, south) = (self.east as f32 * side, self.north as f32 * side);
        [west, south, west + side, south + side]
    }
}

/// The name of a piece of the city: whose it is (a zone, or a model of
/// crown), surface, matter. The first and the last have no underscore in
/// them, so the three are told apart again.
pub(crate) fn piece_name(whose: &str, surface: Surface, matter: Matter) -> String {
    format!("{whose}_{}_{}", surface.slug(), matter.slug())
}

/// What became of the triangles of a surface and a matter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Tally {
    /// Written.
    pub written: usize,
    /// Left out because they have no area.
    pub dropped: usize,
}

/// How much was written.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Counts {
    /// Triangles, by what they are drawn with and made of. Those of the
    /// crowns are counted once a model, not once a tree.
    pub pieces: BTreeMap<(Surface, Matter), Tally>,
    /// Corners written.
    pub vertices: usize,
    /// Meshes, the crowns among them.
    pub meshes: usize,
    /// Zones.
    pub zones: usize,
    /// Materials.
    pub materials: usize,
    /// Models of crown.
    pub crowns: usize,
    /// Trees: nodes that show one of the crowns.
    pub trees: usize,
}

impl Counts {
    /// Triangles written.
    pub(crate) fn triangles(&self) -> usize {
        self.pieces.values().map(|tally| tally.written).sum()
    }

    /// Triangles of the generator left out because they have no area.
    pub(crate) fn dropped(&self) -> usize {
        self.pieces.values().map(|tally| tally.dropped).sum()
    }
}

/// The document, ready to be written.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Document {
    /// The JSON part.
    pub json: Value,
    /// The binary part: geometry, and the pictures when they travel inside.
    pub bin: Vec<u8>,
    /// The pictures that travel beside the document: path and bytes.
    pub files: Vec<(String, Vec<u8>)>,
    /// How much there is.
    pub counts: Counts,
}

/// The arrays of the document as they grow.
#[derive(Debug)]
pub(super) struct Builder {
    layout: Layout,
    bin: Vec<u8>,
    views: Vec<Value>,
    accessors: Vec<Value>,
    pub(super) images: Vec<Value>,
    pub(super) textures: Vec<Value>,
    pub(super) materials: Vec<Value>,
    pub(super) skins: BTreeMap<Surface, Skin>,
    meshes: Vec<Value>,
    pub(super) files: Vec<(String, Vec<u8>)>,
    counts: Counts,
}

impl Builder {
    pub(super) fn new(layout: Layout) -> Self {
        Self {
            layout,
            bin: Vec::new(),
            views: Vec::new(),
            accessors: Vec::new(),
            images: Vec::new(),
            textures: Vec::new(),
            materials: Vec::new(),
            skins: BTreeMap::new(),
            meshes: Vec::new(),
            files: Vec::new(),
            counts: Counts::default(),
        }
    }

    /// Adds bytes to the binary part, on a four-byte boundary, and a view
    /// on them. Returns the number of the view.
    fn view(&mut self, bytes: &[u8], target: Option<u32>) -> usize {
        while !self.bin.len().is_multiple_of(4) {
            self.bin.push(0);
        }
        let mut view = json!({
            "buffer": 0,
            "byteOffset": self.bin.len(),
            "byteLength": bytes.len(),
        });
        if let Some(target) = target {
            view["target"] = json!(target);
        }
        self.bin.extend_from_slice(bytes);
        self.views.push(view);
        self.views.len() - 1
    }

    /// Adds an array of numbers and the accessor that describes it.
    /// Returns the number of the accessor.
    fn accessor(&mut self, bytes: &[u8], count: usize, mut facts: Value, target: u32) -> usize {
        facts["bufferView"] = json!(self.view(bytes, Some(target)));
        facts["count"] = json!(count);
        self.accessors.push(facts);
        self.accessors.len() - 1
    }

    /// Adds a picture (a JPEG or a PNG file) and the texture that shows it.
    /// Returns the number of the texture.
    pub(super) fn picture(&mut self, name: &str, bytes: Vec<u8>) -> usize {
        let is_png = bytes.starts_with(&[0x89, b'P', b'N', b'G']);
        let (kind, ending) = if is_png {
            ("image/png", "png")
        } else {
            ("image/jpeg", "jpg")
        };
        let image = match self.layout {
            Layout::OneFile => json!({
                "name": name,
                "mimeType": kind,
                "bufferView": self.view(&bytes, None),
            }),
            Layout::Separate => {
                let path = format!("texture/{name}.{ending}");
                let image = json!({ "name": name, "uri": path });
                self.files.push((path, bytes));
                image
            }
        };
        self.images.push(image);
        self.textures
            .push(json!({ "name": name, "sampler": 0, "source": self.images.len() - 1 }));
        self.textures.len() - 1
    }

    /// The corners of a mesh as accessors: positions (with the box around
    /// them), normals, texture coordinates, tangents if there are any, tints
    /// if any corner has one.
    fn attributes(&mut self, mesh: &Slim) -> Value {
        let count = mesh.positions.len();
        let (mut low, mut high) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
        for position in &mesh.positions {
            for axis in 0..3 {
                low[axis] = low[axis].min(position[axis]);
                high[axis] = high[axis].max(position[axis]);
            }
        }
        let float = |kind: &str| json!({ "componentType": FLOAT, "type": kind });
        let mut position = float("VEC3");
        position["min"] = json!(low);
        position["max"] = json!(high);
        let mut arrays = vec![
            ("POSITION", floats(&mesh.positions), position),
            ("NORMAL", floats(&mesh.normals), float("VEC3")),
            ("TEXCOORD_0", floats(&mesh.uvs), float("VEC2")),
        ];
        if !mesh.tangents.is_empty() {
            arrays.push(("TANGENT", floats(&mesh.tangents), float("VEC4")));
        }
        if mesh.tints.iter().any(|tint| *tint != [u8::MAX; 4]) {
            let facts =
                json!({ "componentType": UNSIGNED_BYTE, "type": "VEC4", "normalized": true });
            arrays.push(("COLOR_0", mesh.tints.concat(), facts));
        }
        let mut attributes = Map::new();
        for (name, bytes, facts) in arrays {
            let accessor = self.accessor(&bytes, count, facts, ARRAY_BUFFER);
            attributes.insert(name.to_owned(), json!(accessor));
        }
        Value::Object(attributes)
    }

    /// Adds a mesh: one primitive, one material. Returns its number; `None`
    /// when no triangle of it has an area.
    pub(super) fn mesh(
        &mut self,
        mesh: &MeshBuffer,
        (surface, matter): (Surface, Matter),
        skin: Skin,
        tangents: Tangents,
        (name, extras): (&str, &Value),
    ) -> Option<usize> {
        let slim = slim(mesh, skin.stretch, tangents, surface.cut_out());
        let tally = self.counts.pieces.entry((surface, matter)).or_default();
        tally.dropped += slim.dropped;
        tally.written += slim.indices.len() / 3;
        if slim.indices.is_empty() {
            return None;
        }
        self.counts.vertices += slim.positions.len();
        let attributes = self.attributes(&slim);
        // Sixteen bits where they are enough; 65535 itself is not a corner
        // one may name (engines read it as "start again").
        let short = slim.positions.len() < usize::from(u16::MAX);
        let (bytes, component): (Vec<u8>, u32) = if short {
            let indices = slim.indices.iter().map(|index| *index as u16);
            (indices.flat_map(u16::to_le_bytes).collect(), UNSIGNED_SHORT)
        } else {
            let indices = slim.indices.iter().copied();
            (indices.flat_map(u32::to_le_bytes).collect(), UNSIGNED_INT)
        };
        let indices = self.accessor(
            &bytes,
            slim.indices.len(),
            json!({ "componentType": component, "type": "SCALAR" }),
            ELEMENT_ARRAY_BUFFER,
        );
        self.meshes.push(json!({
            "name": name,
            "primitives": [{
                "attributes": attributes,
                "indices": indices,
                "material": skin.material,
                "mode": TRIANGLES,
            }],
            "extras": extras,
        }));
        Some(self.meshes.len() - 1)
    }

    /// What the builder gathered, as a document whose scene is the zones
    /// with what hangs from each. The arrays that would be empty are left
    /// out: glTF does not allow them.
    fn finished(
        mut self,
        zones: BTreeMap<Zone, Vec<Value>>,
        cells: i32,
        about: &About,
    ) -> Document {
        self.counts.zones = zones.len();
        self.counts.meshes = self.meshes.len();
        self.counts.materials = self.materials.len();
        let mut buffer = json!({ "byteLength": self.bin.len() });
        if self.layout == Layout::Separate {
            buffer["uri"] = json!("citta.bin");
        }
        let mut json = Map::new();
        for (name, array) in [
            ("accessors", self.accessors),
            ("bufferViews", self.views),
            ("images", self.images),
            ("textures", self.textures),
            ("materials", self.materials),
            ("meshes", self.meshes),
        ] {
            if !array.is_empty() {
                json.insert(name.to_owned(), Value::Array(array));
            }
        }
        if json.contains_key("textures") {
            // Textures repeat, and are read smoothly from near and from afar.
            json.insert(
                "samplers".to_owned(),
                json!([{ "magFilter": 9729, "minFilter": 9987, "wrapS": 10497, "wrapT": 10497 }]),
            );
        }
        if !self.bin.is_empty() {
            json.insert("buffers".to_owned(), json!([buffer]));
        }
        json.insert(
            "asset".to_owned(),
            json!({
                "version": "2.0",
                "generator": about.generator,
                "copyright": about.copyright,
                "extras": { "formato": about.format },
            }),
        );
        json.insert("scene".to_owned(), json!(0));
        json.insert(
            "scenes".to_owned(),
            json!([{ "name": about.name, "nodes": [0] }]),
        );
        json.insert(
            "nodes".to_owned(),
            Value::Array(hung(zones, cells, &about.name)),
        );
        Document {
            json: Value::Object(json),
            bin: self.bin,
            files: self.files,
            counts: self.counts,
        }
    }
}

/// The nodes of the document: the city, its zones, what hangs from each.
/// The city is the first.
fn hung(zones: BTreeMap<Zone, Vec<Value>>, cells: i32, name: &str) -> Vec<Value> {
    let mut nodes = vec![Value::Null];
    let mut roots = Vec::new();
    for (zone, pieces) in zones {
        let first = nodes.len();
        nodes.extend(pieces);
        let [west, south, east, north] = zone.square(cells);
        let children: Vec<usize> = (first..nodes.len()).collect();
        nodes.push(json!({
            "name": format!("zona_{}", zone.name()),
            "children": children,
            "extras": { "zona": zone.name(), "ovest": west, "sud": south, "est": east, "nord": north },
        }));
        roots.push(nodes.len() - 1);
    }
    if let Some(root) = nodes.first_mut() {
        *root = json!({ "name": name, "children": roots });
    }
    nodes
}

/// Little-endian bytes of some rows of numbers.
fn floats<const N: usize>(rows: &[[f32; N]]) -> Vec<u8> {
    let numbers = rows.iter().flatten();
    numbers.flat_map(|number| number.to_le_bytes()).collect()
}

/// The meshes of the world put together zone by zone, each with its surface
/// and its matter.
fn zoned(world: World, cells: i32) -> BTreeMap<(Zone, Surface, Matter), MeshBuffer> {
    let mut merged: BTreeMap<(Zone, Surface, Matter), MeshBuffer> = BTreeMap::new();
    for (cell, chunk) in world.into_chunks() {
        let zone = Zone::of(cell, cells);
        for (surface, matter, mesh) in chunk.into_pieces() {
            merged
                .entry((zone, surface, matter))
                .or_default()
                .append(&mesh);
        }
    }
    merged
}

/// Makes the document of a city: what stands in its chunks, and the crowns
/// of its trees as seen from near. `painter` gives the texture of a surface
/// at a size, as it does for the game.
pub(crate) fn city(
    world: World,
    grove: &Grove,
    about: &About,
    painter: Painter,
    shape: Shape,
) -> Result<Document, String> {
    let mut builder = Builder::new(shape.layout);
    let mut zones: BTreeMap<Zone, Vec<Value>> = BTreeMap::new();
    for ((zone, surface, matter), mesh) in zoned(world, shape.zone_cells) {
        let skin = builder.skin(surface, painter, shape)?;
        let name = piece_name(&zone.name(), surface, matter);
        let extras = json!({
            "materia": matter.slug(),
            "superficie": surface.slug(),
            "zona": zone.name(),
        });
        let piece = (surface, matter);
        if let Some(number) = builder.mesh(&mesh, piece, skin, shape.tangents, (&name, &extras)) {
            let node = json!({ "name": name, "mesh": number, "extras": extras });
            zones.entry(zone).or_default().push(node);
        }
    }
    trees::plant(
        &mut builder,
        grove,
        Seen::Near,
        (painter, shape),
        &mut zones,
    )?;
    Ok(builder.finished(zones, shape.zone_cells, about))
}

/// Makes the document of the crowns of a city as seen from afar: the same
/// trees in the same places, each with fewer and larger sprays.
pub(crate) fn far_crowns(
    grove: &Grove,
    about: &About,
    painter: Painter,
    shape: Shape,
) -> Result<Document, String> {
    let mut builder = Builder::new(shape.layout);
    let mut zones: BTreeMap<Zone, Vec<Value>> = BTreeMap::new();
    trees::plant(&mut builder, grove, Seen::Far, (painter, shape), &mut zones)?;
    Ok(builder.finished(zones, shape.zone_cells, about))
}

impl Builder {
    /// Counts the models of crown and the trees that show them.
    pub(super) fn count_trees(&mut self, crowns: usize, trees: usize) {
        self.counts.crowns += crowns;
        self.counts.trees += trees;
    }
}

#[cfg(test)]
mod tests {
    use glam::{Vec2, Vec3};

    use super::*;

    #[test]
    fn a_zone_has_a_name_no_engine_has_to_change_and_pieces_are_told_apart_by_theirs() {
        assert_eq!(Zone::of((0, 0), 2).name(), "e00n00");
        assert_eq!(Zone::of((1, 1), 2).name(), "e00n00");
        assert_eq!(Zone::of((2, -1), 2).name(), "e01s01");
        assert_eq!(Zone::of((-1, 5), 2).name(), "o01n02");
        assert_eq!(Zone::of((-4, -5), 2).name(), "o02s03");
        // A zone of no cells is a zone of one.
        assert_eq!(Zone::of((3, -3), 0).name(), "e03s03");
        // The square of a zone holds the cells it is made of.
        assert_eq!(Zone::of((-1, 5), 2).square(2), [-160.0, 320.0, 0.0, 480.0]);

        // Zone and matter have no underscore, so the surface is what is between them.
        for matter in Matter::ALL {
            assert!(!matter.slug().contains('_'), "{matter:?}");
        }
        let zone = Zone::of((-4, 7), 2).name();
        for surface in Surface::ALL {
            let name = piece_name(&zone, surface, Matter::Stone);
            let (first, rest) = name.split_once('_').expect("a zone");
            let (middle, last) = rest.rsplit_once('_').expect("a matter");
            assert_eq!((first, middle, last), ("o02n03", surface.slug(), "stone"));
            assert!(
                name.chars()
                    .all(|letter| letter.is_ascii_alphanumeric() || letter == '_'),
                "{name}"
            );
        }
    }

    #[test]
    fn a_texture_that_repeats_more_often_is_already_so_in_the_numbers() {
        let about = About {
            name: "Prova".to_owned(),
            copyright: String::new(),
            generator: String::new(),
            format: 1,
        };
        let mut world = World::default();
        let square = [Vec3::ZERO, Vec3::X, Vec3::X + Vec3::Y, Vec3::Y];
        let tile = Surface::Brick.tile_metres();
        world
            .chunk_at(Vec2::ZERO)
            .surface(Surface::Brick)
            .quad_mapped(square, Vec3::X, -Vec3::Y, tile, [1.0; 4]);
        // Bricks photographed on a piece a quarter as wide as the geometry counts.
        let painter = |surface: Surface, _: u32| rimini_materials::Texture {
            tile_metres: tile / 4.0,
            ..rimini_materials::paint(surface, 32)
        };
        let shape = Shape::default();
        let document = city(world, &Grove::default(), &about, &painter, shape).expect("a document");
        let uv = &document.json["accessors"][2];
        assert_eq!(uv["type"], "VEC2");
        let view = uv["bufferView"].as_u64().expect("a view") as usize;
        let from = document.json["bufferViews"][view]["byteOffset"]
            .as_u64()
            .expect("an offset") as usize;
        let across: Vec<f32> = document.bin[from..from + 32]
            .as_chunks::<8>()
            .0
            .iter()
            .map(|pair| f32::from_le_bytes([pair[0], pair[1], pair[2], pair[3]]))
            .collect();
        let widest = across.iter().copied().fold(f32::NEG_INFINITY, f32::max)
            - across.iter().copied().fold(f32::INFINITY, f32::min);
        assert!((widest - 4.0 / tile).abs() < 1e-3, "{across:?}");
        // White everywhere: no array of tints. Nobody asked for tangents.
        let attributes = &document.json["meshes"][0]["primitives"][0]["attributes"];
        assert!(attributes.get("COLOR_0").is_none() && attributes.get("TANGENT").is_none());
    }
}
