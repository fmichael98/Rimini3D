//! # rimini-materials
//!
//! What the city is made of: the list of surfaces and, for each, a texture
//! painted in code — colour, relief (as a normal map), and how rough and how
//! shaded each point is. Pure: no engine, no files.
//!
//! Painted textures are the fallback that is always there; photographed
//! (scanned) materials can replace them one by one, see `docs/MATERIALI.md`.

mod carving;
pub mod chevron;
mod cubes;
mod facings;
pub mod letters;
pub mod limestone;
pub mod noise;
mod paint;
mod patchwork;
mod paving;
mod ramparts;
pub mod split;
mod sprays;
mod stains;
mod track;

pub use carving::Carving;
pub use facings::JOINTED_COURSES;
pub use sprays::{Frame, SHEET, SPRAY_MEAN, Spray};
pub use stains::{BRICKS_ACROSS, Stain};

/// How many arcs of porphyry there are side by side in the picture of
/// [`Surface::Porphyry`]: each has its crown in the middle of its share of
/// it, or a few centimetres from there.
pub const ARCS_ACROSS: u8 = cubes::arc::ARCS as u8;

/// What a face is made of. Each variant is one material of the renderer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Surface {
    /// Painted plaster (tinted per building).
    Plaster,
    /// Bare brick.
    Brick,
    /// Bare brick that takes the colour of its building: the pale, the
    /// yellow and the rosy bricks a single red scan cannot be tinted into.
    PaleBrick,
    /// New red bricks in wide pale mortar, every joint to be seen from across
    /// a square: the stair and the court of piazza sull'Acqua. It has its own
    /// two colours (a tint moves both).
    JointedBrick,
    /// Brick six centuries in the weather, half of it under lime: the walls
    /// of a castle. The geometry brings its colour, for a mean of [`MIXED`].
    OldBrick,
    /// The same where it was eaten away: the scarps.
    WornBrick,
    /// Bricks of every colour, red to nearly white, in pale mortar: walls
    /// patched for a thousand years. The geometry brings the colour here too.
    PatchedBrick,
    /// Smooth pale ashlar with fine joints: the Istrian stone of the Roman
    /// bridge and of the arches (tinted per monument).
    Ashlar,
    /// Bare sandstone two thousand years in the weather, no joints: beds
    /// the rain picked out, honeycomb pits (tinted per block).
    Sandstone,
    /// Carved white marble in one piece, no joints: fountains, pedestals,
    /// columns (tinted per monument).
    Marble,
    /// Slabs of travertine, their veins level and full of small holes: the
    /// front of a church, the ground floor of a house of the last century
    /// (tinted).
    Travertine,
    /// Plaster thrown on thick and scratched while it was wet (tinted).
    Roughcast,
    /// Dressed pale stone: monuments, trims, quays.
    Stone,
    /// Terracotta roof tiles (*coppi*).
    RoofTiles,
    /// Window glass.
    Glass,
    /// A whole casement window: frame, glazing bars and the dark panes
    /// between them. One texture is one window.
    Window,
    /// A louvred shutter leaf (the texture spans one leaf).
    Shutter,
    /// A panelled door leaf (the texture spans one leaf).
    Door,
    /// Painted or bare timber: frames, eaves, benches.
    Wood,
    /// Painted iron: lamps, railings.
    Metal,
    /// Small stone cubes.
    Sett,
    /// Large stone slabs.
    Slabs,
    /// Cubes of ten centimetres in straight rows, of stones of several
    /// colours: the bands beside the flagstones of the Corso.
    Cubes,
    /// Porphyry cubes laid in arcs side by side (*ad archi contrastanti*):
    /// the squares and the lanes of the old town.
    Porphyry,
    /// The same cubes laid the same way, their joints filled with pale
    /// mortar: where the paving was mended, or set around something.
    PorphyryPointed,
    /// Narrow grey flagstones laid herringbone, their points down the axis
    /// of the street: the paved main street of the old town.
    Flagstone,
    /// Small oblong blocks of dark porphyry in a chevron down the street,
    /// across it beside the walls: the lanes of the Borgo San Giuliano.
    Chevron,
    /// Slabs of the same grey stone, sawn smooth, in courses half a metre
    /// wide: what one walks on beside the flagstones, the head of a bridge.
    SawnSlabs,
    /// A store of grey sandstone slabs split by hand, one unlike the other,
    /// with the joints around each: taken out one by one, not laid as a
    /// sheet ([`split`]).
    SplitSlabs,
    /// Cubes of fourteen centimetres in straight rows, grey ones and pale
    /// beige ones as they came to hand.
    TwoToneCubes,
    /// Warm limestone to cut large slabs out of, one by one, with the edge a
    /// slab has along the top of its picture ([`limestone`]): not laid as a
    /// sheet.
    Limestone,
    /// Large pale granite slabs in courses: the roadway of the Roman bridge.
    Granite,
    /// River pebbles set on edge in sand (*acciottolato*).
    Pebbles,
    /// Long pale stones end to end, joints across only: kerbs, the bands
    /// drawn into a paving (tinted: white limestone, grey granite).
    Kerb,
    /// Asphalt.
    Asphalt,
    /// Gravel: paths, flat roofs.
    Gravel,
    /// The bed of a railway track: sleepers in crushed stone, laid along the
    /// line of the track, which is its middle.
    Track,
    /// Grass.
    Grass,
    /// Water.
    Water,
    /// Tree bark.
    Bark,
    /// Leaves.
    Foliage,
    /// Pale bark in plates and patches: the mottled trunk of a plane, the
    /// grey of a poplar, the red-brown plates of a pine (tinted per tree).
    PaleBark,
    /// Road paint: crossings, lines, bays (tinted: white, blue, yellow).
    Paint,
    /// Concrete cast smooth, in fields with a hairline joint between them:
    /// paths, a quay (tinted).
    Concrete,
    /// A grating, the ground dark between its bars: the steps and the paths
    /// of a park (tinted: iron gone brown with rust, or paler).
    Grating,
    /// Steel left to rust under the rain, orange and ochre: plates two
    /// metres long, one after the other.
    Corten,
    /// The ends of the branches, leaf by leaf, with nothing between the
    /// leaves: one sheet with a spray for each kind of tree ([`Spray`]).
    /// The only surface with holes ([`Self::cut_out`]).
    Fronds,
    /// What the years leave on a wall, laid over it as a film: streaks,
    /// crusts, damp, bricks of another making, one strip for each
    /// ([`Stain`]). The only surface one sees through ([`Self::is_film`]);
    /// tinted by the geometry, whose opacity says how much there is.
    Stains,
    /// White stone carved in the fifteenth century, and the coloured stones
    /// let into it: one sheet with a piece for each thing ([`Carving`]).
    /// Tinted by the geometry.
    Carving,
    /// A few centimetres of still water over a paving: one sees the stones
    /// through it, and the sky on it ([`Self::is_film`]).
    Shallows,
    /// A picture of our own painted on a wall: the whole of it, cut in
    /// [`MURAL_ROWS`] strips one under the other. A photograph's place, in
    /// `assets/materials/mural`; painted in code it is the bare ground coat.
    Mural,
    /// The letters of the signs, each to be cut out of one sheet
    /// ([`letters`]) and laid as a film on whatever carries it, in the
    /// colour the geometry gives it.
    Lettering,
    /// The same letters where they shine by night.
    LitLettering,
    /// The smooth face of a sign: enamelled sheet, plastic, lacquer (tinted
    /// per sign). One piece, without grain or joints.
    Board,
    /// The same with a lamp behind it: it shines by night.
    LitBoard,
}

