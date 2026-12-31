//! # rimini-tools
//!
//! Looking at the city without starting the game:
//!
//! ```sh
//! cargo run -p rimini-tools -- map --output pianta.svg   # the plan, from above
//! cargo run -p rimini-tools -- stats                     # how much of everything
//! cargo run -p rimini-tools -- textures --output out/    # the painted materials, as PNG
//! cargo run -p rimini-tools -- check FILE.json           # what a map file contains
//! cargo run -p rimini-tools -- cammino                   # where walking and drawing part
//! cargo run -p rimini-tools -- above --output out/       # buildings and heights, for the scripts
//! cargo run -p rimini-tools -- pack --output pacchetto/  # the map for another program (glTF + data)
//! ```
//!
//! Without `--file` the commands work on the built-in test district.

mod above;
mod lights;
mod map;
mod pack;
mod picture;
mod rests;
mod walk;
mod web;

use std::fs::File;
use std::io::BufWriter;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand, ValueEnum};
use rimini_domain::city::{BuildingKind, City, HeightSource};
use rimini_domain::fixtures;
use rimini_domain::matter::Matter;
use rimini_materials::{Surface, paint};

#[derive(Debug, Parser)]
#[command(about = "Rimini — strumenti da riga di comando", version)]
struct Cli {
    #[command(subcommand)]
    command: Task,
}

#[derive(Debug, Subcommand)]
enum Task {
    /// Draw the plan of the city as an SVG file.
    Map {
        /// OpenStreetMap file (Overpass JSON, optionally gzipped); default: the test district.
        #[arg(long)]
        file: Option<PathBuf>,
        /// Where to write the drawing.
        #[arg(long, default_value = "pianta.svg")]
        output: PathBuf,
    },
    /// Count what the city is made of and how many triangles it takes.
    Stats {
        /// OpenStreetMap file; default: the test district.
        #[arg(long)]
        file: Option<PathBuf>,
    },
    /// List the named places with where they are on the plan (metres east
    /// and north of the origin): what `rimini --start` wants.
    Places {
        /// OpenStreetMap file; default: the test district.
        #[arg(long)]
        file: Option<PathBuf>,
    },
    /// Read a map file and report what was understood and what was skipped.
    Check {
        /// OpenStreetMap file (Overpass JSON, optionally gzipped).
        file: PathBuf,
    },
    /// Pack the city for the web page in `web/`: geometry, textures, plan.
    Web {
        /// OpenStreetMap file; default: the test district.
        #[arg(long)]
        file: Option<PathBuf>,
        /// Folder with the photographic sets (`assets/materials`); without it, painted textures.
        #[arg(long)]
        materials: Option<PathBuf>,
        /// Folder to write to (created if missing).
        #[arg(long, default_value = "web/dati")]
        output: PathBuf,
    },
    /// Lay what stops and what carries on what is drawn, and list where
    /// they part: invisible barriers, walls one walks through, floors not
    /// drawn, feet in the air (ADR 0011).
    #[command(name = "cammino")]
    Walk {
        /// OpenStreetMap file; default: the test district.
        #[arg(long)]
        file: Option<PathBuf>,
        /// Only around a point: metres east, metres north, radius.
        #[arg(long, num_args = 3, value_names = ["EST", "NORD", "RAGGIO"], allow_negative_numbers = true)]
        around: Option<Vec<f32>>,
        /// Look closely (every metre, every wall): for a place, not for a whole city.
        #[arg(long)]
        close: bool,
        /// Every single place, one a line, and not only the first of each building.
        #[arg(long)]
        every: bool,
        /// How many places to list.
        #[arg(long, default_value_t = 40)]
        list: usize,
    },
    /// Look at the foot of everything that stands (steps, plinths, piers,
    /// walls, monuments, benches) and list what hangs over the ground, what
    /// is sunk in it and where the paving stops short.
    #[command(name = "appoggi")]
    Rests {
        /// OpenStreetMap file; default: the test district.
        #[arg(long)]
        file: Option<PathBuf>,
        /// Only around a point: metres east, metres north, radius.
        #[arg(long, num_args = 3, value_names = ["EST", "NORD", "RAGGIO"], allow_negative_numbers = true)]
        around: Option<Vec<f32>>,
        /// Every single place, one a line.
        #[arg(long)]
        every: bool,
        /// How many places to list.
        #[arg(long, default_value_t = 40)]
        list: usize,
    },
    /// Write the city as it is seen from above (every building with its
    /// outline, and how high the generated world is over each square metre):
    /// what the scripts that compare it with the surveys of the Region read.
    Above {
        /// OpenStreetMap file; default: the test district.
        #[arg(long)]
        file: Option<PathBuf>,
        /// Folder to write to (created if missing).
        #[arg(long, default_value = "target/dall-alto")]
        output: PathBuf,
    },
    /// Pack the map for another program: the city as glTF 2.0, what it
    /// takes to walk it, the places, how to use it (`docs/PACCHETTO.md`).
    Pack(PackOrder),
    /// Save the painted textures as PNG files.
    Textures {
        /// Folder to write to (created if missing).
        #[arg(long, default_value = "textures")]
        output: PathBuf,
        /// Pixels per side.
        #[arg(long, default_value_t = 512)]
        size: u32,
        /// Only the surface with this name (`fronds`, `porphyry`…); default: all of them.
        #[arg(long)]
        only: Option<String>,
    },
}

