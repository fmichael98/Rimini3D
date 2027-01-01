//! The city as Bevy sees it: one mesh per map cell and surface, one material
//! per surface; and the crowns of the trees, a few meshes each standing in
//! many places, near and far (`docs/adr/0014`).
//!
//! Everything heavy (building the geometry, painting the textures) happens
//! in [`prepare`], away from the main thread; [`spawn`] only hands the
//! results to the renderer.

use std::sync::Arc;

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::VisibilityRange;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use rimini_app::domain::city::City;
use rimini_materials::{Surface, Texture};
use rimini_worldgen::{MeshBuffer, Planted};

use crate::config::Quality;
use crate::look::{images_of, material_of};

/// A city ready to be shown.
#[derive(Debug)]
pub struct Prepared {
    /// The city itself, for the rules.
    pub city: Arc<City>,
    /// Its geometry, by surface.
    pub meshes: Vec<(Surface, Mesh)>,
    /// The crowns of the trees.
    pub crowns: Crowns,
    /// The images of every surface that has its own, with the metres one
    /// repetition covers.
    pub images: Vec<(Surface, f32, [Image; 3])>,
    /// How many triangles in all.
    pub triangles: usize,
}

/// The crowns of the trees: the models, for who stands by them and for who
/// sees them from afar, and where they stand.
#[derive(Debug)]
pub struct Crowns {
    /// Near and far, model by model.
    pub models: Vec<[Mesh; 2]>,
    /// Every tree.
    pub trees: Vec<Planted>,
}

/// From how far the lighter model of a crown takes over, in metres. At once
/// and not little by little: a fade draws both models through a screen of
/// dots, and crowns that are full of holes already turn into ghosts.
const FAR_CROWNS: f32 = 80.0;
/// From how far a tree is a dot and is not drawn, in metres.
const NO_CROWNS: f32 = 1500.0;
/// The largest sheet of sprays, or of letters, in pixels a side: it holds many
/// pictures and is painted twice as fine as the other surfaces, but no finer
/// than this.
const LARGEST_SHEET: u32 = 2048;

/// Marks what belongs to the city on show.
#[derive(Component, Debug)]
pub struct CityPiece;

fn mesh_of(buffer: MeshBuffer) -> Mesh {
    // Only the renderer needs the triangles: no copy is kept in main memory.
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, buffer.positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, buffer.normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, buffer.uvs)
    .with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, buffer.tangents)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, buffer.colours)
    .with_inserted_indices(Indices::U32(buffer.indices))
}

/// Builds the geometry of a city and paints its textures. Slow: call it
/// from a thread of its own. `say` is told what is being done.
pub fn prepare(
    city: Arc<City>,
    quality: Quality,
    painted: &dyn Fn(Surface, u32) -> Texture,
    mut say: impl FnMut(Doing),
) -> Prepared {
    say(Doing::Building);
    let mut world = rimini_worldgen::build(&city);
    let triangles = world.triangle_count();
    let grove = world.take_grove();
    let crowns = Crowns {
        trees: grove.trees().to_vec(),
        models: grove
            .into_crowns()
            .map(|crown| [crown.near, crown.far].map(mesh_of))
            .collect(),
    };
    let meshes = world
        .into_chunks()
        .flat_map(|(_, chunk)| chunk.into_surfaces())
        .map(|(surface, buffer)| (surface, mesh_of(buffer)))
        .collect();
    say(Doing::Painting);
    let size = quality.texture_size();
    let images = Surface::ALL
        .iter()
        .filter(|surface| surface.pictured_as() == **surface)
        .map(|surface| {
            let size = if surface.cut_out() || *surface == Surface::Lettering {
                (size * 2).min(LARGEST_SHEET)
            } else {
                size
            };
            let texture = painted(*surface, size);
            (*surface, texture.tile_metres, images_of(*surface, &texture))
        })
        .collect();
    Prepared {
        city,
        meshes,
        crowns,
        images,
        triangles,
    }
}

/// What [`prepare`] is busy with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Doing {
    /// Walls, roofs, ground.
    Building,
    /// Textures.
    Painting,
}

