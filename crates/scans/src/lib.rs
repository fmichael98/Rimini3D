//! Driven adapter: photographic texture sets (scans) kept in a folder.
//!
//! One folder per surface, named by its slug (`plaster`, `brick`, …):
//!
//! * `colore.jpg` — the colour;
//! * `normale.jpg` — the relief, as a normal map in the OpenGL convention;
//! * `arm.jpg` — occlusion, roughness and metalness in red, green and blue;
//!   or, in its place, `ruvidezza.jpg` — the roughness alone;
//! * `fonte.json` — where the set comes from, whose it is, how many metres
//!   it covers.
//!
//! `scripts/texture_polyhaven.py` fills these folders from Poly Haven, whose
//! materials are in the public domain (CC0). A surface without a folder
//! simply has no scan: whoever asks falls back on a painted texture.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};

use jpeg_decoder::{Decoder, PixelFormat};
use rimini_materials::{Channel, PALE, Surface, Texture, with_mips};
use serde::Deserialize;

/// Why a set that is there could not be used.
#[derive(Debug, thiserror::Error)]
pub enum ScanError {
    /// A file cannot be opened or is not a picture.
    #[error("cannot read {path}: {problem}")]
    Picture {
        /// The file.
        path: PathBuf,
        /// What went wrong.
        problem: String,
    },
    /// A picture is not a square with a power of two for a side.
    #[error("{path} is {width}x{height}: a square with a side that is a power of two is needed")]
    Shape {
        /// The file.
        path: PathBuf,
        /// Its width in pixels.
        width: usize,
        /// Its height in pixels.
        height: usize,
    },
    /// The pictures of a set have different sizes.
    #[error("the pictures in {0} are not all of the same size")]
    Mismatch(PathBuf),
}

/// What `fonte.json` says.
#[derive(Debug, Default, Deserialize)]
struct Source {
    #[serde(default)]
    id: String,
    #[serde(default, rename = "nome")]
    name: String,
    #[serde(default, rename = "autori")]
    authors: Vec<String>,
    #[serde(default, rename = "licenza")]
    licence: String,
    #[serde(default, rename = "pagina")]
    page: String,
    #[serde(default, rename = "lato_metri")]
    tile_metres: Option<f32>,
    #[serde(default, rename = "tinta")]
    tint: Option<[f32; 3]>,
}

/// One photographic set, as found on disk.
#[derive(Debug, Clone, PartialEq)]
pub struct Set {
    /// The surface it is for.
    pub surface: Surface,
    /// Its name where it comes from.
    pub name: String,
    /// Who made it.
    pub authors: Vec<String>,
    /// Under which licence.
    pub licence: String,
    /// Its page on the web.
    pub page: String,
    /// How many metres one repetition covers, if known.
    pub tile_metres: Option<f32>,
    /// What its colour is multiplied by (red, green, blue), to bring a
    /// scan made elsewhere closer to the stone or the clay of this town.
    pub tint: Option<[f32; 3]>,
    folder: PathBuf,
}

/// The sets found in a folder.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Library {
    sets: BTreeMap<Surface, Set>,
}

impl Library {
    /// Looks into a folder for the sets it holds. A folder that is not there
    /// is a library with nothing in it.
    pub fn open(folder: &Path) -> Self {
        let mut sets = BTreeMap::new();
        for surface in Surface::ALL {
            let folder = folder.join(surface.slug());
            if !(folder.join("colore.jpg").is_file() && folder.join("normale.jpg").is_file()) {
                continue;
            }
            // A set with no note about its source is used all the same.
            let source: Source = std::fs::read(folder.join("fonte.json"))
                .ok()
                .and_then(|bytes| serde_json::from_slice(&bytes).ok())
                .unwrap_or_default();
            let name = if source.name.is_empty() {
                source.id
            } else {
                source.name
            };
            sets.insert(
                surface,
                Set {
                    surface,
                    name,
                    authors: source.authors,
                    licence: source.licence,
                    page: source.page,
                    tile_metres: source
                        .tile_metres
                        .filter(|side| side.is_finite() && *side > 0.05),
                    tint: source
                        .tint
                        .filter(|tint| tint.iter().all(|part| part.is_finite() && *part >= 0.0)),
                    folder,
                },
            );
        }
        Self { sets }
    }

