//! An old stone bridge on arches.
//!
//! Without a survey its arches are all alike, as many as the map says.
//! With one (`rimini_domain::bridge`) every arch has its own width and
//! height, the piers are turned to the stream, and what is carved on the
//! bridge is built in relief: the ring of stones around each arch with its
//! keystone, the aedicules on the piers, the cornice on its brackets, the
//! parapets with their rounded top and the raised slabs of the
//! inscription, the walkways at their foot, the cutwaters in the stream.
//!
//! The bridge is described in a frame of its own — `x` along it, `y` up
//! from the roadway, `z` across, towards the left of who walks along `x` —
//! and built with its roadway at height zero: who calls lifts every corner
//! to the ground under it.

use core::f32::consts::PI;

use glam::Vec3;
use rimini_domain::bridge::{Aedicule, BridgeSurvey, Cornice, Cutwater, Ruin};
use rimini_domain::city::ArchBridge;
use rimini_domain::matter::Matter;
use rimini_domain::rng::DetRng;

use crate::mesh::{Chunk, MeshBuffer, Surface, Tint, shade};
use crate::monuments::{Frame, facing};
use crate::rough::{Rough, roughened};

/// The colours of the stone of a bridge, part by part.
struct Palette {
    /// The walls and what is carved on them.
    stone: Tint,
    /// The parapets, and what stands under the open sky.
    parapet: Tint,
    /// The upper face of the cornice.
    ledge: Tint,
    /// The inside of the arches.
    vault: Tint,
    /// The foot of the piers, where the water comes and goes.
    foot: Tint,
    /// The cutwaters.
    cutwater: Tint,
    /// The walkways and their kerbs.
    walkway: Tint,
    /// The mortar and rubble behind a broken slab.
    rubble: Tint,
    /// What is left of a cutwater: near the water, in its middle, at its top.
    heap: [Tint; 3],
}

/// Istrian stone two thousand years in the weather, read on photographs of
/// the bridge as it stands today (docs/CREDITI.md) against captures of the
/// page: cream walls, greyer parapets with black crusts, lichen on the
/// cornice, ochre vaults, the green-black foot of the piers, cutwaters that
/// lost their stone and show their brick.
const WEATHERED: Palette = Palette {
    stone: [1.0, 0.9, 0.73, 1.0],
    parapet: [0.86, 0.77, 0.64, 1.0],
    ledge: [0.25, 0.2, 0.12, 1.0],
    vault: [0.36, 0.31, 0.24, 1.0],
    foot: [0.085, 0.065, 0.02, 1.0],
    cutwater: [0.36, 0.2, 0.11, 1.0],
    walkway: [0.42, 0.37, 0.29, 1.0],
    rubble: [0.16, 0.135, 0.105, 1.0],
    heap: [
        [0.95, 0.84, 0.66, 1.0],
        [0.62, 0.52, 0.42, 1.0],
        [0.85, 0.68, 0.36, 1.0],
    ],
};
/// The stone of a bridge nobody looked at: one colour, a shade darker in
/// the arches.
const PLAIN: Palette = Palette {
    stone: PLAIN_STONE,
    parapet: PLAIN_STONE,
    ledge: PLAIN_STONE,
    vault: [0.837, 0.828, 0.792, 1.0],
    foot: PLAIN_STONE,
    cutwater: PLAIN_STONE,
    walkway: PLAIN_STONE,
    rubble: PLAIN_STONE,
    heap: [PLAIN_STONE; 3],
};
const PLAIN_STONE: Tint = [0.93, 0.92, 0.88, 1.0];
/// How far above the water the foot of a pier is dark with weed: what the
/// tide and the waves reach, by eye on the photographs.
const WEED: f32 = 0.6;
/// How much of its paleness a slab of a parapet has kept where nobody
/// looked: from the least to the most.
const CRUST: (f32, f32) = (0.45, 1.0);
/// How much two slabs side by side, or two stones of the ring of an arch,
/// differ: a share of their colour.
const UNEVEN: f32 = 0.14;
/// The granite slabs of a roadway between walkways: grey, worn dull.
const ROADWAY: Tint = [0.32, 0.32, 0.3, 1.0];
/// How far below the cornice of a weathered bridge its wall is streaked
/// with what the rain washes down, and how dark: from the most to the least.
const STREAKS: (f32, (f32, f32)) = (0.35, (0.4, 0.8));
/// The roadway of a bridge nobody measured.
const PLAIN_ROADWAY: Tint = [0.92, 0.9, 0.86, 1.0];
/// Straight pieces an arch is made of.
const SEGMENTS: usize = 20;
/// Thickness and height of the parapets of a bridge nobody measured.
const PARAPET: (f32, f32) = rimini_domain::stops::STONE_PARAPET;
/// Along the bridge nothing is longer than this: every piece follows the
/// ground under it, which is not a straight line from bank to bank.
const STRETCH: f32 = 2.0;
/// How far the ring of an arch and its keystone stand out of the wall.
const RING: (f32, f32) = (0.06, 0.14);
/// Half the width of a keystone.
const KEYSTONE: f32 = 0.32;
/// How far the foot of a pier comes out of the wall, under its aedicule.
const PLINTH: f32 = 0.45;

/// What a bridge is built of. A measured one is of smooth white ashlar with
/// hairline joints, tinted warm: the scanned stone is a beige rustication
/// that buries every relief. Any other is of the stone of the quays.
fn masonry(measured: bool) -> Surface {
    if measured {
        Surface::Ashlar
    } else {
        Surface::Stone
    }
}

/// One arch on the axis of the bridge: where it opens, the height of its
/// springing and how far it rises from there.
#[derive(Debug, Clone, Copy)]
struct Span {
    start: f32,
    end: f32,
    springing: f32,
    rise: f32,
}

impl Span {
    fn middle(&self) -> f32 {
        f32::midpoint(self.start, self.end)
    }

    /// The curve of the arch from its left foot to its right one, and at
    /// each point the way out of the arch.
    fn curve(&self) -> Vec<((f32, f32), (f32, f32))> {
        let half = (self.end - self.start) * 0.5;
        (0..=SEGMENTS)
            .map(|step| {
                let (sin, cos) = (PI - step as f32 * PI / SEGMENTS as f32).sin_cos();
                let out = glam::Vec2::new(cos / half, sin / self.rise).normalize_or_zero();
                (
                    (self.middle() + half * cos, self.springing + self.rise * sin),
                    (out.x, out.y),
                )
            })
            .collect()
    }
}

/// The measures of the body of a bridge.
struct Body<'a> {
    frame: Frame,
    length: f32,
    /// Half the width between the parapets.
    half: f32,
    /// From the axis to the outer face of a parapet: the wall is flush.
    outer: f32,
    /// How far below the roadway the piers go.
    low: f32,
    /// How far along the bridge a pier moves for each metre to the left.
    shear: f32,
    spans: Vec<Span>,
    survey: Option<&'a BridgeSurvey>,
    palette: &'static Palette,
    /// Up to where the piers are dark with weed.
    weed: f32,
    /// What tells the slabs of its parapets apart.
    seed: u64,
}