/// In how many strips a painting is cut on its square picture
/// ([`Surface::Mural`]).
pub const MURAL_ROWS: u8 = 3;

impl Surface {
    /// Every surface, in a fixed order.
    pub const ALL: [Self; 55] = [
        Self::Plaster,
        Self::Brick,
        Self::PaleBrick,
        Self::JointedBrick,
        Self::OldBrick,
        Self::WornBrick,
        Self::PatchedBrick,
        Self::Ashlar,
        Self::Sandstone,
        Self::Marble,
        Self::Travertine,
        Self::Roughcast,
        Self::Stone,
        Self::RoofTiles,
        Self::Glass,
        Self::Window,
        Self::Shutter,
        Self::Door,
        Self::Wood,
        Self::Metal,
        Self::Sett,
        Self::Slabs,
        Self::Cubes,
        Self::Porphyry,
        Self::PorphyryPointed,
        Self::Flagstone,
        Self::Chevron,
        Self::SawnSlabs,
        Self::SplitSlabs,
        Self::TwoToneCubes,
        Self::Limestone,
        Self::Granite,
        Self::Pebbles,
        Self::Kerb,
        Self::Asphalt,
        Self::Gravel,
        Self::Track,
        Self::Grass,
        Self::Water,
        Self::Bark,
        Self::Foliage,
        Self::PaleBark,
        Self::Paint,
        Self::Concrete,
        Self::Grating,
        Self::Corten,
        Self::Fronds,
        Self::Stains,
        Self::Carving,
        Self::Shallows,
        Self::Mural,
        Self::Lettering,
        Self::LitLettering,
        Self::Board,
        Self::LitBoard,
    ];

