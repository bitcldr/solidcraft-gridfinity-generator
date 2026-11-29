//! Bin footprints made of grid cells, like tetris pieces (port of `binShape.py`): which cells a
//! bin covers and the outline around them. Cells are (x, y) with x along the bin width and y along
//! its length, both from the front left corner.
//!
//! The dialog takes a shape as text: a row of `#` (a cell) and `.` (no cell) per row of feet, from
//! the back row to the front one, the rows separated by `/`. An L three feet long with its foot
//! to the right is `#../#../###`.

use std::collections::{BTreeMap, BTreeSet};

pub type Cell = (i64, i64);

pub const ERROR_EMPTY: &str = "pick at least one cell";
pub const ERROR_NOT_CONNECTED: &str = "all cells must form one piece, joined along their sides";
pub const ERROR_HOLES: &str = "shapes with holes are not supported";

const NEIGHBOURS: [(i64, i64); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

/// Every cell of a `columns` by `rows` grid.
pub fn rectangle(columns: i64, rows: i64) -> Vec<Cell> {
    (0..columns).flat_map(|x| (0..rows).map(move |y| (x, y))).collect()
}

/// The cells of a shape text, rows from the back: the first row is the highest y.
pub fn parse(text: &str) -> Result<Vec<Cell>, String> {
    let rows: Vec<&str> = text.split(['/', '\n']).map(str::trim).filter(|r| !r.is_empty()).collect();
    let mut cells = vec![];
    for (i, row) in rows.iter().enumerate() {
        let y = (rows.len() - 1 - i) as i64;
        for (x, c) in row.chars().filter(|c| !c.is_whitespace()).enumerate() {
            match c {
                '#' | 'x' | 'X' | '1' => cells.push((x as i64, y)),
                '.' | '-' | '0' | '_' => {}
                other => return Err(format!("`{other}` is neither # (a cell) nor . (no cell)")),
            }
        }
    }
    Ok(normalize(&cells, i64::MAX, i64::MAX))
}

/// A shape as text, for the cells of a `columns` by `rows` grid.
pub fn format(cells: &[Cell], columns: i64, rows: i64) -> String {
    let filled: BTreeSet<Cell> = cells.iter().copied().collect();
    (0..rows).rev().map(|y| (0..columns).map(|x| if filled.contains(&(x, y)) { '#' } else { '.' }).collect::<String>()).collect::<Vec<_>>().join("/")
}

/// The cells within the grid, each once, sorted by column then row.
pub fn normalize(cells: &[Cell], columns: i64, rows: i64) -> Vec<Cell> {
    let set: BTreeSet<Cell> = cells.iter().copied().filter(|&(x, y)| (0..columns).contains(&x) && (0..rows).contains(&y)).collect();
    set.into_iter().collect()
}

pub fn is_rectangle(cells: &[Cell], columns: i64, rows: i64) -> bool {
    normalize(cells, columns, rows) == rectangle(columns, rows)
}

/// The same shape in cells `factor` times smaller.
pub fn split_cells(cells: &[Cell], factor: i64) -> Vec<Cell> {
    let set: BTreeSet<Cell> = cells.iter().flat_map(|&(x, y)| (0..factor).flat_map(move |dx| (0..factor).map(move |dy| (x * factor + dx, y * factor + dy)))).collect();
    set.into_iter().collect()
}

/// A shape drawn in feet, `columns` by `rows` of them, in cells of the outline grid, `per_foot`
/// along a foot. The last column or row of a size ending in a half has half feet: one cell.
pub fn foot_shape_to_outline(cells: &[Cell], columns: f64, rows: f64, per_foot: i64) -> Vec<Cell> {
    normalize(&split_cells(cells, per_foot), (columns * per_foot as f64).round() as i64, (rows * per_foot as f64).round() as i64)
}

pub fn is_connected(cells: &[Cell]) -> bool {
    let mut remaining: BTreeSet<Cell> = cells.iter().copied().collect();
    let Some(&first) = remaining.iter().next() else { return false };
    remaining.remove(&first);
    let mut stack = vec![first];
    while let Some((x, y)) = stack.pop() {
        for (dx, dy) in NEIGHBOURS {
            if remaining.remove(&(x + dx, y + dy)) {
                stack.push((x + dx, y + dy));
            }
        }
    }
    remaining.is_empty()
}

/// Empty cells closed in by the shape. Empty space only leaks out along sides, so two cells
/// touching at a corner with empty cells beside them close one of those in.
pub fn has_holes(cells: &[Cell]) -> bool {
    let filled: BTreeSet<Cell> = cells.iter().copied().collect();
    if filled.is_empty() {
        return false;
    }
    let min_x = filled.iter().map(|c| c.0).min().unwrap() - 1;
    let max_x = filled.iter().map(|c| c.0).max().unwrap() + 1;
    let min_y = filled.iter().map(|c| c.1).min().unwrap() - 1;
    let max_y = filled.iter().map(|c| c.1).max().unwrap() + 1;
    let mut outside = BTreeSet::from([(min_x, min_y)]);
    let mut stack = vec![(min_x, min_y)];
    while let Some((x, y)) = stack.pop() {
        for (dx, dy) in NEIGHBOURS {
            let n = (x + dx, y + dy);
            if (min_x..=max_x).contains(&n.0) && (min_y..=max_y).contains(&n.1) && !filled.contains(&n) && outside.insert(n) {
                stack.push(n);
            }
        }
    }
    let empty = (max_x - min_x + 1) * (max_y - min_y + 1) - filled.len() as i64;
    (outside.len() as i64) < empty
}

/// Why a shape cannot be built, none when it can.
pub fn shape_error(cells: &[Cell]) -> Option<&'static str> {
    if cells.is_empty() {
        Some(ERROR_EMPTY)
    } else if !is_connected(cells) {
        Some(ERROR_NOT_CONNECTED)
    } else if has_holes(cells) {
        Some(ERROR_HOLES)
    } else {
        None
    }
}