/// What `pack` is asked for.
#[derive(Debug, clap::Args)]
struct PackOrder {
    /// OpenStreetMap file; default: the test district.
    #[arg(long)]
    file: Option<PathBuf>,
    /// Folder with the photographic sets (`assets/materials`); without it, painted textures.
    #[arg(long)]
    materials: Option<PathBuf>,
    /// Folder to write to (created if missing; best an empty one).
    #[arg(long, default_value = "pacchetto")]
    output: PathBuf,
    /// How much geometry: `full` as in the game, `light` with flat fronts (half the triangles).
    #[arg(long, value_enum, default_value_t = Fineness::Full)]
    detail: Fineness,
    /// Pixels along the side of the textures (twice as many for those that cover more ground).
    #[arg(long, default_value_t = 1024)]
    textures: u32,
    /// Side of a zone, in cells of 80 m: the city is one mesh per zone, surface and matter.
    #[arg(long, default_value_t = 2)]
    zone: i32,
    /// Write `citta.gltf`, `citta.bin` and the pictures in `texture/` instead of one `citta.glb`.
    #[arg(long)]
    separate: bool,
    /// Write the tangents (16 bytes a corner more) instead of leaving them to the engine.
    #[arg(long)]
    tangents: bool,
    /// The commit the map is built from, for `LEGGIMI.md`.
    #[arg(long, default_value = "sconosciuto")]
    commit: String,
    /// The day the package is made, for `LEGGIMI.md` (no clock is read here).
    #[arg(long, default_value = "non detta")]
    date: String,
}

/// How much geometry a package spends on what is seen from close by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum Fineness {
    /// As in the game.
    Full,
    /// Every front drawn flat.
    Light,
}

fn main() -> ExitCode {
    match run(Cli::parse().command) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("rimini-tools: {message}");
            ExitCode::FAILURE
        }
    }
}

fn load(file: Option<&Path>) -> Result<City, String> {
    load_dated(file).map(|(city, _)| city)
}

/// A city, and when its data were current, as the map says it.
fn load_dated(file: Option<&Path>) -> Result<(City, String), String> {
    match file {
        None => City::new(fixtures::district_parts())
            .map(|city| (city, "nessuna: è il borgo di prova".to_owned()))
            .map_err(|error| error.to_string()),
        Some(path) => {
            let import = rimini_osm::read_file(path).map_err(|error| error.to_string())?;
            eprintln!("{}", import.report);
            Ok((import.city, import.report.data_date))
        }
    }
}

