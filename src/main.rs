//! The game executable: the composition root.
//!
//! This is the only place that knows every part of the hexagon. It chooses
//! where the city comes from (the snapshot of OpenStreetMap built into the
//! program, a file given by the player, or the invented test district) and
//! starts the Bevy client on top.

// No console window next to the game on Windows (debug builds keep it).
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, ValueEnum};
use rimini_app::ports::{CitySource, SourceError, Stage};
use rimini_client::{Capture, ClientConfig, Quality, Viewpoint, WindowChoice};
use rimini_domain::city::City;
use rimini_domain::fixtures;
use rimini_materials::Surface;
use rimini_osm::{Aerial, ExtractFile, Known, Snapshot};
use rimini_scans::Library;

/// The old town of Rimini as OpenStreetMap had it when the snapshot was
/// taken (see `data/osm/centro-storico.txt`). © OpenStreetMap contributors.
const SNAPSHOT: &[u8] = include_bytes!("../data/osm/centro-storico.osm.json.gz");
/// What is known and the map does not say yet.
const CORRECTIONS: &[u8] = include_bytes!("../data/osm/correzioni.json");
/// What is drawn into the pavings, measured on the Region's pictures from the air.
const PAVINGS: &[u8] = include_bytes!("../data/osm/pavimentazioni.json");
/// The trees: what was measured of those of the map, and those the map does not have.
const TREES: &[u8] = include_bytes!("../data/osm/alberi.json");
/// What was seen standing on the roofs from the air.
const ON_ROOFS: &[u8] = include_bytes!("../data/osm/sui-tetti.json");
/// The signs of the shops and the plates of the streets, read on photographs.
const SIGNS: &[u8] = include_bytes!("../data/osm/insegne.json");
/// Heights of the buildings measured from the air (Regione Emilia-Romagna).
const MEASURES: &[u8] = include_bytes!("../data/regione/edifici.json.gz");
/// Heights measured from the air, cell by cell: they tell the bodies of a building apart.
const HEIGHTS: &[u8] = include_bytes!("../data/regione/altezze.json.gz");
/// The town photographed from the air (Regione Emilia-Romagna): the colour of each roof.
const PHOTO: &[u8] = include_bytes!("../data/regione/ortofoto.jpg");
/// Where that picture lies.
const PHOTO_FRAME: &[u8] = include_bytes!("../data/regione/ortofoto.json");
/// The height of the bare ground (Regione Emilia-Romagna): the terrain the town stands on.
const TERRAIN: &[u8] = include_bytes!("../data/regione/terreno.json.gz");
/// How the roofs lie, where the heights measured from the air tell (Regione Emilia-Romagna).
const ROOFS: &[u8] = include_bytes!("../data/regione/tetti.json.gz");

/// Rimini: il centro storico, a piedi.
#[derive(Debug, Parser)]
#[command(about = "Rimini — il centro storico, a piedi", version)]
struct Cli {
    /// Finestra invece che schermo intero.
    #[arg(long)]
    windowed: bool,
    /// Dimensioni della finestra, per esempio 1920x1080.
    #[arg(long, value_parser = parse_size)]
    size: Option<(u32, u32)>,
    /// Qualità grafica.
    #[arg(long, value_enum, default_value_t = QualityArg::High)]
    quality: QualityArg,
    /// Cartella con i caratteri (se non è accanto al programma).
    #[arg(long)]
    assets: Option<PathBuf>,
    /// Un'altra mappa: la risposta JSON di Overpass (`out body geom`), anche gzip.
    #[arg(long, value_name = "FILE", conflicts_with = "test_district")]
    map: Option<PathBuf>,
    /// Il quartiere inventato che serve per le prove, al posto di Rimini.
    #[arg(long)]
    test_district: bool,
    /// Solo texture dipinte in codice, anche dove ci sono quelle fotografiche.
    #[arg(long)]
    painted: bool,
    /// Ora solare di partenza, per esempio 17.5 per le cinque e mezza.
    #[arg(long, value_name = "ORE")]
    hours: Option<f32>,
    /// Punto di partenza: metri a est, metri a nord, direzione in gradi
    /// (0 = nord, 90 = est), sguardo in su in gradi, metri da terra.
    #[arg(long, value_name = "EST,NORD,DIREZIONE,SU,ALTEZZA", value_parser = parse_start, allow_hyphen_values = true)]
    start: Option<Viewpoint>,
    /// Giro da solo dei luoghi con nome, uno ogni tot secondi.
    #[arg(long, value_name = "SECONDI")]
    tour: Option<f32>,
    /// Salva delle schermate in questa cartella ed esce (per i controlli automatici).
    #[arg(long, value_name = "CARTELLA")]
    capture: Option<PathBuf>,
    /// Momenti delle schermate, in secondi da quando appare la città.
    #[arg(long, value_delimiter = ',', default_value = "2")]
    capture_at: Vec<f32>,
    /// Fotogrammi disegnati per ogni secondo di gioco durante le schermate.
    #[arg(long, value_name = "FPS", default_value_t = 30, value_parser = clap::value_parser!(u32).range(1..=60))]
    capture_fps: u32,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum QualityArg {
    Low,
    Medium,
    High,
}

fn parse_size(text: &str) -> Result<(u32, u32), String> {
    let (width, height) = text
        .split_once('x')
        .ok_or("expected WIDTHxHEIGHT, e.g. 1280x720")?;
    let parse = |part: &str| {
        part.parse::<u32>()
            .map_err(|error| format!("`{part}`: {error}"))
    };
    Ok((parse(width)?, parse(height)?))
}

/// A starting point: from two to five numbers, in the order of [`Viewpoint`].
fn parse_start(text: &str) -> Result<Viewpoint, String> {
    let numbers = text
        .split(',')
        .map(|part| {
            part.trim()
                .parse::<f32>()
                .map_err(|error| format!("`{part}`: {error}"))
        })
        .collect::<Result<Vec<f32>, String>>()?;
    if !(2..=5).contains(&numbers.len()) || numbers.iter().any(|number| !number.is_finite()) {
        return Err(
            "expected EAST,NORTH and optionally BEARING,PITCH,HEIGHT, e.g. -110,-5,250".to_owned(),
        );
    }
    let number = |index: usize| numbers.get(index).copied().unwrap_or(0.0);
    Ok(Viewpoint {
        east: number(0),
        north: number(1),
        bearing: number(2),
        pitch: number(3),
        height: number(4),
    })
}

/// Where the fonts are: given, or in the repository when run from it, or
/// next to the program.
fn assets_dir(cli: &Cli) -> PathBuf {
    if let Some(explicit) = &cli.assets {
        // Bevy resolves relative paths against the executable, not the
        // current folder: make it absolute so both agree.
        return std::path::absolute(explicit).unwrap_or_else(|_| explicit.clone());
    }
    if let Some(manifest) = std::env::var_os("CARGO_MANIFEST_DIR") {
        return PathBuf::from(manifest).join("assets");
    }
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|folder| folder.join("assets")))
        .unwrap_or_else(|| PathBuf::from("assets"))
}

