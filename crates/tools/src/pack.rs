//! The package of the map: the city for another program to load.
//!
//! This repository builds the map; whoever plays in it is another project,
//! with an engine of its own. `pack` writes a folder that any of them can
//! take: the city as standard glTF 2.0 ([`gltf`]), what it takes to walk
//! and to bump into things ([`walkable`]), where things are ([`places`]),
//! where the trees are ([`trees`]), what stands on the roofs and who saw it
//! ([`on_roofs`]), what lights the town by night ([`lights`]), how to use it
//! all and whose data it is ([`texts`]). What is written is read back and compared with what the
//! generator made ([`check`]) before the command says it is done.
//!
//! The format has a version ([`FORMAT`]) and a contract, field by field:
//! `docs/PACCHETTO.md`. A change that breaks a reader changes the version.

mod check;
mod gltf;
mod material;
mod on_roofs;
mod places;
mod slim;
mod texts;
mod trees;
mod walkable;

use std::io::{Read as _, Write as _};
use std::path::Path;

use rimini_domain::city::City;
use rimini_domain::light::of_the_town;
use rimini_domain::matter::{Break, Matter};
use rimini_materials::{Surface, Texture};
use rimini_scans::Set;
use rimini_worldgen::{CHUNK_METRES, Detail, build_with};
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};

use self::check::{Census, Summary};
use self::gltf::{About, Counts, Document};
use crate::lights;
use crate::web::problem;

/// The version of the format of the package. It changes when a reader
/// written for the version before would break or be misled.
pub(crate) const FORMAT: u32 = 1;

/// Gives the texture of a surface at a size, as it does for the game.
pub(crate) type Painter<'a> = &'a dyn Fn(Surface, u32) -> Texture;

/// Whether the textures travel inside the one file or beside it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Layout {
    /// `citta.glb`: document, geometry and pictures in one binary file.
    #[default]
    OneFile,
    /// `citta.gltf` with `citta.bin` and the pictures in `texture/`.
    Separate,
}

/// Whether every corner carries its tangent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Tangents {
    /// Left out: the engine works them out from the texture coordinates, as
    /// glTF asks it to.
    #[default]
    LeftOut,
    /// Written, sixteen bytes a corner: every engine shades the relief the
    /// same way.
    Written,
}

/// How the document of the city is to be made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Shape {
    /// Cells of the world (80 m) along the side of a zone.
    pub zone_cells: i32,
    /// Pixels along the side of the textures; those that cover more ground
    /// get twice as many.
    pub texture_size: u32,
    /// Inside one file or beside it.
    pub layout: Layout,
    /// With or without tangents.
    pub tangents: Tangents,
}

impl Default for Shape {
    fn default() -> Self {
        Self {
            zone_cells: 2,
            texture_size: 1024,
            layout: Layout::OneFile,
            tangents: Tangents::LeftOut,
        }
    }
}

/// What a package is asked to be.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Order<'a> {
    /// How much geometry to spend on what is seen from close by.
    pub detail: Detail,
    /// How the document of the city is made.
    pub shape: Shape,
    /// The commit the map is built from, as whoever calls knows it.
    pub commit: &'a str,
    /// The day it is built, as whoever calls knows it: no clock is read
    /// here, so the same map gives the same package.
    pub date: &'a str,
    /// When the data of the map were current, as the map says it.
    pub map_date: &'a str,
}

/// A file of the package, as it is on the disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Written {
    /// Its path inside the package.
    pub name: String,
    /// Its size in bytes.
    pub bytes: u64,
    /// The SHA-256 of its bytes, in hexadecimal.
    pub sha256: String,
}

/// What was written.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Packed {
    /// How much there is in the city.
    pub counts: Counts,
    /// Triangles drawn when every tree is seen from near.
    pub drawn: usize,
    /// The files.
    pub files: Vec<Written>,
}

impl Packed {
    /// The size of the whole package, in bytes.
    pub(crate) fn bytes(&self) -> u64 {
        self.files.iter().map(|file| file.bytes).sum()
    }
}

