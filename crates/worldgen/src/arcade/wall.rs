//! The wall above the portico: it opens at every window and at the niche,
//! and carries what runs along it — the course the main windows stand on,
//! the string course, the cornice at the eaves, the stones at the corners.

use rimini_domain::front::{Order, WindowRow};

use super::moulding::{BAND, Bed, CORNICE, scaled, sweep, sweep_between, wrapped};
use super::{Parts, RETURN, Site, boxed, crown, niche, polifora, rect, sides};
use crate::mesh::{MeshBuffer, Tint, shade, tint};
use crate::monuments::{Frame, curve};

/// The stone at the corners: a long block, a short one, the height of a course.
const QUOINS: (f32, f32, f32) = (0.79, 0.53, 0.31);
/// The stone frame of a hooded window: how wide beside the opening, and
/// the frieze and the hood above it, how high each.
const HOODED: (f32, f32, f32) = (0.38, 0.42, 0.24);
/// How far a hood reaches beyond the frame at each side, and out of the wall.
const HOOD: (f32, f32) = (0.29, 0.3);
/// The frame of a plain window: how wide, how far out.
const PLAIN: (f32, f32) = (0.2, 0.045);
/// The course the hooded windows stand on: how high, how far out.
const PODIUM: (f32, f32) = (0.59, 0.1);
/// The cornice at the eaves of a front nobody measured: how high, how far out.
const EAVES: (f32, f32) = (0.38, 0.45);

/// An opening in a wall; a `round` one ends in a half circle as wide as it is.
#[derive(Debug, Clone, Copy)]
pub(super) struct Hole {
    pub(super) x: (f32, f32),
    pub(super) y: (f32, f32),
    pub(super) round: bool,
}

impl Hole {
    /// Where the half circle of a round hole starts.
    fn springing(&self) -> f32 {
        if self.round {
            self.y.1 - (self.x.1 - self.x.0) * 0.5
        } else {
            self.y.1
        }
    }
}

/// The sorted cuts of a wall along one direction: its two ends and every
/// edge of a hole between them.
fn cuts(ends: (f32, f32), edges: impl Iterator<Item = f32>) -> Vec<f32> {
    let mut cuts: Vec<f32> = edges
        .filter(|edge| *edge > ends.0 + 1e-3 && *edge < ends.1 - 1e-3)
        .collect();
    cuts.extend([ends.0, ends.1]);
    cuts.sort_by(f32::total_cmp);
    cuts.dedup_by(|a, b| (*a - *b).abs() < 1e-3);
    cuts
}

/// An upright wall at depth `z` that looks the way of `side`, open at its
/// holes. It is cut along every edge of every hole, so that no piece ends
/// in the middle of another's side.
pub(super) fn pierced(
    mesh: &mut MeshBuffer,
    frame: &Frame,
    (side, z): (f32, f32),
    (x, y): ((f32, f32), (f32, f32)),
    holes: &[Hole],
    colour: Tint,
) {
    let xs = cuts(x, holes.iter().flat_map(|hole| [hole.x.0, hole.x.1]));
    let ys = cuts(
        y,
        holes
            .iter()
            .flat_map(|hole| [hole.y.0, hole.springing(), hole.y.1]),
    );
    for across in xs.windows(2) {
        for up in ys.windows(2) {
            let middle = (
                f32::midpoint(across[0], across[1]),
                f32::midpoint(up[0], up[1]),
            );
            let open = holes.iter().any(|hole| {
                (hole.x.0..hole.x.1).contains(&middle.0) && (hole.y.0..hole.y.1).contains(&middle.1)
            });
            if !open {
                let piece = rect((across[0], across[1]), (up[0], up[1]));
                frame.upright(mesh, side, z, &piece, colour);
            }
        }
    }
    // Beside a round head: the wall between the half circle and its square.
    for hole in holes.iter().filter(|hole| hole.round) {
        let radius = (hole.x.1 - hole.x.0) * 0.5;
        let arch = curve(hole.x.0 + radius, radius, hole.springing(), radius);
        let half = arch.len() / 2;
        for (corner, points) in [(hole.x.0, &arch[..=half]), (hole.x.1, &arch[half..])] {
            for pair in points.windows(2) {
                let piece = [(corner, hole.y.1), pair[0], pair[1]];
                frame.upright(mesh, side, z, &piece, colour);
            }
        }
    }
}

/// The four sides of an opening through a wall, from depth `z.0` to `z.1`.
pub(super) fn reveals(
    mesh: &mut MeshBuffer,
    frame: &Frame,
    (x, y): ((f32, f32), (f32, f32)),
    z: (f32, f32),
    colour: Tint,
) {
    let at = |x: f32, y: f32, z: f32| frame.at(x, y, z);
    for (jamb, inwards) in [(x.0, frame.x), (x.1, -frame.x)] {
        let side = [
            at(jamb, y.0, z.0),
            at(jamb, y.0, z.1),
            at(jamb, y.1, z.1),
            at(jamb, y.1, z.0),
        ];
        Frame::panel(mesh, side, inwards, frame.z, colour);
    }
    for (level, inwards) in [(y.0, glam::Vec3::Y), (y.1, -glam::Vec3::Y)] {
        let side = [
            at(x.0, level, z.0),
            at(x.1, level, z.0),
            at(x.1, level, z.1),
            at(x.0, level, z.1),
        ];
        Frame::panel(mesh, side, inwards, frame.x, colour);
    }
}

