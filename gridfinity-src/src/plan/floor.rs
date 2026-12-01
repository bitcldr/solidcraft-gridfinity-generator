//! A fill plate's area from a picked drawer floor: the floor face's extent along X and Y and its
//! height, read from `model.faces` and `model.edges` of its body. The floor must be flat and face
//! up. A floor that is not a rectangle along X and Y (an L or a U, a cut corner, a hole) fills the
//! rectangle round it, and the cells not wholly on it are found with `inspect.classify_points`.

use serde_json::Value;

/// How much of its bounding rectangle a floor must cover: rounded corners take a little.
const MIN_COVER: f64 = 0.97;
const TOLERANCE: f64 = 1e-3;

/// A floor's extent: min x, min y, max x, max y, and its height.
#[derive(Debug, Clone, PartialEq)]
pub struct Floor {
    pub min: [f64; 2],
    pub max: [f64; 2],
    pub z: f64,
    /// The face's name in `model.faces`, which `inspect.classify_points` reports.
    pub name: String,
    /// Whether it is a rectangle along X and Y, its corners square or rounded.
    pub is_rectangle: bool,
}

/// How many points a cell is tested at along X and along Y.
pub const CELL_SAMPLES: usize = 5;

/// The points to test a cell at: a grid over its rectangle grown by `grow`, at the floor's height.
pub fn cell_points(rect: [f64; 4], grow: f64, z: f64) -> Vec<[f64; 3]> {
    let n = CELL_SAMPLES;
    let at = |lo: f64, hi: f64, i: usize| (lo - grow) + (hi - lo + 2.0 * grow) * i as f64 / (n - 1) as f64;
    (0..n).flat_map(|j| (0..n).map(move |i| [at(rect[0], rect[2], i), at(rect[1], rect[3], j), z])).collect()
}

/// Whether every result of `inspect.classify_points` for a cell is on the floor face.
pub fn all_on_floor(results: &[Value], face: &str) -> bool {
    !results.is_empty() && results.iter().all(|r| r["class"] == "on" && r["face"] == face)
}

/// The face index a `floor` pick names, and its body.
pub fn picked_face(params: &Value) -> Option<(String, u64)> {
    let pick = params["floor"].as_array()?.first()?;
    Some((pick["body"].as_str()?.to_string(), pick["index"].as_u64()?))
}

/// The floor of face `index`, from its body's `model.faces` and `model.edges` replies.
pub fn floor_extent(faces: &Value, edges: &Value, index: u64) -> Result<Floor, String> {
    const NOT_A_FLOOR: &str = "pick a flat floor that faces up";
    let face = faces["faces"].as_array().and_then(|f| f.iter().find(|f| f["index"].as_u64() == Some(index))).ok_or("the picked face is gone")?;
    let normal: Vec<f64> = face["plane_normal"].as_array().map(|n| n.iter().filter_map(Value::as_f64).collect()).unwrap_or_default();
    if normal.len() != 3 || (normal[2] - 1.0).abs() > TOLERANCE {
        return Err(NOT_A_FLOOR.into());
    }
    let name = face["name"].as_str().ok_or(NOT_A_FLOOR)?;
    let points: Vec<[f64; 3]> = edges["edges"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|e| e["name"].as_str().is_some_and(|n| n.split('|').any(|f| f == name)))
        .flat_map(|e| ["start", "end", "mid"].map(|k| e[k].clone()))
        .filter_map(|p| Some([p[0].as_f64()?, p[1].as_f64()?, p[2].as_f64()?]))
        .collect();
    let z = face["point"][2].as_f64().ok_or(NOT_A_FLOOR)?;
    if points.is_empty() || points.iter().any(|p| (p[2] - z).abs() > TOLERANCE) {
        return Err(NOT_A_FLOOR.into());
    }
    let fold = |i: usize, f: fn(f64, f64) -> f64, start: f64| points.iter().map(|p| p[i]).fold(start, f);
    let (min, max) = ([fold(0, f64::min, f64::INFINITY), fold(1, f64::min, f64::INFINITY)], [fold(0, f64::max, f64::NEG_INFINITY), fold(1, f64::max, f64::NEG_INFINITY)]);
    let area = face["area"].as_f64().unwrap_or(0.0);
    let is_rectangle = area >= MIN_COVER * (max[0] - min[0]) * (max[1] - min[1]);
    Ok(Floor { min, max, z, name: name.to_string(), is_rectangle })
}

/// The fill area a floor leaves, the clearance short of its walls on every side: its width, its
/// length and the area's min corner.
pub fn fill_area(floor: &Floor, clearance: f64) -> (f64, f64, [f64; 2]) {
    let width = floor.max[0] - floor.min[0] - 2.0 * clearance;
    let length = floor.max[1] - floor.min[1] - 2.0 * clearance;
    (width, length, [floor.min[0] + clearance, floor.min[1] + clearance])
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A 300 by 200 by 60 box shelled 3 mm thick, open at the top: its floor is face 7.
    fn drawer() -> Value {
        serde_json::from_str(include_str!("floor_fixture.json")).unwrap()
    }

    #[test]
    fn a_drawer_floor_gives_its_extent_and_height() {
        let d = drawer();
        let floor = floor_extent(&d["faces"], &d["edges"], 7).unwrap();
        let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
        assert!(near(floor.min[0], 3.0) && near(floor.min[1], 3.0) && near(floor.max[0], 297.0) && near(floor.max[1], 197.0) && near(floor.z, 3.0), "{floor:?}");
        let (w, l, at) = fill_area(&floor, 0.25);
        assert!(near(w, 293.5) && near(l, 193.5) && near(at[0], 3.25) && near(at[1], 3.25));
    }

    #[test]
    fn a_wall_the_outside_bottom_or_a_missing_face_is_no_floor() {
        let d = drawer();
        // A wall faces sideways, the outside bottom faces down.
        assert!(floor_extent(&d["faces"], &d["edges"], 9).is_err());
        assert!(floor_extent(&d["faces"], &d["edges"], 5).is_err());
        assert_eq!(floor_extent(&d["faces"], &d["edges"], 99).unwrap_err(), "the picked face is gone");
        // The rim on top faces up but covers little of its rectangle: no cell fits on it.
        assert!(!floor_extent(&d["faces"], &d["edges"], 0).unwrap().is_rectangle);
        assert!(floor_extent(&d["faces"], &d["edges"], 7).unwrap().is_rectangle);
    }

    #[test]
    fn the_pick_names_the_body_and_the_face() {
        assert_eq!(picked_face(&json!({"floor": [{"type": "face", "body": "Body1", "index": 7, "point": [1, 2, 3]}]})), Some(("Body1".into(), 7)));
        assert_eq!(picked_face(&json!({"floor": []})), None);
        assert_eq!(picked_face(&json!({})), None);
    }

    #[test]
    fn a_cell_is_tested_on_a_grid_round_its_rectangle() {
        let points = cell_points([0.0, 0.0, 40.0, 20.0], 0.5, 3.0);
        assert_eq!(points.len(), CELL_SAMPLES * CELL_SAMPLES);
        assert_eq!((points[0], points[CELL_SAMPLES * CELL_SAMPLES - 1]), ([-0.5, -0.5, 3.0], [40.5, 20.5, 3.0]));
        let on = json!({"class": "on", "face": "F7"});
        assert!(all_on_floor(&[on.clone(), on.clone()], "F7"));
        assert!(!all_on_floor(&[on.clone(), json!({"class": "inside"})], "F7"));
        assert!(!all_on_floor(&[json!({"class": "on", "face": "F9"})], "F7"));
        assert!(!all_on_floor(&[], "F7"));
    }
}
