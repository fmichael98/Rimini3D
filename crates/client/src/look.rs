//! How things look: the fonts and colours of the interface, and the
//! materials of the city (colour, relief and roughness of every surface).

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::math::Affine2;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureUsages};
use rimini_materials::{CUT, Channel, Surface, Texture, mip_count, with_mips};

/// The colours of the interface: ink on paper, like a town map.
pub mod palette {
    use bevy::prelude::Color;

    /// Background of the loading screen.
    pub const PAPER: Color = Color::srgb(0.925, 0.9, 0.85);
    /// Text on paper.
    pub const INK: Color = Color::srgb(0.16, 0.14, 0.12);
    /// Text on paper, less important.
    pub const FADED: Color = Color::srgb(0.42, 0.38, 0.34);
    /// Text over the city.
    pub const CHALK: Color = Color::srgb(0.98, 0.96, 0.92);
    /// Text over the city, less important.
    pub const DUST: Color = Color::srgba(0.98, 0.96, 0.92, 0.72);
    /// Panels over the city.
    pub const SHADE: Color = Color::srgba(0.06, 0.05, 0.045, 0.72);
    /// What is picked in a list.
    pub const BRICK: Color = Color::srgb(0.93, 0.62, 0.42);
    /// The sky when there is no atmosphere to draw it.
    pub const SKY: Color = Color::srgb(0.47, 0.66, 0.9);
}

/// The fonts of the interface.
#[derive(Resource, Debug, Clone)]
pub struct Fonts {
    /// Names of streets and places: a classical serif.
    pub title: Handle<Font>,
    /// Everything else.
    pub body: Handle<Font>,
    /// Emphasis.
    pub bold: Handle<Font>,
}

/// Loads the fonts. Runs before anything is shown.
pub fn load_fonts(mut commands: Commands, assets: Res<AssetServer>) {
    commands.insert_resource(Fonts {
        title: assets.load("fonts/Cardo-Regular.ttf"),
        body: assets.load("fonts/Lato-Regular.ttf"),
        bold: assets.load("fonts/Lato-Bold.ttf"),
    });
}

/// One channel of a painted texture as an image with all its smaller copies,
/// repeated without end and sharp when seen at a slant.
fn image_of(pixels: &[u8], size: u32, channel: Channel) -> Image {
    let format = match channel {
        Channel::Colour | Channel::CutOut => TextureFormat::Rgba8UnormSrgb,
        Channel::Normal | Channel::Data => TextureFormat::Rgba8Unorm,
    };
    // A picture all of one colour is as good a point wide.
    let points = pixels.as_chunks::<4>().0;
    let even = points.windows(2).all(|pair| pair[0] == pair[1]);
    let (pixels, size) = match points.first() {
        Some(point) if even => (point.as_slice(), 1),
        _ => (pixels, size),
    };
    let extent = Extent3d {
        width: size,
        height: size,
        depth_or_array_layers: 1,
    };
    // Only the renderer needs the pixels: no copy is kept in main memory.
    let mut image = Image::new_uninit(
        extent,
        TextureDimension::D2,
        format,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.data = Some(with_mips(pixels, size, channel));
    image.texture_descriptor.mip_level_count = mip_count(size);
    image.texture_descriptor.usage = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST;
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 16,
        ..default()
    });
    image
}

/// The three images of a surface: colour (with its holes, where it has
/// them), relief, and occlusion with roughness.
pub fn images_of(surface: Surface, texture: &Texture) -> [Image; 3] {
    let colour = if surface.cut_out() {
        Channel::CutOut
    } else {
        Channel::Colour
    };
    [
        image_of(&texture.albedo, texture.size, colour),
        image_of(&texture.normal, texture.size, Channel::Normal),
        image_of(&texture.orm, texture.size, Channel::Data),
    ]
}

