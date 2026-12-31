//! The package, written to a folder and read back.

use std::path::PathBuf;

use rimini_domain::city::CityParts;
use rimini_domain::fixtures;
use rimini_domain::matter::Matter;

use super::*;

/// Small painted textures: the tests are about what is where, not about how it looks.
fn painted(surface: Surface, _: u32) -> Texture {
    rimini_materials::paint(surface, 32)
}

/// A folder of its own for a test.
fn folder(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("rimini-pack-{name}-{}", std::process::id()))
}

fn order(shape: Shape) -> Order<'static> {
    Order {
        detail: Detail::Full,
        shape,
        commit: "abc1234",
        date: "2026-12-29",
        map_date: "2026-12-28T09:11:06Z",
    }
}

/// A district packed into a folder: the city, what was written, the folder.
fn packed(name: &str, parts: CityParts, shape: Shape) -> (City, Packed, PathBuf) {
    let city = City::new(parts).expect("a city");
    let folder = folder(name);
    let packed = pack(&city, &painted, &[], &order(shape), &folder).expect("packed");
    (city, packed, folder)
}

fn json(folder: &Path, name: &str) -> Value {
    serde_json::from_slice(&std::fs::read(folder.join(name)).expect("there")).expect("json")
}

#[test]
fn sums_are_written_as_everyone_else_writes_them() {
    // The SHA-256 of "abc", from the standard that defines it (FIPS 180-4).
    assert_eq!(
        hexadecimal(&Sha256::digest(b"abc")),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

#[test]
fn the_city_is_one_binary_file_that_reads_back_whole() {
    let (city, packed, folder) = packed("glb", fixtures::district_parts(), Shape::default());
    let read = check::open(&folder.join("citta.glb")).expect("a binary glTF file");
    let summary = check::checked(&read, Some(&folder)).expect("coherent");

    // Every triangle of the generator is there, but those without area. The
    // crowns seen from afar are in a file of their own.
    let world = build_with(&city, Detail::Full);
    let far: usize = world
        .grove()
        .crowns()
        .iter()
        .map(|crown| crown.far.triangle_count())
        .sum();
    let generated = world.triangle_count() - far;
    assert!(generated > 20_000);
    let dropped = packed.counts.dropped();
    assert_eq!(summary.triangles() + dropped, generated);
    assert_eq!(summary.triangles(), packed.counts.triangles());
    assert_eq!(summary.vertices, packed.counts.vertices);
    assert!(dropped * 20 < generated, "{:?}", packed.counts);

    // Every mesh says what it is made of, and the district is made of many things.
    let by_matter = summary.by_matter();
    assert_eq!(by_matter.values().sum::<usize>(), summary.triangles());
    for matter in [
        Matter::Plaster,
        Matter::Glass,
        Matter::Terracotta,
        Matter::Wood,
        Matter::Foliage,
    ] {
        assert!(
            by_matter.get(&matter).is_some_and(|count| *count > 0),
            "{matter:?}"
        );
    }
    // One node for every piece, one for every tree; few materials, none unused.
    let (meshes, nodes) = (&read.json["meshes"], &read.json["nodes"]);
    let count = |value: &Value| value.as_array().map_or(0, Vec::len);
    assert_eq!(count(meshes), packed.counts.meshes);
    let pieces = packed.counts.meshes - packed.counts.crowns;
    let trees = world.grove().trees().len();
    assert_eq!(count(nodes), pieces + trees + packed.counts.zones + 1);
    assert_eq!((summary.trees, packed.counts.trees), (trees, trees));
    let materials = read.json["materials"].as_array().expect("materials");
    assert!(materials.len() <= Surface::ALL.len() && materials.len() == packed.counts.materials);
    for (number, material) in materials.iter().enumerate() {
        let used = meshes.as_array().expect("meshes").iter();
        assert!(
            used.clone()
                .any(|mesh| mesh["primitives"][0]["material"] == number),
            "{}",
            material["name"]
        );
    }
    // Nothing optional is asked of whoever reads.
    assert!(read.json.get("extensionsUsed").is_none());
    assert!(read.json.get("extensionsRequired").is_none());
    assert_eq!(read.json["asset"]["extras"]["formato"], FORMAT);

    // The box around everything holds the district (the ground goes on
    // beyond it, to the horizon): metres, up is y, north is −z.
    let bounds = city.bounds();
    let (low, high) = (summary.hull.low, summary.hull.high);
    assert!(low.x <= bounds.min.x && high.x >= bounds.max.x);
    assert!(-high.z <= bounds.min.y && -low.z >= bounds.max.y);
    assert!(high.x - low.x < 20_000.0 && high.z - low.z < 20_000.0);
    assert!(low.y > -10.0 && high.y > 8.0 && high.y < 80.0);
    std::fs::remove_dir_all(&folder).expect("cleaned");
}

#[test]
fn a_crown_is_one_mesh_and_every_tree_that_has_it_a_node() {
    let (city, packed, folder) = packed("trees", fixtures::district_parts(), Shape::default());
    let world = build_with(&city, Detail::Full);
    let grove = world.grove();
    let trees = grove.trees();
    assert!(trees.len() > grove.crowns().len() && packed.counts.crowns == grove.crowns().len());
    let near = check::open(&folder.join("citta.glb")).expect("there");
    let far = check::open(&folder.join("alberi_lontani.glb")).expect("there");
    let table = json(&folder, "alberi.json");
    let rows = table["alberi"]["valori"].as_array().expect("trees");
    assert_eq!(rows.len(), trees.len());
    assert_eq!(table["file_vicino"], "citta.glb");
    assert_eq!(table["file_lontano"], "alberi_lontani.glb");

    let planted = |read: &check::Read| -> std::collections::BTreeMap<String, Value> {
        let nodes = read.json["nodes"].as_array().expect("nodes").iter();
        nodes
            .filter(|node| node["extras"]["modello"].is_string())
            .map(|node| {
                (
                    node["name"].as_str().expect("a name").to_owned(),
                    node.clone(),
                )
            })
            .collect()
    };
    let (beside, across) = (planted(&near), planted(&far));
    assert_eq!((beside.len(), across.len()), (trees.len(), trees.len()));
    for (number, (tree, row)) in trees.iter().zip(rows).enumerate() {
        let name = format!("albero{number:04}_fronds_foliage");
        let (one, other) = (&beside[&name], &across[&name]);
        // The same tree in both files: same place, same turn, same size.
        for key in ["translation", "rotation", "scale"] {
            assert_eq!(one[key], other[key], "{name} {key}");
        }
        let model = &table["modelli"][row[0].as_u64().expect("a model") as usize];
        let mesh = |read: &check::Read, node: &Value| {
            read.json["meshes"][node["mesh"].as_u64().expect("a mesh") as usize].clone()
        };
        assert_eq!(mesh(&near, one)["name"], model["vicino"]);
        assert_eq!(mesh(&far, other)["name"], model["lontano"]);
        assert_eq!(one["extras"]["forma"], model["forma"]);
        // The table says of the plan what the node says of the world.
        let number = |field: usize| row[field].as_f64().expect("a number") as f32;
        let at = glam::Vec3::new(number(1), number(3), -number(2));
        assert!(at.distance(tree.at) < 1e-3);
        assert!((number(4) - tree.turn).abs() < 1e-3);
        assert!((number(5) - tree.wide).abs() < 1e-3 && (number(6) - tree.tall).abs() < 1e-3);
    }
    // From afar a crown has fewer triangles, and the same picture smaller.
    let (beside, across) = (
        check::checked(&near, None).expect("coherent"),
        check::checked(&far, None).expect("coherent"),
    );
    assert!(across.pieces[&trees::PIECE] * 2 < beside.pieces[&trees::PIECE]);
    std::fs::remove_dir_all(&folder).expect("cleaned");
}

#[test]
fn what_is_not_what_the_generator_made_is_noticed() {
    let city = City::new(fixtures::district_parts()).expect("a city");
    let folder = folder("census");
    let shape = Shape::default();
    let packed = pack(&city, &painted, &[], &order(shape), &folder).expect("packed");
    let read = check::open(&folder.join("citta.glb")).expect("there");
    let summary = check::checked(&read, None).expect("coherent");
    let mut world = build_with(&city, Detail::Full);
    let grove = world.take_grove();
    let census = Census::of(&world, &grove);
    assert_eq!(census.compare(&summary, &packed.counts), Ok(()));
    // A triangle lost, a tree lost, a whole matter nobody made, a box that has moved.
    let differs = |change: &dyn Fn(&mut Census)| {
        let mut other = census.clone();
        change(&mut other);
        other
            .compare(&summary, &packed.counts)
            .expect_err("a difference not noticed")
    };
    differs(&|census| {
        *census
            .pieces
            .get_mut(&(Surface::Plaster, Matter::Plaster))
            .expect("plaster") += 1;
    });
    differs(&|census| census.trees += 1);
    differs(&|census| {
        census
            .pieces
            .remove(&(Surface::RoofTiles, Matter::Terracotta));
    });
    differs(&|census| census.hull.high.y += 0.05);
    std::fs::remove_dir_all(&folder).expect("cleaned");
}

#[test]
fn the_package_has_all_its_files_and_they_say_the_same_things() {
    let (city, packed, folder) =
        packed("files", fixtures::hilly_district_parts(), Shape::default());
    let names: Vec<&str> = packed.files.iter().map(|file| file.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "citta.glb",
            "alberi_lontani.glb",
            "alberi.json",
            "sui_tetti.json",
            "luci.json",
            "camminabile.json",
            "luoghi.json",
            "CREDITI.md",
            "LEGGIMI.md",
            "pacchetto.json"
        ]
    );
    for file in &packed.files {
        let on_disk = std::fs::read(folder.join(&file.name)).expect("there");
        assert_eq!(on_disk.len() as u64, file.bytes, "{}", file.name);
        let sum = hexadecimal(&Sha256::digest(&on_disk));
        assert_eq!(sum, file.sha256, "{}", file.name);
    }
    assert_eq!(
        packed.bytes(),
        packed.files.iter().map(|file| file.bytes).sum::<u64>()
    );

    // One version everywhere.
    let facts = json(&folder, "pacchetto.json");
    for file in [
        "alberi.json",
        "sui_tetti.json",
        "luci.json",
        "camminabile.json",
        "luoghi.json",
        "pacchetto.json",
    ] {
        assert_eq!(json(&folder, file)["formato"], FORMAT, "{file}");
    }
    assert_eq!(facts["commit"], "abc1234");
    assert_eq!(facts["data"], "2026-12-29");
    assert_eq!(facts["dati_openstreetmap_del"], "2026-12-28T09:11:06Z");
    assert_eq!(facts["citta"]["triangoli"], packed.counts.triangles());
    assert_eq!(facts["alberi"]["quanti"], packed.counts.trees);
    assert_eq!(facts["citta"]["file"], "citta.glb");
    assert_eq!(facts["citta"]["lato_zona_metri"], 160.0);
    // The manifest lists every file but itself.
    let listed = facts["file"].as_array().expect("files");
    assert_eq!(listed.len(), packed.files.len() - 1);
    assert_eq!(listed[0]["sha256"].as_str().map(str::len), Some(64));
    // What each matter does when it is hit is there for whoever has no copy of this code.
    let matters = facts["materie"].as_array().expect("matters");
    assert_eq!(matters.len(), Matter::ALL.len());
    let glass = matters
        .iter()
        .find(|matter| matter["nome"] == "glass")
        .expect("glass");
    assert_eq!(glass["cede"], "va_in_frantumi");
    assert_eq!(glass["ferma_un_corpo"], false);

    // The walking data are those of this city.
    let walkable = json(&folder, "camminabile.json");
    assert_eq!(walkable["ostacoli"]["quanti"], city.obstacles().len());
    assert_eq!(json(&folder, "luoghi.json")["nome"], city.name());

    // The texts are whole: every name filled, the commit and the day written.
    let readme = std::fs::read_to_string(folder.join("LEGGIMI.md")).expect("there");
    assert!(
        !readme.contains("{{") && readme.contains("`abc1234`") && readme.contains("2026-12-29")
    );
    assert!(
        readme.contains("Unreal Engine 5") && readme.contains("Godot") && readme.contains("Bevy")
    );
    let credits = std::fs::read_to_string(folder.join("CREDITI.md")).expect("there");
    assert!(credits.contains("OpenStreetMap contributors") && credits.contains("ODbL"));
    std::fs::remove_dir_all(&folder).expect("cleaned");
}

#[test]
fn the_city_can_travel_as_separate_files_and_with_tangents() {
    let shape = Shape {
        layout: Layout::Separate,
        tangents: Tangents::Written,
        zone_cells: 1,
        ..Shape::default()
    };
    let (_, packed, folder) = packed("separate", fixtures::district_parts(), shape);
    let (_, whole, other) = self::packed("whole", fixtures::district_parts(), Shape::default());
    let read = check::open(&folder.join("citta.gltf")).expect("a glTF file");
    let summary = check::checked(&read, Some(&folder)).expect("coherent");
    // The same triangles, in smaller zones and so in more meshes.
    assert_eq!(summary.triangles(), whole.counts.triangles());
    assert!(
        packed.counts.zones >= whole.counts.zones && packed.counts.meshes >= whole.counts.meshes
    );
    assert_eq!(read.json["buffers"][0]["uri"], "citta.bin");
    // The pictures are files beside the document, and each is listed.
    let images = read.json["images"].as_array().expect("pictures");
    assert!(images.len() > 3);
    for image in images {
        let uri = image["uri"].as_str().expect("a file");
        assert!(uri.starts_with("texture/"));
        let kind = Path::new(uri).extension().and_then(|kind| kind.to_str());
        // Only the leaves have holes, and only through the dirt one sees.
        let clear = ["texture/fronds_colore.png", "texture/stains_colore.png"];
        let expected = if clear.contains(&uri) { "png" } else { "jpg" };
        assert_eq!(kind, Some(expected));
        assert!(packed.files.iter().any(|file| file.name == uri), "{uri}");
        assert!(folder.join(uri).is_file());
    }
    // Tangents here, none there: sixteen bytes a corner.
    let has_tangents = |json: &Value| {
        json["meshes"].as_array().is_some_and(|meshes| {
            meshes
                .iter()
                .all(|mesh| mesh["primitives"][0]["attributes"]["TANGENT"].is_u64())
        })
    };
    assert!(has_tangents(&read.json));
    let other_city = check::open(&other.join("citta.glb")).expect("there").json;
    assert!(!other_city["meshes"][0]["primitives"][0]["attributes"]["TANGENT"].is_u64());
    // A picture that is not there is noticed.
    std::fs::remove_file(folder.join(images[0]["uri"].as_str().expect("a file"))).expect("removed");
    assert!(check::checked(&read, Some(&folder)).is_err());
    std::fs::remove_dir_all(&folder).expect("cleaned");
    std::fs::remove_dir_all(&other).expect("cleaned");
}

#[test]
fn the_same_city_gives_the_same_package_byte_for_byte() {
    let (_, first, one) = packed("same-1", fixtures::district_parts(), Shape::default());
    let (_, second, other) = packed("same-2", fixtures::district_parts(), Shape::default());
    assert_eq!(first, second);
    for file in &first.files {
        let [a, b] = [&one, &other].map(|folder| std::fs::read(folder.join(&file.name)));
        assert!(a.expect("there") == b.expect("there"), "{}", file.name);
    }
    std::fs::remove_dir_all(&one).expect("cleaned");
    std::fs::remove_dir_all(&other).expect("cleaned");
}

#[test]
fn a_mesh_with_many_corners_names_them_with_thirty_two_bits_and_only_that_one() {
    use glam::{Vec2, Vec3};
    let mut world = rimini_worldgen::World::default();
    let chunk = world.chunk_at(Vec2::ZERO);
    // Twenty-five thousand loose triangles of stone: 75 000 corners. A few of glass beside them.
    for (surface, count) in [(Surface::Stone, 25_000), (Surface::Glass, 10)] {
        let mesh = chunk.surface(surface);
        for step in 0..count {
            // A gap between each and the next, or they would share their corners.
            let from = Vec3::new((step % 100) as f32, (step / 100) as f32, 0.0) * 1.5;
            let corners = [from, from + Vec3::X, from + Vec3::Y];
            mesh.triangle_mapped(corners, Vec3::X, -Vec3::Y, 1.0, [1.0; 4]);
        }
    }
    let about = About {
        name: "Prova".to_owned(),
        copyright: String::new(),
        generator: String::new(),
        format: FORMAT,
    };
    let grove = rimini_worldgen::Grove::default();
    let shape = Shape::default();
    let document = gltf::city(world, &grove, &about, &painted, shape).expect("a document");
    let counts = document.counts;
    assert_eq!((counts.triangles(), counts.vertices), (25_010, 75_030));
    let read = check::Read {
        json: document.json,
        bin: document.bin,
    };
    let summary = check::checked(&read, None).expect("coherent");
    assert_eq!(summary.triangles(), 25_010);
    let width = |name: &str| {
        let meshes = read.json["meshes"].as_array().expect("meshes");
        let mut named = meshes
            .iter()
            .filter(|mesh| mesh["extras"]["superficie"] == name);
        let mesh = named.next().expect("there");
        let indices = mesh["primitives"][0]["indices"].as_u64().expect("indices") as usize;
        read.json["accessors"][indices]["componentType"].as_u64()
    };
    assert_eq!(width("stone"), Some(5125));
    assert_eq!(width("glass"), Some(5123));
}

/// Where the bytes of an accessor start in the arrays.
fn start_of(json: &Value, accessor: &Value) -> usize {
    let accessor = &json["accessors"][accessor.as_u64().expect("an accessor") as usize];
    let view = &json["bufferViews"][accessor["bufferView"].as_u64().expect("a view") as usize];
    view["byteOffset"].as_u64().expect("an offset") as usize
}

#[test]
fn a_city_that_does_not_hold_together_is_not_let_through() {
    let shape = Shape {
        tangents: Tangents::Written,
        ..Shape::default()
    };
    let (_, _, folder) = packed("damaged", fixtures::district_parts(), shape);
    let sound = check::open(&folder.join("citta.glb")).expect("there");
    assert!(check::checked(&sound, None).is_ok());
    let damaged = |damage: &dyn Fn(&mut check::Read)| {
        let mut read = sound.clone();
        damage(&mut read);
        check::checked(&read, None).expect_err("damage not noticed")
    };
    let first = sound.json["meshes"][0]["primitives"][0].clone();

    // A mesh that does not say what it is made of, or says it only in its extras.
    let error = damaged(&|read| read.json["meshes"][0]["extras"]["materia"] = json!("butter"));
    assert!(error.contains("made of"), "{error}");
    damaged(&|read| read.json["meshes"][0]["extras"]["superficie"] = json!("cheese"));
    damaged(&|read| read.json["meshes"][0]["name"] = json!("somewhere"));
    damaged(&|read| read.json["nodes"][1]["extras"]["materia"] = json!("glass"));
    damaged(&|read| read.json["materials"][0]["name"] = json!("other"));
    // A triangle that names a corner that is not there, or has no area.
    let indices = start_of(&sound.json, &first["indices"]);
    let error = damaged(&|read| read.bin[indices..indices + 2].copy_from_slice(&[0xFE, 0xFF]));
    assert!(error.contains("corner that is not there"), "{error}");
    let error = damaged(&|read| {
        let corner = [read.bin[indices + 2], read.bin[indices + 3]];
        read.bin[indices..indices + 2].copy_from_slice(&corner);
    });
    assert!(error.contains("no area"), "{error}");
    // A box that is not the one around the positions; a corner moved out of it.
    damaged(&|read| {
        let accessor = first["attributes"]["POSITION"].as_u64().expect("positions") as usize;
        read.json["accessors"][accessor]["max"][1] = json!(1000.0);
    });
    let positions = start_of(&sound.json, &first["attributes"]["POSITION"]);
    damaged(&|read| read.bin[positions..positions + 4].copy_from_slice(&9999.0_f32.to_le_bytes()));
    damaged(&|read| read.bin[positions..positions + 4].copy_from_slice(&f32::NAN.to_le_bytes()));
    // A normal and a tangent that are not directions.
    let normals = start_of(&sound.json, &first["attributes"]["NORMAL"]);
    let error = damaged(&|read| read.bin[normals..normals + 12].fill(0));
    assert!(error.contains("normal"), "{error}");
    let tangents = start_of(&sound.json, &first["attributes"]["TANGENT"]);
    let error = damaged(&|read| read.bin[tangents + 12..tangents + 16].fill(0));
    assert!(error.contains("tangent"), "{error}");
    // Arrays that end before the document says, a view outside them.
    damaged(&|read| read.bin.truncate(read.bin.len() / 2));
    damaged(&|read| read.json["bufferViews"][0]["byteLength"] = json!(u32::MAX));
    damaged(&|read| read.json["accessors"][0]["count"] = json!(100_000_000));
    // A node lost, a mesh shown twice, a picture that is not a picture.
    damaged(&|read| read.json["nodes"][0]["children"] = json!([]));
    damaged(&|read| read.json["nodes"][2]["mesh"] = json!(0));
    let kind = json!(if sound.json["images"][0]["mimeType"] == "image/png" {
        "image/jpeg"
    } else {
        "image/png"
    });
    damaged(&|read| read.json["images"][0]["mimeType"] = kind.clone());
    damaged(&|read| read.json["textures"][0]["source"] = json!(999));
    damaged(&|read| read.json["asset"]["version"] = json!("1.0"));
    // A tree that is nowhere, badly turned, or of another kind; leaves without holes.
    let tree = sound.json["nodes"]
        .as_array()
        .expect("nodes")
        .iter()
        .position(|node| node["translation"].is_array())
        .expect("a tree");
    damaged(&|read| read.json["nodes"][tree]["rotation"] = json!([0.0, 0.5, 0.0, 0.5]));
    damaged(&|read| read.json["nodes"][tree]["scale"] = json!([1.0, 0.0, 1.0]));
    damaged(&|read| read.json["nodes"][tree]["translation"] = json!("here"));
    damaged(&|read| read.json["nodes"][tree]["extras"]["modello"] = json!("chioma999"));
    let leaves = sound.json["materials"]
        .as_array()
        .expect("materials")
        .iter()
        .position(|material| material["name"] == "fronds")
        .expect("leaves");
    damaged(&|read| read.json["materials"][leaves]["alphaMode"] = json!("OPAQUE"));
    std::fs::remove_dir_all(&folder).expect("cleaned");
}

/// Half-metre squares of the plan in which the geometry of a city read
/// back has at least one corner, the plan taken as (x, `north` · z).
fn drawn_squares(read: &check::Read, north: f32) -> std::collections::HashSet<(i32, i32)> {
    let mut squares = std::collections::HashSet::new();
    for mesh in read.json["meshes"].as_array().expect("meshes") {
        let positions = &mesh["primitives"][0]["attributes"]["POSITION"];
        let count = read.json["accessors"][positions.as_u64().expect("positions") as usize]["count"]
            .as_u64()
            .expect("a count") as usize;
        let from = start_of(&read.json, positions);
        for corner in read.bin[from..from + count * 12].as_chunks::<12>().0 {
            let part = |at: usize| {
                f32::from_le_bytes([corner[at], corner[at + 1], corner[at + 2], corner[at + 3]])
            };
            let (east, north) = (part(0), part(8) * north);
            squares.insert(((east * 2.0).round() as i32, (north * 2.0).round() as i32));
        }
    }
    squares
}

#[test]
fn the_walls_one_bumps_into_are_where_the_walls_are_drawn() {
    // The two files of a package speak of the same place: a point (x, y) of
    // the plan in `camminabile.json` is (x, ·, −y) in the city. Mirrored
    // (north towards +z), the walls would be somewhere else.
    let shape = Shape::default();
    let (_, _, folder) = packed("same-place", fixtures::hilly_district_parts(), shape);
    let read = check::open(&folder.join("citta.glb")).expect("there");
    let walkable = json(&folder, "camminabile.json");
    let ends: Vec<(f32, f32)> = walkable["ostacoli"]["valori"]
        .as_array()
        .expect("walls")
        .iter()
        // The outlines of the buildings: what is one-sided.
        .filter(|row| row[8] == 0 || row[8] == 4)
        .map(|row| {
            let number = |field: usize| row[field].as_f64().expect("a number") as f32;
            (number(0), number(1))
        })
        .collect();
    assert!(ends.len() > 100, "{}", ends.len());
    let on_a_wall = |north: f32| {
        let squares = drawn_squares(&read, north);
        let near = |(east, north): &(f32, f32)| {
            let (column, row) = ((east * 2.0).round() as i32, (north * 2.0).round() as i32);
            (-1..=1).any(|aside| (-1..=1).any(|up| squares.contains(&(column + aside, row + up))))
        };
        ends.iter().filter(|end| near(end)).count()
    };
    let (true_north, mirrored) = (on_a_wall(-1.0), on_a_wall(1.0));
    assert!(
        true_north * 100 >= ends.len() * 95,
        "{true_north} of {}",
        ends.len()
    );
    assert!(
        mirrored * 2 < true_north,
        "{mirrored} mirrored, {true_north} true"
    );
    std::fs::remove_dir_all(&folder).expect("cleaned");
}

/// The whole of Rimini, as the workflow `Pacchetto mappa` packs it. Slow
/// (minutes without optimisation, and some gigabytes): run on purpose with
/// `cargo test --release -p rimini-tools -- --ignored`, and by `pack`
/// itself every time it writes a package.
#[test]
#[ignore = "slow: builds and writes the whole of Rimini"]
fn rimini_itself_packs_and_reads_back_whole() {
    let map = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../data/osm/centro-storico.osm.json.gz"
    );
    let city = rimini_osm::read_file(Path::new(map)).expect("Rimini").city;
    let folder = folder("rimini");
    let packed = pack(&city, &painted, &[], &order(Shape::default()), &folder).expect("packed");
    let read = check::open(&folder.join("citta.glb")).expect("a binary glTF file");
    let summary = check::checked(&read, Some(&folder)).expect("coherent");
    // `pack` has already compared it with what the generator made; here, its size.
    assert!(summary.triangles() > 2_000_000, "{}", summary.triangles());
    assert!(
        packed.counts.dropped() * 20 < summary.triangles(),
        "{:?}",
        packed.counts
    );
    // Two thousand trees, few crowns.
    assert!(packed.counts.trees > 1_500 && packed.counts.crowns < 400);
    // Pieces of a reasonable size: not one mesh, not a hundred thousand.
    assert!(
        (200..20_000).contains(&packed.counts.meshes),
        "{:?}",
        packed.counts
    );
    // Rimini is made of nearly everything there is.
    let by_matter = summary.by_matter();
    for matter in Matter::ALL {
        let nobody_made_one_yet = matter == Matter::Bronze;
        let found = by_matter.get(&matter).is_some_and(|count| *count > 0);
        assert!(found || nobody_made_one_yet, "{matter:?}");
    }
    // Between the sea and the top of the tallest tower.
    let (low, high) = (summary.hull.low.y, summary.hull.high.y);
    assert!(low > -15.0 && high > 30.0 && high < 120.0);
    std::fs::remove_dir_all(&folder).expect("cleaned");
}

