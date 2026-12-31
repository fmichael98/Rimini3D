//! What stands on the roofs: chimneys with their caps, flues, dormers,
//! skylights, terraces, the heads of stairs and lifts, machines.
//!
//! The roof is already there when this comes: each thing asks the triangles
//! under it how high the tiles are ([`Lie`]), so it stands on whatever roof
//! the building has. Its foot goes into the slope, its body stands upright.
//! A terrace let into the slope takes the tiles over it away.
//!
//! A town has thousands of them, so each is a handful of faces: at most
//! forty triangles a chimney or a flue, eighty a dormer or a skylight, two
//! hundred a terrace with its bars.

mod dormer;
mod stack;
mod terrace;

use glam::{Vec2, Vec3};
use rimini_domain::city::Building;
use rimini_domain::math::to_world;
use rimini_domain::matter::Matter;
use rimini_domain::on_roof::{OnRoof, OnRoofKind};

use crate::building::{Style, WallPlane};
use crate::mesh::{Chunk, Mark, MeshBuffer, Surface, Tint, shade, tint};

/// How deep the foot of a thing goes into the tiles, in metres.
const SUNK: f32 = 0.06;
/// The least a face looks up to count as roof: walls do not.
const LOOKS_UP: f32 = 0.3;
/// The frame of what lies in the roof: how high above the tiles, how wide
/// around each pane.
const FRAME: (f32, f32) = (0.1, 0.06);
/// Grey of zinc and steel, for what nobody saw the colour of.
const STEEL: Tint = [0.46, 0.47, 0.48, 1.0];

/// Panes that lie in a roof, side by side and row by row.
struct Panes {
    /// How wide and how deep one is, about, in metres.
    size: (f32, f32),
    /// The most of them along the width and along the depth.
    most: (f32, f32),
    /// The colour of the glass, and of the frame where nobody saw it.
    glass: Tint,
    frame: Tint,
}

/// The panes of a skylight.
const WINDOWS: Panes = Panes {
    size: (1.1, 1.5),
    most: (12.0, 3.0),
    glass: [0.55, 0.62, 0.68, 1.0],
    frame: STEEL,
};
/// Solar panels: a metre by a metre and two thirds each, as they are sold;
/// nearly black, in a thin frame of aluminium.
const PANELS: Panes = Panes {
    size: (1.0, 1.65),
    most: (24.0, 12.0),
    glass: [0.022, 0.03, 0.055, 1.0],
    frame: [0.3, 0.31, 0.33, 1.0],
};

/// The faces of a roof, as seen from above: how high it is at a point.
struct Lie(Vec<[Vec3; 3]>);

/// The roof at a point: how high, and how much higher a metre to the east
/// and a metre to the north.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Tile {
    height: f32,
    slope: Vec2,
}

impl Lie {
    /// What looks up among the faces added since a mark, near some things.
    fn under(things: &[OnRoof], chunk: &Chunk, since: &Mark) -> Self {
        let near = |corners: &[Vec3; 3]| {
            things.iter().any(|thing| {
                let (at, reach) = (thing.at(), thing.wide().hypot(thing.deep()) * 0.5 + 0.1);
                let side = |axis: fn(&Vec3) -> f32, at: f32| {
                    corners.iter().map(axis).fold(f32::INFINITY, f32::min) <= at + reach
                        && corners.iter().map(axis).fold(f32::NEG_INFINITY, f32::max) >= at - reach
                };
                side(|p| p.x, at.x) && side(|p| -p.z, at.y)
            })
        };
        Self(
            chunk
                .triangles_since(since)
                .filter(|[a, b, c]| {
                    let normal = (b - a).cross(c - a);
                    normal.y > LOOKS_UP * normal.length()
                })
                .filter(near)
                .collect(),
        )
    }

    /// The highest face over a point of the plan.
    fn at(&self, point: Vec2) -> Option<Tile> {
        let mut found: Option<Tile> = None;
        for [a, b, c] in &self.0 {
            let plan = |p: &Vec3| Vec2::new(p.x, -p.z);
            let (u, v, w) = (plan(b) - plan(a), plan(c) - plan(a), point - plan(a));
            let area = u.perp_dot(v);
            if area.abs() < 1e-8 {
                continue;
            }
            let (s, t) = (w.perp_dot(v) / area, u.perp_dot(w) / area);
            if s < -1e-4 || t < -1e-4 || s + t > 1.0 + 1e-4 {
                continue;
            }
            let (up, vp) = (b.y - a.y, c.y - a.y);
            let height = a.y + s * up + t * vp;
            if found.is_none_or(|known| height > known.height) {
                let slope = Vec2::new(up * v.y - vp * u.y, vp * u.x - up * v.x) / area;
                found = Some(Tile { height, slope });
            }
        }
        found
    }
}

