//! Where a new bin or baseplate goes (port of `lib/placementUtils.py`): on the free grid spot
//! nearest the origin, clear of the bins (or baseplates) already in the design.

use serde_json::Value;

/// A share of a grid cell, keeps bodies sitting exactly on cell borders from spilling into their
/// neighbours.
const GRID_SNAP_TOLERANCE: f64 = 0.001;

/// What a new part avoids: bins avoid bins, baseplates avoid baseplates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Bin,
    Baseplate,
}

impl Kind {
    /// Whether a body of this name is one of this kind that the plugin (or the Fusion add-in) made.
    pub fn owns(self, name: &str) -> bool {
        match self {
            Kind::Bin => name.starts_with("Gridfinity bin ") || name.starts_with("Gridfinity lid ") || name.starts_with("Bin body"),
            Kind::Baseplate => name.starts_with("Gridfinity baseplate "),
        }
    }
}

/// The grid cells an XY extent (min x, min y, max x, max y) covers, end exclusive.
pub fn extent_to_cells(extent: [f64; 4], cell_width: f64, cell_length: f64) -> [i64; 4] {
    [
        (extent[0] / cell_width + GRID_SNAP_TOLERANCE).floor() as i64,
        (extent[1] / cell_length + GRID_SNAP_TOLERANCE).floor() as i64,
        (extent[2] / cell_width - GRID_SNAP_TOLERANCE).ceil() as i64,
        (extent[3] / cell_length - GRID_SNAP_TOLERANCE).ceil() as i64,
    ]
}

fn overlap(a: [i64; 4], b: [i64; 4]) -> bool {
    a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]
}

/// The non-negative grid offset that moves `footprint` clear of the occupied cells, to the spot
/// whose footprint centre is nearest the origin. Ties go to lower rows, then lower columns.
pub fn free_grid_offset(footprint: [i64; 4], occupied: &[[i64; 4]], cell_width: f64, cell_length: f64) -> (i64, i64) {
    // Past these offsets the footprint clears every occupied cell, so the nearest free spot is within them.
    let limit_x = occupied.iter().map(|c| c[2] - footprint[0]).max().unwrap_or(0).max(0);
    let limit_y = occupied.iter().map(|c| c[3] - footprint[1]).max().unwrap_or(0).max(0);
    let center = ((footprint[0] + footprint[2]) as f64 / 2.0, (footprint[1] + footprint[3]) as f64 / 2.0);
    let distance = |(x, y): (i64, i64)| ((x as f64 + center.0) * cell_width).powi(2) + ((y as f64 + center.1) * cell_length).powi(2);
    let mut candidates: Vec<(i64, i64)> = (0..=limit_x).flat_map(|x| (0..=limit_y).map(move |y| (x, y))).collect();
    candidates.sort_by(|a, b| distance(*a).partial_cmp(&distance(*b)).unwrap().then(a.1.cmp(&b.1)).then(a.0.cmp(&b.0)));
    candidates
        .into_iter()
        .find(|&(x, y)| {
            let shifted = [footprint[0] + x, footprint[1] + y, footprint[2] + x, footprint[3] + y];
            !occupied.iter().any(|c| overlap(shifted, *c))
        })
        .unwrap_or((limit_x, 0))
}

/// The XY offset, in grid cells, that puts an item of `extent` (as built at the origin) on a free
/// spot clear of the `occupied` extents.
pub fn find_placement(extent: [f64; 4], occupied: &[[f64; 4]], cell_width: f64, cell_length: f64) -> (i64, i64) {
    let occupied: Vec<[i64; 4]> = occupied.iter().map(|e| extent_to_cells(*e, cell_width, cell_length)).collect();
    free_grid_offset(extent_to_cells(extent, cell_width, cell_length), &occupied, cell_width, cell_length)
}

/// The names of the bodies of `kind` in an `inspect.measure` reply made with `names_only`.
pub fn owned_names(reply: &Value, kind: Kind) -> Vec<String> {
    reply["bodies"]
        .as_array()
        .map(|bodies| bodies.iter().filter_map(|b| b["name"].as_str()).filter(|n| kind.owns(n)).map(String::from).collect())
        .unwrap_or_default()
}

/// The XY extents of the bodies in an `inspect.measure` reply.
pub fn extents(reply: &Value) -> Vec<[f64; 4]> {
    let Some(bodies) = reply["bodies"].as_array() else { return vec![] };
    bodies
        .iter()
        .filter_map(|b| {
            let (min, max) = (&b["bbox"]["min"], &b["bbox"]["max"]);
            Some([min[0].as_f64()?, min[1].as_f64()?, max[0].as_f64()?, max[1].as_f64()?])
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn extents_cover_whole_cells_without_spilling_over_borders() {
        assert_eq!(extent_to_cells([0.0, 0.0, 83.5, 41.5], 42.0, 42.0), [0, 0, 2, 1]);
        assert_eq!(extent_to_cells([-0.2, -0.2, 83.7, 83.7], 42.0, 42.0), [-1, -1, 2, 2]);
        assert_eq!(extent_to_cells([42.0, 0.0, 84.0, 42.0], 42.0, 42.0), [1, 0, 2, 1]);
    }

    #[test]
    fn the_first_item_stays_at_the_origin() {
        assert_eq!(find_placement([0.0, 0.0, 83.5, 125.5], &[], 42.0, 42.0), (0, 0));
    }

    #[test]
    fn a_second_item_goes_next_to_the_first() {
        // A 2x3 bin at the origin: a 1x1 bin fits beside it at x = 2, nearer than above it.
        let occupied = [[0.0, 0.0, 83.5, 125.5]];
        assert_eq!(find_placement([0.0, 0.0, 41.5, 41.5], &occupied, 42.0, 42.0), (2, 0));
        // A 3x1 one is nearer on top of a wide first one.
        let occupied = [[0.0, 0.0, 167.5, 41.5]];
        assert_eq!(find_placement([0.0, 0.0, 125.5, 41.5], &occupied, 42.0, 42.0), (0, 1));
    }

    #[test]
    fn a_gap_is_filled() {
        let occupied = [[0.0, 0.0, 41.5, 41.5], [84.0, 0.0, 125.5, 41.5]];
        assert_eq!(find_placement([0.0, 0.0, 41.5, 41.5], &occupied, 42.0, 42.0), (1, 0));
    }

    #[test]
    fn ties_go_to_the_lower_row() {
        let occupied = [[0.0, 0.0, 41.5, 41.5]];
        assert_eq!(find_placement([0.0, 0.0, 41.5, 41.5], &occupied, 42.0, 42.0), (1, 0));
    }

    #[test]
    fn bins_and_baseplates_are_told_apart_by_name() {
        let reply = json!({"bodies": [{"name": "Gridfinity bin 2x3x5"}, {"name": "Bin body"}, {"name": "Gridfinity baseplate 2x2"}, {"name": "Body1"}]});
        assert_eq!(owned_names(&reply, Kind::Bin), ["Gridfinity bin 2x3x5", "Bin body"]);
        assert_eq!(owned_names(&reply, Kind::Baseplate), ["Gridfinity baseplate 2x2"]);
    }

    #[test]
    fn extents_come_from_the_bounding_boxes() {
        let reply = json!({"bodies": [{"name": "A", "bbox": {"min": [1, 2, 3], "max": [4, 5, 6]}}]});
        assert_eq!(extents(&reply), [[1.0, 2.0, 4.0, 5.0]]);
    }
}
