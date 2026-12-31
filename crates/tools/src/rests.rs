//! The check that what stands touches the ground, as a list for people: how
//! many feet were looked at, how many hang, are sunk or have a slit beside
//! them, and where, the worst places first.

use std::collections::BTreeMap;

use rimini_domain::city::City;
use rimini_domain::shape::Aabb;
use rimini_worldgen::World;
use rimini_worldgen::audit::rests::{HANGING, Loose, Rest, SINKING, check};
use rimini_worldgen::audit::walls::{self, Hole};

use crate::walk::{owner, window};

fn name(rest: Rest) -> &'static str {
    match rest {
        Rest::Hangs => "sospesi",
        Rest::Sunk => "affondati",
        Rest::Slit => "fessure",
        Rest::Open => "aperti",
    }
}

/// Prints the report over the city, or around a point of it.
pub fn report(city: &City, around: Option<&[f32]>, every: bool, list: usize) {
    let world = rimini_worldgen::build(city);
    let found = check(city, &world, window(around));
    println!(
        "{}: guardati {} piedi e {} piani; {} triangoli",
        city.name(),
        found.looked.0,
        found.looked.1,
        world.triangle_count()
    );
    for (rest, over) in [
        (Rest::Hangs, HANGING),
        (Rest::Sunk, SINKING),
        (Rest::Slit, 0.0),
        (Rest::Open, SINKING),
    ] {
        println!(
            "  {} (oltre {:.0} cm): {}",
            name(rest),
            over * 100.0,
            found.count(rest)
        );
    }
    into_the_houses(city, &world, window(around), every);
    let mut places: BTreeMap<String, Vec<&Loose>> = BTreeMap::new();
    for loose in &found.loose {
        places.entry(owner(city, loose.at)).or_default().push(loose);
    }
    let mut places: Vec<_> = places.into_iter().collect();
    for (_, loose) in &mut places {
        loose.sort_by(|a, b| b.by.total_cmp(&a.by));
    }
    places.sort_by_key(|(_, loose)| core::cmp::Reverse(loose.len()));
    println!(
        "  {} luoghi; i primi {}:",
        places.len(),
        list.min(places.len())
    );
    for (place, loose) in places.into_iter().take(list) {
        let counts = Rest::ALL.map(|rest| loose.iter().filter(|one| one.rest == rest).count());
        println!(
            "    {place}: {} sospesi, {} affondati, {} fessure, {} aperti",
            counts[0], counts[1], counts[2], counts[3]
        );
        for one in loose.iter().take(if every { usize::MAX } else { 2 }) {
            println!(
                "        {} {:.2},{:.2} quota {:.2} di {:.0} cm {}",
                name(one.rest),
                one.at.x,
                one.at.y,
                one.height,
                one.by * 100.0,
                one.matter.slug()
            );
        }
    }
}

/// Prints where one looks into a building, the worst first: how many places
/// (a quarter of a square metre each), and where the lowest of them is.
fn into_the_houses(city: &City, world: &World, window: Option<Aabb>, every: bool) {
    let found = walls::check(city, world, window);
    let mut houses: BTreeMap<String, Vec<&Hole>> = BTreeMap::new();
    for hole in &found.holes {
        let house = hole.building.to_string().replace(' ', "/");
        houses.entry(house).or_default().push(hole);
    }
    println!(
        "  muri che mancano (ci si guarda dentro): {} su {} sguardi, in {} edifici",
        found.holes.len(),
        found.looked,
        houses.len()
    );
    let mut houses: Vec<_> = houses.into_iter().collect();
    for (_, holes) in &mut houses {
        holes.sort_by(|a, b| a.above.total_cmp(&b.above));
    }
    houses.sort_by_key(|(_, holes)| core::cmp::Reverse(holes.len()));
    for (house, holes) in houses.iter().take(if every { usize::MAX } else { 10 }) {
        let (first, last) = (holes[0], holes[holes.len() - 1]);
        println!(
            "    muro {house}: {:.1} m² | es. {:.1},{:.1}, da {:.1} a {:.1} m da terra",
            holes.len() as f32 * 0.25,
            first.at.x,
            first.at.y,
            first.above,
            last.above
        );
    }
}