    /// Whether the colour comes with each wall, roof, door or post: the
    /// texture is kept pale ([`PALE`]) and only adds the grain, the geometry
    /// brings the colour.
    pub fn coloured_by_geometry(self) -> bool {
        matches!(
            self,
            Self::Plaster
                | Self::PaleBrick
                | Self::OldBrick
                | Self::WornBrick
                | Self::PatchedBrick
                | Self::Ashlar
                | Self::Sandstone
                | Self::Marble
                | Self::Travertine
                | Self::Roughcast
                | Self::Wood
                | Self::Metal
                | Self::RoofTiles
                | Self::PaleBark
                | Self::Kerb
                | Self::Paint
                | Self::Concrete
                | Self::Lettering
                | Self::LitLettering
                | Self::Board
                | Self::LitBoard
        )
    }

    /// Whether the picture has holes: the renderer draws only the points
    /// whose opacity is at least [`CUT`], from both sides.
    pub fn cut_out(self) -> bool {
        self == Self::Fronds
    }

    /// Whether it is a film over something else: the renderer mixes it with
    /// what is behind by its opacity (that of the picture times that of the
    /// geometry), after everything solid, and it casts no shadow.
    pub fn is_film(self) -> bool {
        matches!(
            self,
            Self::Stains | Self::Shallows | Self::Lettering | Self::LitLettering
        )
    }

    /// Whether it is one piece and nothing of it comes twice: a letter, the
    /// face of a sign. A renderer that shifts pictures about, so that a wall
    /// does not repeat itself, leaves these alone.
    pub fn is_a_sign(self) -> bool {
        matches!(
            self,
            Self::Lettering | Self::LitLettering | Self::Board | Self::LitBoard
        )
    }

    /// Whether it shines by night with the colour it has by day.
    pub fn is_lit(self) -> bool {
        matches!(self, Self::LitLettering | Self::LitBoard)
    }

    /// The surface whose pictures it is drawn with: its own, but for what is
    /// lit, which looks by day like the same thing without a lamp. Nobody
    /// needs to carry the same pictures twice.
    #[must_use]
    pub fn pictured_as(self) -> Self {
        match self {
            Self::LitLettering => Self::Lettering,
            Self::LitBoard => Self::Board,
            _ => self,
        }
    }

    /// The lightest colour the geometry may give it. White is 1, but a picture
    /// that is darker than what it shows ([`MIXED`]) is tinted lighter than
    /// white, or no wall of it would ever be as light as in the sun.
    pub fn lightest(self) -> f32 {
        if matches!(self, Self::OldBrick | Self::WornBrick | Self::PatchedBrick) {
            1.0 / MIXED
        } else if matches!(self, Self::Marble | Self::JointedBrick) {
            // Istrian stone washed by the rain, in the sun, is whiter than the
            // average of its picture; and so is a wall of bricks where the
            // salt came out.
            1.25
        } else {
            1.0
        }
    }