fn run(task: Task) -> Result<(), String> {
    match task {
        Task::Map { file, output } => {
            let city = load(file.as_deref())?;
            std::fs::write(&output, map::draw(&city))
                .map_err(|error| format!("cannot write {}: {error}", output.display()))?;
            println!("{}: {}", city.name(), output.display());
        }
        Task::Stats { file } => stats(&load(file.as_deref())?),
        Task::Places { file } => {
            let city = load(file.as_deref())?;
            for (index, place) in city.places().iter().enumerate() {
                let here = city.projection().to_geo(place.at);
                println!(
                    "{:3}  {:8.1} {:8.1}   {:.5} {:.5}   {:?}: {}",
                    index + 1,
                    place.at.x,
                    place.at.y,
                    here.lat(),
                    here.lon(),
                    place.kind,
                    place.name
                );
            }
        }
        Task::Check { file } => {
            let import = rimini_osm::read_file(&file).map_err(|error| error.to_string())?;
            println!("{}", import.report);
            stats(&import.city);
        }
        Task::Web {
            file,
            materials,
            output,
        } => {
            let city = load(file.as_deref())?;
            let library = materials
                .map(|folder| rimini_scans::Library::open(&folder))
                .unwrap_or_default();
            let painter = |surface: Surface, size: u32| match library.load(surface, size) {
                Some(Ok(texture)) => texture,
                _ => paint(surface, size),
            };
            let written = web::export(&city, &painter, &output)?;
            println!(
                "{}: {} triangoli, {} vertici, {} mesh, {} alberi con {} chiome diverse, {:.1} MB ({:.1} MB in viaggio) in {}",
                city.name(),
                written.triangles,
                written.vertices,
                written.meshes,
                written.trees.0,
                written.trees.1,
                written.bytes as f64 / 1e6,
                written.packed as f64 / 1e6,
                output.display()
            );
        }
        Task::Pack(order) => pack_map(order)?,
        Task::Walk {
            file,
            around,
            close,
            every,
            list,
        } => walk::report(
            &load(file.as_deref())?,
            around.as_deref(),
            (close, every),
            list,
        ),
        Task::Rests {
            file,
            around,
            every,
            list,
        } => rests::report(&load(file.as_deref())?, around.as_deref(), every, list),
        Task::Above { file, output } => above::write(&load(file.as_deref())?, &output)?,
        Task::Textures { output, size, only } => {
            std::fs::create_dir_all(&output)
                .map_err(|error| format!("cannot create {}: {error}", output.display()))?;
            let wanted =
                |surface: &Surface| only.as_ref().is_none_or(|name| name == surface.slug());
            for surface in Surface::ALL.into_iter().filter(wanted) {
                let texture = paint(surface, size);
                for (kind, pixels) in [
                    ("albedo", &texture.albedo),
                    ("normal", &texture.normal),
                    ("orm", &texture.orm),
                ] {
                    let path = output.join(format!("{}_{kind}.png", surface.slug()));
                    save_png(&path, texture.size, pixels)?;
                }
                println!("{}", surface.slug());
            }
        }
    }
    Ok(())
}

/// Writes the package of the map and says what was written.
fn pack_map(asked: PackOrder) -> Result<(), String> {
    let PackOrder {
        file,
        materials,
        output,
        detail,
        textures,
        zone,
        separate,
        tangents,
        commit,
        date,
    } = asked;
    let (city, map_date) = load_dated(file.as_deref())?;
    let library = materials
        .map(|folder| rimini_scans::Library::open(&folder))
        .unwrap_or_default();
    let painter = |surface: Surface, size: u32| match library.load(surface, size) {
        Some(Ok(texture)) => texture,
        _ => paint(surface, size),
    };
    let order = pack::Order {
        detail: match detail {
            Fineness::Full => rimini_worldgen::Detail::Full,
            Fineness::Light => rimini_worldgen::Detail::Light,
        },
        shape: pack::Shape {
            zone_cells: zone,
            texture_size: textures,
            layout: if separate {
                pack::Layout::Separate
            } else {
                pack::Layout::OneFile
            },
            tangents: if tangents {
                pack::Tangents::Written
            } else {
                pack::Tangents::LeftOut
            },
        },
        commit: &commit,
        date: &date,
        map_date: &map_date,
    };
    let sets: Vec<&rimini_scans::Set> = library.sets().collect();
    let packed = pack::pack(&city, &painter, &sets, &order, &output)?;
    let counts = &packed.counts;
    println!(
        "{}: {} triangoli ({} senza area scartati; {} disegnati, con ogni albero al suo posto), {} vertici, {} mesh in {} zone, {} materiali, {} alberi con {} chiome; riletto e uguale al mondo generato",
        city.name(),
        counts.triangles(),
        counts.dropped(),
        packed.drawn,
        counts.vertices,
        counts.meshes,
        counts.zones,
        counts.materials,
        counts.trees,
        counts.crowns,
    );
    for file in &packed.files {
        println!("  {:>9.1} MB  {}", file.bytes as f64 / 1e6, file.name);
    }
    println!(
        "  {:>9.1} MB  in tutto, in {}",
        packed.bytes() as f64 / 1e6,
        output.display()
    );
    Ok(())
}