/// Some bytes as hexadecimal digits.
fn hexadecimal(bytes: &[u8]) -> String {
    let halves = bytes.iter().flat_map(|byte| [byte >> 4, byte & 15]);
    halves
        .filter_map(|half| char::from_digit(u32::from(half), 16))
        .collect()
}

/// Reads a file of the package again and notes its size and its sum: of
/// what is on the disk, not of what was meant to be there.
fn note(folder: &Path, name: &str, files: &mut Vec<Written>) -> Result<(), String> {
    let path = folder.join(name);
    let wrong = |error: std::io::Error| format!("cannot read {}: {error}", path.display());
    let mut file = std::fs::File::open(&path).map_err(wrong)?;
    let (mut sum, mut bytes) = (Sha256::new(), 0_u64);
    let mut block = vec![0_u8; 1 << 20];
    loop {
        let read = file.read(&mut block).map_err(wrong)?;
        if read == 0 {
            break;
        }
        sum.update(&block[..read]);
        bytes += read as u64;
    }
    files.push(Written {
        name: name.to_owned(),
        bytes,
        sha256: hexadecimal(&sum.finalize()),
    });
    Ok(())
}

/// Writes a file of the package.
fn put(folder: &Path, name: &str, bytes: &[u8], files: &mut Vec<Written>) -> Result<(), String> {
    let path = folder.join(name);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| problem(parent, &error))?;
    }
    std::fs::write(&path, bytes).map_err(|error| problem(&path, &error))?;
    note(folder, name, files)
}

/// The table of the lights, for the engine that draws the night.
fn lit(city: &City) -> Value {
    let mut table = lights::table(city, &of_the_town(city));
    table["formato"] = json!(FORMAT);
    table
}

/// Writes a binary glTF file: header, document, arrays, each chunk filled
/// to a four-byte boundary (spaces after the document, zeros after the
/// arrays). The arrays go straight to the disk: they are hundreds of megabytes.
fn put_glb(
    folder: &Path,
    name: &str,
    document: &Document,
    files: &mut Vec<Written>,
) -> Result<(), String> {
    let mut json = document.json.to_string().into_bytes();
    while !json.len().is_multiple_of(4) {
        json.push(b' ');
    }
    let filling = (4 - document.bin.len() % 4) % 4;
    let bin = document.bin.len() + filling;
    let header = check::glb_header(json.len(), bin)?;
    let path = folder.join(name);
    let wrong = |error: std::io::Error| problem(&path, &error);
    let mut file = std::io::BufWriter::new(std::fs::File::create(&path).map_err(wrong)?);
    file.write_all(&header).map_err(wrong)?;
    file.write_all(&json).map_err(wrong)?;
    file.write_all(&check::bin_header(bin)).map_err(wrong)?;
    file.write_all(&document.bin).map_err(wrong)?;
    file.write_all(&[0_u8; 3][..filling]).map_err(wrong)?;
    file.flush().map_err(wrong)?;
    note(folder, name, files)
}

/// Writes the city in the layout asked for. Returns the name of the file a
/// program opens.
fn put_city(
    folder: &Path,
    document: &Document,
    layout: Layout,
    files: &mut Vec<Written>,
) -> Result<&'static str, String> {
    match layout {
        Layout::OneFile => {
            put_glb(folder, "citta.glb", document, files)?;
            Ok("citta.glb")
        }
        Layout::Separate => {
            let json = document.json.to_string();
            put(folder, "citta.gltf", json.as_bytes(), files)?;
            put(folder, "citta.bin", &document.bin, files)?;
            for (name, bytes) in &document.files {
                put(folder, name, bytes, files)?;
            }
            Ok("citta.gltf")
        }
    }
}

/// Reads a document back from the disk and checks that it holds together
/// and that it is what was written.
fn read_back(folder: &Path, name: &str, written: &Counts) -> Result<Summary, String> {
    let read = check::open(&folder.join(name))?;
    let summary =
        check::checked(&read, Some(folder)).map_err(|error| format!("{name}: {error}"))?;
    if (summary.triangles(), summary.vertices) != (written.triangles(), written.vertices)
        || (summary.meshes, summary.trees) != (written.meshes, written.trees)
    {
        return Err(format!("{name}: what is read back is not what was written"));
    }
    Ok(summary)
}

