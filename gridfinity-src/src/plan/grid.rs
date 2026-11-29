//! Bin sizes in base units, whole or ending in a half (port of `binGrid.py`). A half grid bin
//! stands on half size feet all over. Otherwise a half left over gets a row of half feet along the
//! far side, halved across the row only, like the half cells of a baseplate.

const TOLERANCE: f64 = 1e-6;

/// Whole cells and whether a half one is left over.
pub fn split_half(cells: f64) -> (u32, bool) {
    let whole = (cells + TOLERANCE).floor();
    (whole as u32, cells - whole > TOLERANCE)
}

/// Feet along a base unit.
pub fn feet_per_unit(is_half_grid: bool) -> u32 {
    if is_half_grid { 2 } else { 1 }
}

/// Start and size of the feet along a side the given grid cells long, a half one last.
pub fn foot_spans(cells: f64) -> Vec<(f64, f64)> {
    let (whole, has_half) = split_half(cells);
    let mut spans: Vec<(f64, f64)> = (0..whole).map(|i| (i as f64, 1.0)).collect();
    if has_half {
        spans.push((whole as f64, 0.5));
    }
    spans
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_whole_and_half_cells() {
        assert_eq!(split_half(3.0), (3, false));
        assert_eq!(split_half(2.5), (2, true));
        assert_eq!(split_half(0.5), (0, true));
        assert_eq!(split_half(2.9999999), (3, false));
    }

    #[test]
    fn half_grid_has_two_feet_per_unit() {
        assert_eq!(feet_per_unit(true), 2);
        assert_eq!(feet_per_unit(false), 1);
    }

    #[test]
    fn foot_spans_end_in_a_half() {
        assert_eq!(foot_spans(2.5), vec![(0.0, 1.0), (1.0, 1.0), (2.0, 0.5)]);
        assert_eq!(foot_spans(1.0), vec![(0.0, 1.0)]);
    }
}