fn stats(city: &City) {
    let size = city.bounds().size();
    println!("{}: {:.0} x {:.0} m", city.name(), size.x, size.y);
    let buildings = city.buildings();
    let by_source = |source: HeightSource| {
        buildings
            .iter()
            .filter(|building| building.height_source() == source)
            .count()
    };
    println!(
        "  {} edifici (altezza: {} misurata, {} dai piani, {} stimata)",
        buildings.len(),
        by_source(HeightSource::Measured),
        by_source(HeightSource::FromLevels),
        by_source(HeightSource::Estimated)
    );
    for kind in [
        BuildingKind::House,
        BuildingKind::Civic,
        BuildingKind::Church,
        BuildingKind::Tower,
        BuildingKind::Fortification,
        BuildingKind::Utility,
        BuildingKind::Canopy,
    ] {
        let count = buildings
            .iter()
            .filter(|building| building.kind() == kind)
            .count();
        if count > 0 {
            println!("    {kind:?}: {count}");
        }
    }
    let named = city
        .streets()
        .iter()
        .filter_map(|street| street.name())
        .collect::<std::collections::BTreeSet<_>>()
        .len();
    let length: f32 = city
        .streets()
        .iter()
        .map(|street| street.line().length())
        .sum();
    println!(
        "  {} tratti di strada ({:.1} km, {named} nomi)",
        city.streets().len(),
        length / 1000.0
    );
    println!(
        "  {} aree, {} barriere, {} oggetti, {} luoghi, {} monumenti",
        city.areas().len(),
        city.barriers().len(),
        city.props().len(),
        city.places().len(),
        city.monuments().len()
    );
    let started = std::time::Instant::now();
    let world = rimini_worldgen::build(city);
    println!(
        "  mondo: {} triangoli in {} celle ({:.2} s)",
        world.triangle_count(),
        world.chunks().count(),
        started.elapsed().as_secs_f32()
    );
    let mut by_surface = std::collections::BTreeMap::new();
    let mut by_matter = std::collections::BTreeMap::new();
    let grove = world.grove();
    let (near, far) = grove.triangles_planted();
    println!(
        "  {} alberi con {} chiome diverse ({} triangoli in tutto; disegnati, se tutti da vicino {near}, se tutti da lontano {far})",
        grove.trees().len(),
        grove.crowns().len(),
        grove.triangle_count()
    );
    *by_surface.entry(Surface::Fronds.slug()).or_insert(0) += grove.triangle_count();
    *by_matter.entry(Matter::Foliage.slug()).or_insert(0) += grove.triangle_count();
    for (_, chunk) in world.chunks() {
        for (surface, matter, mesh) in chunk.pieces() {
            *by_surface.entry(surface.slug()).or_insert(0_usize) += mesh.triangle_count();
            *by_matter.entry(matter.slug()).or_insert(0_usize) += mesh.triangle_count();
        }
    }
    let mut by_surface: Vec<_> = by_surface.into_iter().collect();
    by_surface.sort_by_key(|(_, triangles)| core::cmp::Reverse(*triangles));
    for (surface, triangles) in by_surface {
        println!("    {surface}: {triangles}");
    }
    println!("  by matter (what things are made of):");
    let mut by_matter: Vec<_> = by_matter.into_iter().collect();
    by_matter.sort_by_key(|(_, triangles)| core::cmp::Reverse(*triangles));
    for (matter, triangles) in by_matter {
        println!("    {matter}: {triangles}");
    }
}

fn save_png(path: &Path, size: u32, pixels: &[u8]) -> Result<(), String> {
    let problem =
        |error: &dyn std::fmt::Display| format!("cannot write {}: {error}", path.display());
    let file = File::create(path).map_err(|error| problem(&error))?;
    let mut encoder = png::Encoder::new(BufWriter::new(file), size, size);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(|error| problem(&error))?;
    writer
        .write_image_data(pixels)
        .map_err(|error| problem(&error))
}
