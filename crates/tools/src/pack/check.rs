//! Reading a written city back and checking that it holds together.
//!
//! `pack` runs this on what it has just written, and fails if anything is
//! out of place: a package that reaches whoever downloads it has been read
//! once already. It is not a validator of glTF (the Khronos one is, see
//! `docs/PACCHETTO.md`): it checks what *we* promise — every array where the
//! document says, every corner named by a triangle there, the box around the
//! positions true, normals and tangents of length one, no triangle without
//! area, for every mesh what it is drawn with and what it is made of, every
//! mesh and every tree in the scene. And then that what was read is what the
//! generator made ([`Census`]): as many triangles of every surface and
//! matter, as many trees, and the same box around everything.

use std::collections::BTreeMap;
use std::path::Path;

use glam::{Affine3A, Quat, Vec3};
use rimini_domain::matter::Matter;
use rimini_materials::Surface;
use rimini_worldgen::{Grove, World};
use serde_json::Value;

use super::gltf::{
    Counts, FLOAT, TRIANGLES, UNSIGNED_BYTE, UNSIGNED_INT, UNSIGNED_SHORT, piece_name,
};
use super::slim::LEAST_AREA;
use super::trees;

/// `glTF` in ASCII, as the four bytes a binary file starts with.
const MAGIC: u32 = 0x4654_6C67;
/// The kind of the chunk that holds the document: `JSON`.
const JSON_CHUNK: u32 = 0x4E4F_534A;
/// The kind of the chunk that holds the arrays: `BIN`.
const BIN_CHUNK: u32 = 0x004E_4942;
/// How far from one the length of a normal or of a tangent may be: what the
/// validator of Khronos allows.
const NEARLY: f32 = 5e-4;
/// How far the box around what was read may be from the one around what was
/// generated, in metres.
const SAME_BOX: f32 = 0.01;

/// The bytes of a binary glTF file from its two parts.
pub(crate) fn glb_header(json: usize, bin: usize) -> Result<[u8; 20], String> {
    let total = u32::try_from(12 + 8 + json + 8 + bin)
        .map_err(|_| "the city does not fit a binary glTF file (4 GB)".to_owned())?;
    let mut header = [0_u8; 20];
    header[..4].copy_from_slice(&MAGIC.to_le_bytes());
    header[4..8].copy_from_slice(&2_u32.to_le_bytes());
    header[8..12].copy_from_slice(&total.to_le_bytes());
    header[12..16].copy_from_slice(&(json as u32).to_le_bytes());
    header[16..20].copy_from_slice(&JSON_CHUNK.to_le_bytes());
    Ok(header)
}

/// The eight bytes before the arrays of a binary glTF file.
pub(crate) fn bin_header(bin: usize) -> [u8; 8] {
    let mut header = [0_u8; 8];
    header[..4].copy_from_slice(&(bin as u32).to_le_bytes());
    header[4..].copy_from_slice(&BIN_CHUNK.to_le_bytes());
    header
}

/// A city read back: the document and its arrays.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Read {
    /// The document.
    pub json: Value,
    /// The arrays.
    pub bin: Vec<u8>,
}

/// The box around some points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Hull {
    /// The lowest corner.
    pub low: Vec3,
    /// The highest corner.
    pub high: Vec3,
}

impl Default for Hull {
    fn default() -> Self {
        Self {
            low: Vec3::INFINITY,
            high: Vec3::NEG_INFINITY,
        }
    }
}

impl Hull {
    fn add(&mut self, point: Vec3) {
        self.low = self.low.min(point);
        self.high = self.high.max(point);
    }
}

/// What the generator made, counted before it is written: what is read back
/// must be the same.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Census {
    /// Triangles, by what they are drawn with and made of; those of the
    /// crowns once a model.
    pub pieces: BTreeMap<(Surface, Matter), usize>,
    /// Trees with a crown.
    pub trees: usize,
    /// The box around everything, crowns in their places too.
    pub hull: Hull,
}

