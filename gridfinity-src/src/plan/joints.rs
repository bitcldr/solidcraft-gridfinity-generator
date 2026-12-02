//! Joint origins at the bottom centre of every bin foot and every baseplate socket (port of
//! `baseGenerator.createCellJointOrigins`), so a joint between the two seats a bin in its socket.
//! Each stands on a sketch point whose coordinates follow the base unit parameters and the
//! placement move, with Z up.

use super::consts::BIN_BASE_HEIGHT;
use super::dim::{Dim, format_number};
use super::{Plan, reply_ref};
use serde_json::{Value, json};

/// A cell (column, row) and its centre.
pub type Center = (usize, usize, Dim, Dim);

/// The centres of cells `columns` and `rows` of `unit`, each `start` and `size` cells along, which
/// start a clearance before the origin, moved by `offset`.
pub fn centers(spans_x: &[(f64, f64)], spans_y: &[(f64, f64)], unit_x: &Dim, unit_y: &Dim, xy_clearance: f64, offset: Option<&[Dim; 2]>) -> Vec<Center> {
    let clearance = Dim::length(xy_clearance);
    let at = |unit: &Dim, (start, size): (f64, f64), shift: Option<&Dim>| {
        let c = &(unit * (start + size / 2.0)) - &clearance;
        match shift {
            Some(s) => &c + s,
            None => c,
        }
    };
    let mut out = vec![];
    for (column, &sx) in spans_x.iter().enumerate() {
        for (row, &sy) in spans_y.iter().enumerate() {
            out.push((column, row, at(unit_x, sx, offset.map(|o| &o[0])), at(unit_y, sy, offset.map(|o| &o[1]))));
        }
    }
    out
}

/// Adds a joint origin at the base bottom of each centre, named `name` and the cell (`1-1` for
/// the first).
pub fn joint_origins(plan: &mut Plan, scope: &str, name: &str, centers: &[Center]) {
    joint_origins_at(plan, scope, name, centers, 0.0);
}

/// Adds the joint origins `lift` above the base bottom: a plate built on a drawer floor.
pub fn joint_origins_at(plan: &mut Plan, scope: &str, name: &str, centers: &[Center], lift: f64) {
    if centers.is_empty() {
        return;
    }
    let sketch = format!("{scope} {name} sketch");
    plan.push(
        format!("{name} sketch"),
        "sketch.create",
        json!({"plane": "XY", "offset": format!("{} mm", format_number(lift - BIN_BASE_HEIGHT)), "name": sketch}),
    );
    // All the points in one call: a construction line through them, its segments named, so each
    // point is a segment's start (the last one the last segment's end). One alone is a point.
    let points: Vec<Value> = centers.iter().map(|(_, _, x, y)| json!([x.length_expr(), y.length_expr()])).collect();
    let refs: Vec<Value> = if centers.len() == 1 {
        plan.push(format!("{name} point"), "sketch.point", json!({"point": points[0]}));
        vec![reply_ref(&format!("{name} point"), "/created/points/0")]
    } else {
        let ids: Vec<String> = (1..centers.len()).map(|i| format!("j{i}")).collect();
        plan.push(format!("{name} points"), "sketch.line", json!({"points": points, "construction": true, "infer": false, "ids": ids}));
        (0..centers.len()).map(|i| if i + 1 < centers.len() { json!(format!("j{}.start", i + 1)) } else { json!(format!("j{i}.end")) }).collect()
    };
    plan.push(format!("{name} sketch finish"), "sketch.finish", json!({}));
    for ((column, row, _, _), point) in centers.iter().zip(refs) {
        let cell = format!("{}-{}", column + 1, row + 1);
        plan.push(format!("{name} {cell}"), "joint.origin", json!({"sketch": sketch, "point": point, "name": format!("{scope} {name} {cell}")}));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn centres_follow_the_units_and_the_placement() {
        let (w, l) = (Dim::parameter("W", 42.0), Dim::parameter("L", 42.0));
        let spans = [(0.0, 1.0), (1.0, 0.5)];
        let c = centers(&spans, &[(0.0, 1.0)], &w, &l, 0.25, None);
        assert_eq!(c.len(), 2);
        assert_eq!((c[1].2.length_expr(), c[1].2.value), ("(W * 1.25) - 0.25 mm".to_string(), 52.25));
        let moved = centers(&spans, &[(0.0, 1.0)], &w, &l, 0.25, Some(&[Dim::length(-10.0), Dim::length(0.0)]));
        assert!((moved[0].2.value - 10.75).abs() < 1e-9);
    }

    #[test]
    fn each_origin_stands_on_its_own_point_at_the_base_bottom() {
        let (w, l) = (Dim::parameter("W", 42.0), Dim::parameter("L", 42.0));
        let mut plan = Plan::default();
        joint_origins(&mut plan, "gf_bin_1", "Foot joint origin", &centers(&[(0.0, 1.0), (1.0, 1.0)], &[(0.0, 1.0)], &w, &l, 0.25, None));
        assert_eq!(plan.steps[0].args["offset"], "-5 mm");
        let origin = plan.steps.iter().find(|s| s.name == "Foot joint origin 2-1").unwrap();
        assert_eq!(origin.args["point"], "j1.end");
        assert_eq!(plan.steps.iter().find(|s| s.name == "Foot joint origin 1-1").unwrap().args["point"], "j1.start");
        // Every point in one call, then one origin each.
        assert_eq!(plan.steps.len(), 3 + 2);
        assert_eq!(origin.args["name"], "gf_bin_1 Foot joint origin 2-1");
    }
}
