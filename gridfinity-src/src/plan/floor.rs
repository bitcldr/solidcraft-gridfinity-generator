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
    /// A point on the face, as `model.faces` gives it.
    pub point: [f64; 3],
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

/// A `floor` pick: its body, the face index and the point picked on the face.
#[derive(Debug, Clone, PartialEq)]
pub struct Pick {
    pub body: String,
    pub index: u64,
    pub point: Option<[f64; 3]>,
}

/// The face a `floor` pick names.
pub fn picked_face(params: &Value) -> Option<Pick> {
    let pick = params["floor"].as_array()?.first()?;
    let p = &pick["point"];
    let point = (|| Some([p[0].as_f64()?, p[1].as_f64()?, p[2].as_f64()?]))();
    Some(Pick { body: pick["body"].as_str()?.to_string(), index: pick["index"].as_u64()?, point })
}

/// The floor a pick names, from its body's `model.faces` and `model.edges` replies.
pub fn floor_extent(faces: &Value, edges: &Value, pick: &Pick) -> Result<Floor, String> {
    const NOT_A_FLOOR: &str = "pick a flat floor that faces up";
    let all = faces["faces"].as_array().map(Vec::as_slice).unwrap_or_default();
    let indexed = all.iter().find(|f| f["index"].as_u64() == Some(pick.index));
    // Another version can number the faces of the same body differently: the face that holds
    // the picked point wins over the index.
    let face = match pick.point {
        Some(p) if !indexed.is_some_and(|f| holds(f, edges, p)) => all.iter().find(|f| holds(f, edges, p)).or(indexed),
        _ => indexed,
    }
    .ok_or("the picked face is gone")?;
    let normal = plane_normal(face).ok_or(NOT_A_FLOOR)?;
    if (normal[2] - 1.0).abs() > TOLERANCE {
        return Err(NOT_A_FLOOR.into());
    }
    let name = face["name"].as_str().ok_or(NOT_A_FLOOR)?;
    let points = edge_points(edges, name);
    let p = &face["point"];
    let point = [p[0].as_f64(), p[1].as_f64(), p[2].as_f64()];
    let [Some(px), Some(py), Some(z)] = point else { return Err(NOT_A_FLOOR.into()) };
    if points.is_empty() || points.iter().any(|p| (p[2] - z).abs() > TOLERANCE) {
        return Err(NOT_A_FLOOR.into());
    }
    let fold = |i: usize, f: fn(f64, f64) -> f64, start: f64| points.iter().map(|p| p[i]).fold(start, f);
    let (min, max) = ([fold(0, f64::min, f64::INFINITY), fold(1, f64::min, f64::INFINITY)], [fold(0, f64::max, f64::NEG_INFINITY), fold(1, f64::max, f64::NEG_INFINITY)]);
    let area = face["area"].as_f64().unwrap_or(0.0);
    let is_rectangle = area >= MIN_COVER * (max[0] - min[0]) * (max[1] - min[1]);
    Ok(Floor { min, max, z, name: name.to_string(), is_rectangle, point: [px, py, z] })
}

fn plane_normal(face: &Value) -> Option<[f64; 3]> {
    let n = face["plane_normal"].as_array()?;
    Some([n.first()?.as_f64()?, n.get(1)?.as_f64()?, n.get(2)?.as_f64()?])
}

/// The start, end and middle points of the edges of face `name`.
fn edge_points(edges: &Value, name: &str) -> Vec<[f64; 3]> {
    edges["edges"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|e| e["name"].as_str().is_some_and(|n| n.split('|').any(|f| f == name)))
        .flat_map(|e| ["start", "end", "mid"].map(|k| e[k].clone()))
        .filter_map(|p| Some([p[0].as_f64()?, p[1].as_f64()?, p[2].as_f64()?]))
        .collect()
}

