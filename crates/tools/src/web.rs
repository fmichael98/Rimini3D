//! The city for a web page: geometry packed small, textures, the plan for
//! the little map, the walls one cannot walk through.
//!
//! One binary block holds every array; a JSON file says what is where. The
//! page in `web/` reads the two with a few lines of JavaScript: no format
//! to parse, no library needed beyond the one that draws. The block travels
//! squeezed (gzip) and cut into parts of a few megabytes: any web server can
//! hand them out as they are, and the browser puts them back together.
//!
//! Positions are stored as 16-bit fractions of the box around each mesh
//! (two millimetres over a hundred metres), texture coordinates likewise,
//! normals and colours as bytes: 16 bytes a corner instead of 60.
//!
//! The crowns of the trees are a few models, each with the list of the
//! places it stands in (`docs/adr/0014`): the page repeats them.

use std::collections::BTreeMap;
use std::io::Write as _;
use std::path::Path;

use flate2::{Compression, GzBuilder};
use glam::Vec3;

use rimini_domain::city::{AreaKind, BarrierKind, City, Place, PlaceKind, RESCUE_DEPTH};
use rimini_domain::floor::{Against, Datum, Under};
use rimini_domain::light::of_the_town;
use rimini_domain::matter::Matter;
use rimini_domain::quay::{Facet, Quay};
use rimini_domain::sun::{Daytime, sun};
use rimini_domain::terrain::Terrain;
use rimini_domain::units::TICK_RATE;
use rimini_domain::walk;
use rimini_materials::{CUT, Channel, Surface, Texture, with_mips};
use rimini_worldgen::lamplight::{SQUARE, lamplight};
use rimini_worldgen::skylight::{self, skylight};
use rimini_worldgen::{Detail, Grove, MeshBuffer, World, build_with};
use serde_json::{Value, json};

use crate::lights;
use crate::picture::{Picture, has_relief, jpeg, no_larger_than_needed, pixels};

/// Whose data the city is made of, for the page's own list: every licence of
/// theirs asks to be named with it.
const CREDITS: &str = "Mappa © OpenStreetMap contributors (ODbL) · cartografia, foto aeree e \
    rilievi: Regione Emilia-Romagna (CC BY 4.0) · dati aperti: Comune di Rimini (CC BY 4.0) · \
    confini delle case: Agenzia delle Entrate (CC BY 4.0) · laser: Ministero dell'Ambiente \
    (CC BY 4.0) · materiali fotografici: Poly Haven (CC0)";

/// Map cells merged into one mesh, per side: fewer, larger meshes for a
/// browser, which pays for every single one it draws.
const GROUP: i32 = 3;
/// A mesh wider than this keeps full-precision positions, and so do signs.
const WIDEST_PACKED: f32 = 600.0;
/// Side of the cells of the map of where one can stand, in metres.
const STANDING_CELL: f32 = 2.0;

/// The sizes the pictures are written in, each with its folder.
const PICTURES: [(u32, &str); 2] = [(1024, "tex"), (512, "tex512")];

/// Saves RGBA pixels as a JPEG file.
fn save_jpeg(path: &Path, size: u32, rgba: &[u8], picture: Picture) -> Result<(), String> {
    let problem =
        |error: &dyn std::fmt::Display| format!("cannot write {}: {error}", path.display());
    let bytes = jpeg(size, rgba, picture).map_err(|error| problem(&error))?;
    std::fs::write(path, bytes).map_err(|error| problem(&error))
}

/// The opacity of a picture with holes, and of all its smaller copies, as one
/// grey picture: the largest on the left, the others in a column beside it,
/// each half as high as the one above. The page cuts them out as they are:
/// averages made by the browser would lose the thin needles (the rule is
/// `rimini_materials::with_mips`, and it is written once).
fn save_holes(path: &Path, size: u32, rgba: &[u8]) -> Result<(), String> {
    let side = size as usize;
    let chain = with_mips(rgba, size, Channel::CutOut);
    let wide = side + side / 2;
    let mut sheet = vec![0_u8; wide * side];
    let (mut from, mut level, mut left, mut top) = (0, side, 0, 0);
    while level > 0 {
        for (row, line) in chain[from..from + level * level * 4]
            .chunks_exact(level * 4)
            .enumerate()
        {
            for (column, pixel) in line.as_chunks::<4>().0.iter().enumerate() {
                sheet[(top + row) * wide + left + column] = pixel[3];
            }
        }
        from += level * level * 4;
        if left > 0 {
            top += level;
        }
        left = side;
        level /= 2;
    }
    let file = std::fs::File::create(path).map_err(|error| problem(path, &error))?;
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), wide as u32, size);
    encoder.set_color(png::ColorType::Grayscale);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::High);
    let mut writer = encoder
        .write_header()
        .map_err(|error| problem(path, &error))?;
    writer
        .write_image_data(&sheet)
        .map_err(|error| problem(path, &error))
}

/// Largest part the binary block is cut into, in bytes: small enough for
/// the places that refuse big files, large enough to be few.
const PART: usize = 16 * 1024 * 1024;

/// What was written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Written {
    /// Triangles in all.
    pub triangles: usize,
    /// Corners in all.
    pub vertices: usize,
    /// Meshes.
    pub meshes: usize,
    /// Trees, and the models their crowns are repeated from.
    pub trees: (usize, usize),
    /// Size of the binary block, as the page will use it.
    pub bytes: usize,
    /// Size of the block as it travels, squeezed.
    pub packed: usize,
}

/// Appends an array to the file, on a four-byte boundary. Returns where it starts.
fn put(file: &mut Vec<u8>, bytes: &[u8]) -> usize {
    while !file.len().is_multiple_of(4) {
        file.push(0);
    }
    let at = file.len();
    file.extend_from_slice(bytes);
    at
}

