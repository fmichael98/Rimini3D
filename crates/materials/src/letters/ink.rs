//! Fills an outline with ink: how much of each square of a little picture
//! the letter covers.

use super::truetype::Point;

/// Lines a row of the picture is looked at along. Along each the edges are
/// found exactly, so upright strokes are as sharp as they can be.
const LINES: u8 = 8;

/// How much of each square of a picture `wide` by `high` a letter covers,
/// from 0 to 1, rows from the top. An em is `em` squares, and the letter
/// begins `left` squares from the left side and stands `up` squares above
/// the lower one.
pub(super) fn filled(
    rings: &[Vec<Point>],
    em: f32,
    (left, up): (f32, f32),
    (wide, high): (usize, usize),
) -> Vec<f32> {
    let mut picture = vec![0.0_f32; wide * high];
    // Every edge as from its lower end to its upper one, in squares from the
    // upper left corner, and which way the ring went.
    let place = |[x, y]: Point| [left + x * em, high as f32 - up - y * em];
    let edges: Vec<(Point, Point, i32)> = rings
        .iter()
        .flat_map(|ring| {
            (0..ring.len()).map(move |index| (ring[index], ring[(index + 1) % ring.len()]))
        })
        .map(|(a, b)| (place(a), place(b)))
        .filter(|(a, b)| a[1] != b[1])
        .map(|(a, b)| if a[1] < b[1] { (a, b, 1) } else { (b, a, -1) })
        .collect();
    let mut crossings: Vec<(f32, i32)> = Vec::new();
    for (row, squares) in picture.chunks_exact_mut(wide.max(1)).enumerate() {
        for line in 0..LINES {
            let y = row as f32 + (f32::from(line) + 0.5) / f32::from(LINES);
            crossings.clear();
            crossings.extend(
                edges
                    .iter()
                    .filter(|(a, b, _)| a[1] <= y && y < b[1])
                    .map(|(a, b, way)| (a[0] + (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]), *way)),
            );
            crossings.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut around = 0;
            for pair in crossings.windows(2) {
                around += pair[0].1;
                // Strokes that cross each other are ink all the same.
                if around != 0 {
                    cover(squares, (pair[0].0, pair[1].0), 1.0 / f32::from(LINES));
                }
            }
        }
    }
    picture
}

/// Adds a stroke along a row: to each square as much as it covers of it.
fn cover(squares: &mut [f32], (from, to): (f32, f32), ink: f32) {
    let (from, to) = (from.max(0.0), to.min(squares.len() as f32));
    if to <= from {
        return;
    }
    let last = (to.ceil() as usize).min(squares.len());
    for (index, square) in squares
        .iter_mut()
        .enumerate()
        .take(last)
        .skip(from as usize)
    {
        let side = index as f32;
        *square += (to.min(side + 1.0) - from.max(side)).max(0.0) * ink;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_square_covers_its_squares_and_half_of_those_on_its_edge() {
        // Half an em wide and high, from a quarter of an em on: at ten squares
        // an em it goes from 2.5 to 7.5.
        let ring = vec![[0.25, 0.25], [0.75, 0.25], [0.75, 0.75], [0.25, 0.75]];
        let picture = filled(&[ring], 10.0, (0.0, 0.0), (10, 10));
        let at = |x: usize, y: usize| picture[y * 10 + x];
        assert!((at(5, 5) - 1.0).abs() < 1e-4 && at(0, 0) == 0.0);
        assert!((at(2, 5) - 0.5).abs() < 1e-4 && (at(5, 2) - 0.5).abs() < 1e-4);
        assert!((at(2, 2) - 0.25).abs() < 1e-4);
        assert!((picture.iter().sum::<f32>() - 25.0).abs() < 1e-3);
    }

    #[test]
    fn rings_that_overlap_are_ink_and_one_that_goes_the_other_way_is_a_hole() {
        let ring = |a: f32, b: f32| vec![[a, a], [b, a], [b, b], [a, b]];
        let ink = |rings: &[Vec<Point>]| -> f32 {
            filled(rings, 10.0, (0.0, 0.0), (10, 10)).iter().sum()
        };
        assert!((ink(&[ring(0.0, 0.6), ring(0.4, 1.0)]) - 68.0).abs() < 1e-3);
        let mut hole = ring(0.3, 0.7);
        hole.reverse();
        assert!((ink(&[ring(0.0, 1.0), hole]) - 84.0).abs() < 1e-3);
    }
}