impl Body<'_> {
    /// A height cut where the weed ends: what is below it and what is
    /// above, each with its colour.
    fn stained(&self, from: f32, to: f32, tint: Tint) -> Vec<((f32, f32), Tint)> {
        let weed = self.weed.clamp(from, to);
        [((from, weed), self.palette.foot), ((weed, to), tint)]
            .into_iter()
            .filter(|((low, high), _)| high - low > 1e-3)
            .collect()
    }

    /// The colour of something at a height of its own.
    fn at_height(&self, height: f32, tint: Tint) -> Tint {
        if height < self.weed {
            self.palette.foot
        } else {
            tint
        }
    }
}

/// One of the two faces of a bridge: the left one (`side` 1) or the right.
struct Face<'a> {
    body: &'a Body<'a>,
    side: f32,
}

impl Face<'_> {
    /// How far the arches are moved along the bridge on this face.
    fn slide(&self) -> f32 {
        self.body.shear * self.side * self.body.outer
    }

    /// A flat convex piece of the wall, `out` metres in front of it.
    fn wall(&self, mesh: &mut MeshBuffer, out: f32, outline: &[(f32, f32)], tint: Tint) {
        let z = self.side * (self.body.outer + out);
        self.body.frame.upright(mesh, self.side, z, outline, tint);
    }

    /// A block standing `out` metres out of the wall: its front, its two
    /// ends, its top and its underside.
    fn block(&self, mesh: &mut MeshBuffer, x: (f32, f32), y: (f32, f32), out: f32, tint: Tint) {
        self.ledge(mesh, x, y, out, [tint, tint]);
    }

    /// The same, with the colour of its top beside that of the rest.
    fn ledge(
        &self,
        mesh: &mut MeshBuffer,
        x: (f32, f32),
        y: (f32, f32),
        out: f32,
        [tint, top]: [Tint; 2],
    ) {
        let frame = &self.body.frame;
        let (back, front) = (
            self.side * self.body.outer,
            self.side * (self.body.outer + out),
        );
        self.wall(
            mesh,
            out,
            &[(x.0, y.0), (x.1, y.0), (x.1, y.1), (x.0, y.1)],
            tint,
        );
        for (at, toward) in [(x.0, -frame.x), (x.1, frame.x)] {
            let corners = [
                frame.at(at, y.0, back),
                frame.at(at, y.0, front),
                frame.at(at, y.1, front),
                frame.at(at, y.1, back),
            ];
            Frame::panel(mesh, corners, toward, frame.z, shade(tint, 0.92));
        }
        for (at, toward, tint) in [(y.0, -Vec3::Y, shade(tint, 0.8)), (y.1, Vec3::Y, top)] {
            let corners = [
                frame.at(x.0, at, back),
                frame.at(x.1, at, back),
                frame.at(x.1, at, front),
                frame.at(x.0, at, front),
            ];
            Frame::panel(mesh, corners, toward, frame.x, tint);
        }
    }
}

/// Where to cut a piece that runs along the bridge from `from` to `to`.
fn stretches(from: f32, to: f32) -> Vec<(f32, f32)> {
    let pieces = ((to - from) / STRETCH).ceil().max(1.0) as usize;
    (0..pieces)
        .map(|piece| {
            let at = |step: usize| from + (to - from) * step as f32 / pieces as f32;
            (at(piece), at(piece + 1))
        })
        .collect()
}

/// The arches of a bridge nobody measured: all alike, as high as the water
/// allows.
fn plain_spans(bridge: &ArchBridge, length: f32, drop: f32) -> Vec<Span> {
    let count = f32::from(bridge.arches());
    let pier = (length / count * 0.22).clamp(0.9, 2.8);
    let span = length / count - pier;
    (0..bridge.arches())
        .map(|index| {
            let start = pier * 0.5 + f32::from(index) * (span + pier);
            Span {
                start,
                end: start + span,
                springing: -drop + 0.05,
                rise: (span * 0.5).min(drop - 0.45).max(0.2),
            }
        })
        .collect()
}

/// Builds a stone bridge on arches, its roadway at height zero. `drop` is
/// how far below the roadway the water lies, `bottom` how far below it the
/// piers go (below the water).
pub(crate) fn bridge(bridge: &ArchBridge, drop: f32, bottom: f32, chunk: &mut Chunk) {
    let length = bridge.from().distance(bridge.to());
    let survey = bridge.survey();
    let spans = match survey {
        Some(survey) => survey
            .openings()
            .iter()
            .map(|opening| Span {
                start: opening.start,
                end: opening.end,
                springing: -opening.springing(),
                rise: opening.rise,
            })
            .collect(),
        None => plain_spans(bridge, length, drop),
    };
    let half = bridge.width() * 0.5;
    let thickness = survey.map_or(PARAPET.0, |survey| survey.parapet().thickness);
    let body = Body {
        frame: Frame::new(bridge.from(), (bridge.to() - bridge.from()) / length),
        length,
        half,
        outer: half + thickness,
        low: -bottom,
        shear: survey.map_or(0.0, BridgeSurvey::shear),
        spans,
        survey,
        palette: if survey.is_some() { &WEATHERED } else { &PLAIN },
        weed: if survey.is_some() {
            WEED - drop
        } else {
            -bottom
        },
        seed: bridge.id().0,
    };
    let stone = chunk.surface(masonry(survey.is_some()));
    for side in [-1.0, 1.0] {
        let face = Face { body: &body, side };
        walls(&face, stone);
        parapet(&face, stone);
        if let Some(survey) = survey {
            carvings(&face, survey, stone);
        }
    }
    for span in &body.spans {
        vault(&body, span, stone);
    }
    // What is left of the cutwaters: pebbles and broken stone in mortar.
    if let Some(survey) = survey {
        let core = chunk.made_of(Surface::Pebbles, Matter::Stone);
        for side in [-1.0, 1.0] {
            heaps(&Face { body: &body, side }, survey, core);
        }
    }
    roadway(&body, chunk);
}

/// The wall of one face: the piers from the bed of the river to the
/// roadway, and over each arch what is between it and the roadway.
fn walls(face: &Face, mesh: &mut MeshBuffer) {
    let (low, length, slide) = (face.body.low, face.body.length, face.slide());
    let stone = face.body.palette.stone;
    let tint = if face.body.survey.is_some() {
        shade(stone, 0.95)
    } else {
        stone
    };
    let pier = |mesh: &mut MeshBuffer, (from, to): (f32, f32), low: f32| {
        for ((low, high), tint) in face.body.stained(low, 0.0, tint) {
            let outline = [(from, low), (to, low), (to, high), (from, high)];
            face.wall(mesh, 0.0, &outline, tint);
        }
    };
    let mut from = 0.0;
    for span in &face.body.spans {
        let (start, end) = (span.start + slide, span.end + slide);
        pier(mesh, (from, start), low);
        let curve = span.curve();
        for pair in curve.windows(2) {
            let ((x0, y0), (x1, y1)) = (pair[0].0, pair[1].0);
            let (x0, x1) = (x0 + slide, x1 + slide);
            // Beside the foot of an arch the wall is dark with weed too.
            let weed = face.body.weed;
            if y0.max(y1) < weed {
                let outline = [(x0, y0), (x1, y1), (x1, weed), (x0, weed)];
                face.wall(mesh, 0.0, &outline, face.body.palette.foot);
                pier(mesh, (x0, x1), weed);
            } else {
                let outline = [(x0, y0), (x1, y1), (x1, 0.0), (x0, 0.0)];
                face.wall(mesh, 0.0, &outline, tint);
            }
        }
        from = end;
    }
    pier(mesh, (from, length), low);
}

