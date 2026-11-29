//! Fill area layout (port of `baseplateLayout.py`): the most whole cells an area holds, the
//! padding or a row of half cells that takes the rest, and the pieces the plate is cut into so
//! that each fits the print bed. Lengths are in millimetres.

/// Keeps sizes that exactly match the bed or a whole number of cells from being refused by float
/// noise.
const FIT_TOLERANCE: f64 = 1e-6;

/// Where the grid goes along an axis; the padding takes the rest of the space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Align {
    Start,
    Center,
    End,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AxisLayout {
    pub cells: u32,
    pub padding_start: f64,
    pub padding_end: f64,
    /// A row of half cells past the whole ones, between them and the padding.
    pub half_cells_start: bool,
    pub half_cells_end: bool,
    /// Cells of each piece along the axis, from the axis start.
    pub pieces: Vec<u32>,
}

impl AxisLayout {
    /// How far the plate reaches past the whole cells at the start, apart from the xy clearance.
    pub fn start_extent(&self, base_unit: f64) -> f64 {
        self.padding_start + if self.half_cells_start { base_unit / 2.0 } else { 0.0 }
    }

    pub fn end_extent(&self, base_unit: f64) -> f64 {
        self.padding_end + if self.half_cells_end { base_unit / 2.0 } else { 0.0 }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FillPiece {
    pub column: usize,
    pub row: usize,
    pub cell_offset_x: u32,
    pub cell_offset_y: u32,
    pub cells_x: u32,
    pub cells_y: u32,
    pub is_left_edge: bool,
    pub is_right_edge: bool,
    pub is_bottom_edge: bool,
    pub is_top_edge: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FillLayout {
    pub x: AxisLayout,
    pub y: AxisLayout,
    /// The pieces lie on the bed turned by 90 degrees.
    pub is_bed_rotated: bool,
    pub pieces: Vec<FillPiece>,
}

/// What the fill needs: the area, the print bed and the grid.
#[derive(Debug, Clone, PartialEq)]
pub struct FillInput {
    pub area_width: f64,
    pub area_length: f64,
    pub bed_width: f64,
    pub bed_length: f64,
    pub bed_margin: f64,
    pub base_width: f64,
    pub base_length: f64,
    pub xy_clearance: f64,
    pub seam_clearance: f64,
    pub align_x: Align,
    pub align_y: Align,
    pub use_half_cells: bool,
}

/// The most whole cells a plate spanning `span` holds, then a row of half cells if asked for and
/// it fits, on the side the grid is not pushed to. A plate without padding is its cells less the
/// xy clearance on both sides. Returns the cells, the padding at both ends and the half cells.
pub fn fit_axis(span: f64, base_unit: f64, xy_clearance: f64, align: Align, use_half_cells: bool) -> (u32, f64, f64, bool, bool) {
    let cells = ((span + xy_clearance * 2.0) / base_unit + FIT_TOLERANCE).floor().max(0.0);
    let mut leftover = span - (cells * base_unit - xy_clearance * 2.0);
    let (mut half_start, mut half_end) = (false, false);
    if use_half_cells && leftover + FIT_TOLERANCE >= base_unit / 2.0 {
        leftover -= base_unit / 2.0;
        if align == Align::End {
            half_start = true;
        } else {
            half_end = true;
        }
    }
    let leftover = leftover.max(0.0);
    let (start, end) = match align {
        Align::Start => (0.0, leftover),
        Align::End => (leftover, 0.0),
        Align::Center => (leftover / 2.0, leftover / 2.0),
    };
    (cells as u32, start, end, half_start, half_end)
}

/// The fewest pieces that fit the bed, cells spread as evenly as possible with the bigger pieces
/// in the middle, as the edge pieces also carry what the plate reaches past the whole cells. Outer
/// piece sides stay the xy clearance short of the cell border like a plain plate, inner ones have
/// no padding and stay the seam clearance short of it. `None` when no split fits.
pub fn split_axis(cells: u32, start_extent: f64, end_extent: f64, base_unit: f64, xy_clearance: f64, seam_clearance: f64, bed: f64) -> Option<Vec<u32>> {
    for count in 1..=cells as usize {
        let capacity = |index: usize| -> i64 {
            let start_side = if index == 0 { start_extent - xy_clearance } else { -seam_clearance };
            let end_side = if index == count - 1 { end_extent - xy_clearance } else { -seam_clearance };
            ((bed - (start_side + end_side)) / base_unit + FIT_TOLERANCE).floor() as i64
        };
        let capacities: Vec<i64> = (0..count).map(capacity).collect();
        if *capacities.iter().min().unwrap() < 1 || capacities.iter().sum::<i64>() < cells as i64 {
            continue;
        }
        let mut sizes = vec![1i64; count];
        let center = (count as f64 - 1.0) / 2.0;
        for _ in 0..(cells as usize - count) {
            let index = (0..count)
                .filter(|&i| sizes[i] < capacities[i])
                .min_by(|&a, &b| {
                    let key = |i: usize| (sizes[i], (i as f64 - center).abs(), i);
                    let (ka, kb) = (key(a), key(b));
                    ka.0.cmp(&kb.0).then(ka.1.partial_cmp(&kb.1).unwrap()).then(ka.2.cmp(&kb.2))
                })
                .expect("the capacities hold every cell");
            sizes[index] += 1;
        }
        return Some(sizes.into_iter().map(|s| s as u32).collect());
    }
    None
}

fn layout_axis(span: f64, base_unit: f64, input: &FillInput, align: Align, bed: f64) -> Option<AxisLayout> {
    let (cells, padding_start, padding_end, half_cells_start, half_cells_end) = fit_axis(span, base_unit, input.xy_clearance, align, input.use_half_cells);
    let mut axis = AxisLayout { cells, padding_start, padding_end, half_cells_start, half_cells_end, pieces: vec![] };
    axis.pieces = split_axis(cells, axis.start_extent(base_unit), axis.end_extent(base_unit), base_unit, input.xy_clearance, input.seam_clearance, bed)?;
    Some(axis)
}

/// The grid filling the area, aligned as asked and split into pieces fitting the print bed. The
/// bed is tried both ways round; the one needing fewer pieces wins.
pub fn compute_fill_layout(input: &FillInput) -> Result<FillLayout, String> {
    if fit_axis(input.area_width, input.base_width, input.xy_clearance, input.align_x, false).0 < 1
        || fit_axis(input.area_length, input.base_length, input.xy_clearance, input.align_y, false).0 < 1
    {
        return Err("The area is too small to fit a single cell".into());
    }
    let usable_width = input.bed_width - input.bed_margin * 2.0;
    let usable_length = input.bed_length - input.bed_margin * 2.0;
    let mut best: Option<(AxisLayout, AxisLayout, bool)> = None;
    for (bed_x, bed_y, rotated) in [(usable_width, usable_length, false), (usable_length, usable_width, true)] {
        let x = layout_axis(input.area_width, input.base_width, input, input.align_x, bed_x);
        let y = layout_axis(input.area_length, input.base_length, input, input.align_y, bed_y);
        if let (Some(x), Some(y)) = (x, y) {
            let count = x.pieces.len() * y.pieces.len();
            if best.as_ref().is_none_or(|(bx, by, _)| count < bx.pieces.len() * by.pieces.len()) {
                best = Some((x, y, rotated));
            }
        }
    }
    let (x, y, is_bed_rotated) = best.ok_or("The print bed is too small to fit a single cell with the side padding")?;
    let mut pieces = vec![];
    for (row, &cells_y) in y.pieces.iter().enumerate() {
        for (column, &cells_x) in x.pieces.iter().enumerate() {
            pieces.push(FillPiece {
                column,
                row,
                cell_offset_x: x.pieces[..column].iter().sum(),
                cell_offset_y: y.pieces[..row].iter().sum(),
                cells_x,
                cells_y,
                is_left_edge: column == 0,
                is_right_edge: column == x.pieces.len() - 1,
                is_bottom_edge: row == 0,
                is_top_edge: row == y.pieces.len() - 1,
            });
        }
    }
    Ok(FillLayout { x, y, is_bed_rotated, pieces })
}

/// The XY extent (min x, min y, max x, max y) of a piece, where a plate without padding starts at
/// the origin and its cells the xy clearance before it. A piece is the xy clearance short of its
/// cells on the outer sides and the seam clearance on the sides between pieces.
pub fn piece_outline(layout: &FillLayout, piece: &FillPiece, input: &FillInput) -> [f64; 4] {
    let (c, seam) = (input.xy_clearance, input.seam_clearance);
    let axis = |axis: &AxisLayout, offset: u32, cells: u32, unit: f64, is_start: bool, is_end: bool| -> (f64, f64) {
        let start = if is_start { -axis.start_extent(unit) } else { offset as f64 * unit - c + seam };
        let end = (offset + cells) as f64 * unit - c + if is_end { axis.end_extent(unit) - c } else { -seam };
        (start, end)
    };
    let (x0, x1) = axis(&layout.x, piece.cell_offset_x, piece.cells_x, input.base_width, piece.is_left_edge, piece.is_right_edge);
    let (y0, y1) = axis(&layout.y, piece.cell_offset_y, piece.cells_y, input.base_length, piece.is_bottom_edge, piece.is_top_edge);
    [x0, y0, x1, y1]
}

/// The XY extent of the whole fill.
pub fn layout_outline(layout: &FillLayout, input: &FillInput) -> [f64; 4] {
    let outlines: Vec<[f64; 4]> = layout.pieces.iter().map(|p| piece_outline(layout, p, input)).collect();
    let fold = |i: usize, f: fn(f64, f64) -> f64| outlines.iter().map(|o| o[i]).reduce(f).unwrap();
    [fold(0, f64::min), fold(1, f64::min), fold(2, f64::max), fold(3, f64::max)]
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: f64 = 42.0;
    const CLEARANCE: f64 = 0.25;
    const SEAM: f64 = 0.1;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6
    }

    fn input(area_width: f64, area_length: f64, bed_width: f64, bed_length: f64, bed_margin: f64) -> FillInput {
        FillInput {
            area_width, area_length, bed_width, bed_length, bed_margin, base_width: BASE, base_length: BASE, xy_clearance: CLEARANCE, seam_clearance: SEAM,
            align_x: Align::Center, align_y: Align::Center, use_half_cells: false,
        }
    }

    fn layout(area_width: f64, area_length: f64, bed_width: f64, bed_length: f64) -> FillLayout {
        compute_fill_layout(&input(area_width, area_length, bed_width, bed_length, 0.0)).unwrap()
    }

    fn fit(span: f64, align: Align, half: bool) -> (u32, f64, f64, bool, bool) {
        fit_axis(span, BASE, CLEARANCE, align, half)
    }

    fn split(cells: u32, start: f64, end: f64, bed: f64) -> Option<Vec<u32>> {
        split_axis(cells, start, end, BASE, CLEARANCE, SEAM, bed)
    }

    #[test]
    fn leftover_is_split_between_both_sides() {
        let (cells, start, end, _, _) = fit(600.0, Align::Center, false);
        // 14 cells make a 587.5 mm plate without padding.
        assert_eq!(cells, 14);
        assert!(close(start, 6.25) && close(end, 6.25));
    }

    #[test]
    fn exact_fit_needs_no_padding() {
        let (cells, start, end, _, _) = fit(3.0 * BASE - CLEARANCE * 2.0, Align::Center, false);
        assert_eq!(cells, 3);
        assert!(close(start, 0.0) && close(end, 0.0));
    }

    #[test]
    fn area_smaller_than_a_cell_fits_none() {
        assert_eq!(fit(40.0, Align::Center, false).0, 0);
    }

    #[test]
    fn the_padding_goes_where_the_grid_is_not_pushed() {
        let (_, start, end, _, _) = fit(600.0, Align::Start, false);
        assert!(close(start, 0.0) && close(end, 12.5));
        let (_, start, end, _, _) = fit(600.0, Align::End, false);
        assert!(close(start, 12.5) && close(end, 0.0));
    }

    #[test]
    fn half_cells_take_the_leftover_when_they_fit_opposite_the_grid() {
        // 3 cells leave 30 mm, enough for 21 mm of half cells and 9 mm of padding.
        let span = 3.0 * BASE - CLEARANCE * 2.0 + 30.0;
        let (cells, start, end, hs, he) = fit(span, Align::Center, true);
        assert_eq!((cells, hs, he), (3, false, true));
        assert!(close(start, 4.5) && close(end, 4.5));
        let (_, start, end, hs, he) = fit(span, Align::End, true);
        assert_eq!((hs, he), (true, false));
        assert!(close(start, 9.0) && close(end, 0.0));
        // Not when they do not fit.
        let (_, _, _, hs, he) = fit(3.0 * BASE - CLEARANCE * 2.0 + 20.0, Align::Center, true);
        assert_eq!((hs, he), (false, false));
    }

    #[test]
    fn splits_spread_cells_evenly_with_bigger_pieces_in_the_middle() {
        assert_eq!(split(5, 0.0, 0.0, 256.0), Some(vec![5]));
        assert_eq!(split(13, 0.0, 0.0, 210.0), Some(vec![4, 5, 4]));
        assert_eq!(split(14, 0.0, 0.0, 210.0), Some(vec![5, 5, 4]));
        // 20 mm of padding leaves room for 4 cells on the edge pieces, 5 in the middle.
        assert_eq!(split(10, 20.0, 20.0, 210.0), Some(vec![3, 4, 3]));
        assert_eq!(split(15, 0.0, 0.0, 5.0 * BASE), Some(vec![5, 5, 5]));
    }

    #[test]
    fn seams_are_cut_by_the_seam_clearance() {
        // 5 cells less the xy clearance on the outer side and the seam clearance on the other.
        assert_eq!(split(10, 0.0, 0.0, 5.0 * BASE - 0.35), Some(vec![5, 5]));
        assert_eq!(split(10, 0.0, 0.0, 5.0 * BASE - 0.4), Some(vec![3, 4, 3]));
        assert_eq!(split(13, 0.0, 0.0, 5.0 * BASE - 0.2), Some(vec![4, 5, 4]));
        assert_eq!(split(13, 0.0, 0.0, 5.0 * BASE - 0.3), Some(vec![5, 4, 4]));
    }

    #[test]
    fn a_bed_too_small_for_padding_and_a_cell_fits_nothing() {
        assert_eq!(split(3, 30.0, 30.0, 60.0), None);
    }

    #[test]
    fn pieces_cover_the_grid_row_by_row() {
        let result = layout(600.0, 400.0, 256.0, 256.0);
        assert_eq!((result.x.cells, result.y.cells), (14, 9));
        assert_eq!((result.x.pieces.clone(), result.y.pieces.clone()), (vec![5, 5, 4], vec![5, 4]));
        let summary: Vec<_> = result.pieces.iter().map(|p| (p.column, p.row, p.cell_offset_x, p.cell_offset_y, p.cells_x, p.cells_y)).collect();
        assert_eq!(summary, [(0, 0, 0, 0, 5, 5), (1, 0, 5, 0, 5, 5), (2, 0, 10, 0, 4, 5), (0, 1, 0, 5, 5, 4), (1, 1, 5, 5, 5, 4), (2, 1, 10, 5, 4, 4)]);
        let p = &result.pieces[1];
        assert_eq!((p.is_left_edge, p.is_right_edge, p.is_bottom_edge, p.is_top_edge), (false, false, true, false));
        assert!(!result.is_bed_rotated);
    }

    #[test]
    fn bed_margin_shrinks_the_usable_bed() {
        assert_eq!(compute_fill_layout(&input(210.0, 42.0, 210.0, 210.0, 0.0)).unwrap().x.pieces, [5]);
        assert_eq!(compute_fill_layout(&input(210.0, 42.0, 210.0, 210.0, 5.0)).unwrap().x.pieces, [3, 2]);
    }

    #[test]
    fn the_bed_is_turned_when_that_needs_fewer_pieces() {
        let result = layout(300.0, 120.0, 130.0, 310.0);
        assert!(result.is_bed_rotated);
        assert_eq!(result.pieces.len(), 1);
    }

    #[test]
    fn too_small_areas_and_beds_are_refused() {
        assert!(compute_fill_layout(&input(40.0, 300.0, 256.0, 256.0, 0.0)).unwrap_err().contains("area is too small"));
        assert!(compute_fill_layout(&input(300.0, 300.0, 40.0, 40.0, 0.0)).unwrap_err().contains("print bed is too small"));
    }

    #[test]
    fn pieces_span_the_area_with_seams_centred_on_cell_borders() {
        let fill = input(600.0, 400.0, 256.0, 256.0, 0.0);
        let result = compute_fill_layout(&fill).unwrap();
        let [x0, y0, x1, y1] = layout_outline(&result, &fill);
        assert!(close(x1 - x0, 600.0) && close(y1 - y0, 400.0));
        assert!(close(x0, -result.x.padding_start) && close(y0, -result.y.padding_start));
        let first = piece_outline(&result, &result.pieces[0], &fill);
        let second = piece_outline(&result, &result.pieces[1], &fill);
        assert!(close(second[0] - first[2], SEAM * 2.0));
        assert!(close((first[2] + second[0]) / 2.0, 5.0 * BASE - CLEARANCE));
    }

    #[test]
    fn half_cells_go_on_the_edge_pieces_and_count_against_the_bed() {
        let mut fill = input(10.0 * BASE - CLEARANCE * 2.0 + BASE / 2.0, 42.0, 5.0 * BASE, 5.0 * BASE, 0.0);
        fill.use_half_cells = true;
        let result = compute_fill_layout(&fill).unwrap();
        assert!(result.x.half_cells_end && !result.x.half_cells_start);
        assert_eq!(result.x.pieces, [3, 4, 3]);
    }

    #[test]
    fn the_outline_includes_half_cells_and_padding() {
        let area = 10.0 * BASE - CLEARANCE * 2.0 + 30.0;
        let mut fill = input(area, 42.0, 256.0, 256.0, 0.0);
        fill.use_half_cells = true;
        fill.align_x = Align::Start;
        let result = compute_fill_layout(&fill).unwrap();
        let [x0, _, x1, _] = layout_outline(&result, &fill);
        assert!(close(x0, 0.0) && close(x1 - x0, area));
    }
}