/// A corner of the outline: where it is in grid units, and whether it points out of the shape.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Corner {
    pub x: i64,
    pub y: i64,
    pub convex: bool,
}

/// The corners around a valid shape in grid units, counterclockwise from the lowest corner of the
/// leftmost column.
pub fn outline(cells: &[Cell]) -> Vec<Corner> {
    let filled: BTreeSet<Cell> = cells.iter().copied().collect();
    // The sides of the cells facing out, directed so the shape is on their left.
    let mut edges: BTreeMap<Cell, Cell> = BTreeMap::new();
    for &(x, y) in &filled {
        if !filled.contains(&(x, y - 1)) {
            edges.insert((x, y), (x + 1, y));
        }
        if !filled.contains(&(x + 1, y)) {
            edges.insert((x + 1, y), (x + 1, y + 1));
        }
        if !filled.contains(&(x, y + 1)) {
            edges.insert((x + 1, y + 1), (x, y + 1));
        }
        if !filled.contains(&(x - 1, y)) {
            edges.insert((x, y + 1), (x, y));
        }
    }
    let start = *edges.keys().next().expect("a shape has cells");
    let mut points = vec![start];
    let mut point = edges[&start];
    while point != start {
        points.push(point);
        point = edges[&point];
    }
    let n = points.len();
    (0..n)
        .filter_map(|i| {
            let (p, prev, next) = (points[i], points[(i + n - 1) % n], points[(i + 1) % n]);
            let incoming = (p.0 - prev.0, p.1 - prev.1);
            let outgoing = (next.0 - p.0, next.1 - p.1);
            let turn = incoming.0 * outgoing.1 - incoming.1 * outgoing.0;
            (turn != 0).then_some(Corner { x: p.0, y: p.1, convex: turn > 0 })
        })
        .collect()
}

fn sign(v: i64) -> i64 {
    v.signum()
}