/// Builds the wall above the portico and what it carries.
pub(super) fn upper(site: &Site, parts: &mut Parts) {
    let (front, frame) = (site.front, &site.frame);
    let mut holes: Vec<Hole> = front
        .rows()
        .iter()
        .flat_map(|row| {
            front.axes().map(|axis| Hole {
                x: (axis - row.width * 0.5, axis + row.width * 0.5),
                y: (site.floor + row.sill, site.floor + row.lintel),
                round: false,
            })
        })
        .collect();
    holes.extend(front.niche().map(|niche| Hole {
        x: (
            niche.axis - niche.width * 0.5,
            niche.axis + niche.width * 0.5,
        ),
        y: (site.floor + niche.sill, site.floor + niche.head),
        round: true,
    }));
    holes.extend(
        front
            .polifore()
            .iter()
            .flat_map(|window| polifora::holes(site, window)),
    );
    // What somebody saw in this wall besides: more polifore, single windows.
    let seen = front.seen_on_the_front();
    holes.extend(
        seen.polifore
            .iter()
            .flat_map(|window| polifora::holes(site, window)),
    );
    holes.extend(
        seen.arched
            .iter()
            .map(|opening| sides::hole_of(site, opening)),
    );
    let whole = ((0.0, site.length), (site.top, site.eaves));
    pierced(
        &mut parts.wall,
        frame,
        (-1.0, 0.0),
        whole,
        &holes,
        site.brick,
    );
    for window in &seen.polifore {
        polifora::build(site, window, parts);
    }
    for opening in &seen.arched {
        sides::single(site, opening, parts);
    }
    // The holes of the scaffolding keep clear of windows and arches.
    let mut taken: Vec<_> = holes.iter().map(|hole| (hole.x, hole.y)).collect();
    let (half, wide) = (front.radius(), front.archivolt().unwrap_or(0.0));
    taken.extend(front.axes().map(|axis| {
        let x = (axis - half - wide, axis + half + wide);
        (x, (site.ground, site.floor + front.crown() + wide))
    }));
    crown::putlogs(site, site.ground, &taken, &mut parts.wall);
    for row in front.rows() {
        for axis in front.axes() {
            window(site, row, axis, parts);
        }
    }
    if let Some(niche) = front.niche() {
        niche::build(site, &niche, parts);
    }
    for window in front.polifore() {
        polifora::build(site, window, parts);
    }
    let cornice = front_courses(site, &mut parts.stone);
    // Stones at the corners go with the order of pilasters, under its cornice.
    if let (Order::Pilasters, Some(cornice)) = (front.order(), cornice) {
        quoins(site, cornice, &mut parts.stone);
    }
}

/// A window with its blind down, behind the face of the wall: the sides
/// of the opening, a stone frame around it, and over those of the main
/// floor a frieze and a hood.
pub(super) fn window(site: &Site, row: &WindowRow, axis: f32, parts: &mut Parts) {
    let frame = &site.frame;
    let half = row.width * 0.5;
    let (x, y) = (
        (axis - half, axis + half),
        (site.floor + row.sill, site.floor + row.lintel),
    );
    let recess = row.recess.max(0.01);
    reveals(
        &mut parts.stone,
        frame,
        (x, y),
        (0.0, recess),
        shade(site.stone, 0.92),
    );
    let blind = tint(site.front.blinds());
    frame.upright(&mut parts.blinds, -1.0, recess, &rect(x, y), blind);
    let stone = &mut parts.stone;
    // Up one side, across the top, down the other: the frame stands on the sill.
    let around = [(x.1, y.0), (x.1, y.1), (x.0, y.1), (x.0, y.0)];
    let face = Bed::upright(frame, 0.0);
    if row.hooded {
        let (beside, frieze, hood) = HOODED;
        // Two fasciae, the outer one prouder, and a fillet at the edge.
        let architrave = [
            (0.0, 0.0),
            (0.0, 0.05),
            (0.15, 0.05),
            (0.17, 0.08),
            (beside - 0.04, 0.08),
            (beside, 0.05),
            (beside, 0.0),
        ];
        sweep(stone, &face, &around, &architrave, false, site.stone);
        let over = y.1 + beside;
        let wide = (x.0 - beside, x.1 + beside);
        boxed(
            stone,
            frame,
            [wide, (over, over + frieze), (-0.06, 0.0)],
            false,
            site.stone,
        );
        let profile = scaled(&CORNICE, HOOD.1 - 0.06, (over + frieze, hood));
        let reach = HOOD.0 - (HOOD.1 - 0.06);
        let under = (wide.0 - reach, wide.1 + reach);
        wrapped(
            stone,
            &Bed::level(frame, 0.0),
            under,
            (0.0, 0.06),
            &profile,
            site.stone,
        );
    } else {
        let (wide, out) = PLAIN;
        let plain = [(0.0, 0.0), (0.0, out), (wide, out), (wide, 0.0)];
        sweep(stone, &face, &around, &plain, false, site.stone);
        // A sill of its own, unless it stands on the string course.
        let on_the_course = site
            .front
            .course()
            .is_some_and(|(_, over)| (over - row.sill).abs() < 0.05);
        if !on_the_course {
            let ledge = [
                (x.0 - wide - 0.07, x.1 + wide + 0.07),
                (y.0 - 0.12, y.0),
                (-0.16, 0.0),
            ];
            boxed(stone, frame, ledge, true, site.stone);
        }
    }
}