/// One merged mesh, packed. Returns its entry for the index.
fn pack(surface: Surface, mesh: &MeshBuffer, file: &mut Vec<u8>) -> Value {
    let mut low = [f32::INFINITY; 3];
    let mut high = [f32::NEG_INFINITY; 3];
    for position in &mesh.positions {
        for axis in 0..3 {
            low[axis] = low[axis].min(position[axis]);
            high[axis] = high[axis].max(position[axis]);
        }
    }
    let size = [0, 1, 2].map(|axis| (high[axis] - low[axis]).max(1e-3));
    // Letters a hair before their board want every place as it is.
    let packed = size.iter().all(|side| *side <= WIDEST_PACKED) && !surface.is_a_sign();
    let positions: Vec<u8> = if packed {
        mesh.positions
            .iter()
            .flat_map(|position| {
                [0, 1, 2].map(|axis| {
                    (((position[axis] - low[axis]) / size[axis]).clamp(0.0, 1.0) * 65535.0 + 0.5)
                        as u16
                })
            })
            .flat_map(u16::to_le_bytes)
            .collect()
    } else {
        mesh.positions
            .iter()
            .flatten()
            .flat_map(|value| value.to_le_bytes())
            .collect()
    };
    let normals: Vec<u8> = mesh
        .normals
        .iter()
        .flatten()
        .map(|value| ((value.clamp(-1.0, 1.0) * 127.0).round() as i8).to_le_bytes()[0])
        .collect();
    // Texture coordinates as 16-bit fractions of their own range in this
    // mesh: a few millimetres of error on a wall, half the bytes.
    let mut uv_low = [f32::INFINITY; 2];
    let mut uv_high = [f32::NEG_INFINITY; 2];
    for uv in &mesh.uvs {
        for axis in 0..2 {
            uv_low[axis] = uv_low[axis].min(uv[axis]);
            uv_high[axis] = uv_high[axis].max(uv[axis]);
        }
    }
    let uv_size = [0, 1].map(|axis| (uv_high[axis] - uv_low[axis]).max(1e-6));
    let uvs: Vec<u8> = mesh
        .uvs
        .iter()
        .flat_map(|uv| {
            [0, 1].map(|axis| {
                (((uv[axis] - uv_low[axis]) / uv_size[axis]).clamp(0.0, 1.0) * 65535.0 + 0.5) as u16
            })
        })
        .flat_map(u16::to_le_bytes)
        .collect();
    // Only a film says corner by corner how opaque it is.
    let parts = if surface.is_film() { 4 } else { 3 };
    let lightest = surface.lightest();
    let colours: Vec<u8> = mesh
        .colours
        .iter()
        .flat_map(|[red, green, blue, there]| {
            // The page multiplies by the same number (`schiarita`).
            [red / lightest, green / lightest, blue / lightest, *there]
                .into_iter()
                .take(parts)
        })
        .map(|part| (part.clamp(0.0, 1.0) * 255.0 + 0.5) as u8)
        .collect();
    let count = mesh.positions.len();
    let small = u16::try_from(count).is_ok();
    let indices: Vec<u8> = if small {
        mesh.indices
            .iter()
            .flat_map(|index| (*index as u16).to_le_bytes())
            .collect()
    } else {
        mesh.indices
            .iter()
            .flat_map(|index| index.to_le_bytes())
            .collect()
    };
    json!({
        "superficie": surface.slug(),
        "vertici": count,
        "indici": mesh.indices.len(),
        "compatte": packed,
        "indici16": small,
        "da": low,
        "lato": size,
        "posizioni": put(file, &positions),
        "normali": put(file, &normals),
        "uv": put(file, &uvs),
        "uv_da": uv_low,
        "uv_lato": uv_size,
        "colori": put(file, &colours),
        "per_colore": parts,
        "triangoli": put(file, &indices),
    })
}

/// A list of points as whole decimetres: short to write, exact enough to draw.
fn decimetres(points: &[glam::Vec2]) -> Vec<i32> {
    points
        .iter()
        .flat_map(|point| {
            [
                (point.x * 10.0).round() as i32,
                (point.y * 10.0).round() as i32,
            ]
        })
        .collect()
}

/// The plan of the city for the little map.
fn plan(city: &City) -> Value {
    let mut names: Vec<&str> = Vec::new();
    let streets: Vec<Value> = city
        .streets()
        .iter()
        .map(|street| {
            let name = street.name().map(|name| {
                names.iter().position(|known| *known == name).unwrap_or_else(|| {
                    names.push(name);
                    names.len() - 1
                })
            });
            json!({ "l": (street.width() * 10.0).round() as i32, "p": decimetres(street.line().points()), "n": name })
        })
        .collect();
    let areas = |wanted: fn(AreaKind) -> bool| -> Vec<Vec<i32>> {
        city.areas()
            .iter()
            .filter(|area| wanted(area.kind()))
            .map(|area| decimetres(area.outline().points()))
            .collect()
    };
    json!({
        "edifici": city.buildings().iter().map(|building| decimetres(building.outline().points())).collect::<Vec<_>>(),
        "cortili": city.buildings().iter().flat_map(|building| building.courtyards().iter().map(|yard| decimetres(yard.points()))).collect::<Vec<_>>(),
        "strade": streets,
        "nomi": names,
        "acqua": areas(|kind| kind == AreaKind::Water),
        "verde": areas(|kind| kind == AreaKind::Green),
        "piazze": areas(|kind| matches!(kind, AreaKind::Square(_))),
        "mura": city.barriers().iter().filter(|barrier| barrier.kind() == BarrierKind::CityWall).map(|barrier| decimetres(barrier.line().points())).collect::<Vec<_>>(),
    })
}

/// How far one steps back from a place to look at it, at most, in metres.
const STEP_BACK: usize = 24;
/// Directions tried around a monument one can stand on.
const AROUND: usize = 16;

/// How many metres one can step from a point in a direction, one at a time,
/// before something is in the way (never more than [`STEP_BACK`]).
fn clear_steps(city: &City, from: glam::Vec2, direction: glam::Vec2) -> usize {
    (1..=STEP_BACK)
        .take_while(|step| city.is_free(from + direction * *step as f32, walk::BODY_RADIUS))
        .count()
}

/// Where to stand to look at a place: nobody admires a front with the nose
/// against it, or an arch from underneath.
///
/// * On a square, the place itself.
/// * For what one cannot stand on (a church, a castle): the nearest free
///   ground, then straight backwards as far as the way stays clear.
/// * For a monument one can stand on (under an arch, on a bridge): back
///   along the clearest of the ways that lead to it.
pub(crate) fn viewpoint(city: &City, place: &Place) -> glam::Vec2 {
    let near = city.free_point_near(place.at, walk::BODY_RADIUS);
    let away = near - place.at;
    let direction = match away.try_normalize().filter(|_| away.length() >= 1.0) {
        Some(direction) => direction,
        None if place.kind == PlaceKind::Square => return near,
        None => {
            let ways = (0..AROUND).map(|step| {
                glam::Vec2::from_angle(step as f32 * std::f32::consts::TAU / AROUND as f32)
            });
            // The first of the longest: the same city always gives the same answer.
            let mut best = (glam::Vec2::X, 0);
            for way in ways {
                let clear = clear_steps(city, near, way);
                if clear > best.1 {
                    best = (way, clear);
                }
            }
            best.0
        }
    };
    near + direction * clear_steps(city, near, direction) as f32
}

/// Says what could not be written.
pub(crate) fn problem(what: &Path, error: &dyn std::fmt::Display) -> String {
    format!("cannot write {}: {error}", what.display())
}

/// How many numbers the page gets for every tree.
const TREE_NUMBERS: usize = 7;

/// One version of a crown, packed like any other mesh.
fn pack_crown(mesh: &MeshBuffer, block: &mut Vec<u8>) -> Value {
    let mut entry = pack(Surface::Fronds, mesh, block);
    entry["materia"] = json!(Matter::Foliage.slug());
    entry
}

