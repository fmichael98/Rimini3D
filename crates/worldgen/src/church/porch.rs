//! What stands low against the front: the porch between its posts of pale
//! stone, closed by leaves of dark bronze, and the two wings under their
//! roofs of copper.

use super::{
    BRONZE, Bed, DARK_COPPER, Frame, MeshBuffer, Parts, Site, Span, Tint, Vec3, bar, boxed,
    moulding, shade,
};
use crate::turned::plate;

/// The posts of the porch: how wide, how deep.
const POST: (f32, f32) = (0.46, 0.42);
/// The stone beam over the doors, the roof over it and how far that goes
/// beyond the posts.
const BEAM: f32 = 0.36;
const ROOF: (f32, f32) = (0.26, 0.4);
/// The sill, one step up.
const SILL: f32 = 0.1;
/// How high the panels of a leaf of the door end, as parts of it.
const PANELS: [Span; 5] = [
    (0.03, 0.27),
    (0.3, 0.5),
    (0.52, 0.7),
    (0.725, 0.79),
    (0.815, 0.98),
];
/// The wings: how much their coping stands out, how high it is, the plinth.
const COPING: (f32, f32) = (0.14, 0.24);
const PLINTH: (f32, f32) = (0.06, 0.45);
/// The picture of glazed tiles on the right wing: how far from the hall and
/// how high its middle is, how wide and how high it is.
const TILES: (f32, f32, f32, f32) = (2.0, 3.0, 0.86, 1.6);