/// What runs along the whole wall: the course under each row of hooded
/// windows, the string course, the cornice at the eaves with the band
/// under it. Returns where that cornice starts; a front that ends in
/// merlons has none ([`super::crown`] builds what it has instead).
fn front_courses(site: &Site, stone: &mut MeshBuffer) -> Option<f32> {
    let (front, path) = (site.front, site.along());
    let level = Bed::level(&site.frame, 0.0);
    for row in front.rows().iter().filter(|row| row.hooded) {
        // A fillet, a flat, and the band the windows stand on.
        let height = PODIUM.0.min(row.sill - front.cornice());
        let podium = [
            (0.0, 0.0),
            (0.6, 0.0),
            (0.6, 0.29),
            (0.2, 0.29),
            (0.2, 0.64),
            (1.0, 0.71),
            (1.0, 1.0),
            (0.0, 1.0),
        ];
        let profile = scaled(&podium, PODIUM.1, (site.floor + row.sill - height, height));
        sweep_between(
            stone, &level, &path, site.leads, &profile, false, site.stone,
        );
    }
    courses(site, &path, f32::NEG_INFINITY, stone)
}

/// The string course and the cornice at the eaves along a path on the plan
/// of a wall, where they are above `bottom` (what hides the foot of the
/// wall). Returns where the cornice starts; a wall that ends in merlons
/// has none.
pub(super) fn courses(
    site: &Site,
    path: &[(f32, f32)],
    bottom: f32,
    stone: &mut MeshBuffer,
) -> Option<f32> {
    let front = site.front;
    let level = Bed::level(&site.frame, 0.0);
    let run = |stone: &mut MeshBuffer, profile: &[(f32, f32)]| {
        sweep_between(stone, &level, path, site.leads, profile, false, site.stone);
    };
    if let Some((under, over)) = front
        .course()
        .filter(|course| site.floor + course.0 >= bottom)
    {
        let profile = scaled(&BAND, 0.08, (site.floor + under, over - under));
        run(stone, &profile);
    }
    if front.battlements().is_some() {
        return None;
    }
    let (foot, reach) = match front.eaves() {
        Some(eaves) => (
            (site.floor + eaves.foot).min(site.eaves - 0.15),
            eaves.reach,
        ),
        None => (site.eaves - EAVES.0, EAVES.1),
    };
    let profile = scaled(&CORNICE, reach, (foot, site.eaves - foot));
    run(stone, &profile);
    // Under a measured cornice, a flat band down to the last windows.
    if let (Some(_), Some(row)) = (front.eaves(), front.rows().last()) {
        let low = (site.floor + row.lintel + 0.05).max(foot - 0.3);
        let band = [(0.0, low), (0.03, low), (0.03, foot), (0.0, foot)];
        run(stone, &band);
        return Some(low);
    }
    Some(foot)
}

/// Long and short blocks, one over the other, at the two corners; where
/// the building turns square each goes around the corner, long on one
/// wall and short on the other.
fn quoins(site: &Site, until: f32, stone: &mut MeshBuffer) {
    let level = Bed::level(&site.frame, 0.0);
    let (ends, length) = (site.front.square_ends(), site.length);
    let (mut low, mut long) = (site.top + 0.4, true);
    while low + QUOINS.2 <= until {
        let (here, there) = if long {
            (QUOINS.0, QUOINS.1)
        } else {
            (QUOINS.1, QUOINS.0)
        };
        let block = [
            (0.0, low),
            (0.03, low),
            (0.03, low + QUOINS.2 - 0.02),
            (0.0, low + QUOINS.2 - 0.02),
        ];
        let mut west = vec![(0.0, 0.0), (here, 0.0)];
        let mut east = vec![(length - here, 0.0), (length, 0.0)];
        if ends.0 {
            west.insert(0, (0.0, there.min(RETURN)));
        }
        if ends.1 {
            east.push((length, there.min(RETURN)));
        }
        sweep(stone, &level, &west, &block, false, site.stone);
        sweep(stone, &level, &east, &block, false, site.stone);
        (low, long) = (low + QUOINS.2, !long);
    }
}