/// The crowns: the models, each seen from near and from far, and where they
/// stand. For every tree: which model (its place in the list), the point the
/// crown begins at (east, up, south), how far it is turned around the
/// vertical (radians, as every rotation around the axis that goes up), how
/// many times wider and how many times deeper than the model it is.
fn crowns(grove: &Grove, block: &mut Vec<u8>) -> Value {
    let models: Vec<Value> = grove
        .crowns()
        .iter()
        .map(|crown| {
            json!({
                "forma": crown.kind.form().slug(),
                "vicino": pack_crown(&crown.near, block),
                "lontano": pack_crown(&crown.far, block),
            })
        })
        .collect();
    let places: Vec<u8> = grove
        .trees()
        .iter()
        .flat_map(|tree| {
            let Vec3 { x, y, z } = tree.at;
            [tree.crown as f32, x, y, z, tree.turn, tree.wide, tree.tall]
        })
        .flat_map(f32::to_le_bytes)
        .collect();
    json!({
        "superficie": Surface::Fronds.slug(),
        "materia": Matter::Foliage.slug(),
        "modelli": models,
        "da": put(block, &places),
        "quanti": grove.trees().len(),
        "numeri": TREE_NUMBERS,
    })
}

/// The geometry of the city, in light detail and in few large meshes, added
/// to the block. Returns the entries for the index, triangles and corners.
fn geometry(world: World, block: &mut Vec<u8>) -> (Vec<Value>, usize, usize) {
    // One mesh for each surface and each matter of a group of cells: what a
    // thing is made of travels with its geometry, for whoever hits it.
    let mut merged: BTreeMap<(i32, i32, Surface, Matter), MeshBuffer> = BTreeMap::new();
    for ((column, row), chunk) in world.into_chunks() {
        for (surface, matter, mesh) in chunk.into_pieces() {
            let group = (column.div_euclid(GROUP), row.div_euclid(GROUP));
            merged
                .entry((group.0, group.1, surface, matter))
                .or_default()
                .append(&mesh);
        }
    }
    let (mut triangles, mut vertices) = (0, 0);
    let meshes = merged
        .iter()
        .map(|((_, _, surface, matter), mesh)| {
            triangles += mesh.triangle_count();
            vertices += mesh.positions.len();
            let mut entry = pack(*surface, mesh, block);
            entry["materia"] = json!(matter.slug());
            entry
        })
        .collect();
    (meshes, triangles, vertices)
}

/// How many numbers the page gets for every obstacle.
const OBSTACLE_NUMBERS: usize = 10;

/// What stops a walker, as the city itself knows it: for every wall the two
/// ends, the side one can stand on, its foot and its top, three bits
/// (whether both sides are free (1), whether it stops the feet only (2),
/// whether its heights are above the sea and not above the ground (4)) and
/// what it is made of, as its place in the list `materie` of the index.
/// The contract is in `docs/CAMMINABILITA.md`.
fn obstacles(city: &City, block: &mut Vec<u8>) -> Value {
    let walls: Vec<u8> = city
        .obstacles()
        .iter()
        .flat_map(|wall| {
            let bits = u8::from(wall.two_sided)
                | (u8::from(wall.against == Against::Feet) << 1)
                | (u8::from(wall.datum == Datum::Sea) << 2);
            let normal = wall.normal;
            [
                wall.a.x,
                wall.a.y,
                wall.b.x,
                wall.b.y,
                normal.x,
                normal.y,
                wall.reach.foot(),
                wall.reach.top(),
                f32::from(bits),
                matter_number(wall.matter),
            ]
        })
        .flat_map(f32::to_le_bytes)
        .collect();
    json!({
        "da": put(block, &walls),
        "quanti": city.obstacles().len(),
        "numeri": OBSTACLE_NUMBERS,
        "soccorso": RESCUE_DEPTH,
    })
}

/// The place of a matter in [`Matter::ALL`], as the page gets it.
fn matter_number(matter: Matter) -> f32 {
    Matter::ALL
        .iter()
        .position(|known| *known == matter)
        .map_or(-1.0, |place| place as f32)
}

/// What carries a walker besides the ground: for every floor its height
/// above the sea, its underside (nothing, when it is stone down to the
/// ground) and its outline, in centimetres.
fn floors(city: &City) -> Vec<Value> {
    let rounded = |metres: f32| (f64::from(metres) * 100.0).round() / 100.0;
    city.floors()
        .iter()
        .map(|floor| {
            let outline: Vec<f64> = floor
                .outline()
                .points()
                .iter()
                .flat_map(|point| [rounded(point.x), rounded(point.y)])
                .collect();
            let under = match floor.under() {
                Under::Solid => Value::Null,
                Under::Open(below) => json!(rounded(below)),
            };
            json!({
                "quota": floor.height(),
                "sotto": under,
                "contorno": outline,
                "materia": floor.matter().slug(),
            })
        })
        .collect()
}

/// The lattice of the terrain, as the nucleus has it (heights of its corners
/// row after row from the south-west): the page finds the height of the
/// ground under the visitor the same way `Terrain::height_at` does.
fn ground(city: &City, block: &mut Vec<u8>) -> Value {
    let terrain = city.terrain();
    let heights: Vec<u8> = terrain
        .heights()
        .iter()
        .copied()
        .flat_map(f32::to_le_bytes)
        .collect();
    json!({
        "da": put(block, &heights),
        "colonne": terrain.columns(),
        "righe": terrain.rows(),
        "lato": terrain.step(),
        "x": terrain.origin().x,
        "y": terrain.origin().y,
        "banchine": quays(terrain),
    })
}

/// The quays, where the ground is not the lattice: each as its triangles,
/// `east, north, height` for every corner, one after the other.
pub(crate) fn quays(terrain: &Terrain) -> Vec<Vec<f32>> {
    let of = |quay: &Quay| {
        let corners = quay.facets().iter().flat_map(Facet::corners);
        let numbers = corners.flat_map(|(place, height)| [place.x, place.y, height]);
        numbers.collect()
    };
    terrain.quays().iter().map(of).collect()
}

/// Where one can stand, asked to the city cell by cell (one bit each): the
/// page uses it to put the visitor down when a point of the map is chosen.
fn standing(city: &City, block: &mut Vec<u8>) -> Value {
    let bounds = city.bounds();
    let cells = |metres: f32| (metres / STANDING_CELL).ceil().max(1.0) as usize;
    let (columns, rows) = (
        cells(bounds.max.x - bounds.min.x),
        cells(bounds.max.y - bounds.min.y),
    );
    let mut free = vec![0_u8; (columns * rows).div_ceil(8)];
    for cell in 0..columns * rows {
        let middle = glam::Vec2::new((cell % columns) as f32 + 0.5, (cell / columns) as f32 + 0.5);
        if city.is_free(bounds.min + middle * STANDING_CELL, walk::BODY_RADIUS)
            && let Some(byte) = free.get_mut(cell / 8)
        {
            *byte |= 1 << (cell % 8);
        }
    }
    json!({ "da": put(block, &free), "colonne": columns, "righe": rows, "lato": STANDING_CELL, "x": bounds.min.x, "y": bounds.min.y })
}