impl Site<'_> {
    /// The porch: two posts before the front and two against it, the beam,
    /// the roof, and the doors on its three open sides.
    pub(super) fn porch(&self, parts: &mut Parts) {
        let porch = &self.measures.porch;
        let ((left, right), out) = (porch.across, porch.out);
        let (wide, deep) = POST;
        let top = porch.high - ROOF.0;
        let head = top - BEAM;
        let frame = &self.frame;
        let sill = ((left - 0.1, right + 0.1), (0.0, SILL), (0.0, out + 0.12));
        boxed(&mut parts.stone, frame, sill, shade(self.stone, 0.92));
        for x in [(left, left + wide), (right - wide, right)] {
            for z in [(out - deep, out), (0.0, deep * 0.8)] {
                boxed(&mut parts.stone, frame, (x, (0.0, head), z), self.stone);
                let foot = ((x.0 - 0.05, x.1 + 0.05), (0.0, 0.42), (z.0, z.1 + 0.05));
                boxed(&mut parts.stone, frame, foot, self.stone);
            }
        }
        // The beam is of a darker stone, stained by the roof over it.
        let brown: Tint = [0.33, 0.25, 0.17, 1.0];
        let beam = ((left - 0.02, right + 0.02), (head, top), (0.0, out - 0.04));
        boxed(&mut parts.stone, frame, beam, brown);
        self.lid(parts, (left, right), out, top);
        // Four leaves in front, two on each side.
        let doors = (left + wide - 0.1, right - wide + 0.1);
        let face = Frame {
            origin: frame.at(doors.0, 0.0, out - deep + 0.02),
            x: frame.x,
            z: frame.z,
        };
        Self::leaves(&mut parts.bronze, &face, (doors.1 - doors.0, 4), head);
        Self::garlands(&mut parts.bronze, &face, doors.1 - doors.0, head);
        let side = (deep * 0.8, out - deep);
        let flank = side.1 - side.0;
        let on_the_right = Frame {
            origin: frame.at(right - 0.12, 0.0, side.1),
            x: -frame.z,
            z: frame.x,
        };
        let on_the_left = Frame {
            origin: frame.at(left + 0.12, 0.0, side.0),
            x: frame.z,
            z: -frame.x,
        };
        for face in [&on_the_right, &on_the_left] {
            Self::leaves(&mut parts.bronze, face, (flank, 2), head);
            let shelf = ((-0.1, flank + 0.1), (2.42, 2.5), (0.0, 0.28));
            boxed(&mut parts.bronze, face, shelf, shade(BRONZE, 0.7));
        }
    }

    /// The flat roof of the porch: a dark edge, a white line under it, and
    /// copper that rises a little towards the hall.
    fn lid(&self, parts: &mut Parts, (left, right): Span, out: f32, top: f32) {
        let more = ROOF.1;
        let frame = &self.frame;
        let x = (left - more, right + more);
        let under = (x, (top, top + 0.1), (0.0, out + more));
        boxed(&mut parts.stone, frame, under, shade(self.stone, 0.98));
        let edge = (
            (x.0 - 0.03, x.1 + 0.03),
            (top + 0.1, top + ROOF.0),
            (0.0, out + more + 0.03),
        );
        boxed(&mut parts.copper, frame, edge, shade(DARK_COPPER, 0.35));
        let eave = top + ROOF.0;
        let rise = 0.24;
        let front = out + more;
        let corners = [
            frame.at(x.0, eave, front),
            frame.at(x.1, eave, front),
            frame.at(right - 0.3, eave + rise, 0.0),
            frame.at(left + 0.3, eave + rise, 0.0),
        ];
        let copper = shade(self.copper, 0.95);
        crate::turned::face(&mut parts.copper, &corners, Vec3::Y, copper);
        for (hand, end, back) in [
            (1.0, corners[1], corners[2]),
            (-1.0, corners[0], corners[3]),
        ] {
            let foot = frame.at(if hand > 0.0 { x.1 } else { x.0 }, eave, 0.0);
            let toward = Vec3::Y + frame.x * hand;
            crate::turned::face(&mut parts.copper, &[end, foot, back], toward, copper);
        }
    }

    /// Leaves of bronze side by side, each with its five panels.
    fn leaves(mesh: &mut MeshBuffer, face: &Frame, (wide, count): (f32, u8), head: f32) {
        let whole = [
            face.at(0.0, SILL, 0.0),
            face.at(wide, SILL, 0.0),
            face.at(wide, head, 0.0),
            face.at(0.0, head, 0.0),
        ];
        Frame::panel(mesh, whole, face.z, face.x, BRONZE);
        let leaf = wide / f32::from(count);
        let high = head - SILL;
        for index in 0..count {
            let x = leaf * f32::from(index);
            // A raised border between two leaves.
            if index > 0 {
                let border = ((x - 0.035, x + 0.035), (SILL, head), (0.0, 0.05));
                boxed(mesh, face, border, shade(BRONZE, 1.15));
            }
            let middle = x + leaf * 0.5;
            let reach = leaf * 0.5 - 0.12;
            for (row, (from, to)) in PANELS.into_iter().enumerate() {
                let y = (SILL + high * from, SILL + high * to);
                for (part, thick, tone) in [(1.0, 0.035, 1.3), (0.78, 0.055, 0.85)] {
                    let inset = (1.0 - part) * 0.4;
                    let outline = [
                        (middle - reach * part, y.0 + inset),
                        (middle + reach * part, y.0 + inset),
                        (middle + reach * part, y.1 - inset),
                        (middle - reach * part, y.1 - inset),
                    ];
                    if y.1 - y.0 < inset * 3.0 {
                        continue;
                    }
                    let at = face.at(0.0, 0.0, 0.0);
                    let ways = (face.x, face.z);
                    // The rain washes the upper panels greener.
                    let green = 1.0 + 0.12 * row as f32;
                    let tint = [
                        BRONZE[0] * tone,
                        BRONZE[1] * tone * green,
                        BRONZE[2] * tone * green,
                        1.0,
                    ];
                    plate(mesh, at, ways, &outline, thick, tint);
                }
            }
        }
    }

    /// Two garlands of bronze across the upper panels.
    fn garlands(mesh: &mut MeshBuffer, face: &Frame, wide: f32, head: f32) {
        const LUMPS: i8 = 6;
        for middle in [wide * 0.25, wide * 0.75] {
            for lump in -LUMPS..=LUMPS {
                let part = f32::from(lump) / f32::from(LUMPS);
                let x = middle + part * wide * 0.2;
                let y = head - 0.98 + part * part * 0.72;
                let thick = 0.12 - 0.06 * part.abs();
                let at = face.at(x, y, 0.1);
                let brown = shade(
                    [0.1, 0.1, 0.065, 1.0],
                    0.85 + 0.1 * f32::from(lump.rem_euclid(3)),
                );
                mesh.blob(at, Vec3::splat(thick), 1.0, brown, 0.6);
            }
        }
    }

    /// The two wings: a wall that goes on with the front, a plinth, a coping
    /// and a roof of copper that leans on the hall.
    pub(super) fn wings(&self, parts: &mut Parts) {
        let wings = &self.measures.wings;
        let walls = &self.measures.walls;
        let (left, right) = self.church.front();
        let sides = [
            (right, wings.ends.1, walls[walls.len() - 2]),
            (left, wings.ends.0, walls[1]),
        ];
        for (from, to, back) in sides {
            let hand = (to - from).signum();
            let frame = &self.frame;
            let stone = &mut parts.stone;
            let front = [(from, 0.0), (to, 0.0), (to, wings.high), (from, wings.high)];
            frame.upright(stone, 1.0, 0.0, &front, self.stone);
            let (end, far) = (frame.at(to, 0.0, 0.0), frame.at(back.0, 0.0, back.1));
            let flank = [
                end,
                far,
                far + Vec3::Y * wings.high,
                end + Vec3::Y * wings.high,
            ];
            Frame::panel(stone, flank, frame.x * hand, frame.z, self.stone);
            // Plinth and coping go round the corner; out is on their right.
            let mut path = vec![(from, 0.0), (to, 0.0), back];
            if hand > 0.0 {
                path.reverse();
            }
            let bed = Bed::level(frame, 0.0);
            let plinth = [
                (0.0, 0.0),
                (PLINTH.0, 0.0),
                (PLINTH.0, PLINTH.1),
                (0.0, PLINTH.1 + 0.04),
            ];
            moulding(stone, &bed, &path, &plinth, false, self.stone);
            let bed = Bed::level(frame, wings.high - COPING.1);
            let (out, high) = COPING;
            let coping = [
                (0.0, 0.0),
                (out * 0.5, 0.0),
                (out * 0.6, high * 0.5),
                (out, high * 0.55),
                (out, high),
                (0.0, high),
            ];
            moulding(stone, &bed, &path, &coping, false, self.stone);
            let edge = [
                (0.0, 0.0),
                (out + 0.04, 0.0),
                (out + 0.04, 0.07),
                (0.0, 0.07),
            ];
            let bed = Bed::level(frame, wings.high);
            let dark = shade(DARK_COPPER, 0.35);
            moulding(&mut parts.copper, &bed, &path, &edge, false, dark);
            // The roof: from the coping up to the wall of the hall.
            let eave = wings.high + 0.07;
            let ridge = [
                frame.at(from, wings.roof, 0.0),
                frame.at(from + (back.0 - from) * 0.5, wings.roof, back.1 * 0.5),
            ];
            let outer = [
                frame.at(from, eave, out),
                frame.at(to + hand * out, eave, out),
                frame.at(back.0, eave, back.1),
            ];
            let green = [
                self.copper[0] * 0.62,
                self.copper[1] * 0.68,
                self.copper[2] * 0.5,
                1.0,
            ];
            for slope in [
                &[outer[0], outer[1], ridge[1], ridge[0]][..],
                &[outer[1], outer[2], ridge[1]][..],
            ] {
                crate::turned::face(&mut parts.copper, slope, Vec3::Y, green);
            }
            bar(
                &mut parts.copper,
                outer[1],
                ridge[1],
                (0.03, 0.03),
                4,
                shade(green, 0.7),
            );
            if hand > 0.0 {
                self.tiles(&mut parts.paint, from);
            }
        }
    }

    /// The picture of glazed tiles, without its picture: a blue border and a
    /// field of plain tiles in the colours it has from far away.
    fn tiles(&self, mesh: &mut MeshBuffer, from: f32) {
        let (away, up, wide, high) = TILES;
        let x = from + away;
        let border: Tint = [0.05, 0.06, 0.17, 1.0];
        let size = (
            (x - wide * 0.5, x + wide * 0.5),
            (up - high * 0.5, up + high * 0.5),
            (0.0, 0.03),
        );
        boxed(mesh, &self.frame, size, border);
        let colours: [Tint; 4] = [
            [0.36, 0.42, 0.4, 1.0],
            [0.38, 0.23, 0.07, 1.0],
            [0.1, 0.18, 0.31, 1.0],
            [0.2, 0.2, 0.13, 1.0],
        ];
        let (columns, rows) = (4_u8, 8_u8);
        let step = (
            (wide - 0.14) / f32::from(columns),
            (high - 0.14) / f32::from(rows),
        );
        for row in 0..rows {
            for column in 0..columns {
                let low = (
                    x - wide * 0.5 + 0.07 + step.0 * f32::from(column),
                    up - high * 0.5 + 0.07 + step.1 * f32::from(row),
                );
                let pick = usize::from((row * 5 + column * 3 + row * column) % 4);
                let tile = [
                    low,
                    (low.0 + step.0 - 0.01, low.1),
                    (low.0 + step.0 - 0.01, low.1 + step.1 - 0.01),
                    (low.0, low.1 + step.1 - 0.01),
                ];
                self.frame.upright(mesh, 1.0, 0.036, &tile, colours[pick]);
            }
        }
    }
}