impl Census {
    /// Counts what is in the chunks of a world and the crowns of its trees,
    /// as seen from near.
    pub(crate) fn of(world: &World, grove: &Grove) -> Self {
        let mut census = Self::default();
        for (_, chunk) in world.chunks() {
            for (surface, matter, mesh) in chunk.pieces() {
                *census.pieces.entry((surface, matter)).or_default() += mesh.triangle_count();
                for index in &mesh.indices {
                    if let Some(position) = mesh.positions.get(*index as usize) {
                        census.hull.add(Vec3::from_array(*position));
                    }
                }
            }
        }
        census.trees = grove.trees().len();
        for crown in grove.crowns() {
            *census.pieces.entry(trees::PIECE).or_default() += crown.near.triangle_count();
        }
        for tree in grove.trees() {
            let Some(crown) = grove.crowns().get(tree.crown) else {
                continue;
            };
            for position in &crown.near.positions {
                census.hull.add(tree.place(Vec3::from_array(*position)));
            }
        }
        census
    }

    /// Compares what was read back with what the generator made: nothing
    /// lost on the way but the triangles without area, which were counted.
    pub(crate) fn compare(&self, read: &Summary, written: &Counts) -> Result<(), String> {
        for (piece, generated) in &self.pieces {
            let dropped = written.pieces.get(piece).map_or(0, |tally| tally.dropped);
            let found = read.pieces.get(piece).copied().unwrap_or_default();
            if found + dropped != *generated {
                return Err(format!(
                    "{piece:?}: {generated} triangles generated, {found} read back, {dropped} left out"
                ));
            }
        }
        if read
            .pieces
            .keys()
            .any(|piece| !self.pieces.contains_key(piece))
        {
            return Err("something was read back that nobody generated".to_owned());
        }
        if read.trees != self.trees {
            return Err(format!("{} trees of {}", read.trees, self.trees));
        }
        let apart = (read.hull.low - self.hull.low)
            .abs()
            .max((read.hull.high - self.hull.high).abs());
        if apart.is_nan() || apart.max_element() > SAME_BOX {
            return Err(format!(
                "the box around everything is {:?}, it was {:?}",
                read.hull, self.hull
            ));
        }
        Ok(())
    }
}

/// What a checked city holds.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Summary {
    /// Triangles by what they are drawn with and made of, once a mesh.
    pub pieces: BTreeMap<(Surface, Matter), usize>,
    /// Triangles drawn when everything is: those of a crown once a tree.
    pub drawn: usize,
    /// Corners.
    pub vertices: usize,
    /// Meshes.
    pub meshes: usize,
    /// Pictures.
    pub pictures: usize,
    /// Nodes that show a mesh others may show too: the trees.
    pub trees: usize,
    /// The box around everything.
    pub hull: Hull,
}

impl Summary {
    /// Triangles in all, once a mesh.
    pub(crate) fn triangles(&self) -> usize {
        self.pieces.values().sum()
    }

    /// Triangles by what they are made of.
    pub(crate) fn by_matter(&self) -> BTreeMap<Matter, usize> {
        let mut by_matter = BTreeMap::new();
        for ((_, matter), triangles) in &self.pieces {
            *by_matter.entry(*matter).or_default() += triangles;
        }
        by_matter
    }
}

fn word(bytes: &[u8], at: usize) -> Result<u32, String> {
    bytes
        .get(at..at + 4)
        .and_then(|four| <[u8; 4]>::try_from(four).ok())
        .map(u32::from_le_bytes)
        .ok_or_else(|| format!("the file ends before byte {}", at + 4))
}