    /// The sets, by surface.
    pub fn sets(&self) -> impl Iterator<Item = &Set> {
        self.sets.values()
    }

    /// The texture of a surface from its photographic set, no larger than
    /// `size` pixels a side. `None` when there is no set for it.
    pub fn load(&self, surface: Surface, size: u32) -> Option<Result<Texture, ScanError>> {
        self.sets.get(&surface).map(|set| set.load(size))
    }
}

impl Set {
    fn load(&self, size: u32) -> Result<Texture, ScanError> {
        let (mut albedo, side) = picture(&self.folder.join("colore.jpg"))?;
        let (normal, normal_side) = picture(&self.folder.join("normale.jpg"))?;
        let arm = self.folder.join("arm.jpg");
        let (orm, orm_side) = if arm.is_file() {
            picture(&arm)?
        } else {
            // Roughness alone: no shading in the crevices, no metal.
            let (rough, side) = picture(&self.folder.join("ruvidezza.jpg"))?;
            (
                rough
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .flat_map(|pixel| [255, pixel[0], 0, 255])
                    .collect(),
                side,
            )
        };
        if normal_side != side || orm_side != side {
            return Err(ScanError::Mismatch(self.folder.clone()));
        }
        if self.surface.coloured_by_geometry() {
            make_pale(&mut albedo);
        }
        if let Some(tint) = self.tint {
            tinted(&mut albedo, tint);
        }
        // Never larger than asked: a weak machine asks for small textures.
        let wanted = (size.max(16).next_power_of_two() as usize).min(side);
        Ok(Texture {
            size: wanted as u32,
            tile_metres: self.tile_metres.unwrap_or(self.surface.tile_metres()),
            albedo: shrunk(albedo, side, wanted, Channel::Colour),
            normal: shrunk(normal, side, wanted, Channel::Normal),
            orm: shrunk(orm, side, wanted, Channel::Data),
        })
    }
}

/// Reads a picture as four bytes per pixel and checks that it is a square
/// texture. Returns the pixels and the side.
fn picture(path: &Path) -> Result<(Vec<u8>, usize), ScanError> {
    let problem = |problem: String| ScanError::Picture {
        path: path.to_owned(),
        problem,
    };
    let file = File::open(path).map_err(|error| problem(error.to_string()))?;
    let mut decoder = Decoder::new(BufReader::new(file));
    let pixels = decoder
        .decode()
        .map_err(|error| problem(error.to_string()))?;
    let info = decoder
        .info()
        .ok_or_else(|| problem("no size".to_owned()))?;
    let (width, height) = (usize::from(info.width), usize::from(info.height));
    if width != height || !width.is_power_of_two() || width < 16 {
        return Err(ScanError::Shape {
            path: path.to_owned(),
            width,
            height,
        });
    }
    let rgba: Vec<u8> = match info.pixel_format {
        PixelFormat::RGB24 => pixels
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect(),
        PixelFormat::L8 => pixels
            .iter()
            .flat_map(|&grey| [grey, grey, grey, 255])
            .collect(),
        // Sixteen bits a pixel, high byte first: the high byte is enough.
        PixelFormat::L16 => pixels
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[0], p[0], 255])
            .collect(),
        PixelFormat::CMYK32 => {
            return Err(problem(
                "a picture for print (CMYK), not for a screen".to_owned(),
            ));
        }
    };
    if rgba.len() != width * height * 4 {
        return Err(problem("the picture is cut short".to_owned()));
    }
    Ok((rgba, width))
}

/// A picture made smaller by halving, with the right kind of averaging.
fn shrunk(pixels: Vec<u8>, side: usize, wanted: usize, channel: Channel) -> Vec<u8> {
    if wanted >= side {
        return pixels;
    }
    // The smaller copies follow the picture one after the other.
    let all = with_mips(&pixels, side as u32, channel);
    let mut from = 0;
    let mut level = side;
    while level > wanted {
        from += level * level * 4;
        level /= 2;
    }
    all.get(from..from + wanted * wanted * 4)
        .map(<[u8]>::to_vec)
        .unwrap_or(pixels)
}