/// Writes the block squeezed and cut into parts: the same bytes whenever the
/// city is the same (no date inside), so an unchanged city is an unchanged
/// download. Returns the parts for the index and the squeezed size.
///
/// The name of a part says what is inside. The parts of a new city can then
/// be put beside those of the old one, a few at a time, and the page goes on
/// showing the old city until its index changes.
fn write_block(block: &[u8], folder: &Path, called: &str) -> Result<(Vec<Value>, usize), String> {
    let mut squeezer = GzBuilder::new()
        .mtime(0)
        .write(Vec::new(), Compression::best());
    squeezer
        .write_all(block)
        .map_err(|error| problem(folder, &error))?;
    let packed = squeezer.finish().map_err(|error| problem(folder, &error))?;
    sweep(folder, called)?;
    let mut parts = Vec::new();
    for (number, part) in packed.chunks(PART).enumerate() {
        let name = format!("{called}-{}-{:08x}.bin", number + 1, mark(part));
        let path = folder.join(&name);
        std::fs::write(&path, part).map_err(|error| problem(&path, &error))?;
        parts.push(json!({ "file": name, "byte": part.len() }));
    }
    Ok((parts, packed.len()))
}

/// Thirty-two bits that change when the bytes do (FNV-1a): a name, not a
/// proof against anybody.
fn mark(bytes: &[u8]) -> u32 {
    bytes.iter().fold(0x811c_9dc5, |mark: u32, byte| {
        (mark ^ u32::from(*byte)).wrapping_mul(0x0100_0193)
    })
}

/// Takes away the parts an earlier export left: their names were others.
fn sweep(folder: &Path, called: &str) -> Result<(), String> {
    let begins = format!("{called}-");
    let entries = std::fs::read_dir(folder).map_err(|error| problem(folder, &error))?;
    for entry in entries {
        let path = entry.map_err(|error| problem(folder, &error))?.path();
        let ours = path.extension().is_some_and(|kind| kind == "bin")
            && path
                .file_stem()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with(&begins));
        if ours {
            std::fs::remove_file(&path).map_err(|error| problem(&path, &error))?;
        }
    }
    Ok(())
}

/// A picture as the page downloads it: one quantity after the other, each
/// rounded to its number of steps. Neighbours that say the same squeeze
/// better, and whoever reads the picture goes smoothly from one to the next.
fn layered(texels: &[[u8; 4]], steps: [u8; 4]) -> Vec<u8> {
    (0..4)
        .flat_map(|layer| {
            let steps = f32::from(steps[layer].max(1));
            texels.iter().map(move |texel| {
                let part = f32::from(texel[layer]) / 255.0;
                ((part * steps).round() / steps * 255.0).round() as u8
            })
        })
        .collect()
}

/// How much of the sky every place sees and where the shade of the houses
/// lies, seen from above: a picture of the plan in a file of its own.
fn day(city: &City, world: &World, folder: &Path) -> Result<Value, String> {
    let latitude = city.projection().origin().lat() as f32;
    let light = skylight(city, world, sun(latitude, Daytime::RAKING).direction);
    // Steps of 3% of the sky and of half a metre of shade: a third of the bytes.
    let texels = layered(&light.texels, [31, 31, 64, 255]);
    let (parts, _) = write_block(&texels, folder, "cielo")?;
    Ok(json!({
        "parti": parts,
        "a_strati": true,
        "byte": texels.len(),
        "colonne": light.columns,
        "righe": light.rows,
        "lato": skylight::SQUARE,
        "x": light.origin.x,
        "y": light.origin.y,
        "primo_piano": skylight::UPSTAIRS,
        "ombra_fino_a": skylight::HIGHEST_SHADE,
        "soffitto_fino_a": skylight::HIGHEST_CEILING,
    }))
}

/// The lights of the town and what the street lamps light, seen from above:
/// a picture of the plan in a file of its own, which the page asks for only
/// when somebody wants the night.
fn night(city: &City, folder: &Path) -> Result<Value, String> {
    let lights = of_the_town(city);
    let lamplight = lamplight(city, &lights);
    let texels = layered(&lamplight.texels, [255; 4]);
    let (parts, _) = write_block(&texels, folder, "notte")?;
    let mut entry = lights::table(city, &lights);
    entry["pianta"] = json!({
        "parti": parts,
        "a_strati": true,
        "byte": texels.len(),
        "colonne": lamplight.columns,
        "righe": lamplight.rows,
        "lato": SQUARE,
        "x": lamplight.origin.x,
        "y": lamplight.origin.y,
        "basso": lamplight.low,
        "alto": lamplight.high,
    });
    Ok(entry)
}

/// The pictures of every surface: colour and relief (in two sizes: a phone
/// takes the small ones), and the roughness as one number.
fn pictures(
    painter: &dyn Fn(Surface, u32) -> Texture,
    folder: &Path,
) -> Result<serde_json::Map<String, Value>, String> {
    let mut surfaces = serde_json::Map::new();
    for surface in Surface::ALL {
        let pictured = surface.pictured_as();
        if pictured != surface {
            // The pictures are there already, and so is what they are like.
            if let Some(mut entry) = surfaces.get(pictured.slug()).cloned() {
                entry["figura"] = json!(pictured.slug());
                surfaces.insert(surface.slug().to_owned(), entry);
            }
            continue;
        }
        let mut facts = None;
        for (size, folder_name) in PICTURES {
            let pictures = folder.join(folder_name);
            std::fs::create_dir_all(&pictures).map_err(|error| problem(&pictures, &error))?;
            let texture = painter(surface, pixels(surface, size));
            // Whether the relief is worth a picture is decided on the large one.
            let (relief, roughness) = *facts.get_or_insert_with(|| {
                let rough: f32 = texture
                    .orm
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|pixel| f32::from(pixel[1]))
                    .sum();
                (
                    has_relief(&texture.normal),
                    rough / (texture.orm.len() / 4).max(1) as f32 / 255.0,
                )
            });
            let named = |kind: &str| pictures.join(format!("{}_{kind}.jpg", surface.slug()));
            let (side, colours) = no_larger_than_needed(texture.size, &texture.albedo);
            save_jpeg(&named("c"), side, colours, Picture::Colours)?;
            if relief {
                save_jpeg(&named("n"), texture.size, &texture.normal, Picture::Relief)?;
            }
            let mut entry = json!({
                // How many times the pictures repeat over what the geometry calls one tile.
                "ripetizioni": surface.tile_metres() / texture.tile_metres,
                "ruvidezza": (roughness * 100.0).round() / 100.0,
                "rilievo": relief,
            });
            if surface.lightest() > 1.0 {
                // The colours of the corners are to be taken so many times.
                entry["schiarita"] = json!(surface.lightest());
            }
            if surface.cut_out() {
                let path = pictures.join(format!("{}_a.png", surface.slug()));
                save_holes(&path, texture.size, &texture.albedo)?;
                // There are holes: where the opacity is less than this there is nothing.
                entry["soglia"] = json!(CUT);
            }
            if surface.is_film() {
                let opacity = named("v");
                save_jpeg(&opacity, texture.size, &texture.albedo, Picture::Opacity)?;
                // One sees through it: what is behind shows as much as this picture lets it.
                entry["velo"] = json!(true);
            }
            surfaces.insert(surface.slug().to_owned(), entry);
        }
    }
    Ok(surfaces)
}