/// The file left next to the program when it cannot start and there is no
/// terminal to say why (a double click on Windows).
const PROBLEM_FILE: &str = "rimini-errore.txt";

fn problem_file() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf))
        .unwrap_or_else(std::env::temp_dir)
        .join(PROBLEM_FILE)
}

fn leave_note(message: &str) {
    if std::io::stderr().is_terminal() {
        return;
    }
    let file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(problem_file());
    if let Ok(mut file) = file {
        // If even this fails there is nobody left to tell.
        let _ = writeln!(file, "{message}");
    }
}

/// The invented district, as a source like any other.
fn test_district(progress: &mut dyn FnMut(Stage)) -> Result<City, SourceError> {
    progress(Stage::Building);
    City::new(fixtures::district_parts()).map_err(|problem| SourceError(problem.to_string()))
}

fn main() -> ExitCode {
    let cli = Cli::parse();

    // The note tells about the last run only.
    let _ = std::fs::remove_file(problem_file());
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        leave_note(&info.to_string());
        default_hook(info);
    }));

    let source: Box<dyn CitySource> = if cli.test_district {
        Box::new(test_district)
    } else if let Some(file) = &cli.map {
        Box::new(ExtractFile(file.clone()))
    } else {
        Box::new(Snapshot {
            extract: SNAPSHOT,
            known: Known {
                corrections: Some(CORRECTIONS),
                measures: Some(MEASURES),
                heights: Some(HEIGHTS),
                photo: Some(Aerial {
                    picture: PHOTO,
                    frame: PHOTO_FRAME,
                }),
                terrain: Some(TERRAIN),
                roofs: Some(ROOFS),
                pavings: Some(PAVINGS),
                trees: Some(TREES),
                on_roofs: Some(ON_ROOFS),
                signs: Some(SIGNS),
            },
        })
    };
    // Photographs where there are some, paint everywhere else.
    let assets = assets_dir(&cli);
    let library = if cli.painted {
        Library::default()
    } else {
        Library::open(&assets.join("materials"))
    };
    let painter = move |surface: Surface, size: u32| match library.load(surface, size) {
        Some(Ok(texture)) => texture,
        Some(Err(problem)) => {
            eprintln!("rimini: {problem}; al suo posto la texture dipinta");
            rimini_materials::paint(surface, size)
        }
        None => rimini_materials::paint(surface, size),
    };
    let window = match (cli.size, cli.windowed || cli.capture.is_some()) {
        (Some((width, height)), _) => WindowChoice::Windowed { width, height },
        (None, true) => WindowChoice::Windowed {
            width: 1280,
            height: 720,
        },
        (None, false) => WindowChoice::Fullscreen,
    };
    let config = ClientConfig {
        assets_dir: assets,
        window,
        quality: match cli.quality {
            QualityArg::Low => Quality::Low,
            QualityArg::Medium => Quality::Medium,
            QualityArg::High => Quality::High,
        },
        capture: cli.capture.clone().map(|folder| Capture {
            folder,
            at_seconds: cli.capture_at.clone(),
            frames_per_second: cli.capture_fps,
        }),
        viewpoint: cli.start,
        hours: cli.hours,
        tour_seconds: cli.tour,
        invented: cli.test_district,
    };
    if rimini_client::run(source, Box::new(painter), config).is_success() {
        ExitCode::SUCCESS
    } else {
        let message = "the game stopped with an error";
        eprintln!("rimini: {message}");
        leave_note(message);
        ExitCode::FAILURE
    }
}