/// The file of the crowns as seen from afar. It is another file because
/// glTF alone cannot say "this one or that one" ([`trees`]).
const FAR_CROWNS: &str = "alberi_lontani.glb";

/// Which program writes the package.
fn generator() -> String {
    format!("rimini-tools {} (pack)", env!("CARGO_PKG_VERSION"))
}

/// The side of a zone, in metres.
fn zone_metres(shape: Shape) -> f32 {
    shape.zone_cells.max(1) as f32 * CHUNK_METRES
}

/// The name of a detail, as the documents call it.
fn detail_name(detail: Detail) -> &'static str {
    match detail {
        Detail::Full => "pieno",
        Detail::Light => "leggero",
    }
}

/// What things are made of, for whoever hits them: how each matter gives
/// way, and whether it stops a body.
fn matters(summary: &Summary) -> Vec<Value> {
    let triangles = summary.by_matter();
    Matter::ALL
        .iter()
        .map(|matter| {
            let gives_way = match matter.breaks() {
                Break::Chips => "si_scheggia",
                Break::Crumbles => "si_sbriciola",
                Break::Shatters => "va_in_frantumi",
                Break::Splinters => "schegge_di_legno",
                Break::Dents => "si_ammacca",
                Break::Scatters => "si_sparge",
                Break::Yields => "lascia_passare",
            };
            json!({
                "nome": matter.slug(),
                "cede": gives_way,
                "ferma_un_corpo": matter.stops(),
                "triangoli": triangles.get(matter).copied().unwrap_or_default(),
            })
        })
        .collect()
}

/// The facts of a package, for `pacchetto.json`.
fn manifest(
    city: &City,
    order: &Order,
    city_file: &str,
    counts: &Counts,
    summary: &Summary,
) -> Value {
    json!({
        "formato": FORMAT,
        "nome": city.name(),
        "generatore": generator(),
        "commit": order.commit,
        "data": order.date,
        "dati_openstreetmap_del": order.map_date,
        "citta": {
            "file": city_file,
            "dettaglio": detail_name(order.detail),
            "triangoli": counts.triangles(),
            "triangoli_disegnati": summary.drawn,
            "triangoli_senza_area_scartati": counts.dropped(),
            "vertici": counts.vertices,
            "mesh": counts.meshes,
            "zone": counts.zones,
            "materiali": counts.materials,
            "immagini": summary.pictures,
            "lato_zona_metri": zone_metres(order.shape),
            "lato_texture_pixel": order.shape.texture_size,
            "tangenti": order.shape.tangents == Tangents::Written,
            "scatola": {
                "min": summary.hull.low.to_array(),
                "max": summary.hull.high.to_array(),
            },
        },
        "alberi": {
            "quanti": counts.trees,
            "chiome": counts.crowns,
        },
        "materie": matters(summary),
    })
}