/// The places with a name: where to stand, and what to look at from there.
fn places(city: &City) -> Vec<Value> {
    city.places()
        .iter()
        .map(|place| {
            let at = viewpoint(city, place);
            let kind = match place.kind {
                PlaceKind::Square => "piazza",
                PlaceKind::Monument => "monumento",
                PlaceKind::Church => "chiesa",
                PlaceKind::Other => "altro",
            };
            json!({ "nome": place.name, "tipo": kind, "x": at.x, "y": at.y, "verso": [place.at.x, place.at.y] })
        })
        .collect()
}

/// The numbers of walking, the same the game uses.
pub(crate) fn walking() -> Value {
    json!({
        "al_secondo": TICK_RATE,
        "occhi": walk::EYE_HEIGHT,
        "raggio": walk::BODY_RADIUS,
        "cammino": walk::WALK_SPEED,
        "corsa": walk::RUN_SPEED,
        "volo": walk::FLY_SPEED,
        "volo_veloce": walk::FLY_FAST_SPEED,
        "sguardo": walk::PITCH_LIMIT,
        "soffitto": walk::CEILING,
        "spinta": walk::ACCELERATION,
        "salto": walk::JUMP_SPEED,
        "peso": walk::GRAVITY,
        "alzata": walk::STEP_RISE,
        "corpo": walk::BODY_HEIGHT,
        "punta": walk::TOE,
        "assesto": walk::SETTLE,
    })
}