/// Hands a prepared city to the renderer.
pub fn spawn(
    commands: &mut Commands,
    prepared_meshes: Vec<(Surface, Mesh)>,
    crowns: Crowns,
    prepared_images: Vec<(Surface, f32, [Image; 3])>,
    meshes: &mut Assets<Mesh>,
    images: &mut Assets<Image>,
    materials: &mut Assets<StandardMaterial>,
) {
    let handles: Vec<(Surface, Handle<StandardMaterial>)> = prepared_images
        .into_iter()
        .flat_map(|(pictured, tile, textures)| {
            let textures = textures.map(|image| images.add(image));
            // One set of images does for the lit and for the unlit.
            let alike = Surface::ALL.into_iter();
            let alike = alike.filter(|surface| surface.pictured_as() == pictured);
            let dressed = alike.map(|surface| {
                let material = material_of(surface, tile, textures.clone());
                (surface, materials.add(material))
            });
            dressed.collect::<Vec<_>>()
        })
        .collect();
    let of = |surface: Surface| handles.iter().find(|(of, _)| *of == surface);
    if let Some((_, material)) = of(Surface::Fronds) {
        plant(commands, crowns, material, meshes);
    }
    for (surface, mesh) in prepared_meshes {
        let Some((_, material)) = of(surface) else {
            continue;
        };
        let mut piece = commands.spawn((
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(material.clone()),
            CityPiece,
        ));
        // Flat things on the ground shade nothing, nor do films on a wall.
        if matches!(
            surface,
            Surface::Water
                | Surface::Asphalt
                | Surface::Sett
                | Surface::Slabs
                | Surface::Cubes
                | Surface::Porphyry
                | Surface::PorphyryPointed
                | Surface::Flagstone
                | Surface::Chevron
                | Surface::SawnSlabs
                | Surface::SplitSlabs
                | Surface::TwoToneCubes
                | Surface::Limestone
                | Surface::Granite
                | Surface::Concrete
                | Surface::Pebbles
                | Surface::Gravel
                | Surface::Track
                | Surface::Grass
                | Surface::Paint
                | Surface::Stains
                | Surface::Shallows
                | Surface::Lettering
                | Surface::LitLettering
        ) {
            piece.insert(NotShadowCaster);
        }
    }
}

/// Plants the crowns: for each tree the near model and the far one, each
/// shown over its own distances. Trees with the same model share its mesh,
/// so the renderer draws them together.
fn plant(
    commands: &mut Commands,
    crowns: Crowns,
    material: &Handle<StandardMaterial>,
    meshes: &mut Assets<Mesh>,
) {
    let models: Vec<[Handle<Mesh>; 2]> = crowns
        .models
        .into_iter()
        .map(|pair| pair.map(|mesh| meshes.add(mesh)))
        .collect();
    let ranges = [(0.0, FAR_CROWNS), (FAR_CROWNS, NO_CROWNS)];
    for tree in &crowns.trees {
        let Some(model) = models.get(tree.crown) else {
            continue;
        };
        for (mesh, (from, to)) in model.iter().zip(ranges) {
            commands.spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(material.clone()),
                placed(tree),
                VisibilityRange::abrupt(from, to),
                CityPiece,
            ));
        }
    }
}

/// Where a crown stands, as a transform.
fn placed(tree: &Planted) -> Transform {
    Transform {
        translation: tree.at,
        rotation: Quat::from_rotation_y(tree.turn),
        scale: Vec3::new(tree.wide, tree.tall, tree.wide),
    }
}

#[cfg(test)]
mod tests {
    use rimini_app::domain::fixtures;

    use super::*;

    #[test]
    fn a_city_is_prepared_with_every_surface_and_complete_meshes() {
        let city = Arc::new(City::new(fixtures::district_parts()).expect("a city"));
        let mut said = Vec::new();
        let prepared = prepare(
            city,
            Quality::Low,
            &|surface, _| rimini_materials::paint(surface, 16),
            |doing| said.push(doing),
        );
        assert_eq!(said, [Doing::Building, Doing::Painting]);
        // The lit surfaces show the images of the unlit ones.
        let lit = Surface::ALL.iter().filter(|surface| surface.is_lit());
        assert_eq!(prepared.images.len(), Surface::ALL.len() - lit.count());
        assert!(prepared.triangles > 50_000);
        let mut counted = 0;
        let crowns = prepared.crowns.models.iter().flatten();
        let pieces = prepared.meshes.iter().map(|(_, mesh)| mesh);
        for mesh in pieces.chain(crowns) {
            for attribute in [
                Mesh::ATTRIBUTE_POSITION,
                Mesh::ATTRIBUTE_NORMAL,
                Mesh::ATTRIBUTE_UV_0,
                Mesh::ATTRIBUTE_TANGENT,
                Mesh::ATTRIBUTE_COLOR,
            ] {
                assert_eq!(
                    mesh.attribute(attribute)
                        .map(bevy::mesh::VertexAttributeValues::len),
                    Some(mesh.count_vertices())
                );
            }
            counted += mesh.indices().map_or(0, Indices::len) / 3;
        }
        assert_eq!(counted, prepared.triangles);
        assert!(prepared.crowns.trees.len() > 10);
    }

    #[test]
    fn a_crown_stands_where_the_world_says() {
        let tree = Planted {
            crown: 0,
            at: Vec3::new(12.0, 5.0, -30.0),
            turn: 1.1,
            wide: 1.2,
            tall: 0.9,
        };
        let point = Vec3::new(2.0, 3.0, -1.0);
        let (ours, theirs) = (tree.place(point), placed(&tree).transform_point(point));
        assert!(ours.distance(theirs) < 1e-4, "{ours} and {theirs}");
    }
}