/// The inside of an arch, from one face to the other: the two jambs below
/// the springing and the vault, turned as the piers are.
fn vault(body: &Body, span: &Span, mesh: &mut MeshBuffer) {
    let frame = &body.frame;
    let slide = body.shear * body.outer;
    // A line across the bridge at a point of the curve, from the right
    // face to the left one.
    let across = |x: f32, y: f32| {
        (
            frame.at(x - slide, y, -body.outer),
            frame.at(x + slide, y, body.outer),
        )
    };
    let inside = frame.at(span.middle(), span.springing, 0.0);
    let tint = body.palette.vault;
    let foot = body.low.min(span.springing);
    for x in [span.start, span.end] {
        for ((low, high), tint) in body.stained(foot, span.springing, tint) {
            let ((right, left), (right_up, left_up)) = (across(x, low), across(x, high));
            Frame::panel(
                mesh,
                [right, left, left_up, right_up],
                inside - frame.at(x, span.springing, 0.0),
                frame.z,
                tint,
            );
        }
    }
    let curve = span.curve();
    for pair in curve.windows(2) {
        let ((x0, y0), (x1, y1)) = (pair[0].0, pair[1].0);
        let ((right, left), (right_on, left_on)) = (across(x0, y0), across(x1, y1));
        let here = frame.at(f32::midpoint(x0, x1), f32::midpoint(y0, y1), 0.0);
        Frame::panel(
            mesh,
            [right, left, left_on, right_on],
            inside - here - Vec3::Y * 0.01,
            frame.z,
            body.at_height(f32::midpoint(y0, y1), tint),
        );
    }
}

/// The outline of a parapet across the bridge, from the foot of its inner
/// face to the foot of its outer one: distance from the axis, height. A
/// measured one has rounded shoulders.
fn parapet_outline(body: &Body, height: f32) -> Vec<(f32, f32)> {
    let (inner, outer) = (body.half, body.outer);
    if body.survey.is_none() {
        return vec![(inner, 0.0), (inner, height), (outer, height), (outer, 0.0)];
    }
    let round = ((outer - inner) / 3.0).min(0.18);
    vec![
        (inner, 0.0),
        (inner, height - round),
        (inner + round, height),
        (outer - round, height),
        (outer, height - round),
        (outer, 0.0),
    ]
}

/// The parapet of one face, with the raised slabs of the inscription where
/// there are any, and on their inner face the smooth slab it is cut in.
fn parapet(face: &Face, mesh: &mut MeshBuffer) {
    let body = face.body;
    let height = body.survey.map_or(PARAPET.1, |s| s.parapet().height);
    let raised = body.survey.and_then(BridgeSurvey::raised);
    let mut runs = Vec::new();
    match raised {
        Some(raised) => {
            runs.push((0.0, raised.from, height, false));
            runs.push((raised.from, raised.to, raised.height, true));
            runs.push((raised.to, body.length, height, false));
        }
        None => runs.push((0.0, body.length, height, false)),
    }
    let frame = &body.frame;
    let tint = body.palette.parapet;
    let mut crusts = DetRng::new(body.seed ^ 0x43_5255_5354 ^ u64::from(face.side > 0.0));
    for (from, to, height, capped) in runs {
        if to - from < 1e-3 {
            continue;
        }
        let outline = parapet_outline(body, height);
        let middle = (f32::midpoint(body.half, body.outer), height * 0.5);
        for (a, b) in stretches(from, to) {
            let tint = if body.survey.is_some() {
                let share = f32::midpoint(a, b) / body.length;
                let kept = body
                    .survey
                    .and_then(|survey| survey.paleness(face.side > 0.0, share))
                    .unwrap_or_else(|| crusts.range(CRUST.0, CRUST.1));
                shade(tint, kept * crusts.range(1.0 - UNEVEN, 1.0))
            } else {
                tint
            };
            for pair in outline.windows(2) {
                let ((z0, y0), (z1, y1)) = (pair[0], pair[1]);
                // Out of the parapet, in the plane across the bridge.
                let (mut out_z, mut out_y) = (y1 - y0, z0 - z1);
                if (f32::midpoint(z0, z1) - middle.0) * out_z
                    + (f32::midpoint(y0, y1) - middle.1) * out_y
                    < 0.0
                {
                    (out_z, out_y) = (-out_z, -out_y);
                }
                let corners = [
                    frame.at(a, y0, face.side * z0),
                    frame.at(b, y0, face.side * z0),
                    frame.at(b, y1, face.side * z1),
                    frame.at(a, y1, face.side * z1),
                ];
                let toward = frame.z * (face.side * out_z) + Vec3::Y * out_y;
                Frame::panel(mesh, corners, toward, frame.x, tint);
            }
        }
        if capped {
            for (at, toward) in [(from, -frame.x), (to, frame.x)] {
                let corner = |&(z, y): &(f32, f32)| frame.at(at, y, face.side * z);
                for third in 2..outline.len() {
                    let corners = [
                        corner(&outline[0]),
                        corner(&outline[third - 1]),
                        corner(&outline[third]),
                    ];
                    facing(mesh, corners, toward, frame.z, 2.4, shade(tint, 0.92));
                }
            }
            // The slab of the inscription: smooth, a finger out of the
            // inner face.
            let z = face.side * (body.half - 0.03);
            let outline = [
                (from + 0.4, 0.45),
                (to - 0.4, 0.45),
                (to - 0.4, height - 0.25),
                (from + 0.4, height - 0.25),
            ];
            if to - from > 1.2 && height > 0.9 {
                frame.upright(mesh, -face.side, z, &outline, body.palette.stone);
            }
            broken_slabs(face, (from + 0.4, to - 0.4), height - 0.25, mesh);
        }
    }
}