/// Writes everything a web page needs to show the city into `folder`.
/// `painter` gives the textures, as it does for the game.
pub fn export(
    city: &City,
    painter: &dyn Fn(Surface, u32) -> Texture,
    folder: &Path,
) -> Result<Written, String> {
    std::fs::create_dir_all(folder).map_err(|error| problem(folder, &error))?;
    let mut block = Vec::new();
    let mut world = build_with(city, Detail::Light);
    let day = day(city, &world, folder)?;
    let grove = world.take_grove();
    let (meshes, triangles, vertices) = geometry(world, &mut block);
    let trees = crowns(&grove, &mut block);
    let walls = obstacles(city, &mut block);
    let free = standing(city, &mut block);
    let terrain = ground(city, &mut block);
    let (parts, packed) = write_block(&block, folder, "citta")?;
    let written = Written {
        triangles: triangles + grove.triangle_count(),
        vertices: vertices + grove.vertex_count(),
        meshes: meshes.len(),
        trees: (grove.trees().len(), grove.crowns().len()),
        bytes: block.len(),
        packed,
    };

    let (bounds, start, origin) = (
        city.bounds(),
        city.arrival_point(walk::BODY_RADIUS),
        city.projection().origin(),
    );
    let light = sun(origin.lat() as f32, Daytime::RAKING);
    let index = json!({
        "nome": city.name(),
        "origine": [origin.lat(), origin.lon()],
        "confini": [bounds.min.x, bounds.min.y, bounds.max.x, bounds.max.y],
        "partenza": [start.x, start.y],
        "sole": light.direction.to_array(),
        "superfici": pictures(painter, folder)?,
        "mesh": meshes,
        "alberi": trees,
        "ostacoli": walls,
        "pavimenti": floors(city),
        "materie": Matter::ALL.map(Matter::slug),
        "liberi": free,
        "terreno": terrain,
        "luci": night(city, folder)?,
        "cielo": day,
        "passo": walking(),
        // The binary block: its parts in order (together, one gzip stream) and its size once opened.
        "blocco": { "parti": parts, "byte": written.bytes },
        "luoghi": places(city),
        "pianta": plan(city),
        "crediti": CREDITS,
    });
    let path = folder.join("citta.json");
    std::fs::write(&path, index.to_string()).map_err(|error| problem(&path, &error))?;
    Ok(written)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use rimini_domain::fixtures;

    use super::*;

    #[test]
    fn a_part_is_named_after_what_is_inside_and_the_old_ones_go_away() {
        let folder = std::env::temp_dir().join(format!("rimini-web-parts-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder");
        std::fs::write(folder.join("citta-9.bin"), [1]).expect("an old part");
        std::fs::write(folder.join("notte-1.bin"), [1]).expect("another block");
        let names = |parts: &[Value]| -> Vec<String> {
            let name = |part: &Value| part["file"].as_str().expect("a name").to_owned();
            parts.iter().map(name).collect()
        };
        let (first, _) = write_block(&[1, 2, 3], &folder, "citta").expect("written");
        let (same, _) = write_block(&[1, 2, 3], &folder, "citta").expect("written");
        assert_eq!(first, same);
        let (other, _) = write_block(&[1, 2, 4], &folder, "citta").expect("written");
        assert_ne!(names(&first), names(&other));
        let mut left: Vec<String> = std::fs::read_dir(&folder)
            .expect("the folder")
            .map(|entry| {
                entry
                    .expect("an entry")
                    .file_name()
                    .into_string()
                    .expect("text")
            })
            .collect();
        left.sort();
        assert_eq!(
            left,
            [names(&other), vec!["notte-1.bin".to_owned()]].concat()
        );
        std::fs::remove_dir_all(&folder).expect("removed");
    }

    #[test]
    fn a_wall_lighter_than_its_picture_keeps_its_colour() {
        let colour = |surface: Surface, tint: [f32; 4]| -> Vec<f32> {
            let mut mesh = MeshBuffer::default();
            let corners = [Vec3::ZERO, Vec3::X, Vec3::Y];
            mesh.triangle(corners, [glam::Vec2::ZERO; 3], tint);
            let mut block = Vec::new();
            let entry = pack(surface, &mesh, &mut block);
            let at = entry["colori"].as_u64().expect("where they are") as usize;
            let bytes = &block[at..at + 3];
            bytes
                .iter()
                .map(|byte| f32::from(*byte) / 255.0 * surface.lightest())
                .collect()
        };
        // Lighter than white, and as red as it was told.
        let told = [1.2, 0.8, 0.5, 1.0];
        for (seen, told) in colour(Surface::OldBrick, told).iter().zip(told) {
            assert!((seen - told).abs() < 0.005, "{seen} for {told}");
        }
        assert!((colour(Surface::Plaster, told)[0] - 1.0).abs() < 1e-6);
    }

    /// The district exported into a folder of its own: the city, the index,
    /// the block put back together, what was written, the folder.
    fn exported(name: &str) -> (City, Value, Vec<u8>, Written, PathBuf) {
        exported_from(name, fixtures::district_parts())
    }

    fn exported_from(
        name: &str,
        parts: rimini_domain::city::CityParts,
    ) -> (City, Value, Vec<u8>, Written, PathBuf) {
        let city = City::new(parts).expect("a city");
        let folder = std::env::temp_dir().join(format!("rimini-web-{name}-{}", std::process::id()));
        let written = export(
            &city,
            &|surface, _| rimini_materials::paint(surface, 64),
            &folder,
        )
        .expect("written");
        let index: Value =
            serde_json::from_slice(&std::fs::read(folder.join("citta.json")).expect("there"))
                .expect("json");
        // The block comes back whole from its parts.
        let mut packed = Vec::new();
        for part in index["blocco"]["parti"].as_array().expect("parts") {
            let bytes =
                std::fs::read(folder.join(part["file"].as_str().expect("a name"))).expect("there");
            assert_eq!(part["byte"].as_u64(), Some(bytes.len() as u64));
            assert!(bytes.len() <= PART);
            packed.extend(bytes);
        }
        assert_eq!(packed.len(), written.packed);
        let mut block = Vec::new();
        std::io::Read::read_to_end(
            &mut flate2::read::GzDecoder::new(packed.as_slice()),
            &mut block,
        )
        .expect("gzip");
        assert_eq!(block.len(), written.bytes);
        assert_eq!(index["blocco"]["byte"].as_u64(), Some(written.bytes as u64));
        (city, index, block, written, folder)
    }

    #[test]
    fn the_night_is_a_picture_of_its_own_that_the_block_of_the_day_does_not_carry() {
        let (city, index, _, _, folder) = exported("night");
        let lights = &index["luci"];
        assert_eq!(
            lights["valori"].as_array().map(Vec::len),
            Some(of_the_town(&city).len())
        );
        let plan = &lights["pianta"];
        let mut packed = Vec::new();
        for part in plan["parti"].as_array().expect("parts") {
            let name = part["file"].as_str().expect("a name");
            assert!(name.starts_with("notte-"), "{name}");
            packed.extend(std::fs::read(folder.join(name)).expect("there"));
        }
        let mut texels = Vec::new();
        std::io::Read::read_to_end(
            &mut flate2::read::GzDecoder::new(packed.as_slice()),
            &mut texels,
        )
        .expect("gzip");
        let of = |field: &str| plan[field].as_u64().expect("a number") as usize;
        assert_eq!(texels.len(), of("byte"));
        assert_eq!(texels.len(), of("colonne") * of("righe") * 4);
        // Somewhere there is light, and somewhere there is none.
        let red = &texels[..texels.len() / 4];
        let lit = red.iter().filter(|red| **red > 0).count();
        assert!(lit > 100 && lit < red.len(), "{lit}");
        std::fs::remove_dir_all(folder).expect("cleaned");
    }

    #[test]
    fn the_day_says_how_much_sky_each_place_sees_and_where_the_shade_is() {
        let (_, index, _, _, folder) = exported("day");
        let sky = &index["cielo"];
        let mut packed = Vec::new();
        for part in sky["parti"].as_array().expect("parts") {
            let name = part["file"].as_str().expect("a name");
            assert!(name.starts_with("cielo-"), "{name}");
            packed.extend(std::fs::read(folder.join(name)).expect("there"));
        }
        let mut texels = Vec::new();
        std::io::Read::read_to_end(
            &mut flate2::read::GzDecoder::new(packed.as_slice()),
            &mut texels,
        )
        .expect("gzip");
        let of = |field: &str| sky[field].as_u64().expect("a number") as usize;
        assert_eq!(texels.len(), of("byte"));
        assert_eq!(texels.len(), of("colonne") * of("righe") * 4);
        // Open ground in the sun, narrow places, shade.
        let squares = texels.len() / 4;
        let (seen, shade) = (&texels[..squares], &texels[2 * squares..3 * squares]);
        assert!(
            seen.iter()
                .zip(shade)
                .any(|(sky, shade)| *sky > 240 && *shade == 0)
        );
        assert!(seen.iter().any(|sky| *sky < 120));
        assert!(shade.iter().any(|shade| *shade > 30));
        std::fs::remove_dir_all(folder).expect("cleaned");
    }

    #[test]
    fn a_picture_travels_by_layers_and_keeps_its_ends() {
        let texels = [[0, 255, 7, 200], [255, 0, 9, 201]];
        assert_eq!(
            layered(&texels, [31, 31, 1, 255]),
            [0, 255, 255, 0, 0, 0, 200, 201]
        );
        // Never further from the truth than half a step.
        for value in 0..=255_u8 {
            let there = layered(&[[value; 4]], [31, 64, 255, 255]);
            assert!(there[0].abs_diff(value) <= 5 && there[1].abs_diff(value) <= 2);
            assert_eq!(there[2], value);
        }
    }

    #[test]
    fn a_place_is_looked_at_from_where_one_sees_it() {
        let city = City::new(fixtures::district_parts()).expect("a city");
        let place = |kind, at| Place {
            name: "Qui".to_owned(),
            kind,
            at,
        };
        let free = city.arrival_point(walk::BODY_RADIUS);
        let straight_back = |from: glam::Vec2, direction: glam::Vec2, stand: glam::Vec2| {
            // A whole number of steps within the limit, each of them on free ground.
            let steps = stand.distance(from).round();
            assert!(
                (stand.distance(from) - steps).abs() < 1e-3 && steps as usize <= STEP_BACK,
                "{stand}"
            );
            assert!(
                (0..=steps as usize)
                    .all(|step| city.is_free(from + direction * step as f32, walk::BODY_RADIUS)),
                "{stand}"
            );
            steps as usize
        };

        // On a square one stands on the place itself.
        assert_eq!(viewpoint(&city, &place(PlaceKind::Square, free)), free);

        // A monument one can stand on is seen from the clearest way that leads to it.
        let stand = viewpoint(&city, &place(PlaceKind::Monument, free));
        assert!(stand.distance(free) >= 1.0, "no way is clear around {free}");
        let steps = straight_back(free, (stand - free).normalize(), stand);
        for step in 0..AROUND {
            let way = glam::Vec2::from_angle(step as f32 * std::f32::consts::TAU / AROUND as f32);
            assert!(
                clear_steps(&city, free, way) <= steps,
                "a clearer way was there: {way}"
            );
        }

        // What one cannot stand on is seen from the nearest free ground, stepping straight back.
        let mut stepped_back = 0;
        for building in city.buildings() {
            let inside = building.outline().bounds().centre();
            let near = city.free_point_near(inside, walk::BODY_RADIUS);
            if near.distance(inside) < 1.0 {
                continue;
            }
            let stand = viewpoint(&city, &place(PlaceKind::Church, inside));
            stepped_back +=
                usize::from(straight_back(near, (near - inside).normalize(), stand) >= 1);
            assert!(
                stand.distance(inside) >= near.distance(inside) - 1e-3,
                "{inside}"
            );
        }
        assert!(
            stepped_back > 0,
            "the district has no building to step back from"
        );
    }

    #[test]
    fn the_block_holds_every_mesh_where_the_index_says() {
        let (_, index, block, written, folder) = exported("meshes");
        assert!(written.triangles > 20_000 && written.vertices > written.triangles);
        let meshes = index["mesh"].as_array().expect("meshes");
        assert_eq!(meshes.len(), written.meshes);
        // The models of the crowns are packed like any other mesh.
        let models = index["alberi"]["modelli"].as_array().expect("models");
        let crowns = models.iter().flat_map(|m| [&m["vicino"], &m["lontano"]]);
        let mut triangles = 0;
        for mesh in meshes.iter().chain(crowns) {
            let number = |key: &str| mesh[key].as_u64().expect("a number") as usize;
            let (vertices, indices) = (number("vertici"), number("indici"));
            // Every mesh says what it is made of, for whoever hits it.
            let matter = mesh["materia"].as_str().expect("a matter");
            assert!(Matter::named(matter).is_some(), "{matter}");
            let position_bytes = if mesh["compatte"] == true { 6 } else { 12 };
            let index_bytes = if mesh["indici16"] == true { 2 } else { 4 };
            // Every array is whole, and starts on a four-byte boundary.
            let arrays = [
                ("posizioni", vertices * position_bytes),
                ("normali", vertices * 3),
                ("uv", vertices * 4),
                ("colori", vertices * 3),
                ("triangoli", indices * index_bytes),
            ];
            for (key, bytes) in arrays {
                assert!(
                    number(key).is_multiple_of(4) && number(key) + bytes <= block.len(),
                    "{key}"
                );
            }
            // No corner is named that is not there.
            let at = number("triangoli");
            let highest = (0..indices)
                .map(|corner| match index_bytes {
                    2 => usize::from(u16::from_le_bytes([
                        block[at + corner * 2],
                        block[at + corner * 2 + 1],
                    ])),
                    _ => u32::from_le_bytes([
                        block[at + corner * 4],
                        block[at + corner * 4 + 1],
                        block[at + corner * 4 + 2],
                        block[at + corner * 4 + 3],
                    ]) as usize,
                })
                .max();
            assert!(highest.is_some_and(|highest| highest < vertices), "{mesh}");
            assert!(
                index["superfici"]
                    .get(mesh["superficie"].as_str().expect("a name"))
                    .is_some()
            );
            triangles += indices / 3;
        }
        assert_eq!(triangles, written.triangles);
        std::fs::remove_dir_all(&folder).expect("cleaned");
    }

    #[test]
    fn the_page_gets_every_crown_and_where_it_stands() {
        let (city, index, block, written, folder) = exported("crowns");
        let trees = &index["alberi"];
        let count = trees["quanti"].as_u64().expect("a number") as usize;
        let planted = city
            .props()
            .iter()
            .filter(|prop| matches!(prop.kind, rimini_domain::city::PropKind::Tree(_)))
            .count();
        assert!(count > 0 && count == planted);
        let models = trees["modelli"].as_array().expect("models");
        assert_eq!(written.trees, (count, models.len()));
        for model in models {
            let size = |which: &str| model[which]["indici"].as_u64().expect("a number");
            assert!(size("vicino") > size("lontano") && size("lontano") > 0);
        }
        let from = trees["da"].as_u64().expect("a place") as usize;
        assert_eq!(trees["numeri"].as_u64(), Some(TREE_NUMBERS as u64));
        for tree in block[from..from + count * TREE_NUMBERS * 4]
            .as_chunks::<{ TREE_NUMBERS * 4 }>()
            .0
        {
            let number = |k: usize| f32::from_le_bytes(*tree[k * 4..].first_chunk().expect("4"));
            assert!((number(0) as usize) < models.len());
            // The crown is over a tree of the city.
            let at = glam::Vec2::new(number(1), -number(3));
            assert!(city.props().iter().any(|prop| prop.at.distance(at) < 2.0));
            assert!(number(2) > city.ground(at) && number(5) > 0.5 && number(6) > 0.5);
        }
        // Where there is nothing between the leaves: the picture and its
        // smaller copies beside it. No other surface has one.
        for surface in Surface::ALL {
            let holes = folder.join(format!("tex/{}_a.png", surface.slug()));
            assert_eq!(holes.is_file(), surface.cut_out(), "{surface:?}");
            let entry = &index["superfici"][surface.slug()];
            assert_eq!(entry.get("soglia").is_some(), surface.cut_out());
            // And only the films have a picture of how much one sees through them.
            let veil = folder.join(format!("tex512/{}_v.jpg", surface.slug()));
            // What is lit is drawn with the pictures of the same thing unlit.
            let own = surface.pictured_as() == surface;
            assert_eq!(veil.is_file(), surface.is_film() && own, "{surface:?}");
            assert_eq!(entry.get("figura").is_none(), own);
            assert_eq!(entry["velo"] == true, surface.is_film());
        }
        let file = std::fs::File::open(folder.join("tex/fronds_a.png")).expect("there");
        let reader = png::Decoder::new(std::io::BufReader::new(file))
            .read_info()
            .expect("a picture");
        let info = reader.info();
        assert_eq!((info.width, info.height), (96, 64));
        std::fs::remove_dir_all(folder).expect("cleaned");
    }

    #[test]
    fn the_page_gets_the_lattice_of_the_terrain() {
        let (city, index, block, _, folder) =
            exported_from("hills", fixtures::hilly_district_parts());
        let terrain = city.terrain();
        let lattice = &index["terreno"];
        let number = |key: &str| lattice[key].as_f64().expect("a number");
        assert_eq!(
            (number("colonne") as usize, number("righe") as usize),
            (terrain.columns(), terrain.rows())
        );
        assert_eq!(
            (
                number("x") as f32,
                number("y") as f32,
                number("lato") as f32
            ),
            (terrain.origin().x, terrain.origin().y, terrain.step())
        );
        // The heights, as the nucleus has them, where the index says.
        let at = number("da") as usize;
        assert!(at.is_multiple_of(4) && at + terrain.heights().len() * 4 <= block.len());
        for (corner, height) in terrain.heights().iter().enumerate() {
            let bytes = &block[at + corner * 4..at + corner * 4 + 4];
            let found = f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
            assert_eq!(found, *height, "corner {corner}");
        }
        std::fs::remove_dir_all(&folder).expect("cleaned");
        // Flat ground is a lattice of one corner, at the level of the sea.
        let (_, flat, _, _, folder) = exported("flat");
        assert_eq!(flat["terreno"]["colonne"].as_u64(), Some(1));
        assert_eq!(flat["terreno"]["righe"].as_u64(), Some(1));
        std::fs::remove_dir_all(&folder).expect("cleaned");
    }

    #[test]
    fn the_page_gets_the_quays_as_the_planes_one_stands_on() {
        let bank = rimini_domain::quay::fixtures::quayside_parts();
        let (city, index, _, _, folder) = exported_from("quays", bank);
        let written = index["terreno"]["banchine"].as_array().expect("a list");
        let quay = &city.terrain().quays()[0];
        assert_eq!(written.len(), 1);
        let numbers = written[0].as_array().expect("numbers");
        assert_eq!(numbers.len(), quay.facets().len() * 9);
        for (corner, (place, height)) in numbers
            .chunks(3)
            .zip(quay.facets().iter().flat_map(Facet::corners))
        {
            let found = [0, 1, 2].map(|at| corner[at].as_f64().expect("a number") as f32);
            assert_eq!(found, [place.x, place.y, height]);
        }
        std::fs::remove_dir_all(&folder).expect("cleaned");
    }

    #[test]
    fn the_page_gets_every_floor_with_its_height_its_outline_and_its_matter() {
        let square = rimini_domain::floor::fixtures::square_parts();
        let (city, index, _, _, folder) = exported_from("floors", square);
        let floors = index["pavimenti"].as_array().expect("the floors");
        assert!(floors.len() > 20 && floors.len() == city.floors().len());
        for (written, known) in floors.iter().zip(city.floors()) {
            assert_eq!(written["quota"].as_f64(), Some(f64::from(known.height())));
            assert_eq!(written["materia"].as_str(), Some(known.matter().slug()));
            // Steps and the floors of porticoes: stone down to the ground.
            assert!(written["sotto"].is_null());
            assert_eq!(
                written["contorno"].as_array().map(Vec::len),
                Some(known.outline().points().len() * 2)
            );
        }
        // The sides of floors stop the feet only, at heights above the sea.
        let feet = city
            .obstacles()
            .iter()
            .filter(|wall| wall.against == Against::Feet)
            .count();
        assert!(feet >= floors.len() * 4);
        std::fs::remove_dir_all(&folder).expect("cleaned");
    }

    #[test]
    fn the_page_gets_walls_standing_ground_places_and_pictures() {
        let (city, index, block, _, folder) = exported("page");
        assert_eq!(
            index["ostacoli"]["quanti"].as_u64(),
            Some(city.obstacles().len() as u64)
        );
        let walls = index["ostacoli"]["da"].as_u64().expect("an offset") as usize;
        assert!(
            walls.is_multiple_of(4)
                && walls + city.obstacles().len() * OBSTACLE_NUMBERS * 4 <= block.len()
        );

        // Every obstacle with its foot, its top, its bits and its matter;
        // every floor with its height, its outline and its matter.
        let numbers = |wall: usize| -> Vec<f32> {
            let at = walls + wall * OBSTACLE_NUMBERS * 4;
            block[at..at + OBSTACLE_NUMBERS * 4]
                .as_chunks::<4>()
                .0
                .iter()
                .map(|bytes| f32::from_le_bytes(*bytes))
                .collect()
        };
        assert_eq!(index["ostacoli"]["numeri"].as_u64(), Some(10));
        let matters = index["materie"].as_array().expect("the matters");
        assert_eq!(matters.len(), Matter::ALL.len());
        for (wall, known) in city.obstacles().iter().enumerate() {
            let written = numbers(wall);
            assert_eq!(written[0..2], [known.a.x, known.a.y]);
            assert_eq!(written[6..8], [known.reach.foot(), known.reach.top()]);
            assert_eq!(written[8] as u8 & 1 == 1, known.two_sided);
            assert_eq!(written[8] as u8 & 4 == 4, known.datum == Datum::Sea);
            let matter = matters[written[9] as usize].as_str().expect("a name");
            assert_eq!(Matter::named(matter), Some(known.matter));
        }
        let floors = index["pavimenti"].as_array().expect("the floors");
        assert_eq!(floors.len(), city.floors().len());

        // The map of where one can stand says what the city says.
        let free = &index["liberi"];
        let number = |key: &str| free[key].as_f64().expect("a number");
        let (columns, rows, at) = (
            number("colonne") as usize,
            number("righe") as usize,
            number("da") as usize,
        );
        assert!(at + (columns * rows).div_ceil(8) <= block.len());
        let mut standing = 0;
        for cell in 0..columns * rows {
            let centre = glam::Vec2::new(
                number("x") as f32 + ((cell % columns) as f32 + 0.5) * STANDING_CELL,
                number("y") as f32 + ((cell / columns) as f32 + 0.5) * STANDING_CELL,
            );
            let marked = block[at + cell / 8] >> (cell % 8) & 1 == 1;
            assert_eq!(
                marked,
                city.is_free(centre, walk::BODY_RADIUS),
                "cell {cell}"
            );
            standing += usize::from(marked);
        }
        assert!(
            standing > columns * rows / 4 && standing < columns * rows,
            "{standing} of {}",
            columns * rows
        );

        assert_eq!(
            index["passo"]["occhi"].as_f64(),
            Some(f64::from(walk::EYE_HEIGHT))
        );
        assert_eq!(
            index["luoghi"].as_array().map(Vec::len),
            Some(city.places().len())
        );
        assert_eq!(
            index["pianta"]["edifici"].as_array().map(Vec::len),
            Some(city.buildings().len())
        );
        assert!(
            index["crediti"]
                .as_str()
                .is_some_and(|credit| credit.contains("OpenStreetMap"))
        );

        // Every surface has its colours; its relief only if there is some to show.
        let surfaces = index["superfici"].as_object().expect("surfaces");
        assert_eq!(surfaces.len(), Surface::ALL.len());
        for (name, facts) in surfaces {
            let name = facts["figura"].as_str().unwrap_or(name);
            for (_, pictures) in PICTURES {
                assert!(
                    folder.join(format!("{pictures}/{name}_c.jpg")).is_file(),
                    "{name}"
                );
                assert_eq!(
                    folder.join(format!("{pictures}/{name}_n.jpg")).is_file(),
                    facts["rilievo"] == true,
                    "{name}"
                );
            }
        }
        assert!(
            surfaces.values().any(|facts| facts["rilievo"] == true)
                && surfaces.values().any(|facts| facts["rilievo"] == false)
        );
        std::fs::remove_dir_all(&folder).expect("cleaned");
    }
}