/// The direction a corner moves when the outline moves in by 1: the left normals of both sides
/// it joins, added up. Each side keeps its direction, so the corner moves along both.
pub fn inset_direction(corners: &[Corner], i: usize) -> (i64, i64) {
    let n = corners.len();
    let (c, prev, next) = (corners[i], corners[(i + n - 1) % n], corners[(i + 1) % n]);
    let left = |dx: i64, dy: i64| (-sign(dy), sign(dx));
    let a = left(c.x - prev.x, c.y - prev.y);
    let b = left(next.x - c.x, next.y - c.y);
    (a.0 + b.0, a.1 + b.1)
}

/// The radius of a corner of the outline moved in by `offset`: every corner is centred where a
/// bin's corner is, so outer ones get smaller as the outline moves in, inner ones bigger.
pub fn corner_radius(convex: bool, cell_corner_radius: f64, offset: f64) -> f64 {
    if convex { cell_corner_radius - offset } else { cell_corner_radius + offset }
}

/// The grid points along the outline where feet meet under the outer wall: every point along a
/// side and every inner corner. Outer corners have a single foot under them.
pub fn wall_junctions(cells: &[Cell]) -> Vec<Cell> {
    let corners = outline(cells);
    let n = corners.len();
    let mut junctions = vec![];
    for i in 0..n {
        let (c, next) = (corners[i], corners[(i + 1) % n]);
        if !c.convex {
            junctions.push((c.x, c.y));
        }
        let (dx, dy) = (sign(next.x - c.x), sign(next.y - c.y));
        let steps = (next.x - c.x).abs() + (next.y - c.y).abs();
        junctions.extend((1..steps).map(|s| (c.x + dx * s, c.y + dy * s)));
    }
    junctions.sort_unstable();
    junctions
}

/// The inner corners of the outline with the direction of the empty cell beside them, (-1, -1)
/// for the one left of and in front of the corner.
pub fn inner_corner_openings(cells: &[Cell]) -> BTreeMap<Cell, (i64, i64)> {
    let filled: BTreeSet<Cell> = cells.iter().copied().collect();
    let mut openings = BTreeMap::new();
    for c in outline(cells).into_iter().filter(|c| !c.convex) {
        for (dx, dy) in [(-1, -1), (1, -1), (-1, 1), (1, 1)] {
            // Cells meeting at a grid point start there or one before it.
            if !filled.contains(&(c.x + dx.min(0), c.y + dy.min(0))) {
                openings.insert((c.x, c.y), (dx, dy));
            }
        }
    }
    openings
}