/// Where the slabs of the inscription are broken, the mortar and the rubble
/// they were set in: from their foot up to an edge as ragged as a break is,
/// here and there up to their top.
fn broken_slabs(face: &Face, slab: (f32, f32), top: f32, mesh: &mut MeshBuffer) {
    /// How long a side of the break is, about.
    const SPLINTER: f32 = 0.38;
    let body = face.body;
    let Some(broken) = body.survey.and_then(BridgeSurvey::broken) else {
        return;
    };
    let (from, to) = (broken.from.max(slab.0), broken.to.min(slab.1));
    if broken.on_the_left != (face.side > 0.0) || to - from < SPLINTER || top < 0.7 {
        return;
    }
    let mut breaks = DetRng::new(body.seed ^ 0x4252_4F4B_454E);
    let count = ((to - from) / SPLINTER).ceil() as usize;
    // The foot of the slab stays, a hand high, at both ends of the break.
    let low = body
        .survey
        .and_then(BridgeSurvey::sidewalk)
        .map_or(0.0, |walk| walk.height)
        + 0.08;
    let edge: Vec<(f32, f32)> = (0..=count)
        .map(|step| {
            let along = from + (to - from) * step as f32 / count as f32;
            let whole = step == 0 || step == count;
            // One splinter in seven fell from top to bottom.
            let gone = if breaks.below(7) == 0 {
                1.0
            } else {
                breaks.range(0.15, 0.6)
            };
            (along, low + if whole { 0.02 } else { (top - low) * gone })
        })
        .collect();
    // Just in front of the slab, which goes on behind it.
    let z = face.side * (body.half - 0.045);
    for pair in edge.windows(2) {
        let ((a, high), (b, on)) = (pair[0], pair[1]);
        let outline = [(a, low), (b, low), (b, on), (a, high)];
        body.frame
            .upright(mesh, -face.side, z, &outline, body.palette.rubble);
    }
}

/// What is carved on one face of a measured bridge.
fn carvings(face: &Face, survey: &BridgeSurvey, mesh: &mut MeshBuffer) {
    let slide = face.slide();
    if let Some(depth) = survey.archivolt() {
        for span in &face.body.spans {
            ring(face, span, depth, mesh);
        }
    }
    if let Some(cornice) = survey.cornice() {
        self::cornice(face, cornice, mesh);
    }
    let cutwater = survey
        .cutwater()
        .filter(|cutwater| cutwater.on_the_left == (face.side > 0.0));
    for pair in face.body.spans.windows(2) {
        let pier = (pair[0].end + slide, pair[1].start + slide);
        if let Some(aedicule) = survey.aedicule() {
            self::aedicule(face, pier, aedicule, mesh);
        }
        if let Some(cutwater) = cutwater
            && survey.ruins().is_empty()
        {
            self::cutwater(face, pier, cutwater, mesh);
        }
    }
}

/// The ring of stones around an arch, a little out of the wall, with its
/// keystone.
fn ring(face: &Face, span: &Span, depth: f32, mesh: &mut MeshBuffer) {
    let frame = &face.body.frame;
    let slide = face.slide();
    let stone = face.body.palette.stone;
    let curve = span.curve();
    // The outer edge of the ring, which stays under the roadway.
    let edge = |&((x, y), (out_x, out_y)): &((f32, f32), (f32, f32))| {
        (x + out_x * depth + slide, (y + out_y * depth).min(-0.02))
    };
    let (back, front) = (
        face.side * face.body.outer,
        face.side * (face.body.outer + RING.0),
    );
    let seed = face.body.seed ^ 0x5249_4E47 ^ u64::from(face.side > 0.0);
    let mut stones = DetRng::new(seed ^ (u64::from(span.start.to_bits()) << 16));
    for pair in curve.windows(2) {
        let stone = if face.body.survey.is_some() {
            shade(stone, stones.range(1.0 - UNEVEN, 1.0))
        } else {
            stone
        };
        let (inner, on) = (
            (pair[0].0.0 + slide, pair[0].0.1),
            (pair[1].0.0 + slide, pair[1].0.1),
        );
        let (outer, outer_on) = (edge(&pair[0]), edge(&pair[1]));
        let tint = face.body.at_height(f32::midpoint(inner.1, on.1), stone);
        face.wall(mesh, RING.0, &[inner, on, outer_on, outer], tint);
        let corners = [
            frame.at(outer.0, outer.1, back),
            frame.at(outer_on.0, outer_on.1, back),
            frame.at(outer_on.0, outer_on.1, front),
            frame.at(outer.0, outer.1, front),
        ];
        let out = (pair[0].1.0 + pair[1].1.0, pair[0].1.1 + pair[1].1.1);
        let toward = frame.x * out.0 + Vec3::Y * out.1;
        Frame::panel(mesh, corners, toward, frame.x, shade(tint, 0.85));
    }
    let crown = span.springing + span.rise;
    let middle = span.middle() + slide;
    face.block(
        mesh,
        (middle - KEYSTONE, middle + KEYSTONE),
        (crown, (crown + depth).min(-0.02)),
        RING.1,
        stone,
    );
}

/// The cornice of one face: brackets, a band on them, and the slab the
/// parapet stands on. It runs over the arches and a metre beyond.
fn cornice(face: &Face, cornice: Cornice, mesh: &mut MeshBuffer) {
    let body = face.body;
    let (Some(first), Some(last)) = (body.spans.first(), body.spans.last()) else {
        return;
    };
    let slide = face.slide();
    let from = (first.start + slide - 1.0).max(0.0);
    let to = (last.end + slide + 1.0).min(body.length);
    // From the top: the slab, the band, the brackets.
    let Palette { stone, ledge, .. } = *body.palette;
    let slab = -cornice.height * 0.28;
    let band = -cornice.height * 0.63;
    let mut streaks = DetRng::new(body.seed ^ 0x5354_5245_414B ^ u64::from(face.side > 0.0));
    for (a, b) in stretches(from, to) {
        let weathered = [shade(body.palette.parapet, 0.6), ledge];
        face.ledge(mesh, (a, b), (slab, 0.0), cornice.projection, weathered);
        face.block(mesh, (a, b), (band, slab), cornice.projection * 0.45, stone);
        // The wall between the brackets and just below them.
        let low = -cornice.height - STREAKS.0;
        let streaked = shade(stone, streaks.range(STREAKS.1.0, STREAKS.1.1));
        let outline = [(a, low), (b, low), (b, band), (a, band)];
        face.wall(mesh, 0.02, &outline, streaked);
    }
    let count = ((to - from) / cornice.pitch).floor().max(1.0);
    let width = (cornice.pitch * 0.33).min(0.4);
    let first = from + (to - from - (count - 1.0) * cornice.pitch) * 0.5;
    for bracket in 0..count as usize {
        let at = first + bracket as f32 * cornice.pitch;
        face.block(
            mesh,
            (at - width * 0.5, at + width * 0.5),
            (-cornice.height, band),
            cornice.projection * 0.45,
            stone,
        );
    }
}

