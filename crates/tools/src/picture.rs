//! Pictures squeezed as JPEG: the same settings for the web preview and for
//! the package of the map, so a texture looks the same wherever it goes. The
//! one that has holes is a PNG: a JPEG cannot say what is not there.

use jpeg_encoder::{ColorType, Encoder, SamplingFactor};
use rimini_materials::Surface;

/// A surface whose picture covers at least this many metres gets one twice as
/// large: else the stones of a paving made not to repeat itself would be the
/// only blurred ones. So does the sheet of sprays, which holds sixteen. Not
/// the sheet of stains: dirt has no edges to be sharp.
const FAR_REACHING: f32 = 5.0;

/// The side of a picture that is all of one colour, in pixels.
const SMALLEST: u32 = 16;

/// A picture whose points are all of one colour is as good small as large:
/// its first corner. Any other picture as it is.
pub(crate) fn no_larger_than_needed(size: u32, rgba: &[u8]) -> (u32, &[u8]) {
    let points = rgba.as_chunks::<4>().0;
    let small = (SMALLEST * SMALLEST) as usize;
    let even = points.windows(2).all(|pair| pair[0][..3] == pair[1][..3]);
    if even && points.len() > small {
        (SMALLEST, &rgba[..small * 4])
    } else {
        (size, rgba)
    }
}

/// How many pixels along its side the picture of a surface has, when the
/// others have `size`.
pub(crate) fn pixels(surface: Surface, size: u32) -> u32 {
    let far = surface.tile_metres() >= FAR_REACHING && !surface.is_film();
    let letters = surface.pictured_as() == Surface::Lettering;
    // The carved stone is a sheet of small things looked at from close by; a
    // painting is a whole wall on one picture.
    let close = matches!(surface, Surface::Carving | Surface::Mural) || letters;
    if surface.pictured_as() == Surface::Board {
        // One colour from side to side.
        SMALLEST
    } else if far || close || surface.cut_out() {
        size * 2
    } else {
        size
    }
}

/// What a picture holds, which decides how it is squeezed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Picture {
    /// Colours: the eye forgives a little.
    Colours,
    /// Relief: every pixel is a direction, colour tricks would bend it.
    Relief,
    /// Three unrelated numbers per pixel (shading, roughness, metal): each
    /// channel is kept whole.
    Numbers,
    /// How opaque each point is, the fourth number of a pixel, as a picture
    /// in grey: for films, which fade; what has holes needs a sharp edge.
    Opacity,
}

/// RGBA pixels of a square picture as the bytes of a JPEG file.
pub(crate) fn jpeg(size: u32, rgba: &[u8], picture: Picture) -> Result<Vec<u8>, String> {
    let side = u16::try_from(size).map_err(|error| error.to_string())?;
    let (quality, sampling) = match picture {
        Picture::Colours => (86, SamplingFactor::F_2_2),
        Picture::Relief => (90, SamplingFactor::F_1_1),
        Picture::Numbers | Picture::Opacity => (88, SamplingFactor::F_1_1),
    };
    let mut bytes = Vec::new();
    let mut encoder = Encoder::new(&mut bytes, quality);
    encoder.set_sampling_factor(sampling);
    let written = if picture == Picture::Opacity {
        let grey: Vec<u8> = rgba
            .as_chunks::<4>()
            .0
            .iter()
            .map(|pixel| pixel[3])
            .collect();
        encoder.encode(&grey, side, side, ColorType::Luma)
    } else {
        encoder.encode(rgba, side, side, ColorType::Rgba)
    };
    written.map_err(|error| error.to_string())?;
    Ok(bytes)
}

/// RGBA pixels of a square picture as the bytes of a PNG file, opacity and
/// all.
pub(crate) fn png(size: u32, rgba: &[u8]) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, size, size);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::High);
    let mut writer = encoder.write_header().map_err(|error| error.to_string())?;
    writer
        .write_image_data(rgba)
        .map_err(|error| error.to_string())?;
    writer.finish().map_err(|error| error.to_string())?;
    Ok(bytes)
}

/// Whether a relief map says anything: one whose pixels all lean less than
/// [`FLAT_RELIEF`] is a flat face, and a renderer does better without it.
pub(crate) fn has_relief(normal: &[u8]) -> bool {
    normal
        .as_chunks::<4>()
        .0
        .iter()
        .any(|pixel| pixel[0].abs_diff(128) > FLAT_RELIEF || pixel[1].abs_diff(128) > FLAT_RELIEF)
}

/// A relief map whose pixels all lean less than this (out of 255) says nothing.
pub(crate) const FLAT_RELIEF: u8 = 3;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_becomes_a_jpeg_file_and_a_flat_relief_is_told_from_a_real_one() {
        let texture = rimini_materials::paint(Surface::Brick, 32);
        for picture in [
            Picture::Colours,
            Picture::Relief,
            Picture::Numbers,
            Picture::Opacity,
        ] {
            let bytes = jpeg(texture.size, &texture.albedo, picture).expect("a jpeg");
            // Start of image … end of image.
            assert_eq!(bytes[..2], [0xFF, 0xD8]);
            assert_eq!(bytes[bytes.len() - 2..], [0xFF, 0xD9]);
        }
        // A picture too large for the format is refused, not cut.
        assert!(jpeg(70_000, &[], Picture::Colours).is_err());
        // A PNG has the opacity too; pixels that are not all there are refused.
        let bytes = png(texture.size, &texture.albedo).expect("a png");
        assert_eq!(bytes[..4], [0x89, b'P', b'N', b'G']);
        assert!(png(texture.size, &texture.albedo[4..]).is_err());

        // What covers more ground gets more pixels, and so does the sheet of leaves.
        assert_eq!(pixels(Surface::Brick, 512), 512);
        assert_eq!(pixels(Surface::Porphyry, 512), 1024);
        assert_eq!(pixels(Surface::Fronds, 512), 1024);
        assert_eq!(pixels(Surface::Stains, 512), 512);
        // So does the sheet of letters; the face of a sign is one colour.
        assert_eq!(pixels(Surface::LitLettering, 512), 1024);
        assert_eq!(pixels(Surface::Board, 1024), 16);
        let sheet = rimini_materials::paint(Surface::Lettering, 64);
        let (size, points) = no_larger_than_needed(sheet.size, &sheet.albedo);
        assert_eq!((size, points.len()), (16, 16 * 16 * 4));
        assert_eq!(no_larger_than_needed(32, &texture.albedo).0, 32);

        let leaning: Vec<u8> = [128, 128, 255, 255, 160, 128, 255, 255].repeat(8);
        assert!(has_relief(&leaning));
        let flat: Vec<u8> = [128, 128, 255, 255].repeat(16);
        assert!(!has_relief(&flat));
        let barely: Vec<u8> = [130, 126, 255, 255].repeat(16);
        assert!(!has_relief(&barely));
    }
}