    /// How many metres one repetition of the texture covers. Textures are
    /// painted for this size (24 courses of brick in 1.56 m, and so on) and
    /// geometry is mapped with it.
    pub fn tile_metres(self) -> f32 {
        match self {
            Self::Plaster | Self::Slabs | Self::Grass | Self::Gravel => 3.0,
            Self::Track => track::SIDE,
            Self::Brick | Self::PaleBrick => 1.56,
            Self::JointedBrick => facings::JOINTED,
            Self::OldBrick | Self::WornBrick | Self::PatchedBrick => ramparts::SIDE,
            Self::Stone | Self::Ashlar | Self::Marble => 2.4,
            Self::RoofTiles | Self::Sett | Self::Foliage | Self::Paint | Self::Corten => 2.0,
            Self::Asphalt | Self::Water | Self::Shallows | Self::Kerb | Self::Concrete => 4.0,
            // Four arcs of porphyry; five courses of granite; a street of
            // flagstones from its axis to beyond its edge, and back.
            Self::Porphyry | Self::PorphyryPointed => cubes::arc::SIDE / 1000.0,
            Self::Granite => 4.8,
            Self::Flagstone => paving::HERRINGBONE.0 / 1000.0,
            Self::Chevron => chevron::TILE / 1000.0,
            // Thirty rows of the larger cubes; a dozen courses of slabs.
            Self::SawnSlabs | Self::Cubes | Self::TwoToneCubes => 4.2,
            Self::SplitSlabs => split::SIDE / 1000.0,
            Self::Limestone => limestone::SIDE,
            Self::Travertine => facings::TRAVERTINE,
            Self::Roughcast => facings::ROUGHCAST,
            Self::Pebbles | Self::Sandstone => 1.8,
            Self::Stains => stains::SIDE,
            Self::Carving => carving::SIDE,
            Self::Wood
            | Self::Bark
            | Self::PaleBark
            | Self::Metal
            | Self::Glass
            | Self::Grating => 1.2,
            // One leaf (or one whole window, or a whole sheet), corner to corner.
            Self::Window
            | Self::Shutter
            | Self::Door
            | Self::Fronds
            | Self::Mural
            | Self::Lettering
            | Self::LitLettering
            | Self::Board
            | Self::LitBoard => 1.0,
        }
    }

    /// A short lower-case name: for folders, files and messages.
    pub fn slug(self) -> &'static str {
        match self {
            Self::Plaster => "plaster",
            Self::Brick => "brick",
            Self::Mural => "mural",
            Self::PaleBrick => "pale_brick",
            Self::JointedBrick => "jointed_brick",
            Self::OldBrick => "old_brick",
            Self::WornBrick => "worn_brick",
            Self::PatchedBrick => "patched_brick",
            Self::Ashlar => "ashlar",
            Self::Sandstone => "sandstone",
            Self::Marble => "marble",
            Self::Travertine => "travertine",
            Self::Roughcast => "roughcast",
            Self::Stone => "stone",
            Self::RoofTiles => "roof_tiles",
            Self::Glass => "glass",
            Self::Window => "window",
            Self::Shutter => "shutter",
            Self::Door => "door",
            Self::Wood => "wood",
            Self::Metal => "metal",
            Self::Sett => "sett",
            Self::Slabs => "slabs",
            Self::Cubes => "cubes",
            Self::Porphyry => "porphyry",
            Self::PorphyryPointed => "porphyry_pointed",
            Self::Flagstone => "flagstone",
            Self::Chevron => "chevron",
            Self::SawnSlabs => "sawn_slabs",
            Self::SplitSlabs => "split_slabs",
            Self::TwoToneCubes => "two_tone_cubes",
            Self::Limestone => "limestone",
            Self::Granite => "granite",
            Self::Pebbles => "pebbles",
            Self::Kerb => "kerb",
            Self::Asphalt => "asphalt",
            Self::Gravel => "gravel",
            Self::Track => "track",
            Self::Grass => "grass",
            Self::Water => "water",
            Self::Bark => "bark",
            Self::Foliage => "foliage",
            Self::PaleBark => "pale_bark",
            Self::Paint => "paint",
            Self::Concrete => "concrete",
            Self::Grating => "grating",
            Self::Corten => "corten",
            Self::Fronds => "fronds",
            Self::Stains => "stains",
            Self::Carving => "carving",
            Self::Shallows => "shallows",
            Self::Lettering => "lettering",
            Self::LitLettering => "lit_lettering",
            Self::Board => "board",
            Self::LitBoard => "lit_board",
        }
    }
}

/// What one point of a material looks like, as the painters describe it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Texel {
    /// Relief, 0 (deepest) to 1 (highest).
    pub height: f32,
    /// Linear red, green, blue.
    pub colour: [f32; 3],
    /// 0 = mirror, 1 = chalk.
    pub roughness: f32,
}