/// Whether point `p` lies on the plane of a flat face and inside the box round its edges.
fn holds(face: &Value, edges: &Value, p: [f64; 3]) -> bool {
    let (Some(n), Some(q), Some(name)) = (plane_normal(face), face["point"].as_array(), face["name"].as_str()) else { return false };
    let Some(q) = (0..3).map(|i| q.get(i).and_then(Value::as_f64)).collect::<Option<Vec<f64>>>() else { return false };
    if (0..3).map(|i| n[i] * (p[i] - q[i])).sum::<f64>().abs() > TOLERANCE {
        return false;
    }
    let points = edge_points(edges, name);
    !points.is_empty() && (0..3).all(|i| points.iter().any(|e| e[i] <= p[i] + TOLERANCE) && points.iter().any(|e| e[i] >= p[i] - TOLERANCE))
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

    /// A pick that names face `index` and no point.
    fn at_index(index: u64) -> Pick {
        Pick { body: "Body1".into(), index, point: None }
    }

    #[test]
    fn a_drawer_floor_gives_its_extent_and_height() {
        let d = drawer();
        let floor = floor_extent(&d["faces"], &d["edges"], &at_index(7)).unwrap();
        let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
        assert!(near(floor.min[0], 3.0) && near(floor.min[1], 3.0) && near(floor.max[0], 297.0) && near(floor.max[1], 197.0) && near(floor.z, 3.0), "{floor:?}");
        let (w, l, at) = fill_area(&floor, 0.25);
        assert!(near(w, 293.5) && near(l, 193.5) && near(at[0], 3.25) && near(at[1], 3.25));
    }

    #[test]
    fn a_wall_the_outside_bottom_or_a_missing_face_is_no_floor() {
        let d = drawer();
        // A wall faces sideways, the outside bottom faces down.
        assert!(floor_extent(&d["faces"], &d["edges"], &at_index(9)).is_err());
        assert!(floor_extent(&d["faces"], &d["edges"], &at_index(5)).is_err());
        assert_eq!(floor_extent(&d["faces"], &d["edges"], &at_index(99)).unwrap_err(), "the picked face is gone");
        // The rim on top faces up but covers little of its rectangle: no cell fits on it.
        assert!(!floor_extent(&d["faces"], &d["edges"], &at_index(0)).unwrap().is_rectangle);
        assert!(floor_extent(&d["faces"], &d["edges"], &at_index(7)).unwrap().is_rectangle);
    }

    #[test]
    fn the_picked_point_finds_the_floor_when_another_version_numbers_the_faces_differently() {
        // SolidCraft 0.68 numbers a shell's inside faces in another order: a pick saved as face 9
        // with its point on the floor still means the floor.
        let d = drawer();
        let pick = Pick { body: "Body1".into(), index: 9, point: Some([70.88, 129.12, 3.0]) };
        let floor = floor_extent(&d["faces"], &d["edges"], &pick).unwrap();
        assert_eq!((floor.z, floor.is_rectangle), (3.0, true), "{floor:?}");
    }

    #[test]
    fn a_point_on_no_face_leaves_the_index_to_decide() {
        let d = drawer();
        let pick = Pick { body: "Body1".into(), index: 7, point: Some([150.0, 100.0, 30.0]) };
        assert_eq!(floor_extent(&d["faces"], &d["edges"], &pick).unwrap().z, 3.0);
        let wall = Pick { index: 9, ..pick };
        assert!(floor_extent(&d["faces"], &d["edges"], &wall).is_err());
    }

    #[test]
    fn the_pick_names_the_body_and_the_face() {
        assert_eq!(picked_face(&json!({"floor": [{"type": "face", "body": "Body1", "index": 7, "point": [1, 2, 3]}]})), Some(Pick { body: "Body1".into(), index: 7, point: Some([1.0, 2.0, 3.0]) }));
        assert_eq!(picked_face(&json!({"floor": [{"type": "face", "body": "Body1", "index": 7}]})), Some(at_index(7)));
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
