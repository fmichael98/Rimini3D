//! The materials of the package: one for each surface, plain
//! metal-and-roughness, with its pictures.
//!
//! They say what `client/src/look.rs` and `web/app.js` say, in the words of
//! glTF. What the format has no word for (light that goes through a leaf,
//! how much of the sky a pane mirrors) is left to the engine and told in
//! `LEGGIMI.md`.

use rimini_materials::{CUT, Surface, Texture};
use serde_json::{Map, Value, json};

use super::gltf::Builder;
use super::{Painter, Shape};
use crate::picture::{Picture, has_relief, jpeg, pixels, png};

/// Shading or roughness that changes less than this (out of 255) over a
/// whole texture is one number, not a picture.
const EVEN: u8 = 3;

/// What a sheet of glass is multiplied by (linear red, green, blue, and
/// opacity): the game's own dark pane.
const GLASS: [f32; 4] = [0.0060, 0.0072, 0.0085, 1.0];

/// A material as the meshes use it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Skin {
    /// Its number in the document.
    pub material: usize,
    /// How many times its pictures repeat over what the geometry calls one
    /// repetition: the texture coordinates are multiplied by it.
    pub stretch: f32,
}

/// How one channel of a picture is spread: its lowest, its highest, its mean.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Spread {
    low: u8,
    high: u8,
    mean: f32,
}

impl Spread {
    /// The spread of one channel (0 red, 1 green, 2 blue) of RGBA pixels.
    fn of(rgba: &[u8], channel: usize) -> Self {
        let (mut low, mut high, mut sum) = (u8::MAX, u8::MIN, 0_u64);
        let pixels = rgba.as_chunks::<4>().0;
        for pixel in pixels {
            let value = pixel[channel.min(3)];
            low = low.min(value);
            high = high.max(value);
            sum += u64::from(value);
        }
        if pixels.is_empty() {
            return Self {
                low: 255,
                high: 255,
                mean: 255.0,
            };
        }
        Self {
            low,
            high,
            mean: sum as f32 / pixels.len() as f32,
        }
    }

    /// Whether the channel is one number all over.
    fn is_even(self) -> bool {
        self.high - self.low <= EVEN
    }
}

impl Builder {
    /// The material of a surface, made the first time it is asked for: only
    /// the surfaces that are there get one, nothing unused travels.
    pub(super) fn skin(
        &mut self,
        surface: Surface,
        painter: Painter,
        shape: Shape,
    ) -> Result<Skin, String> {
        if let Some(skin) = self.skins.get(&surface) {
            return Ok(*skin);
        }
        let texture = painter(surface, pixels(surface, shape.texture_size));
        let stretch = if texture.tile_metres > 0.0 {
            surface.tile_metres() / texture.tile_metres
        } else {
            1.0
        };
        let material = self
            .material(surface, &texture)
            .map_err(|error| format!("texture of {}: {error}", surface.slug()))?;
        let skin = Skin { material, stretch };
        self.skins.insert(surface, skin);
        Ok(skin)
    }

    /// Writes the material of a surface. Returns its number.
    fn material(&mut self, surface: Surface, texture: &Texture) -> Result<usize, String> {
        let slug = surface.slug();
        // What is lit shows the picture of the same thing unlit: it travels once.
        let name = format!("{}_colore", surface.pictured_as().slug());
        let there = (self.textures.iter()).position(|texture| texture["name"] == name);
        let colour = match there {
            Some(there) => there,
            // Holes and films are opacity, and a JPEG has none.
            None if surface.cut_out() || surface.is_film() => {
                self.picture(&name, png(texture.size, &texture.albedo)?)
            }
            None => {
                let colours = jpeg(texture.size, &texture.albedo, Picture::Colours)?;
                self.picture(&name, colours)
            }
        };
        let mut pbr = Map::new();
        pbr.insert("baseColorTexture".to_owned(), json!({ "index": colour }));
        // As in the game: no surface is a metal, whatever its picture says.
        pbr.insert("metallicFactor".to_owned(), json!(0.0));
        if surface == Surface::Glass {
            // Sheets of glass are painted pale and darkened here: a dark room behind the pane.
            pbr.insert("baseColorFactor".to_owned(), json!(GLASS));
        }
        let mut material = Map::new();
        material.insert("name".to_owned(), json!(slug));
        self.roughness(slug, texture, &mut pbr, &mut material)?;
        if has_relief(&texture.normal) {
            let relief = jpeg(texture.size, &texture.normal, Picture::Relief)?;
            let relief = self.picture(&format!("{slug}_rilievo"), relief);
            material.insert("normalTexture".to_owned(), json!({ "index": relief }));
        }
        if surface.cut_out() {
            // Leaves with nothing between them, seen from both sides.
            material.insert("alphaMode".to_owned(), json!("MASK"));
            material.insert("alphaCutoff".to_owned(), json!(CUT));
            material.insert("doubleSided".to_owned(), json!(true));
        }
        if surface.is_film() {
            // Mixed with what it lies on, by its picture times its corners.
            material.insert("alphaMode".to_owned(), json!("BLEND"));
        }
        material.insert("pbrMetallicRoughness".to_owned(), Value::Object(pbr));
        material.insert(
            "extras".to_owned(),
            json!({
                "superficie": slug,
                "lato_metri": texture.tile_metres,
                "tinta_dai_vertici": surface.coloured_by_geometry(),
                "luminosa": surface.is_lit(),
            }),
        );
        self.materials.push(Value::Object(material));
        Ok(self.materials.len() - 1)
    }