#[test]
fn what_stands_on_the_roofs_is_told_with_who_saw_it() {
    use rimini_domain::on_roof::{Cap, Known, OnRoofKind, OnRoofSpec};

    let mut parts = fixtures::district_parts();
    let mut put = |index: usize, known: Known| {
        let house = &mut parts.buildings[index];
        let at = house.outline().interior_point();
        let kind = OnRoofKind::Chimney {
            rises: 1.25,
            cap: Cap::Open,
        };
        house
            .put_on_roof(OnRoofSpec {
                kind,
                at,
                towards: glam::Vec2::X,
                wide: 0.6,
                deep: 0.5,
                colour: None,
                known,
            })
            .expect("it stands on the roof");
        at
    };
    let at = put(0, Known::Seen);
    put(1, Known::Estimated);
    let table = on_roofs::table(&City::new(parts).expect("a city"), FORMAT);
    assert_eq!((&table["visti"], &table["stimati"]), (&json!(1), &json!(1)));
    let rows = table["valori"].as_array().expect("rows");
    let seen = rows.iter().find(|row| row[7] == "visto").expect("a row");
    assert_eq!(
        seen.as_array().map(Vec::len),
        table["campi"].as_array().map(Vec::len)
    );
    assert_eq!(
        (&seen[0], &seen[5], &seen[6]),
        (&json!("comignolo"), &json!(1.25), &json!(90.0))
    );
    let number = |field: usize| seen[field].as_f64().expect("a number") as f32;
    assert!(glam::Vec2::new(number(1), number(2)).distance(at) < 0.01);
}