/// The material of a surface. Textures decide roughness and relief; the
/// colour of the single wall or shutter comes with the geometry.
/// `tile_metres` is what one repetition of these textures covers: the
/// geometry is mapped for the size the surface usually has.
pub fn material_of(
    surface: Surface,
    tile_metres: f32,
    [albedo, normal, orm]: [Handle<Image>; 3],
) -> StandardMaterial {
    let stretch = if tile_metres > 0.0 {
        surface.tile_metres() / tile_metres
    } else {
        1.0
    };
    let base = StandardMaterial {
        uv_transform: Affine2::from_scale(Vec2::splat(stretch)),
        base_color_texture: Some(albedo),
        normal_map_texture: Some(normal),
        // Green is roughness, red is how much light reaches the hollows.
        metallic_roughness_texture: Some(orm.clone()),
        occlusion_texture: Some(orm),
        perceptual_roughness: 1.0,
        metallic: 0.0,
        ..default()
    };
    match surface {
        // Sheets of glass are painted pale and darkened here: a mirror of the sky over a dark room.
        Surface::Glass => StandardMaterial {
            base_color: Color::srgb(0.07, 0.08, 0.09),
            reflectance: 0.7,
            ..base
        },
        Surface::Window => StandardMaterial {
            reflectance: 0.65,
            ..base
        },
        Surface::Water => StandardMaterial {
            reflectance: 0.6,
            ..base
        },
        // Water over a paving: the stones show through, the sky lies on it.
        Surface::Shallows => StandardMaterial {
            alpha_mode: AlphaMode::Blend,
            reflectance: 0.6,
            ..base
        },
        // Leaves with nothing between them, seen from both sides. Their
        // normals say which way the crown faces there, not the card: they
        // must not be turned for who sees its back (`double_sided`). Light
        // goes through a leaf, and a thousand of them turned every way are
        // no mirror of the sky.
        Surface::Fronds => StandardMaterial {
            alpha_mode: AlphaMode::Mask(CUT),
            cull_mode: None,
            double_sided: false,
            diffuse_transmission: 0.25,
            reflectance: 0.2,
            ..base
        },
        // Dirt over a wall: the wall shows through as much as the picture
        // and the corners let it.
        Surface::Stains => StandardMaterial {
            alpha_mode: AlphaMode::Blend,
            reflectance: 0.2,
            ..base
        },
        // Letters of our fonts over a board or a wall.
        Surface::Lettering | Surface::LitLettering => StandardMaterial {
            alpha_mode: AlphaMode::Blend,
            reflectance: 0.3,
            ..base
        },
        _ => base,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_painted_texture_becomes_three_images_with_all_their_smaller_copies() {
        let texture = rimini_materials::paint(Surface::Brick, 64);
        let [albedo, normal, orm] = images_of(Surface::Brick, &texture);
        assert_eq!(
            albedo.texture_descriptor.format,
            TextureFormat::Rgba8UnormSrgb
        );
        assert_eq!(normal.texture_descriptor.format, TextureFormat::Rgba8Unorm);
        assert_eq!(orm.texture_descriptor.format, TextureFormat::Rgba8Unorm);
        for image in [&albedo, &normal, &orm] {
            // 64, 32, 16, 8, 4, 2, 1.
            assert_eq!(image.texture_descriptor.mip_level_count, 7);
            let pixels: usize = (0..7)
                .map(|level| (64_usize >> level) * (64 >> level))
                .sum();
            assert_eq!(image.data.as_ref().map(Vec::len), Some(pixels * 4));
        }
    }

    #[test]
    fn a_picture_all_of_one_colour_takes_no_room() {
        let sheet = rimini_materials::paint(Surface::Lettering, 256);
        let [letters, relief, numbers] = images_of(Surface::Lettering, &sheet);
        assert_eq!(letters.texture_descriptor.size.width, 256);
        for even in [&relief, &numbers] {
            assert_eq!(even.texture_descriptor.size.width, 1);
            assert_eq!(even.texture_descriptor.mip_level_count, 1);
            assert_eq!(even.data.as_ref().map(Vec::len), Some(4));
        }
    }

    #[test]
    fn leaves_keep_their_holes_and_do_not_vanish_in_the_smaller_copies() {
        let texture = rimini_materials::paint(Surface::Fronds, 256);
        let [colour, ..] = images_of(Surface::Fronds, &texture);
        let pixels = colour.data.expect("pixels");
        let leaf = |from: usize, side: usize| {
            let all = pixels[from..from + side * side * 4].as_chunks::<4>().0;
            all.iter().filter(|pixel| pixel[3] >= 128).count() as f32 / (side * side) as f32
        };
        let (large, small) = (
            leaf(0, 256),
            leaf((256 * 256 + 128 * 128 + 64 * 64) * 4, 32),
        );
        assert!(large > 0.3 && large < 0.75, "{large}");
        assert!(
            (small / large - 1.0).abs() < 0.12,
            "{large} and then {small}"
        );
    }

    #[test]
    fn every_surface_has_a_material_that_lets_its_textures_decide() {
        for surface in Surface::ALL {
            let material = material_of(
                surface,
                surface.tile_metres(),
                [Handle::default(), Handle::default(), Handle::default()],
            );
            assert!(material.base_color_texture.is_some() && material.normal_map_texture.is_some());
            assert_eq!(
                (material.perceptual_roughness, material.metallic),
                (1.0, 0.0)
            );
            assert_eq!(material.uv_transform, Affine2::IDENTITY);
        }
        // Only the leaves have holes, and are drawn from both sides.
        for surface in Surface::ALL {
            let images = [Handle::default(), Handle::default(), Handle::default()];
            let material = material_of(surface, surface.tile_metres(), images);
            let holes = matches!(material.alpha_mode, AlphaMode::Mask(cut) if cut == CUT);
            assert_eq!(holes, surface.cut_out(), "{surface:?}");
            assert_eq!(material.cull_mode.is_none(), surface.cut_out());
            // Only the films are mixed with what is behind them.
            let film = material.alpha_mode == AlphaMode::Blend;
            assert_eq!(film, surface.is_film(), "{surface:?}");
            assert!(!material.double_sided);
        }
        // A scan that covers one metre on a surface mapped for two is repeated twice.
        let scan = material_of(
            Surface::Sett,
            1.0,
            [Handle::default(), Handle::default(), Handle::default()],
        );
        assert_eq!(scan.uv_transform, Affine2::from_scale(Vec2::splat(2.0)));
    }
}