/// The three images of a material, square, `size` pixels a side, four bytes
/// per pixel, rows from the top.
#[derive(Debug, Clone, PartialEq)]
pub struct Texture {
    /// Pixels per side (a power of two).
    pub size: u32,
    /// How many metres one repetition covers. Geometry is mapped for
    /// [`Surface::tile_metres`]; a renderer scales by the ratio of the two.
    pub tile_metres: f32,
    /// Colour, sRGB; the fourth byte is how opaque the point is (all of it,
    /// but for the surface with holes, [`Surface::cut_out`], and for the
    /// films, [`Surface::is_film`]).
    pub albedo: Vec<u8>,
    /// Normal map, OpenGL convention (green = up in the image).
    pub normal: Vec<u8>,
    /// Red = shading in crevices (1 = none), green = roughness, blue = metalness.
    pub orm: Vec<u8>,
}

/// How an image is to be averaged when it is made smaller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    /// sRGB colours: averaged as light, not as numbers.
    Colour,
    /// Directions: averaged and brought back to length one.
    Normal,
    /// Plain numbers.
    Data,
    /// sRGB colours with holes between them: as [`Self::Colour`], and every
    /// smaller copy keeps as much leaf as the picture has, square by square
    /// of the sheet. Plain averages would eat the thin needles away: a pine
    /// would be bare from fifty metres.
    CutOut,
}

fn to_srgb(linear: f32) -> u8 {
    let linear = linear.clamp(0.0, 1.0);
    let encoded = if linear <= 0.003_130_8 {
        linear * 12.92
    } else {
        1.055 * linear.powf(1.0 / 2.4) - 0.055
    };
    (encoded * 255.0 + 0.5) as u8
}