/// The grid lines where feet meet or the grid ends, along a side `cells` feet long, in outline
/// cells `per_foot` to a foot.
pub fn foot_lines(cells: f64, per_foot: i64) -> BTreeSet<i64> {
    let total = (cells * per_foot as f64).round() as i64;
    (0..=((cells - 1e-6).ceil() as i64)).map(|i| (i * per_foot).min(total)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const L: [Cell; 4] = [(0, 0), (1, 0), (0, 1), (0, 2)];

    fn corner(x: i64, y: i64, convex: bool) -> Corner {
        Corner { x, y, convex }
    }

    #[test]
    fn text_rows_run_from_the_back() {
        assert_eq!(parse("#./#./##").unwrap(), [(0, 0), (0, 1), (0, 2), (1, 0)]);
        assert_eq!(format(&L, 2, 3), "#./#./##");
        assert_eq!(parse(" ## / #. ").unwrap(), [(0, 0), (0, 1), (1, 1)]);
        assert!(parse("#?").unwrap_err().contains('?'));
    }

    #[test]
    fn normalize_drops_cells_outside_the_grid_and_repeats() {
        assert_eq!(normalize(&[(1, 0), (0, 0), (1, 0), (2, 0), (0, -1)], 2, 1), [(0, 0), (1, 0)]);
        assert!(is_rectangle(&rectangle(2, 3), 2, 3));
        assert!(!is_rectangle(&L, 2, 3));
    }

    #[test]
    fn shape_errors() {
        assert_eq!(shape_error(&[]), Some(ERROR_EMPTY));
        assert_eq!(shape_error(&[(0, 0), (2, 0)]), Some(ERROR_NOT_CONNECTED));
        assert_eq!(shape_error(&[(0, 0), (1, 1)]), Some(ERROR_NOT_CONNECTED));
        let ring: Vec<Cell> = rectangle(3, 3).into_iter().filter(|&c| c != (1, 1)).collect();
        assert_eq!(shape_error(&ring), Some(ERROR_HOLES));
        assert_eq!(shape_error(&[(0, 0), (1, 0), (2, 0), (0, 1), (2, 1), (0, 2), (1, 2)]), Some(ERROR_HOLES));
        assert_eq!(shape_error(&L), None);
        assert_eq!(shape_error(&rectangle(3, 2)), None);
    }

    #[test]
    fn outlines() {
        assert_eq!(outline(&rectangle(2, 3)), [corner(0, 0, true), corner(2, 0, true), corner(2, 3, true), corner(0, 3, true)]);
        assert_eq!(outline(&L), [corner(0, 0, true), corner(2, 0, true), corner(2, 1, true), corner(1, 1, false), corner(1, 3, true), corner(0, 3, true)]);
        let plus = [(1, 0), (0, 1), (1, 1), (2, 1), (1, 2)];
        let corners = outline(&plus);
        assert_eq!(corners.len(), 12);
        assert_eq!(corners.iter().filter(|c| !c.convex).count(), 4);
    }

    #[test]
    fn junctions_and_openings() {
        assert_eq!(wall_junctions(&rectangle(3, 2)), [(0, 1), (1, 0), (1, 2), (2, 0), (2, 2), (3, 1)]);
        assert_eq!(wall_junctions(&L), [(0, 1), (0, 2), (1, 0), (1, 1), (1, 2)]);
        assert!(wall_junctions(&[(0, 0)]).is_empty());
        assert_eq!(inner_corner_openings(&L), BTreeMap::from([((1, 1), (1, 1))]));
        assert!(inner_corner_openings(&rectangle(2, 2)).is_empty());
        let plus = [(1, 0), (0, 1), (1, 1), (2, 1), (1, 2)];
        assert_eq!(inner_corner_openings(&plus), BTreeMap::from([((1, 1), (-1, -1)), ((2, 1), (1, -1)), ((2, 2), (1, 1)), ((1, 2), (-1, 1))]));
    }

    #[test]
    fn insets_move_every_side_in() {
        let corners = outline(&L);
        let directions: Vec<(i64, i64)> = (0..corners.len()).map(|i| inset_direction(&corners, i)).collect();
        // The inner corner moves away from the notch, further into the shape.
        assert_eq!(directions, [(1, 1), (-1, 1), (-1, -1), (-1, -1), (-1, -1), (1, -1)]);
        assert!((corner_radius(true, 4.0, 0.25) - 3.75).abs() < 1e-12);
        assert!((corner_radius(false, 4.0, 0.25) - 4.25).abs() < 1e-12);
    }

    #[test]
    fn foot_shapes_in_outline_cells() {
        assert_eq!(split_cells(&[(0, 0), (1, 0)], 2), [(0, 0), (0, 1), (1, 0), (1, 1), (2, 0), (2, 1), (3, 0), (3, 1)]);
        assert_eq!(foot_shape_to_outline(&[(0, 0), (1, 0)], 1.5, 1.0, 2), [(0, 0), (0, 1), (1, 0), (1, 1), (2, 0), (2, 1)]);
        assert_eq!(foot_shape_to_outline(&L, 2.0, 3.0, 1), L.iter().copied().collect::<BTreeSet<_>>().into_iter().collect::<Vec<_>>());
        assert_eq!(foot_lines(2.5, 2), BTreeSet::from([0, 2, 4, 5]));
        assert_eq!(foot_lines(3.0, 1), BTreeSet::from([0, 1, 2, 3]));
    }
}