/// `LEGGIMI.md` for this package.
fn readme(
    city: &City,
    order: &Order,
    city_file: &str,
    (counts, drawn): (&Counts, usize),
    files: &[Written],
) -> Result<String, String> {
    let origin = city.projection().origin();
    let listed: Vec<String> = files
        .iter()
        .map(|file| format!("| `{}` | {:.1} MB |", file.name, file.bytes as f64 / 1e6))
        .collect();
    let tangents = match order.shape.tangents {
        Tangents::Written => "presenti in ogni vertice (`TANGENT`, con il verso in `w`)",
        Tangents::LeftOut => {
            "non ci sono: il motore le calcola dalle UV (MikkTSpace), come vuole glTF"
        }
    };
    texts::readme(&[
        ("nome", city.name().to_owned()),
        ("formato", FORMAT.to_string()),
        ("commit", order.commit.to_owned()),
        ("data", order.date.to_owned()),
        ("data_mappa", order.map_date.to_owned()),
        ("generatore", generator()),
        ("dettaglio", detail_name(order.detail).to_owned()),
        ("file_citta", city_file.to_owned()),
        ("triangoli", texts::thousands(counts.triangles())),
        ("disegnati", texts::thousands(drawn)),
        ("vertici", texts::thousands(counts.vertices)),
        ("mesh", texts::thousands(counts.meshes)),
        ("zone", texts::thousands(counts.zones)),
        ("materiali", counts.materials.to_string()),
        ("alberi", texts::thousands(counts.trees)),
        ("chiome", texts::thousands(counts.crowns)),
        ("lato_zona", format!("{:.0}", zone_metres(order.shape))),
        ("lato_texture", order.shape.texture_size.to_string()),
        ("tangenti", tangents.to_owned()),
        ("crediti", texts::COPYRIGHT.to_owned()),
        ("origine_lat", format!("{:.7}", origin.lat())),
        ("origine_lon", format!("{:.7}", origin.lon())),
        (
            "elenco_file",
            format!("| File | Peso |\n|---|---|\n{}", listed.join("\n")),
        ),
    ])
}

/// Writes the package of a city into `folder`. `painter` gives the
/// textures; `sets` are the photographic ones among them, for the credits.
pub(crate) fn pack(
    city: &City,
    painter: Painter,
    sets: &[&Set],
    order: &Order,
    folder: &Path,
) -> Result<Packed, String> {
    std::fs::create_dir_all(folder).map_err(|error| problem(folder, &error))?;
    let mut world = build_with(city, order.detail);
    let grove = world.take_grove();
    let census = Census::of(&world, &grove);
    let about = About {
        name: city.name().to_owned(),
        copyright: texts::COPYRIGHT.to_owned(),
        generator: generator(),
        format: FORMAT,
    };
    let document = gltf::city(world, &grove, &about, painter, order.shape)?;
    let mut files = Vec::new();
    let city_file = put_city(folder, &document, order.shape.layout, &mut files)?;
    let counts = document.counts.clone();
    // The arrays are on the disk: no need to keep them while they are read back.
    drop(document);
    let summary = read_back(folder, city_file, &counts)?;
    census
        .compare(&summary, &counts)
        .map_err(|error| format!("{city_file}: {error}"))?;

    let far = (counts.trees > 0).then_some(FAR_CROWNS);
    if let Some(name) = far {
        // From across a square half the pixels are as many as one sees.
        let shape = Shape {
            texture_size: (order.shape.texture_size / 2).max(1),
            layout: Layout::OneFile,
            ..order.shape
        };
        let document = gltf::far_crowns(&grove, &about, painter, shape)?;
        put_glb(folder, name, &document, &mut files)?;
        read_back(folder, name, &document.counts)?;
    }
    let mut put = |name: &str, text: &str| put(folder, name, text.as_bytes(), &mut files);
    let trees = trees::table(&grove, FORMAT, (city_file, far));
    put("alberi.json", &trees.to_string())?;
    put("sui_tetti.json", &on_roofs::table(city, FORMAT).to_string())?;
    put("luci.json", &lit(city).to_string())?;
    put(
        "camminabile.json",
        &walkable::walkable(city, FORMAT).to_string(),
    )?;
    put("luoghi.json", &places::located(city, FORMAT).to_string())?;
    put("CREDITI.md", &texts::credits(sets))?;
    let text = readme(city, order, city_file, (&counts, summary.drawn), &files)?;
    self::put(folder, "LEGGIMI.md", text.as_bytes(), &mut files)?;

    let mut facts = manifest(city, order, city_file, &counts, &summary);
    let listed = files
        .iter()
        .map(|file| json!({ "nome": file.name, "byte": file.bytes, "sha256": file.sha256 }));
    facts["file"] = listed.collect();
    let facts = serde_json::to_string_pretty(&facts).map_err(|error| error.to_string())?;
    self::put(folder, "pacchetto.json", facts.as_bytes(), &mut files)?;
    Ok(Packed {
        counts,
        drawn: summary.drawn,
        files,
    })
}

#[cfg(test)]
mod tests;