/// Takes a binary glTF file apart: header, document, arrays.
pub(crate) fn glb(mut bytes: Vec<u8>) -> Result<Read, String> {
    if word(&bytes, 0)? != MAGIC || word(&bytes, 4)? != 2 {
        return Err("not a binary glTF 2.0 file".to_owned());
    }
    if word(&bytes, 8)? as usize != bytes.len() {
        return Err(format!(
            "the header says {} bytes, the file has {}",
            word(&bytes, 8)?,
            bytes.len()
        ));
    }
    let json_length = word(&bytes, 12)? as usize;
    if word(&bytes, 16)? != JSON_CHUNK || !json_length.is_multiple_of(4) {
        return Err("the first chunk is not a JSON chunk on a four-byte boundary".to_owned());
    }
    let json_end = 20 + json_length;
    let json = bytes
        .get(20..json_end)
        .ok_or("the JSON chunk is longer than the file")?;
    let json: Value = serde_json::from_slice(json).map_err(|error| error.to_string())?;
    if json_end == bytes.len() {
        return Ok(Read {
            json,
            bin: Vec::new(),
        });
    }
    let bin_length = word(&bytes, json_end)? as usize;
    if word(&bytes, json_end + 4)? != BIN_CHUNK || !bin_length.is_multiple_of(4) {
        return Err("the second chunk is not a BIN chunk on a four-byte boundary".to_owned());
    }
    if json_end + 8 + bin_length != bytes.len() {
        return Err("the chunks do not fill the file".to_owned());
    }
    let bin = bytes.split_off(json_end + 8);
    Ok(Read { json, bin })
}

/// Reads a city from a `.glb` file, or from a `.gltf` file with its arrays
/// beside it.
pub(crate) fn open(path: &Path) -> Result<Read, String> {
    let problem = |what: &Path, error: &dyn std::fmt::Display| {
        format!("cannot read {}: {error}", what.display())
    };
    let bytes = std::fs::read(path).map_err(|error| problem(path, &error))?;
    if path.extension().is_some_and(|kind| kind == "glb") {
        return glb(bytes).map_err(|error| problem(path, &error));
    }
    let json: Value = serde_json::from_slice(&bytes).map_err(|error| problem(path, &error))?;
    let folder = path.parent().unwrap_or(Path::new("."));
    let bin = match json["buffers"][0]["uri"].as_str() {
        Some(uri) => {
            let beside = folder.join(uri);
            std::fs::read(&beside).map_err(|error| problem(&beside, &error))?
        }
        None => Vec::new(),
    };
    Ok(Read { json, bin })
}

/// A number of the document that must be there.
fn number(value: &Value, key: &str) -> Result<usize, String> {
    value[key]
        .as_u64()
        .map(|number| number as usize)
        .ok_or_else(|| format!("`{key}` is missing in {}", brief(value)))
}

/// The start of a piece of the document, for a message.
fn brief(value: &Value) -> String {
    let text = value.to_string();
    match text.char_indices().nth(160) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text,
    }
}

/// An array of the document that must be there.
fn array<'a>(json: &'a Value, key: &str) -> Result<&'a [Value], String> {
    json[key]
        .as_array()
        .map(Vec::as_slice)
        .ok_or_else(|| format!("the document has no `{key}`"))
}

impl Read {
    /// The bytes an accessor describes, after checking that it is of the
    /// kind expected and that it lies whole inside its view and its buffer.
    fn bytes(
        &self,
        accessor: usize,
        components: &[u32],
        kind: &str,
    ) -> Result<(&[u8], u32), String> {
        let facts = array(&self.json, "accessors")?
            .get(accessor)
            .ok_or_else(|| format!("there is no accessor {accessor}"))?;
        let component = number(facts, "componentType")? as u32;
        if !components.contains(&component) || facts["type"] != kind {
            return Err(format!(
                "accessor {accessor} is not {kind} of {components:?}"
            ));
        }
        let width = match component {
            UNSIGNED_BYTE => 1,
            UNSIGNED_SHORT => 2,
            _ => 4,
        };
        let parts = match kind {
            "SCALAR" => 1,
            "VEC2" => 2,
            "VEC3" => 3,
            _ => 4,
        };
        let length = number(facts, "count")? * width * parts;
        let view = array(&self.json, "bufferViews")?
            .get(number(facts, "bufferView")?)
            .ok_or_else(|| format!("accessor {accessor} names a view that is not there"))?;
        let from = number(view, "byteOffset")?;
        let within = facts["byteOffset"].as_u64().unwrap_or(0) as usize;
        if !from.is_multiple_of(4) || !within.is_multiple_of(4) || view.get("byteStride").is_some()
        {
            return Err(format!(
                "accessor {accessor} is not on a four-byte boundary"
            ));
        }
        if within + length > number(view, "byteLength")? {
            return Err(format!("accessor {accessor} is longer than its view"));
        }
        let bytes = self
            .bin
            .get(from + within..from + within + length)
            .ok_or_else(|| format!("accessor {accessor} is outside the buffer"))?;
        Ok((bytes, component))
    }