/// A blind aedicule on a pier: a sill, two pilasters, an entablature and
/// a pediment, and under it the foot of the pier, down to the bed.
fn aedicule(face: &Face, pier: (f32, f32), aedicule: Aedicule, mesh: &mut MeshBuffer) {
    let stone = face.body.palette.stone;
    let middle = f32::midpoint(pier.0, pier.1);
    let (width, height) = (aedicule.width, aedicule.height);
    let top = -aedicule.top;
    let pediment = top - height * 0.16;
    let entablature = pediment - height * 0.13;
    let foot = top - height;
    let sill = foot + height * 0.07;
    let wide = |more: f32| (middle - width * 0.5 - more, middle + width * 0.5 + more);
    // The pediment: its front, and its two sloping sides.
    let (left, right) = wide(0.15);
    let frame = &face.body.frame;
    let (back, front) = (
        face.side * face.body.outer,
        face.side * (face.body.outer + 0.25),
    );
    face.wall(
        mesh,
        0.25,
        &[(left, pediment), (right, pediment), (middle, top)],
        stone,
    );
    for (eave, toward) in [(left, -1.0), (right, 1.0)] {
        let corners = [
            frame.at(eave, pediment, back),
            frame.at(eave, pediment, front),
            frame.at(middle, top, front),
            frame.at(middle, top, back),
        ];
        let out = frame.x * (toward * (top - pediment)) + Vec3::Y * (right - middle);
        Frame::panel(mesh, corners, out, frame.z, stone);
    }
    face.block(mesh, wide(0.1), (entablature, pediment), 0.22, stone);
    let pilaster = width * 0.13;
    for from in [middle - width * 0.5, middle + width * 0.5 - pilaster] {
        face.block(
            mesh,
            (from, from + pilaster),
            (sill, entablature),
            0.2,
            stone,
        );
    }
    face.block(mesh, wide(0.15), (foot, sill), 0.3, stone);
    // The blind field between the pilasters: one slab, a shade darker.
    let inside = (
        middle - width * 0.5 + pilaster,
        middle + width * 0.5 - pilaster,
    );
    face.wall(
        mesh,
        0.03,
        &[
            (inside.0, sill),
            (inside.1, sill),
            (inside.1, entablature),
            (inside.0, entablature),
        ],
        shade(stone, 0.9),
    );
    if foot > face.body.low {
        let tint = shade(stone, 0.95);
        for (heights, tint) in face.body.stained(face.body.low, foot, tint) {
            face.block(mesh, pier, heights, PLINTH, tint);
        }
    }
}

/// A cutwater at the foot of a pier: a wedge against the stream, turned as
/// the pier is, from the bed of the river to its top.
fn cutwater(face: &Face, pier: (f32, f32), cutwater: Cutwater, mesh: &mut MeshBuffer) {
    let body = face.body;
    let top = -cutwater.top;
    if top <= body.low {
        return;
    }
    let frame = &body.frame;
    let wall = face.side * body.outer;
    let point = face.side * (body.outer + cutwater.length);
    // The point is as far along the bridge as the skew takes the pier.
    let tip = f32::midpoint(pier.0, pier.1) + body.shear * face.side * cutwater.length;
    let tint = body.palette.cutwater;
    for (corner, toward) in [(pier.0, -1.0), (pier.1, 1.0)] {
        let out =
            frame.x * (toward * cutwater.length) + frame.z * (face.side * (tip - corner).abs());
        for ((low, high), tint) in body.stained(body.low, top, tint) {
            let corners = [
                frame.at(corner, low, wall),
                frame.at(tip, low, point),
                frame.at(tip, high, point),
                frame.at(corner, high, wall),
            ];
            Frame::panel(mesh, corners, out, frame.x, tint);
        }
    }
    facing(
        mesh,
        [
            frame.at(pier.0, top, wall),
            frame.at(pier.1, top, wall),
            frame.at(tip, top, point),
        ],
        Vec3::Y,
        frame.x,
        Surface::Stone.tile_metres(),
        tint,
    );
}

/// What is left of the cutwaters of a face.
fn heaps(face: &Face, survey: &BridgeSurvey, core: &mut MeshBuffer) {
    let slide = face.slide();
    let Some(cutwater) = survey.cutwater() else {
        return;
    };
    if cutwater.on_the_left != (face.side > 0.0) {
        return;
    }
    for (number, pair) in face.body.spans.windows(2).enumerate() {
        let pier = (pair[0].end + slide, pair[1].start + slide);
        for ruin in survey.ruins() {
            if usize::from(ruin.pier) == number + 1 {
                let mut heap = MeshBuffer::default();
                ruined(face, pier, (cutwater.length, *ruin), &mut heap);
                let rough = Rough {
                    edge: 0.1,
                    depth: 0.2,
                    stone: 0.2,
                    tile: 1.2,
                    seed: face.body.seed ^ (number as u64 + 1),
                };
                roughened(&heap, rough, core);
            }
        }
    }
}

/// What is left of a cutwater: a heap of its core against the pier, wide at
/// the water and ragged all the way up, stones below and brick above.
fn ruined(face: &Face, pier: (f32, f32), (length, ruin): (f32, Ruin), mesh: &mut MeshBuffer) {
    /// How large the heap is at each level, for its size at the water, and
    /// how many corners it has from one end on the wall to the other.
    const LEVELS: [f32; 6] = [1.0, 1.0, 0.97, 0.9, 0.62, 0.42];
    const AROUND: usize = 9;
    /// How much of the pier it takes at the water.
    const WIDE: f32 = 0.72;
    let body = face.body;
    let (top, frame) = (-ruin.top, &body.frame);
    if top <= body.weed {
        return;
    }
    let mut rng = DetRng::new(body.seed ^ 0x5255_494E ^ (u64::from(ruin.pier) << 24));
    let middle = f32::midpoint(pier.0, pier.1);
    let half = (pier.1 - pier.0) * 0.5 * WIDE;
    // Where the wall of the pier is, behind the foot that comes out of it.
    let wall = body.outer + PLINTH - 0.1;
    let heights = [body.low, body.weed, 0.24, 0.5, 0.72, 1.0].map(|part| {
        if part < 0.0 {
            part
        } else {
            body.weed + (top - body.weed) * part
        }
    });
    let mut levels: Vec<Vec<Vec3>> = Vec::new();
    for (size, height) in LEVELS.into_iter().zip(heights) {
        let ragged = if size < 1.0 { 0.16 } else { 0.05 };
        let ring = (0..AROUND).map(|corner| {
            let (sin, cos) = (PI * corner as f32 / (AROUND - 1) as f32).sin_cos();
            let reach = size * rng.range(1.0 - ragged, 1.0 + ragged);
            // Rather a block than a cone: its front is nearly flat.
            let (cos, sin) = (cos.signum() * cos.abs().powf(0.55), sin.powf(0.55));
            let out = sin * length * reach;
            let x = middle - cos * half * reach + body.shear * face.side * out;
            let y = height
                + if size < 1.0 {
                    rng.range(-0.12, 0.12)
                } else {
                    0.0
                };
            frame.at(x, y, face.side * (wall + out))
        });
        levels.push(ring.collect());
    }
    let axis = frame.at(middle, 0.0, face.side * wall);
    let outward = |at: Vec3| Vec3::new(at.x - axis.x, 0.3, at.z - axis.z);
    let tile = Surface::Ashlar.tile_metres();
    for (step, pair) in levels.windows(2).enumerate() {
        for corner in 0..AROUND - 1 {
            // Black with weed at the water, pale stones over it, brown in
            // the hollow, and lichen on what sticks out at the top.
            let tint = match step {
                0 => body.palette.foot,
                1 => shade(body.palette.heap[0], rng.range(0.8, 1.15)),
                2 | 3 => shade(body.palette.heap[1], rng.range(0.75, 1.2)),
                _ => shade(body.palette.heap[2], rng.range(0.8, 1.2)),
            };
            let quad = [
                pair[0][corner],
                pair[0][corner + 1],
                pair[1][corner + 1],
                pair[1][corner],
            ];
            for corners in [[quad[0], quad[1], quad[2]], [quad[0], quad[2], quad[3]]] {
                let toward = outward((corners[0] + corners[1] + corners[2]) / 3.0);
                facing(mesh, corners, toward, frame.x, tile, tint);
            }
        }
    }
    if let Some(ring) = levels.last() {
        for pair in ring[1..].windows(2) {
            let corners = [ring[0], pair[0], pair[1]];
            facing(mesh, corners, Vec3::Y, frame.x, tile, body.palette.heap[2]);
        }
    }
}