fn to_linear(byte: u8) -> f32 {
    let value = f32::from(byte) / 255.0;
    if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

fn to_srgb(value: f32) -> u8 {
    let value = value.clamp(0.0, 1.0);
    let encoded = if value <= 0.003_130_8 {
        value * 12.92
    } else {
        1.055 * value.powf(1.0 / 2.4) - 0.055
    };
    (encoded * 255.0 + 0.5) as u8
}

/// Takes the colour out of a picture and leaves its grain: every channel is
/// scaled so that its mean is the same pale grey.
fn make_pale(pixels: &mut [u8]) {
    let count = (pixels.len() / 4).max(1) as f32;
    let mut means = [0.0_f32; 3];
    for pixel in pixels.as_chunks::<4>().0 {
        for (mean, byte) in means.iter_mut().zip(pixel) {
            *mean += to_linear(*byte) / count;
        }
    }
    let gains = means.map(|mean| if mean > 1e-4 { PALE / mean } else { 1.0 });
    for pixel in pixels.as_chunks_mut::<4>().0 {
        for (byte, gain) in pixel.iter_mut().zip(gains) {
            *byte = to_srgb(to_linear(*byte) * gain);
        }
    }
}

/// Multiplies the colour of a picture, channel by channel, in linear light.
fn tinted(pixels: &mut [u8], tint: [f32; 3]) {
    for pixel in pixels.as_chunks_mut::<4>().0 {
        for (byte, gain) in pixel.iter_mut().zip(tint) {
            *byte = to_srgb(to_linear(*byte) * gain);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_that_is_not_there_holds_nothing() {
        let library = Library::open(Path::new("/nowhere/at/all"));
        assert_eq!(library.sets().count(), 0);
        assert!(library.load(Surface::Brick, 256).is_none());
    }

    #[test]
    fn a_picture_is_halved_until_it_is_as_small_as_asked() {
        // 4x4: left half black, right half white.
        let pixels: Vec<u8> = (0..16)
            .flat_map(|index| {
                if index % 4 < 2 {
                    [0, 0, 0, 255]
                } else {
                    [255, 255, 255, 255]
                }
            })
            .collect();
        let half = shrunk(pixels.clone(), 4, 2, Channel::Data);
        assert_eq!(
            half,
            [
                0, 0, 0, 255, 255, 255, 255, 255, 0, 0, 0, 255, 255, 255, 255, 255
            ]
        );
        assert_eq!(
            shrunk(pixels.clone(), 4, 1, Channel::Data),
            [128, 128, 128, 255]
        );
        // Never made larger.
        assert_eq!(shrunk(pixels.clone(), 4, 8, Channel::Data), pixels);
    }

    #[test]
    fn a_coloured_grain_becomes_a_pale_one_and_keeps_its_contrast() {
        // A yellowish plaster with a darker stain.
        let mut pixels = Vec::new();
        for index in 0..64 {
            pixels.extend(if index < 8 {
                [120, 100, 60, 255]
            } else {
                [200, 180, 110, 255]
            });
        }
        make_pale(&mut pixels);
        let mean = |channel: usize| {
            pixels
                .as_chunks::<4>()
                .0
                .iter()
                .map(|p| to_linear(p[channel]))
                .sum::<f32>()
                / 64.0
        };
        for channel in 0..3 {
            assert!(
                (mean(channel) - PALE).abs() < 0.01,
                "channel {channel}: {}",
                mean(channel)
            );
        }
        // The stain is still darker, and no channel stands out any more.
        assert!(pixels[0] + 20 < pixels[60]);
        assert!(pixels[60].abs_diff(pixels[62]) < 6);
    }

    #[test]
    fn a_tint_multiplies_each_channel_in_linear_light() {
        let mut pixels = vec![200, 200, 200, 255];
        tinted(&mut pixels, [1.0, 0.5, 0.0]);
        assert_eq!(pixels[0], 200);
        assert!((to_linear(pixels[1]) - to_linear(200) * 0.5).abs() < 0.004);
        assert_eq!((pixels[2], pixels[3]), (0, 255));
    }

    #[test]
    fn colours_survive_the_round_trip_to_linear_light() {
        for byte in [0_u8, 1, 13, 64, 128, 200, 255] {
            assert_eq!(to_srgb(to_linear(byte)), byte);
        }
    }
}