    /// The numbers of an accessor of floats.
    fn floats<const N: usize>(&self, accessor: usize, kind: &str) -> Result<Vec<[f32; N]>, String> {
        let (bytes, _) = self.bytes(accessor, &[FLOAT], kind)?;
        let numbers = bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|four| f32::from_le_bytes(*four));
        let numbers: Vec<f32> = numbers.collect();
        if numbers.iter().any(|number| !number.is_finite()) {
            return Err(format!("accessor {accessor} holds what is not a number"));
        }
        Ok(numbers.as_chunks::<N>().0.to_vec())
    }

    /// The corners the triangles of an accessor name.
    fn indices(&self, accessor: usize) -> Result<(Vec<u32>, u32), String> {
        let (bytes, component) = self.bytes(accessor, &[UNSIGNED_SHORT, UNSIGNED_INT], "SCALAR")?;
        let indices = if component == UNSIGNED_SHORT {
            let short = bytes.as_chunks::<2>().0.iter();
            short
                .map(|two| u32::from(u16::from_le_bytes(*two)))
                .collect()
        } else {
            let long = bytes.as_chunks::<4>().0.iter();
            long.map(|four| u32::from_le_bytes(*four)).collect()
        };
        Ok((indices, component))
    }
}

/// The corners of a primitive, checked one array at a time. Returns the
/// positions.
fn corners(read: &Read, primitive: &Value) -> Result<Vec<[f32; 3]>, String> {
    let attributes = &primitive["attributes"];
    let positions: Vec<[f32; 3]> = read.floats(number(attributes, "POSITION")?, "VEC3")?;
    let facts = &array(&read.json, "accessors")?[number(attributes, "POSITION")?];
    let (mut low, mut high) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
    for position in &positions {
        for axis in 0..3 {
            low[axis] = low[axis].min(position[axis]);
            high[axis] = high[axis].max(position[axis]);
        }
    }
    let said = |key: &str| serde_json::from_value::<[f32; 3]>(facts[key].clone()).ok();
    if said("min") != Some(low) || said("max") != Some(high) {
        return Err(format!(
            "the box around the positions is not {low:?}…{high:?}"
        ));
    }
    let count = positions.len();
    let normals: Vec<[f32; 3]> = read.floats(number(attributes, "NORMAL")?, "VEC3")?;
    let uvs: Vec<[f32; 2]> = read.floats(number(attributes, "TEXCOORD_0")?, "VEC2")?;
    if normals.len() != count || uvs.len() != count {
        return Err("corners, normals and texture coordinates are not as many".to_owned());
    }
    let is_unit = |direction: [f32; 3]| (Vec3::from_array(direction).length() - 1.0).abs() < NEARLY;
    if !normals.iter().all(|normal| is_unit(*normal)) {
        return Err("a normal is not of length one".to_owned());
    }
    if let Some(accessor) = attributes["TANGENT"].as_u64() {
        let tangents: Vec<[f32; 4]> = read.floats(accessor as usize, "VEC4")?;
        let sound = |tangent: &[f32; 4]| {
            is_unit([tangent[0], tangent[1], tangent[2]]) && tangent[3].abs() == 1.0
        };
        if tangents.len() != count || !tangents.iter().all(sound) {
            return Err("a tangent is not of length one with a side".to_owned());
        }
    }
    if let Some(accessor) = attributes["COLOR_0"].as_u64() {
        let (bytes, _) = read.bytes(accessor as usize, &[UNSIGNED_BYTE], "VEC4")?;
        let facts = &array(&read.json, "accessors")?[accessor as usize];
        if bytes.len() != count * 4 || facts["normalized"] != true {
            return Err("the tints are not one for every corner, as fractions".to_owned());
        }
    }
    Ok(positions)
}

