//! The check that walking and drawing agree, as a list for people: how
//! much was looked at, how many places part by kind, and the places
//! themselves, building by building (ADR 0011).

use std::collections::BTreeMap;

use glam::Vec2;
use rimini_domain::city::City;
use rimini_domain::shape::Aabb;
use rimini_worldgen::audit::{Finding, Kind, Report, Sampling, check};

/// What a kind of finding is called.
fn name(kind: Kind) -> &'static str {
    match kind {
        Kind::Unseen => "barriere invisibili (ostacolo senza niente di disegnato)",
        Kind::Unfelt => {
            "muri attraversabili (disegnato all'altezza di una persona, senza ostacolo)"
        }
        Kind::Unlaid => "pavimenti senza superficie disegnata",
        Kind::Adrift => "piedi fuori dal disegno (sopra o sotto ciò che è disegnato)",
    }
}

/// One word for a kind of finding, for a list of many.
fn slug(kind: Kind) -> &'static str {
    match kind {
        Kind::Unseen => "invisibile",
        Kind::Unfelt => "attraversabile",
        Kind::Unlaid => "pavimento",
        Kind::Adrift => "piedi",
    }
}

/// The building a finding belongs to, or the street it is on.
pub(crate) fn owner(city: &City, at: Vec2) -> String {
    let near = Aabb { min: at, max: at }.grown(1.5);
    let building = city
        .buildings_in(near)
        .into_iter()
        .map(|building| (building, building.outline().distance_to_edge(at)))
        .filter(|(building, distance)| *distance <= 1.5 || building.covers(at))
        .min_by(|a, b| a.1.total_cmp(&b.1));
    if let Some((building, _)) = building {
        let id = building.id().to_string().replace(' ', "/");
        return building
            .name()
            .map_or(id.clone(), |name| format!("{id} ({name})"));
    }
    city.street_near(at, 12.0)
        .and_then(|street| street.name())
        .map_or("suolo aperto".to_owned(), |street| {
            format!("lungo {street}")
        })
}

/// The part of the plan around a point, if one was given.
pub(crate) fn window(around: Option<&[f32]>) -> Option<Aabb> {
    match around {
        Some(&[east, north, radius]) => Aabb::around([
            Vec2::new(east - radius, north - radius),
            Vec2::new(east + radius, north + radius),
        ]),
        _ => None,
    }
}

/// Prints the report of a check over the city, or around a point of it.
pub fn report(city: &City, around: Option<&[f32]>, (close, every): (bool, bool), list: usize) {
    let sampling = Sampling {
        window: window(around),
        ..if close {
            Sampling::close()
        } else {
            Sampling::light()
        }
    };
    let started = std::time::Instant::now();
    let world = rimini_worldgen::build(city);
    let found = check(city, &world, &sampling);
    println!(
        "{}: {} ostacoli, {} pavimenti, {} triangoli ({:.1} s)",
        city.name(),
        city.obstacles().len(),
        city.floors().len(),
        world.triangle_count(),
        started.elapsed().as_secs_f32()
    );
    println!(
        "  sponde dell'acqua (ferma l'acqua, disegnata sotto): {}",
        found.banks
    );
    println!(
        "  sull'asfalto delle carreggiate (disegnato un cordolo, 12 cm, sotto il suolo): {}",
        found.kerbs
    );
    println!(
        "  su una rotaia (16 cm sul pietrisco: si scavalca): {}",
        found.rails
    );
    for (kind, looked) in Kind::ALL.into_iter().zip(found.looked) {
        println!(
            "  {}: {} su {} controlli",
            name(kind),
            found.count(kind),
            looked
        );
    }
    // Feet off the drawing, by how much.
    let mut drift: BTreeMap<i32, usize> = BTreeMap::new();
    for finding in found.of(Kind::Adrift) {
        *drift.entry((finding.by * 20.0).round() as i32).or_default() += 1;
    }
    for (step, count) in drift {
        println!(
            "      piedi {:+.2} m rispetto al disegno: {count}",
            step as f32 * 0.05
        );
    }
    places(city, &found, every, list);
}

/// The places where they part, the buildings with most to mend first.
fn places(city: &City, found: &Report, every: bool, list: usize) {
    let mut places: BTreeMap<String, Vec<&Finding>> = BTreeMap::new();
    for finding in &found.findings {
        places
            .entry(owner(city, finding.at))
            .or_default()
            .push(finding);
    }
    let mut places: Vec<_> = places.into_iter().collect();
    places.sort_by_key(|(_, findings)| core::cmp::Reverse(findings.len()));
    println!(
        "  {} luoghi con discordanze; i primi {}:",
        places.len(),
        list.min(places.len())
    );
    for (place, findings) in places.into_iter().take(list) {
        let count = |kind: Kind| {
            findings
                .iter()
                .filter(|finding| finding.kind == kind)
                .count()
        };
        let first = findings[0];
        let here = city.projection().to_geo(first.at);
        let matter = first.matter.map_or("", |matter| matter.slug());
        println!(
            "    {place}: {} invisibili, {} attraversabili, {} pavimenti, {} piedi | es. {:.1},{:.1} ({:.6},{:.6}) piedi {:.2} {matter}",
            count(Kind::Unseen),
            count(Kind::Unfelt),
            count(Kind::Unlaid),
            count(Kind::Adrift),
            first.at.x,
            first.at.y,
            here.lat(),
            here.lon(),
            first.feet,
        );
        if every {
            for finding in &findings {
                println!(
                    "        {} {:.2},{:.2} piedi {:.2} di {:.2} {}",
                    slug(finding.kind),
                    finding.at.x,
                    finding.at.y,
                    finding.feet,
                    finding.by,
                    finding.matter.map_or("", |matter| matter.slug())
                );
            }
        }
    }
}