    /// How rough a surface is and how shaded its hollows: a picture, or one
    /// number when it is the same all over.
    fn roughness(
        &mut self,
        slug: &str,
        texture: &Texture,
        pbr: &mut Map<String, Value>,
        material: &mut Map<String, Value>,
    ) -> Result<(), String> {
        let (shading, roughness) = (Spread::of(&texture.orm, 0), Spread::of(&texture.orm, 1));
        if roughness.is_even() && shading.is_even() {
            let rounded = (f64::from(roughness.mean) / 255.0 * 1000.0).round() / 1000.0;
            pbr.insert("roughnessFactor".to_owned(), json!(rounded));
            return Ok(());
        }
        // Red is the shading of the hollows, green the roughness, blue the
        // metal: the very layout glTF asks for, so one picture does for both.
        let numbers = jpeg(texture.size, &texture.orm, Picture::Numbers)?;
        let numbers = self.picture(&format!("{slug}_orm"), numbers);
        pbr.insert("roughnessFactor".to_owned(), json!(1.0));
        pbr.insert(
            "metallicRoughnessTexture".to_owned(),
            json!({ "index": numbers }),
        );
        if !shading.is_even() {
            material.insert("occlusionTexture".to_owned(), json!({ "index": numbers }));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pack::Layout;

    #[test]
    fn an_even_channel_is_a_number_and_a_varied_one_a_picture() {
        let even: Vec<u8> = [255, 100, 0, 255, 254, 102, 0, 255].repeat(8);
        assert!(Spread::of(&even, 0).is_even() && Spread::of(&even, 1).is_even());
        assert!((Spread::of(&even, 1).mean - 101.0).abs() < 1e-3);
        let varied: Vec<u8> = [255, 100, 0, 255, 200, 180, 0, 255].repeat(8);
        assert!(!Spread::of(&varied, 0).is_even() && !Spread::of(&varied, 1).is_even());
        // No pixels: nothing to say, no shading.
        assert!(Spread::of(&[], 1).is_even());

        // A texture that is one roughness all over, no shading, no relief.
        let plain = |_: Surface, _: u32| Texture {
            size: 16,
            tile_metres: 0.6,
            albedo: [200, 200, 200, 255].repeat(256),
            normal: [128, 128, 255, 255].repeat(256),
            orm: [255, 51, 0, 255].repeat(256),
        };
        let mut builder = Builder::new(Layout::OneFile);
        let shape = Shape::default();
        let skin = builder
            .skin(Surface::Glass, &plain, shape)
            .expect("a material");
        let material = &builder.materials[skin.material];
        assert_eq!(material["name"], "glass");
        assert!(material["pbrMetallicRoughness"]["baseColorFactor"].is_array());
        assert_eq!(material["pbrMetallicRoughness"]["roughnessFactor"], 0.2);
        for absent in [
            "normalTexture",
            "occlusionTexture",
            "alphaMode",
            "doubleSided",
        ] {
            assert!(material.get(absent).is_none(), "{absent}");
        }
        assert_eq!(builder.images.len(), 1);
        // The picture repeats more often than the geometry counts.
        assert_eq!(material["extras"]["lato_metri"], json!(0.6_f32));
        let expected = Surface::Glass.tile_metres() / 0.6;
        assert!((skin.stretch - expected).abs() < 1e-5);
        // Asked again, it is the same material.
        assert_eq!(builder.skin(Surface::Glass, &plain, shape), Ok(skin));
        assert_eq!(builder.materials.len(), 1);
    }

    #[test]
    fn a_film_is_mixed_with_what_it_lies_on() {
        let small = |surface: Surface, _: u32| rimini_materials::paint(surface, 64);
        let mut builder = Builder::new(Layout::Separate);
        builder
            .skin(Surface::Stains, &small, Shape::default())
            .expect("a material");
        let material = &builder.materials[0];
        assert_eq!(material["alphaMode"], "BLEND");
        assert!(material.get("alphaCutoff").is_none() && material.get("doubleSided").is_none());
        // It has no relief, and one roughness.
        assert!(material.get("normalTexture").is_none());
        assert!(builder.files[0].0.ends_with("stains_colore.png"));
    }

    #[test]
    fn signs_lit_and_unlit_share_their_picture_and_say_which_they_are() {
        let small = |surface: Surface, _: u32| rimini_materials::paint(surface, 64);
        let mut builder = Builder::new(Layout::Separate);
        for surface in [
            Surface::LitLettering,
            Surface::Lettering,
            Surface::Board,
            Surface::LitBoard,
        ] {
            let skin = builder.skin(surface, &small, Shape::default());
            let material = &builder.materials[skin.expect("a material").material];
            assert_eq!(material["extras"]["luminosa"], surface.is_lit());
            assert_eq!(material["alphaMode"] == "BLEND", surface.is_film());
        }
        assert_eq!((builder.materials.len(), builder.images.len()), (4, 2));
    }

    #[test]
    fn leaves_are_cut_out_and_seen_from_both_sides() {
        let small = |surface: Surface, _: u32| rimini_materials::paint(surface, 64);
        let mut builder = Builder::new(Layout::Separate);
        builder
            .skin(Surface::Fronds, &small, Shape::default())
            .expect("a material");
        let material = &builder.materials[0];
        assert_eq!(material["alphaMode"], "MASK");
        assert_eq!(material["alphaCutoff"], json!(CUT));
        assert_eq!(material["doubleSided"], true);
        // The holes are in the picture of the colours, so it is a PNG.
        let (name, bytes) = &builder.files[0];
        assert_eq!(name, "texture/fronds_colore.png");
        assert!(bytes.starts_with(&[0x89, b'P', b'N', b'G']));
    }
}