/// Where a thing stands: itself, the roof under its middle and under each of
/// its corners.
struct Stand<'a> {
    thing: &'a OnRoof,
    tile: Tile,
    corners: [Vec2; 4],
    /// The roof at each corner; where there is none (a corner flush with the
    /// wall) as if the slope under the middle went on.
    under: [f32; 4],
}

impl<'a> Stand<'a> {
    fn on(thing: &'a OnRoof, lie: &Lie) -> Option<Self> {
        let tile = lie.at(thing.at())?;
        let corners = thing.corners();
        let under = corners.map(|corner| {
            let beyond = tile.height + tile.slope.dot(corner - thing.at());
            lie.at(corner).map_or(beyond, |found| found.height)
        });
        Some(Self {
            thing,
            tile,
            corners,
            under,
        })
    }

    /// Where the lowest corner meets the roof, a little inside it.
    fn foot(&self) -> f32 {
        self.under.into_iter().fold(self.tile.height, f32::min) - SUNK
    }

    /// The top of the thing.
    fn top(&self) -> f32 {
        self.tile.height + self.thing.kind().rises()
    }

    /// The middle of the thing at some height.
    fn middle(&self, height: f32) -> Vec3 {
        to_world(self.thing.at(), height)
    }

    /// The way along its width, in the world.
    fn along(&self) -> Vec3 {
        let towards = self.thing.towards();
        Vec3::new(towards.y, 0.0, towards.x)
    }

    /// The wall on the side it looks: from the corner on the left of who
    /// looks at it from outside.
    fn front(&self) -> WallPlane {
        let [left, .., right] = self.corners;
        WallPlane::new(right, (left - right).normalize_or(Vec2::X), 0.0)
    }

    /// A box around its middle between two heights, larger than it by `out`
    /// on every side.
    fn block(
        &self,
        mesh: &mut MeshBuffer,
        (low, high): (f32, f32),
        out: f32,
        tile: f32,
        colour: Tint,
    ) {
        let size = self.size(high - low, out);
        mesh.block(self.middle(low), self.along(), size, tile, colour);
    }

    /// Its width, a height and its depth, larger by `out` on every side.
    fn size(&self, height: f32, out: f32) -> Vec3 {
        Vec3::new(
            (self.thing.wide() + 2.0 * out).max(0.02),
            height.max(0.01),
            (self.thing.deep() + 2.0 * out).max(0.02),
        )
    }
}

/// Builds what stands on the roof of a building: the building, roof and all,
/// is what the chunk got since the mark, on level ground.
pub(crate) fn things(building: &Building, style: &Style, since: &Mark, chunk: &mut Chunk) {
    if building.on_roof().is_empty() {
        return;
    }
    let lie = Lie::under(building.on_roof(), chunk, since);
    let tiles = crate::roof::tile_tint(building);
    for thing in building.on_roof() {
        // No roof there: nothing to stand on.
        let Some(stand) = Stand::on(thing, &lie) else {
            continue;
        };
        match thing.kind() {
            OnRoofKind::Chimney { cap, .. } => stack::chimney(&stand, cap, style, tiles, chunk),
            OnRoofKind::Flue { .. } => stack::flue(&stand, chunk),
            OnRoofKind::Dormer { roof, .. } => dormer::dormer(&stand, roof, style, tiles, chunk),
            OnRoofKind::Skylight => panes(&stand, &WINDOWS, chunk),
            OnRoofKind::Panels => panes(&stand, &PANELS, chunk),
            OnRoofKind::Deck { edge, .. } => terrace::deck(&stand, edge, style, chunk),
            OnRoofKind::Pocket => terrace::pocket(&stand, style, since, chunk),
            OnRoofKind::Hut { .. } => hut(&stand, style, chunk),
            OnRoofKind::Plant { .. } => plant(&stand, chunk),
        }
    }
}

