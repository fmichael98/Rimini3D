//! The crowns of the trees: few meshes, shown by many nodes.
//!
//! A crown stands in many places (`docs/adr/0014`), and glTF has words for
//! that without any extension: a node with a place, a turn and a size of
//! its own shows a mesh that other nodes show too. Engines import it as one
//! mesh and many instances. `citta.glb` has the crowns as seen from near;
//! `alberi_lontani.glb` has the same nodes, with the same names in the same
//! places, that show the crowns as seen from afar. Two files, because glTF
//! alone cannot say "this one or that one": in one file every engine would
//! show both at once.
//!
//! `alberi.json` is the same table without the triangles, for who plants
//! the crowns from code.

use std::collections::BTreeMap;

use glam::Vec2;
use rimini_domain::matter::Matter;
use rimini_materials::Surface;
use rimini_worldgen::{Crown, Grove, MeshBuffer, Planted, World};
use serde_json::{Value, json};

use super::gltf::{Builder, Zone, piece_name};
use super::{Painter, Shape};

/// What every crown is drawn with, and what it is made of.
pub(super) const PIECE: (Surface, Matter) = (Surface::Fronds, Matter::Foliage);

/// From how many metres away the game and the web page show a crown as seen
/// from afar.
const FAR_FROM: f32 = 80.0;

/// The names of the numbers of a tree, in the order they are written.
const TREE_FIELDS: [&str; 7] = ["modello", "x", "y", "quota", "giro", "larga", "alta"];

/// From where a crown is seen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Seen {
    /// From beside the tree.
    Near,
    /// From across the square.
    Far,
}

impl Seen {
    /// The mesh of a crown for who sees it from here.
    fn mesh(self, crown: &Crown) -> &MeshBuffer {
        match self {
            Self::Near => &crown.near,
            Self::Far => &crown.far,
        }
    }

    /// The name of a model: `chioma012`, and `lontana012` for the same crown
    /// from afar. Two names, so that both can be imported side by side.
    fn model(self, number: usize) -> String {
        match self {
            Self::Near => format!("chioma{number:03}"),
            Self::Far => format!("lontana{number:03}"),
        }
    }
}

/// The name of the mesh of a model.
fn mesh_name(seen: Seen, number: usize) -> String {
    piece_name(&seen.model(number), PIECE.0, PIECE.1)
}

/// The name of the node of a tree: the same near and far.
fn tree_name(number: usize) -> String {
    piece_name(&format!("albero{number:04}"), PIECE.0, PIECE.1)
}

/// The zone the crown of a tree is in: the one its trunk is in.
fn zone_of(tree: &Planted, cells: i32) -> Zone {
    Zone::of(World::cell_of(Vec2::new(tree.at.x, -tree.at.z)), cells)
}

/// Adds the crowns to a document: their meshes, and for every tree a node
/// in its zone.
pub(super) fn plant(
    builder: &mut Builder,
    grove: &Grove,
    seen: Seen,
    (painter, shape): (Painter, Shape),
    zones: &mut BTreeMap<Zone, Vec<Value>>,
) -> Result<(), String> {
    if grove.trees().is_empty() {
        return Ok(());
    }
    let skin = builder.skin(PIECE.0, painter, shape)?;
    let mut models: Vec<Option<(usize, Value)>> = Vec::new();
    for (number, crown) in grove.crowns().iter().enumerate() {
        let extras = json!({
            "materia": PIECE.1.slug(),
            "superficie": PIECE.0.slug(),
            "modello": seen.model(number),
            "forma": crown.kind.form().slug(),
        });
        let name = mesh_name(seen, number);
        let mesh = builder.mesh(
            seen.mesh(crown),
            PIECE,
            skin,
            shape.tangents,
            (&name, &extras),
        );
        models.push(mesh.map(|mesh| (mesh, extras)));
    }
    let mut planted = 0;
    for (number, tree) in grove.trees().iter().enumerate() {
        let Some(Some((mesh, extras))) = models.get(tree.crown) else {
            continue;
        };
        let zone = zone_of(tree, shape.zone_cells);
        let mut extras = extras.clone();
        extras["zona"] = json!(zone.name());
        // Half the turn, around the axis that goes up.
        let (sin, cos) = (tree.turn * 0.5).sin_cos();
        zones.entry(zone).or_default().push(json!({
            "name": tree_name(number),
            "mesh": mesh,
            "translation": tree.at.to_array(),
            "rotation": [0.0, sin, 0.0, cos],
            "scale": [tree.wide, tree.tall, tree.wide],
            "extras": extras,
        }));
        planted += 1;
    }
    builder.count_trees(models.iter().flatten().count(), planted);
    Ok(())
}

/// A number to a tenth of a millimetre: short to write.
fn rounded(number: f32) -> f64 {
    (f64::from(number) * 10_000.0).round() / 10_000.0
}

/// The table of the trees, as one JSON document: the models with their
/// names in the two files, and for every tree which model it is, where its
/// crown begins, how far it is turned and how much larger it is.
pub(super) fn table(grove: &Grove, format: u32, files: (&str, Option<&str>)) -> Value {
    let models: Vec<Value> = grove
        .crowns()
        .iter()
        .enumerate()
        .map(|(number, crown)| {
            let (reach, deep) = crown.kind.size();
            json!({
                "vicino": mesh_name(Seen::Near, number),
                "lontano": mesh_name(Seen::Far, number),
                "forma": crown.kind.form().slug(),
                "raggio": rounded(reach),
                "altezza": rounded(deep),
            })
        })
        .collect();
    let trees: Vec<Value> = grove
        .trees()
        .iter()
        .map(|tree| {
            json!([
                tree.crown,
                rounded(tree.at.x),
                rounded(-tree.at.z),
                rounded(tree.at.y),
                rounded(tree.turn),
                rounded(tree.wide),
                rounded(tree.tall),
            ])
        })
        .collect();
    json!({
        "formato": format,
        "superficie": PIECE.0.slug(),
        "materia": PIECE.1.slug(),
        "file_vicino": files.0,
        "file_lontano": files.1,
        "lontano_da_metri": FAR_FROM,
        "modelli": models,
        "alberi": { "campi": TREE_FIELDS, "quanti": trees.len(), "valori": trees },
    })
}