/// One primitive: its corners and its triangles. Returns the positions and
/// how many triangles there are.
fn primitive(read: &Read, primitive: &Value) -> Result<(Vec<[f32; 3]>, usize), String> {
    if number(primitive, "mode")? as u32 != TRIANGLES {
        return Err("a primitive is not made of triangles".to_owned());
    }
    let positions = corners(read, primitive)?;
    let (indices, component) = read.indices(number(primitive, "indices")?)?;
    if indices.is_empty() || !indices.len().is_multiple_of(3) {
        return Err("the corners of the triangles are not three by three".to_owned());
    }
    // Thirty-two bits only where sixteen are not enough.
    let long = positions.len() >= usize::from(u16::MAX);
    if long != (component == UNSIGNED_INT) {
        return Err(format!(
            "{} corners are named with the wrong width",
            positions.len()
        ));
    }
    for triangle in indices.as_chunks::<3>().0 {
        let corner = |index: u32| {
            positions
                .get(index as usize)
                .map(|at| Vec3::from_array(*at))
        };
        let [Some(a), Some(b), Some(c)] = triangle.map(corner) else {
            return Err(format!(
                "a triangle names a corner that is not there: {triangle:?}"
            ));
        };
        if (b - a).cross(c - a).length() * 0.5 < LEAST_AREA {
            return Err(format!("a triangle has no area: {a} {b} {c}"));
        }
    }
    Ok((positions, indices.len() / 3))
}

/// Whether some bytes start as a picture of a kind does.
fn is_picture(bytes: &[u8], kind: &str) -> bool {
    match kind {
        "image/jpeg" => bytes.starts_with(&[0xFF, 0xD8]),
        "image/png" => bytes.starts_with(&[0x89, b'P', b'N', b'G']),
        _ => false,
    }
}

/// The pictures of the document: each a JPEG or a PNG, inside or beside.
/// Returns how many.
fn pictures(read: &Read, folder: Option<&Path>) -> Result<usize, String> {
    let Some(images) = read.json["images"].as_array() else {
        return Ok(0);
    };
    for image in images {
        let sound = if let Some(view) = image["bufferView"].as_u64() {
            let view = array(&read.json, "bufferViews")?
                .get(view as usize)
                .ok_or("a picture names a view that is not there")?;
            let from = number(view, "byteOffset")?;
            let bytes = read.bin.get(from..from + number(view, "byteLength")?);
            let kind = image["mimeType"].as_str().unwrap_or_default();
            bytes.is_some_and(|bytes| is_picture(bytes, kind))
        } else if let (Some(uri), Some(folder)) = (image["uri"].as_str(), folder) {
            let kind = if Path::new(uri).extension().is_some_and(|kind| kind == "png") {
                "image/png"
            } else {
                "image/jpeg"
            };
            std::fs::read(folder.join(uri)).is_ok_and(|bytes| is_picture(&bytes, kind))
        } else {
            image["uri"].is_string()
        };
        if !sound {
            return Err(format!("a picture is not there: {}", brief(image)));
        }
    }
    let count = images.len();
    for texture in read.json["textures"].as_array().into_iter().flatten() {
        if number(texture, "source")? >= count {
            return Err("a texture shows a picture that is not there".to_owned());
        }
    }
    Ok(count)
}

/// A field of the extras of a mesh or of a node, as a word.
fn said<'a>(thing: &'a Value, key: &str) -> &'a str {
    thing["extras"][key].as_str().unwrap_or_default()
}