fn to_linear(encoded: u8) -> f32 {
    let value = f32::from(encoded) / 255.0;
    if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

/// The opacity a surface with holes is cut at: less is nothing, more is leaf.
pub const CUT: f32 = 0.5;

/// The mean lightness (linear light) that the textures of the surfaces
/// coloured by the geometry are brought to: pale, so that the colour given
/// to a wall or to a roof shows nearly as it is.
pub const PALE: f32 = 0.84;

/// The same for brickwork whose bricks are as different as white and black:
/// half way, or the palest would all be cut at white. Whoever gives such a
/// wall its colour divides it by this.
pub const MIXED: f32 = 0.6;

/// Takes the colour out of some linear colours and leaves their grain:
/// every channel is scaled so that its mean is `level`.
fn made_pale(texels: &mut [Texel], level: f32) {
    let count = texels.len().max(1) as f32;
    let mut means = [0.0_f32; 3];
    for texel in texels.iter() {
        for (mean, channel) in means.iter_mut().zip(texel.colour) {
            *mean += channel / count;
        }
    }
    let gains = means.map(|mean| if mean > 1e-4 { level / mean } else { 1.0 });
    for texel in texels {
        for (channel, gain) in texel.colour.iter_mut().zip(gains) {
            *channel *= gain;
        }
    }
}

/// How much of the paving under it still water hides, from 0 to 255: read
/// on a photograph of the basin before Castel Sismondo, where the joints of
/// the slabs show at five metres.
const SHALLOW: u8 = 112;

/// How opaque a painted sheet is, from 0 to 255.
fn veil(surface: Surface) -> u8 {
    match surface {
        Surface::Shallows => SHALLOW,
        _ => 255,
    }
}

/// What some materials still want once every point is painted.
fn finished(surface: Surface, texels: &mut [Texel], side: usize) {
    // Tiles are painted in their own terracotta, then left pale like their
    // photograph is: each roof brings its own colour. So does road paint.
    match surface {
        Surface::RoofTiles | Surface::Paint | Surface::Travertine | Surface::Roughcast => {
            made_pale(texels, PALE);
        }
        Surface::OldBrick | Surface::WornBrick | Surface::PatchedBrick => {
            made_pale(texels, MIXED);
        }
        _ => {}
    }
    if surface == Surface::Carving {
        carving::settle(texels, side);
    }
}

/// Paints a material at the given size (rounded up to a power of two
/// between 16 and 4096).
pub fn paint(surface: Surface, size: u32) -> Texture {
    let size = size.clamp(16, 4096).next_power_of_two();
    let side = size as usize;
    let Some((painter, relief_mm)) = paint::recipe(surface) else {
        return match surface {
            Surface::Stains => stains::paint(size),
            Surface::Lettering | Surface::LitLettering => letters::paint(size),
            _ => sprays::paint(size),
        };
    };

    // The painters are independent point by point: one band of rows per core.
    let mut texels = vec![
        Texel {
            height: 0.0,
            colour: [0.0; 3],
            roughness: 1.0
        };
        side * side
    ];
    let threads = std::thread::available_parallelism()
        .map_or(1, usize::from)
        .min(side);
    let band = side.div_ceil(threads) * side;
    std::thread::scope(|scope| {
        for (index, rows) in texels.chunks_mut(band).enumerate() {
            scope.spawn(move || {
                let first = index * band;
                for (offset, texel) in rows.iter_mut().enumerate() {
                    let (x, y) = ((first + offset) % side, (first + offset) / side);
                    *texel = painter(
                        (x as f32 + 0.5) / side as f32,
                        (y as f32 + 0.5) / side as f32,
                    );
                }
            });
        }
    });

    finished(surface, &mut texels, side);

    // Relief of one texel step: how steep a height difference of 1 is.
    let steepness = relief_mm / 1000.0 / (surface.tile_metres() / side as f32);
    let height = |x: usize, y: usize| texels[(y % side) * side + x % side].height;
    // A blurred copy of the relief: points below their surroundings are in shade.
    let reach = (side / 96).max(1);
    let mut blurred = vec![0.0_f32; side * side];
    let mut pass = vec![0.0_f32; side * side];
    for y in 0..side {
        for x in 0..side {
            pass[y * side + x] = (0..=2 * reach)
                .map(|k| height(x + side + k - reach, y))
                .sum::<f32>()
                / (2 * reach + 1) as f32;
        }
    }
    for y in 0..side {
        for x in 0..side {
            blurred[y * side + x] = (0..=2 * reach)
                .map(|k| pass[((y + side + k - reach) % side) * side + x])
                .sum::<f32>()
                / (2 * reach + 1) as f32;
        }
    }
    let veil = veil(surface);
    let shading = (relief_mm / 4.0).clamp(0.15, 1.2);

    let mut texture = Texture {
        size,
        tile_metres: surface.tile_metres(),
        albedo: Vec::with_capacity(side * side * 4),
        normal: Vec::with_capacity(side * side * 4),
        orm: Vec::with_capacity(side * side * 4),
    };
    for y in 0..side {
        for x in 0..side {
            let texel = texels[y * side + x];
            texture.albedo.extend([
                to_srgb(texel.colour[0]),
                to_srgb(texel.colour[1]),
                to_srgb(texel.colour[2]),
                veil,
            ]);
            let across = (height(x + 1, y) - height(x + side - 1, y)) * 0.5 * steepness;
            let down = (height(x, y + 1) - height(x, y + side - 1)) * 0.5 * steepness;
            // Up in the image is where y shrinks.
            let length = (across * across + down * down + 1.0).sqrt();
            let pack = |value: f32| ((value / length * 0.5 + 0.5) * 255.0 + 0.5) as u8;
            texture
                .normal
                .extend([pack(-across), pack(down), pack(1.0), 255]);
            let shade =
                1.0 - ((blurred[y * side + x] - texel.height) * 1.6 * shading).clamp(0.0, 0.7);
            texture.orm.extend([
                (shade * 255.0 + 0.5) as u8,
                (texel.roughness.clamp(0.02, 1.0) * 255.0 + 0.5) as u8,
                0,
                255,
            ]);
        }
    }
    texture
}

/// An image followed by all its smaller copies, each half the size of the
/// one before, down to one pixel. Without them a texture seen from afar
/// sparkles and crawls.
pub fn with_mips(image: &[u8], size: u32, channel: Channel) -> Vec<u8> {
    let mut all = image.to_vec();
    let (mut from, mut side) = (0, size as usize);
    while side > 1 {
        let half = side / 2;
        let mut smaller = Vec::with_capacity(half * half * 4);
        for y in 0..half {
            for x in 0..half {
                let pixel = |dx: usize, dy: usize| {
                    let at = from + ((2 * y + dy) * side + 2 * x + dx) * 4;
                    [all[at], all[at + 1], all[at + 2], all[at + 3]]
                };
                let four = [pixel(0, 0), pixel(1, 0), pixel(0, 1), pixel(1, 1)];
                let mean = |decode: fn(u8) -> f32, channel: usize| {
                    four.iter().map(|p| decode(p[channel])).sum::<f32>() / 4.0
                };
                let plain = |value: u8| f32::from(value) / 255.0;
                let byte = |value: f32| (value.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                let alpha = byte(mean(plain, 3));
                match channel {
                    Channel::Colour | Channel::CutOut => smaller.extend([
                        to_srgb(mean(to_linear, 0)),
                        to_srgb(mean(to_linear, 1)),
                        to_srgb(mean(to_linear, 2)),
                        alpha,
                    ]),
                    Channel::Data => smaller.extend([
                        byte(mean(plain, 0)),
                        byte(mean(plain, 1)),
                        byte(mean(plain, 2)),
                        alpha,
                    ]),
                    Channel::Normal => {
                        let signed = |value: u8| f32::from(value) / 127.5 - 1.0;
                        let (x, y, z) = (mean(signed, 0), mean(signed, 1), mean(signed, 2));
                        let length = (x * x + y * y + z * z).sqrt().max(1e-6);
                        smaller.extend([
                            byte(x / length * 0.5 + 0.5),
                            byte(y / length * 0.5 + 0.5),
                            byte(z / length * 0.5 + 0.5),
                            alpha,
                        ]);
                    }
                }
            }
        }
        from = all.len();
        all.extend(smaller);
        side = half;
    }
    if channel == Channel::CutOut {
        keep_the_leaves(&mut all, size as usize);
    }
    all
}

/// Raises or lowers the opacity of the smaller copies of a picture with
/// holes until each square of the sheet shows as much leaf at [`CUT`] as in
/// the picture itself.
fn keep_the_leaves(chain: &mut [u8], size: usize) {
    let sheet = SHEET as usize;
    let (mut from, mut side) = (0, size);
    let mut wanted = vec![0.0_f32; sheet * sheet];
    while side >= sheet {
        let square = side / sheet;
        for (number, wanted) in wanted.iter_mut().enumerate() {
            let (left, top) = (number % sheet * square, number / sheet * square);
            let place = |index: usize| {
                let (x, y) = (left + index % square, top + index / square);
                from + (y * side + x) * 4 + 3
            };
            let mut found: Vec<u8> = (0..square * square).map(|i| chain[place(i)]).collect();
            let edge = CUT * 255.0;
            if side == size {
                let leaf = found.iter().filter(|alpha| f32::from(**alpha) >= edge);
                *wanted = leaf.count() as f32 / found.len() as f32;
                continue;
            }
            // The opacity that as many points as wanted reach becomes the cut.
            found.sort_unstable_by(|a, b| b.cmp(a));
            let last = (*wanted * found.len() as f32).round() as usize;
            let reached = found.get(last.saturating_sub(1)).copied().unwrap_or(0);
            if last == 0 || reached == 0 {
                continue;
            }
            let gain = edge / f32::from(reached);
            for index in 0..square * square {
                let at = place(index);
                chain[at] = (f32::from(chain[at]) * gain + 0.5).min(255.0) as u8;
            }
        }
        from += side * side * 4;
        side /= 2;
    }
}

/// How many images [`with_mips`] produces for a size.
pub fn mip_count(size: u32) -> u32 {
    size.max(1).ilog2() + 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_material_is_painted_and_no_two_are_alike() {
        let mut seen: Vec<Vec<u8>> = Vec::new();
        for surface in Surface::ALL {
            let texture = paint(surface, 64);
            if surface.is_lit() {
                assert_eq!(texture, paint(surface.pictured_as(), 64), "{surface:?}");
                continue;
            }
            assert_eq!(texture.size, 64);
            for image in [&texture.albedo, &texture.normal, &texture.orm] {
                assert_eq!(image.len(), 64 * 64 * 4, "{surface:?}");
            }
            // Normals have length one and point out of the surface.
            for pixel in texture.normal.as_chunks::<4>().0 {
                let [x, y, z] = [0, 1, 2].map(|i| f32::from(pixel[i]) / 127.5 - 1.0);
                assert!(
                    z > 0.2 && ((x * x + y * y + z * z).sqrt() - 1.0).abs() < 0.03,
                    "{surface:?}"
                );
            }
            assert!(
                texture
                    .orm
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .all(|pixel| pixel[1] >= 5 && pixel[2] == 0)
            );
            assert!(
                !seen.contains(&texture.albedo),
                "{surface:?} looks like another material"
            );
            assert_eq!(surface.pictured_as(), surface);
            seen.push(texture.albedo);
        }
    }

    #[test]
    fn painting_is_repeatable_and_sizes_are_powers_of_two() {
        assert_eq!(paint(Surface::Brick, 32), paint(Surface::Brick, 32));
        assert_eq!(paint(Surface::Brick, 100).size, 128);
        assert_eq!(paint(Surface::Brick, 1).size, 16);
    }

    #[test]
    fn tiling_materials_have_no_seam() {
        // The last column continues into the first as smoothly as anywhere else.
        for surface in [
            Surface::Plaster,
            Surface::Brick,
            Surface::Stone,
            Surface::RoofTiles,
            Surface::Sett,
            Surface::Slabs,
            Surface::Cubes,
            Surface::Porphyry,
            Surface::PorphyryPointed,
            Surface::Flagstone,
            Surface::Chevron,
            Surface::SawnSlabs,
            Surface::SplitSlabs,
            Surface::TwoToneCubes,
            Surface::Limestone,
            Surface::Granite,
            Surface::Pebbles,
            Surface::Kerb,
            Surface::Asphalt,
            Surface::Grass,
            Surface::Concrete,
            Surface::Grating,
        ] {
            let texture = paint(surface, 128);
            let step = |x0: usize, x1: usize| -> f32 {
                (0..128)
                    .map(|y| {
                        (0..3)
                            .map(|c| {
                                (f32::from(texture.albedo[(y * 128 + x0) * 4 + c])
                                    - f32::from(texture.albedo[(y * 128 + x1) * 4 + c]))
                                .abs()
                            })
                            .sum::<f32>()
                    })
                    .sum::<f32>()
                    / 128.0
            };
            let seam = step(127, 0);
            let steps: Vec<f32> = (0..127).map(|x| step(x, x + 1)).collect();
            let usual = steps.iter().sum::<f32>() / 127.0;
            // Where joints line up (bricks, slabs) a column can differ a lot
            // from the next: the seam may be such a column, but no worse.
            let sharpest = steps.iter().copied().fold(0.0, f32::max);
            assert!(
                seam < usual * 2.5 + 2.0 || seam <= sharpest * 1.2,
                "{surface:?}: {seam} at the seam, {usual} on average, {sharpest} at most"
            );
        }
    }

    #[test]
    fn smaller_copies_average_light_and_keep_normals_whole() {
        // A black and white checker averages to middle grey *light*: 188 in sRGB, not 128.
        let checker: Vec<u8> = (0..16)
            .flat_map(|i| {
                if (i % 4 + i / 4) % 2 == 0 {
                    [255, 255, 255, 255]
                } else {
                    [0, 0, 0, 255]
                }
            })
            .collect();
        let chain = with_mips(&checker, 4, Channel::Colour);
        assert_eq!(chain.len(), (16 + 4 + 1) * 4);
        assert_eq!(mip_count(4), 3);
        assert!(
            (i32::from(chain[16 * 4]) - 188).abs() <= 1,
            "{}",
            chain[16 * 4]
        );
        assert_eq!(with_mips(&checker, 4, Channel::Data)[16 * 4], 128);
        // Two normals leaning opposite ways average to straight up.
        let leaning: Vec<u8> = [
            [200, 128, 220, 255],
            [56, 128, 220, 255],
            [200, 128, 220, 255],
            [56, 128, 220, 255],
        ]
        .concat();
        let top = &with_mips(&leaning, 2, Channel::Normal)[16..20];
        assert!(
            (i32::from(top[0]) - 128).abs() <= 1 && top[2] >= 254,
            "{top:?}"
        );
    }
}