/// From the middle of a bridge to the edge of its roadway, in metres: to
/// the foot of its walkways, or of its parapets if it has none. The bridge
/// lays this roadway itself, from end to end: the ground leaves it alone.
pub(crate) fn roadway_half(bridge: &ArchBridge) -> f32 {
    let walk = bridge.survey().and_then(BridgeSurvey::sidewalk);
    bridge.width() * 0.5 - walk.map_or(0.0, |walk| walk.width)
}

/// Where the strips of a roadway meet, as a share of half its width.
const THIRD: f32 = 1.0 / 3.0;

/// The roadway, and the walkways at the foot of the parapets if there are
/// any.
fn roadway(body: &Body, chunk: &mut Chunk) {
    let frame = &body.frame;
    let walk = body.survey.and_then(BridgeSurvey::sidewalk);
    let edge = body.half - walk.map_or(0.0, |walk| walk.width);
    // A measured bridge has its large granite slabs, laid in courses
    // across it; one nobody measured, slabs like any street.
    let (surface, tint) = if body.survey.is_some() {
        (Surface::Granite, ROADWAY)
    } else {
        (Surface::Slabs, PLAIN_ROADWAY)
    };
    let slabs = chunk.surface(surface);
    let tile = surface.tile_metres();
    for (a, b) in stretches(0.0, body.length) {
        // In three strips: across the bridge too the ground it is lifted to
        // bends, and one stands on the ground.
        for (near, far) in [(-1.0, -THIRD), (-THIRD, THIRD), (THIRD, 1.0)] {
            let deck = [
                frame.at(a, 0.0, near * edge),
                frame.at(b, 0.0, near * edge),
                frame.at(b, 0.0, far * edge),
                frame.at(a, 0.0, far * edge),
            ];
            for corners in [[deck[0], deck[1], deck[2]], [deck[0], deck[2], deck[3]]] {
                facing(slabs, corners, Vec3::Y, frame.x, tile, tint);
            }
        }
    }
    let Some(walk) = walk else {
        return;
    };
    let stone = chunk.surface(masonry(true));
    // The kerb is of a dark sandstone, eaten and dirty under its edge.
    let kerb_light = 0.4;
    for side in [-1.0, 1.0] {
        // As short as the floors one stands on there.
        let halves = |(a, b): (f32, f32)| [(a, f32::midpoint(a, b)), (f32::midpoint(a, b), b)];
        for (a, b) in stretches(0.0, body.length).into_iter().flat_map(halves) {
            let top = [
                frame.at(a, walk.height, side * edge),
                frame.at(b, walk.height, side * edge),
                frame.at(b, walk.height, side * body.half),
                frame.at(a, walk.height, side * body.half),
            ];
            Frame::panel(stone, top, Vec3::Y, frame.x, body.palette.walkway);
            let kerb = [(a, 0.0), (b, 0.0), (b, walk.height), (a, walk.height)];
            frame.upright(
                stone,
                -side,
                side * edge,
                &kerb,
                shade(body.palette.walkway, kerb_light),
            );
        }
        // Its two ends, where one steps up to it from the street.
        for (end, out) in [(0.0, -frame.x), (body.length, frame.x)] {
            let close = [
                (-0.1, edge),
                (-0.1, body.half),
                (walk.height, body.half),
                (walk.height, edge),
            ]
            .map(|(up, across)| frame.at(end, up, side * across));
            let light = shade(body.palette.walkway, kerb_light);
            Frame::panel(stone, close, out, frame.z, light);
        }
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec2;
    use rimini_domain::bridge::{BridgeSurveySpec, Broken, Paleness, Parapet, Raised, Sidewalk};
    use rimini_domain::city::ElementId;

    use super::*;
    use crate::mesh::MeshBuffer;

    fn crossings(mesh: &MeshBuffer, from: Vec3, direction: Vec3) -> usize {
        mesh.indices
            .as_chunks::<3>()
            .0
            .iter()
            .filter(|t| {
                let [a, b, c] = [0, 1, 2].map(|i| Vec3::from_array(mesh.positions[t[i] as usize]));
                let (e1, e2) = (b - a, c - a);
                let p = direction.cross(e2);
                let det = e1.dot(p);
                if det.abs() < 1e-9 {
                    return false;
                }
                let s = from - a;
                let u = s.dot(p) / det;
                let q = s.cross(e1);
                let v = direction.dot(q) / det;
                u >= 0.0 && v >= 0.0 && u + v <= 1.0 && e2.dot(q) / det > 0.0
            })
            .count()
    }

    /// Every face is wound the way its normal looks.
    fn outward(mesh: &MeshBuffer) -> bool {
        mesh.indices.as_chunks::<3>().0.iter().all(|t| {
            let [a, b, c] = [0, 1, 2].map(|i| Vec3::from_array(mesh.positions[t[i] as usize]));
            let normal = (b - a).cross(c - a);
            let stored = Vec3::from_array(mesh.normals[t[0] as usize]);
            normal.length() < 1e-6 || normal.normalize().dot(stored) > 0.5
        })
    }

    fn plain() -> ArchBridge {
        ArchBridge::new(
            ElementId(2),
            None,
            Vec2::new(-20.0, 0.0),
            Vec2::new(23.0, 0.0),
            8.0,
            5,
            2.6,
        )
        .expect("valid")
    }

    /// A bridge of three arches from west to east, 44 m long and 6 m
    /// wide, measured: the middle arch wider and higher, the piers turned.
    fn measured(skew: f32) -> ArchBridge {
        ArchBridge::new(
            ElementId(3),
            None,
            Vec2::new(0.0, 0.0),
            Vec2::new(44.0, 0.0),
            6.0,
            1,
            5.5,
        )
        .expect("valid")
        .surveyed(&measured_spec(skew))
        .expect("a survey that fits")
    }

    /// What was measured on it.
    fn measured_spec(skew: f32) -> BridgeSurveySpec {
        BridgeSurveySpec {
            abutment: 3.0,
            spans: vec![8.0, 10.0, 8.0],
            piers: vec![4.5, 4.5],
            crowns: vec![2.4, 2.0, 2.4],
            rises: vec![3.8, 4.4, 3.8],
            skew,
            parapet: Parapet {
                height: 1.05,
                thickness: 0.65,
            },
            raised: Some(Raised {
                from: 17.0,
                to: 27.0,
                height: 1.45,
            }),
            sidewalk: Some(Sidewalk {
                width: 0.6,
                height: 0.25,
            }),
            cornice: Some(Cornice {
                projection: 0.65,
                height: 1.05,
                pitch: 0.92,
            }),
            aedicule: Some(Aedicule {
                width: 2.2,
                height: 3.75,
                top: 1.45,
            }),
            archivolt: Some(0.9),
            cutwater: Some(Cutwater {
                length: 2.5,
                top: 5.2,
                on_the_left: false,
            }),
            ruins: Vec::new(),
            paleness: Paleness {
                left: vec![1.0, 0.3],
                right: Vec::new(),
            },
            broken: Some(Broken {
                from: 18.0,
                to: 22.0,
                on_the_left: true,
            }),
        }
    }

    fn built(crossing: &ArchBridge) -> Chunk {
        let mut chunk = Chunk::default();
        bridge(crossing, 5.5, 7.0, &mut chunk);
        chunk
    }

    /// The body of a bridge: of smooth white stone if it was measured.
    fn stone(chunk: &Chunk) -> &MeshBuffer {
        let measured = chunk
            .surfaces()
            .any(|(surface, _)| surface == Surface::Ashlar);
        chunk
            .surfaces()
            .find(|(surface, _)| *surface == masonry(measured))
            .map(|(_, mesh)| mesh)
            .expect("stone")
    }

    #[test]
    fn the_bridge_carries_a_roadway_over_five_arches() {
        let crossing = plain();
        let mut chunk = Chunk::default();
        bridge(&crossing, crossing.drop(), 3.8, &mut chunk);
        let stone = stone(&chunk);
        assert!(outward(stone));
        let deck = chunk
            .surfaces()
            .find(|(s, _)| *s == Surface::Slabs)
            .map(|(_, m)| m)
            .expect("a roadway");
        assert!(
            deck.positions.iter().all(|p| p[1].abs() < 1e-5)
                && deck.normals.iter().all(|n| n[1] > 0.999)
        );
        // Looking along the river just above the water: under each arch one sees through,
        // at each pier one does not.
        let span = 43.0 / 5.0;
        for arch in 0..5 {
            let middle = -20.0 + (arch as f32 + 0.5) * span;
            assert_eq!(
                crossings(stone, Vec3::new(middle, -2.0, -30.0), Vec3::Z),
                0,
                "arch {arch}"
            );
            let pier = -20.0 + arch as f32 * span;
            assert!(
                crossings(stone, Vec3::new(pier, -2.0, -30.0), Vec3::Z) >= 2,
                "pier {arch}"
            );
        }
        // The parapets rise a metre above the roadway.
        let top = stone
            .positions
            .iter()
            .map(|p| p[1])
            .fold(f32::NEG_INFINITY, f32::max);
        assert!((top - 1.0).abs() < 1e-5);
    }

    #[test]
    fn each_measured_arch_opens_where_and_as_high_as_it_was_measured() {
        let chunk = built(&measured(0.0));
        let stone = stone(&chunk);
        assert!(outward(stone));
        // The bridge runs east: along the river is world z. Under each
        // crown one sees through, just over it one does not.
        for (middle, crown) in [(7.0, 2.4), (20.5, 2.0), (34.0, 2.4)] {
            let eye = |depth: f32| Vec3::new(middle, -depth, -30.0);
            assert_eq!(crossings(stone, eye(crown + 0.2), Vec3::Z), 0, "{middle}");
            assert!(crossings(stone, eye(crown - 0.2), Vec3::Z) >= 2, "{middle}");
            // And just inside each foot, a hand above the springing.
            let foot = if crown > 2.2 { 3.8 } else { 4.8 };
            for side in [-1.0, 1.0] {
                let from = Vec3::new(middle + side * foot, -(crown + 3.6), -30.0);
                assert_eq!(crossings(stone, from, Vec3::Z), 0);
            }
        }
        // The piers stand between the arches, down to the bed.
        for pier in [13.2, 27.8] {
            for depth in [1.5, 4.0, 6.8] {
                let from = Vec3::new(pier, -depth, -30.0);
                assert!(crossings(stone, from, Vec3::Z) >= 2, "{pier} {depth}");
            }
        }
    }

    #[test]
    fn turned_piers_move_the_arches_on_the_two_faces() {
        // Twelve degrees, and their tangent.
        const TAN: f32 = 0.212_556_56;
        let chunk = built(&measured(12.0_f32.to_radians()));
        let stone = stone(&chunk);
        assert!(outward(stone));
        // The bridge runs east, its left is north (world -z). Clockwise
        // from above, the northern end of a pier is farther east: along
        // the turned line of a pier one still sees under the arch...
        let along = Vec3::new(TAN, 0.0, -1.0).normalize();
        let under = Vec3::new(20.5, -3.0, 0.0);
        assert_eq!(crossings(stone, under - along * 30.0, along), 0);
        // ... and the edge of the first arch on the northern face is
        // 0.76 m east of where it is on the southern one.
        let slide = TAN * 3.65;
        // (the ring of the arch begins 0.9 m before its foot).
        let edge = |z: f32, after: f32| {
            let mut seen: Vec<f32> = stone
                .positions
                .iter()
                .filter(|p| (p[2] - z).abs() < 1e-3 && (p[1] + 6.2).abs() < 1e-3)
                .map(|p| p[0])
                .collect();
            seen.sort_by(f32::total_cmp);
            seen.into_iter()
                .find(|x| *x > after)
                .expect("the foot of an arch")
        };
        let (north, south) = (
            edge(-3.65, 3.0 + slide - 0.3),
            edge(3.65, 3.0 - slide - 0.3),
        );
        assert!((north - (3.0 + slide)).abs() < 1e-3, "{north}");
        assert!((south - (3.0 - slide)).abs() < 1e-3, "{south}");
    }

    #[test]
    fn what_is_carved_stands_out_of_the_wall() {
        let chunk = built(&measured(0.0));
        let stone = stone(&chunk);
        let most = |keep: &dyn Fn(&[f32; 3]) -> bool, of: usize| {
            stone
                .positions
                .iter()
                .filter(|p| keep(p))
                .map(|p| p[of].abs())
                .fold(0.0, f32::max)
        };
        // The slab of the cornice: 0.65 m beyond the wall (3.65 from the
        // axis), up to the roadway and no higher.
        assert!((most(&|p| p[1] <= 1e-3 && p[1] > -1.2, 2) - 4.3).abs() < 1e-3);
        // The raised slabs in the middle, the parapet elsewhere.
        assert!((most(&|p| (17.0..=27.0).contains(&p[0]) && p[1] > 0.0, 1) - 1.45).abs() < 1e-3);
        assert!((most(&|p| p[0] < 16.9 && p[1] > 0.0, 1) - 1.05).abs() < 1e-3);
        // As many brackets on each face as fit over the arches and a
        // metre beyond: 37 m, one every 0.92.
        let feet = stone
            .positions
            .iter()
            .filter(|p| (p[1] + 1.05).abs() < 1e-4 && p[2] > 0.0)
            .count();
        // Each bracket has fifteen corners of triangles at its foot.
        assert_eq!(feet, 40 * 15, "the corners at the foot of the brackets");
        // The pediment of an aedicule on each pier, on both faces, with
        // its top 1.45 m under the roadway.
        for pier in [13.25, 27.75] {
            for face in [-1.0, 1.0] {
                let tops = stone
                    .positions
                    .iter()
                    .filter(|p| {
                        (p[0] - pier).abs() < 1e-3
                            && (p[1] + 1.45).abs() < 1e-3
                            && (p[2] - face * 3.9).abs() < 1e-3
                    })
                    .count();
                assert!(tops >= 1, "{pier} {face}");
            }
        }
        // Cutwaters on the right face only (south, world +z), 2.5 m out.
        assert!((most(&|p| p[2] > 0.0 && p[1] < -5.0, 2) - 6.15).abs() < 1e-3);
        assert!(most(&|p| p[2] < 0.0 && p[1] < -5.0, 2) < 4.2);
        // Nothing of a measured bridge is of the stone of the quays.
        assert!(
            chunk
                .surfaces()
                .all(|(surface, _)| surface != Surface::Stone)
        );
        // The walkways are a step above the roadway, which is of granite.
        let deck = chunk
            .surfaces()
            .find(|(s, _)| *s == Surface::Granite)
            .map(|(_, m)| m)
            .expect("a roadway");
        assert!(deck.positions.iter().all(|p| p[2].abs() <= 2.4 + 1e-3));
        assert!(
            stone
                .positions
                .iter()
                .any(|p| (p[1] - 0.25).abs() < 1e-4 && (p[2].abs() - 2.4).abs() < 1e-3)
        );
    }

    #[test]
    fn a_weathered_bridge_is_cream_crusted_on_top_and_black_with_weed_at_its_foot() {
        let chunk = built(&measured(0.0));
        let mesh = stone(&chunk);
        let corners = || {
            let points = mesh.positions.iter().map(|p| Vec3::from_array(*p));
            points.zip(&mesh.colours)
        };
        // Warm everywhere, never a grey or a blue.
        assert!(corners().all(|(_, c)| c[0] > c[1] && c[1] > c[2]));
        let mean = |keep: &dyn Fn(Vec3) -> bool| {
            let green: Vec<f32> = corners()
                .filter(|(p, _)| keep(*p))
                .map(|(_, c)| c[1])
                .collect();
            assert_ne!(green, Vec::<f32>::new());
            green.iter().sum::<f32>() / green.len() as f32
        };
        // The water lies 5.5 m down: below, all is dark; the outer walls
        // and the aedicules above the weed are the palest thing there is.
        let weed = WEED - 5.5;
        let drowned = mesh.indices.as_chunks::<3>().0.iter().filter(|t| {
            // On the wall and in the arches (the sill of an aedicule may
            // come down to the weed, and is as pale as the rest of it).
            let below = |i: &u32| {
                let p = mesh.positions[*i as usize];
                p[1] < weed + 1e-3 && p[2].abs() < 3.66
            };
            t.iter().all(below)
        });
        let foot = drowned
            .map(|t| mesh.colours[t[0] as usize][1])
            .fold(0.0, f32::max);
        let wall = mean(&|p| p.y > weed + 0.5 && p.y < -1.5 && p.z.abs() > 3.7);
        let parapet = mean(&|p| p.y > 0.5);
        assert!(foot < wall * 0.25, "{foot} against {wall}");
        assert!(parapet < wall * 0.8 && parapet > wall * 0.4, "{parapet}");
        // No two slabs of the parapet have the same crust.
        let mut crusts: Vec<u32> = corners()
            .filter(|(p, _)| p.y > 0.9)
            .map(|(_, c)| (c[1] * 1000.0) as u32)
            .collect();
        crusts.sort_unstable();
        crusts.dedup();
        assert!(crusts.len() > 20, "{}", crusts.len());
        // Where somebody read the crust it is as he read it: on the left
        // (north, world -z) the second half is black, the first clean.
        let left = |far: bool| mean(&|p| p.y > 0.5 && p.z < 0.0 && (p.x > 22.0) == far);
        assert!(left(true) < left(false) * 0.5);
        // The slabs broken on the left show their rubble there and nowhere
        // else, on the inner face.
        let rubble: Vec<Vec3> = corners()
            .filter(|(_, c)| **c == WEATHERED.rubble)
            .map(|(p, _)| p)
            .collect();
        assert_ne!(rubble, Vec::<Vec3>::new());
        assert!(rubble.iter().all(|p| {
            (18.0..=22.0).contains(&p.x) && p.z > -3.0 && p.z < -2.9 && p.y > 0.25 && p.y < 1.25
        }));
        // The granite of the roadway is grey, and darker than the stone.
        let granite = chunk
            .surfaces()
            .find(|(s, _)| *s == Surface::Granite)
            .map(|(_, m)| m)
            .expect("a roadway");
        assert!(
            granite
                .colours
                .iter()
                .all(|c| c[0] - c[2] < 0.05 && c[1] < wall)
        );
        // Of a bridge nobody looked at nothing is said: one stone.
        let mut plain_one = Chunk::default();
        bridge(&plain(), 2.6, 3.8, &mut plain_one);
        assert!(stone(&plain_one).colours.iter().all(|c| c[1] > 0.6));
    }

    #[test]
    fn of_the_cutwaters_in_ruins_only_heaps_are_left_at_their_piers() {
        let whole = measured(0.0);
        let survey = |ruins: Vec<Ruin>| BridgeSurveySpec {
            ruins,
            ..measured_spec(0.0)
        };
        let ruined = whole
            .clone()
            .surveyed(&survey(vec![Ruin { pier: 2, top: 4.0 }]))
            .expect("a ruin that fits");
        let chunk = built(&ruined);
        assert!(outward(stone(&chunk)));
        let heaps = chunk
            .pieces()
            .find(|(surface, _, _)| *surface == Surface::Pebbles)
            .map(|(_, _, mesh)| mesh)
            .expect("a heap");
        // South (world +z) is where the stream comes from. Beyond the foot
        // of the piers something stands at the second only, not above its
        // top, and no farther out than the cutwater was.
        let out: Vec<Vec3> = heaps
            .positions
            .iter()
            .map(|p| Vec3::from_array(*p))
            .filter(|p| p.z > 3.65 + PLINTH + 0.05 && p.y < -1.2)
            .collect();
        assert!(out.len() > 60, "{}", out.len());
        for p in out {
            assert!(
                (25.0..=30.5).contains(&p.x) && p.y < -3.8 && p.z < 7.2,
                "{p}"
            );
        }
    }

    #[test]
    fn nothing_along_the_bridge_is_longer_than_a_stretch() {
        assert_eq!(stretches(0.0, 1.5), [(0.0, 1.5)]);
        let pieces = stretches(2.0, 7.0);
        assert_eq!(pieces.len(), 3);
        assert!(pieces.iter().all(|(a, b)| b - a <= STRETCH + 1e-4));
        assert!((pieces[2].1 - 7.0).abs() < 1e-5);
        // The same bridge every time.
        assert_eq!(built(&measured(0.2)), built(&measured(0.2)));
    }
}