/// What a mesh says of itself: the surface it is drawn with and the matter
/// it is made of, in its extras, in its name and in its material.
fn label(read: &Read, mesh: &Value, primitive: &Value) -> Result<(Surface, Matter), String> {
    let matter = Matter::named(said(mesh, "materia"))
        .ok_or_else(|| format!("a mesh does not say what it is made of: {}", brief(mesh)))?;
    let surface = Surface::ALL
        .into_iter()
        .find(|known| known.slug() == said(mesh, "superficie"))
        .ok_or_else(|| format!("a mesh does not say what it is drawn with: {}", brief(mesh)))?;
    // Whose it is: a zone, or a model of crown.
    let whose = match said(mesh, "modello") {
        "" => said(mesh, "zona"),
        model => model,
    };
    if whose.is_empty() || mesh["name"] != piece_name(whose, surface, matter) {
        return Err(format!(
            "the name of a mesh does not say what its extras say: {}",
            brief(mesh)
        ));
    }
    let material = array(&read.json, "materials")?
        .get(number(primitive, "material")?)
        .ok_or("a mesh names a material that is not there")?;
    if material["name"] != surface.slug() {
        return Err(format!(
            "the material of {} is not its surface",
            mesh["name"]
        ));
    }
    if (material["alphaMode"] == "MASK") != surface.cut_out() {
        return Err(format!("{} has holes, or should have", material["name"]));
    }
    if (material["alphaMode"] == "BLEND") != surface.is_film() {
        return Err(format!("{} is a film, or should be", material["name"]));
    }
    let textures = read.json["textures"].as_array().map_or(0, Vec::len);
    let shown = [
        &material["pbrMetallicRoughness"]["baseColorTexture"],
        &material["pbrMetallicRoughness"]["metallicRoughnessTexture"],
        &material["normalTexture"],
        &material["occlusionTexture"],
    ];
    for texture in shown {
        if !texture.is_null() && number(texture, "index")? >= textures {
            return Err(format!(
                "material {} shows a texture that is not there",
                material["name"]
            ));
        }
    }
    Ok((surface, matter))
}

/// A mesh as the nodes find it: the box around it is not enough for one
/// that is turned, so its corners.
struct Shown {
    corners: Vec<Vec3>,
    triangles: usize,
    hung: usize,
}

/// Where the node of a tree puts its mesh; `None` for a node that puts it
/// nowhere else, as those of the pieces of the city.
fn placed(node: &Value) -> Result<Option<Affine3A>, String> {
    fn numbers<const N: usize>(node: &Value, key: &str) -> Option<[f32; N]> {
        let numbers = node[key].as_array()?.iter().map(Value::as_f64);
        let numbers: Option<Vec<f32>> = numbers.map(|part| part.map(|part| part as f32)).collect();
        numbers?.try_into().ok()
    }
    if node.get("translation").is_none() {
        return Ok(None);
    }
    let (Some(at), Some(turn), Some(size)) = (
        numbers::<3>(node, "translation"),
        numbers::<4>(node, "rotation"),
        numbers::<3>(node, "scale"),
    ) else {
        return Err(format!("a node is nowhere: {}", brief(node)));
    };
    let turn = Quat::from_array(turn);
    if !turn.is_normalized() || size.iter().any(|part| *part <= 0.0) {
        return Err(format!("a node is badly turned: {}", brief(node)));
    }
    Ok(Some(Affine3A::from_scale_rotation_translation(
        size.into(),
        turn,
        at.into(),
    )))
}

/// The nodes: every mesh hangs from at least one node that says what the
/// mesh says, and every node is reached once from the scene. A piece of the
/// city is shown once and where it is; a crown by every tree that has it.
fn nodes(json: &Value, shown: &mut [Shown], summary: &mut Summary) -> Result<(), String> {
    let nodes = array(json, "nodes")?;
    let mut reached = vec![0_usize; nodes.len()];
    let mut next: Vec<usize> = Vec::new();
    for root in array(&json["scenes"][0], "nodes")? {
        next.push(root.as_u64().unwrap_or(u64::MAX) as usize);
    }
    while let Some(index) = next.pop() {
        let node = nodes
            .get(index)
            .ok_or_else(|| format!("there is no node {index}"))?;
        reached[index] += 1;
        if reached[index] > 1 {
            return Err(format!("node {index} hangs from two places"));
        }
        for child in node["children"].as_array().into_iter().flatten() {
            next.push(child.as_u64().unwrap_or(u64::MAX) as usize);
        }
        let Some(mesh) = node["mesh"].as_u64() else {
            continue;
        };
        let (Some(facts), Some(shown)) = (
            json["meshes"].get(mesh as usize),
            shown.get_mut(mesh as usize),
        ) else {
            return Err(format!("node {index} shows a mesh that is not there"));
        };
        let place = placed(node)?;
        let same = ["materia", "superficie", "modello"]
            .iter()
            .all(|key| said(node, key) == said(facts, key));
        let named = place.is_some() || node["name"] == facts["name"];
        if !same || !named || said(node, "zona").is_empty() {
            return Err(format!("node {index} does not say what its mesh says"));
        }
        shown.hung += 1;
        summary.trees += usize::from(place.is_some());
        summary.drawn += shown.triangles;
        for corner in &shown.corners {
            let at = place.map_or(*corner, |place| place.transform_point3(*corner));
            summary.hull.add(at);
        }
        if place.is_none() && shown.hung > 1 {
            return Err(format!("node {index} shows again a piece of the city"));
        }
    }
    if reached.contains(&0) || shown.iter().any(|mesh| mesh.hung == 0) {
        return Err("a node or a mesh is not part of the scene".to_owned());
    }
    Ok(())
}