/// Panes in a frame of metal, lying in the slope a hand above the tiles:
/// one for a window of a roof, rows of them for a whole glazing or for a
/// roof that makes electricity.
fn panes(stand: &Stand, kind: &Panes, chunk: &mut Chunk) {
    let (thing, tile) = (stand.thing, stand.tile);
    let raised = |point: Vec2, by: f32| {
        let rise = tile.slope.dot(point - thing.at());
        to_world(point, tile.height + rise + by)
    };
    let frame = thing.colour().map_or(kind.frame, tint);
    let mesh = chunk.surface(Surface::Metal);
    let size = Surface::Metal.tile_metres();
    face(
        mesh,
        stand.corners.map(|corner| raised(corner, FRAME.0)),
        size,
        frame,
    );
    for (index, corner) in stand.corners.iter().enumerate() {
        let next = stand.corners[(index + 1) % 4];
        let side = [
            raised(*corner, -SUNK),
            raised(next, -SUNK),
            raised(next, FRAME.0),
            raised(*corner, FRAME.0),
        ];
        face(mesh, side, size, shade(frame, 0.85));
    }
    let count = |side: f32, pane: f32, most: f32| (side / pane).round().clamp(1.0, most);
    let (columns, rows) = (
        count(thing.wide(), kind.size.0, kind.most.0),
        count(thing.deep(), kind.size.1, kind.most.1),
    );
    let (ahead, right) = (thing.towards(), -thing.towards().perp());
    let cell = Vec2::new(thing.wide() / columns, thing.deep() / rows);
    // Half of what is glass in each cell: the frame shows around it.
    let half = (cell * 0.5 - FRAME.1).max(cell * 0.2);
    let glass = chunk.surface(Surface::Glass);
    for column in 0..columns as usize {
        for row in 0..rows as usize {
            let middle = thing.at()
                + right * (cell.x * (column as f32 + 0.5) - thing.wide() * 0.5)
                + ahead * (cell.y * (row as f32 + 0.5) - thing.deep() * 0.5);
            let pane = [(-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0), (1.0, 1.0)]
                .map(|(x, y)| middle + right * (half.x * x) + ahead * (half.y * y))
                .map(|corner| raised(corner, FRAME.0 + 0.012));
            face(glass, pane, Surface::Glass.tile_metres(), kind.glass);
        }
    }
}

/// The head of a staircase or of a lift: four walls, a slab over them, a
/// door on the side it looks.
fn hut(stand: &Stand, style: &Style, chunk: &mut Chunk) {
    const SLAB: (f32, f32) = (0.16, 0.14);
    let (foot, top) = (stand.foot(), stand.top());
    let colour = stand.thing.colour().map_or(style.wall_tint, tint);
    let wall = wall_of(stand, style);
    let walls = (foot, top - SLAB.0);
    stand.block(chunk.surface(wall), walls, 0.0, wall.tile_metres(), colour);
    chunk.made_of(Surface::Plaster, Matter::Stone).slab(
        stand.middle(top - SLAB.0),
        stand.along(),
        stand.size(SLAB.0, SLAB.1),
        Surface::Plaster.tile_metres(),
        [0.62, 0.61, 0.59, 1.0],
    );
    let [left, .., right] = stand.corners;
    let threshold = stand.under[0].max(stand.under[3]) + 0.05;
    let (width, height) = (0.85_f32, 2.0_f32);
    if left.distance(right) > width + 0.3 && top - SLAB.0 - threshold > height + 0.05 {
        let plane = stand.front();
        let middle = left.distance(right) * 0.5;
        plane.panel(
            chunk.surface(Surface::Door),
            (middle - width * 0.5, middle + width * 0.5),
            (threshold, threshold + height),
            0.03,
            style.door_tint,
            false,
        );
    }
}

/// A machine: a box of metal on the roof, dark where the air goes in.
fn plant(stand: &Stand, chunk: &mut Chunk) {
    let (foot, top) = (stand.foot(), stand.top());
    let colour = stand.thing.colour().map_or(shade(STEEL, 1.4), tint);
    let tile = Surface::Metal.tile_metres();
    let mesh = chunk.surface(Surface::Metal);
    stand.block(mesh, (foot, top), 0.0, tile, colour);
    let across = stand.corners[0].distance(stand.corners[3]);
    let low = stand.under[0].max(stand.under[3]);
    let (margin, height) = ((across * 0.12).min(0.2), top - low);
    if height > 0.3 && across > 0.4 {
        stand.front().rect(
            mesh,
            tile,
            (margin, across - margin),
            (low + height * 0.2, top - height * 0.15),
            0.015,
            [0.06, 0.06, 0.07, 1.0],
        );
    }
}

/// What the walls of a small building on a roof are drawn with: as those
/// below, or plaster where somebody saw their colour.
fn wall_of(stand: &Stand, style: &Style) -> Surface {
    if stand.thing.colour().is_some() {
        Surface::Plaster
    } else {
        style.wall
    }
}

/// A flat face with four corners, counter-clockwise from the front, its
/// texture running along its first side.
fn face(mesh: &mut MeshBuffer, corners: [Vec3; 4], tile: f32, colour: Tint) {
    let along = (corners[1] - corners[0]).normalize_or(Vec3::X);
    let normal = (corners[1] - corners[0])
        .cross(corners[2] - corners[0])
        .normalize_or(Vec3::Y);
    mesh.quad_mapped(corners, along, along.cross(normal), tile, colour);
}

#[cfg(test)]
mod tests;