/// Checks a city read back. `folder` is where its pictures are, when they
/// travel beside it. Returns what it holds.
pub(crate) fn checked(read: &Read, folder: Option<&Path>) -> Result<Summary, String> {
    let json = &read.json;
    if json["asset"]["version"] != "2.0" {
        return Err("the document is not glTF 2.0".to_owned());
    }
    // The arrays may be followed by up to three bytes that fill the chunk.
    let said = number(&json["buffers"][0], "byteLength")?;
    if said > read.bin.len() || read.bin.len() - said >= 4 {
        return Err(format!(
            "the document says {said} bytes of arrays, there are {}",
            read.bin.len()
        ));
    }
    for view in array(json, "bufferViews")? {
        if number(view, "byteOffset")? + number(view, "byteLength")? > said {
            return Err(format!("a view is outside the buffer: {view}"));
        }
    }
    let meshes = array(json, "meshes")?;
    let mut summary = Summary {
        meshes: meshes.len(),
        pictures: pictures(read, folder)?,
        ..Summary::default()
    };
    let mut shown = Vec::with_capacity(meshes.len());
    for mesh in meshes {
        let [only] = array(mesh, "primitives")? else {
            return Err(format!("a mesh is not one primitive: {}", mesh["name"]));
        };
        let piece = label(read, mesh, only)?;
        let (positions, triangles) =
            primitive(read, only).map_err(|error| format!("{}: {error}", mesh["name"]))?;
        summary.vertices += positions.len();
        *summary.pieces.entry(piece).or_default() += triangles;
        shown.push(Shown {
            corners: positions.into_iter().map(Vec3::from_array).collect(),
            triangles,
            hung: 0,
        });
    }
    nodes(json, &mut shown, &mut summary)?;
    Ok(summary)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A binary file from a document and some arrays.
    fn file(json: &str, bin: &[u8]) -> Vec<u8> {
        let mut bytes = glb_header(json.len(), bin.len()).expect("small").to_vec();
        bytes.extend_from_slice(json.as_bytes());
        bytes.extend_from_slice(&bin_header(bin.len()));
        bytes.extend_from_slice(bin);
        bytes
    }

    #[test]
    fn a_binary_file_is_taken_apart_only_if_it_is_whole() {
        let whole = file("{\"a\":1} ", &[1, 2, 3, 4]);
        let read = glb(whole.clone()).expect("whole");
        assert_eq!(read.json["a"], 1);
        assert_eq!(read.bin, vec![1, 2, 3, 4]);

        // Cut short, grown, with another magic, with a chunk off its boundary.
        let mut short = whole.clone();
        short.pop();
        assert!(glb(short).is_err());
        let mut long = whole.clone();
        long.push(0);
        assert!(glb(long).is_err());
        let mut other = whole.clone();
        other[0] = b'x';
        assert!(glb(other).is_err());
        let mut swapped = whole.clone();
        swapped[16] = b'B';
        assert!(glb(swapped).is_err());
        assert!(glb(file("{\"a\":1}", &[1, 2, 3, 4])).is_err());
        assert!(glb(file("{\"a\":1} ", &[1, 2, 3])).is_err());
        assert!(glb(Vec::new()).is_err());
        // Too large for the four bytes of the header.
        assert!(glb_header(16, u32::MAX as usize).is_err());
    }
}
