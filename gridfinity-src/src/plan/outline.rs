//! The outline of a shaped bin (port of `baseGenerator.createShapeOutlineSketch`): the outline of
//! its cells moved in by an offset from the cell lines, with rounded corners. Corners are rounded
//! around where a bin's corner is, so outer ones match a plain bin and inner ones keep an even gap
//! to a bin filling the notch. The corner points follow the base unit parameters.

use super::consts::BIN_CORNER_FILLET_RADIUS;
use super::dim::{Dim, format_number};
use super::shape::{Cell, Corner, corner_radius, inner_corner_openings, inset_direction, outline, wall_junctions};
use super::{Plan, reply_ref};
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// A shape on the bin grid: its cells in outline cells, which start a clearance before the origin.
#[derive(Debug, Clone)]
pub struct ShapeOutline {
    pub cells: Vec<Cell>,
    pub corners: Vec<Corner>,
    /// The size of an outline cell along X and Y.
    pub unit_width: Dim,
    pub unit_length: Dim,
    pub xy_clearance: f64,
    /// The grid lines where feet meet or the grid ends, for the pockets and notches.
    pub foot_lines: (BTreeSet<i64>, BTreeSet<i64>),
}

/// The coordinate of grid line `index` of `unit`, moved by `shift`.
pub fn grid_line(unit: &Dim, index: i64, shift: f64) -> Dim {
    let at = match index {
        0 => return Dim::length(shift),
        1 => unit.clone(),
        _ => unit * index as f64,
    };
    if shift.abs() < 1e-12 {
        at
    } else if shift < 0.0 {
        &at - &Dim::length(-shift)
    } else {
        &at + &Dim::length(shift)
    }
}

impl ShapeOutline {
    pub fn new(cells: Vec<Cell>, unit_width: Dim, unit_length: Dim, xy_clearance: f64, foot_lines: (BTreeSet<i64>, BTreeSet<i64>)) -> ShapeOutline {
        let corners = outline(&cells);
        ShapeOutline { cells, corners, unit_width, unit_length, xy_clearance, foot_lines }
    }

    /// The corner points of the outline moved in by `offset`.
    pub fn points(&self, offset: f64) -> Vec<(Dim, Dim)> {
        let c = self.xy_clearance;
        (0..self.corners.len())
            .map(|i| {
                let (dx, dy) = inset_direction(&self.corners, i);
                let corner = self.corners[i];
                (grid_line(&self.unit_width, corner.x, -c + dx as f64 * offset), grid_line(&self.unit_length, corner.y, -c + dy as f64 * offset))
            })
            .collect()
    }

    /// The extent of the outline moved in by `offset`: min x, min y, max x, max y.
    pub fn extent(&self, offset: f64) -> [f64; 4] {
        let points = self.points(offset);
        let xs = points.iter().map(|p| p.0.value);
        let ys = points.iter().map(|p| p.1.value);
        [xs.clone().fold(f64::INFINITY, f64::min), ys.clone().fold(f64::INFINITY, f64::min), xs.fold(f64::NEG_INFINITY, f64::max), ys.fold(f64::NEG_INFINITY, f64::max)]
    }

    /// A point well inside the outline: the centre of its first cell.
    pub fn inside_point(&self) -> [f64; 2] {
        let (x, y) = self.cells[0];
        let c = self.xy_clearance;
        [(x as f64 + 0.5) * self.unit_width.value - c, (y as f64 + 0.5) * self.unit_length.value - c]
    }

    /// A point on the straight part of every side of the outline moved in by `offset`, its middle,
    /// for picks of its edges.
    pub fn side_points(&self, offset: f64) -> Vec<[f64; 2]> {
        let points = self.points(offset);
        let n = points.len();
        (0..n).map(|i| [(points[i].0.value + points[(i + 1) % n].0.value) / 2.0, (points[i].1.value + points[(i + 1) % n].1.value) / 2.0]).collect()
    }

    /// A point on the straight part of the first side of the outline moved in by `offset`, for a
    /// pick of its edge.
    pub fn first_side_point(&self, offset: f64) -> [f64; 2] {
        let points = self.points(offset);
        [(points[0].0.value + points[1].0.value) / 2.0, (points[0].1.value + points[1].1.value) / 2.0]
    }

    /// Sketches the outline moved in by `offset` on the XY plane at `z`, its outer corners at least
    /// `min_convex_radius` round. `step` names the steps, `sketch` the sketch.
    #[allow(clippy::too_many_arguments)]
    pub fn sketch(&self, plan: &mut Plan, step: &str, sketch: &str, z: Option<&Dim>, offset: f64, min_convex_radius: f64) {
        let mut args = json!({"plane": "XY", "name": sketch});
        if let Some(z) = z {
            args["offset"] = json!(z.length_expr());
        }
        plan.push(format!("{step} sketch"), "sketch.create", args);
        self.draw(plan, step, offset, min_convex_radius);
        plan.push(format!("{step} sketch finish"), "sketch.finish", json!({}));
    }

    /// Draws the outline into the sketch being edited.
    pub fn draw(&self, plan: &mut Plan, step: &str, offset: f64, min_convex_radius: f64) {
        let outer = corner_radius(true, BIN_CORNER_FILLET_RADIUS, offset).max(min_convex_radius);
        self.draw_with(plan, step, offset, outer, corner_radius(false, BIN_CORNER_FILLET_RADIUS, offset));
    }

    /// Draws the outline moved in by `offset`, its outer and inner corners of these radii.
    pub fn draw_with(&self, plan: &mut Plan, step: &str, offset: f64, outer: f64, inner: f64) {
        let points: Vec<Value> = self.points(offset).iter().map(|(x, y)| json!([x.length_expr(), y.length_expr()])).collect();
        let lines = format!("{step} outline");
        plan.push(lines.clone(), "sketch.line", json!({"points": points, "closed": true}));
        // Corner i joins line i - 1 (into it) and line i (out of it).
        let n = self.corners.len();
        let corner = |i: usize| json!({"a": reply_ref(&lines, &format!("/created/curves/{}", (i + n - 1) % n)), "b": reply_ref(&lines, &format!("/created/curves/{i}"))});
        for convex in [true, false] {
            let corners: Vec<Value> = (0..n).filter(|&i| self.corners[i].convex == convex).map(corner).collect();
            if corners.is_empty() {
                continue;
            }
            let radius = if convex { outer } else { inner };
            let kind = if convex { "outer" } else { "inner" };
            plan.push(format!("{step} {kind} corners"), "sketch.fillet", json!({"points": corners, "radius": format!("{} mm", format_number(radius))}));
        }
    }

    /// Cuts everything outside the outline, a clearance in from the cell lines, off the targets,
    /// through their full height (`cutOutsideShape`).
    pub fn trim(&self, plan: &mut Plan, scope: &str, name: &str, targets: Value) {
        let c = self.xy_clearance;
        self.trim_with(plan, scope, name, targets, c, corner_radius(true, BIN_CORNER_FILLET_RADIUS, c), corner_radius(false, BIN_CORNER_FILLET_RADIUS, c));
    }

    /// Cuts everything outside the outline moved in by `offset`, its corners of these radii, off
    /// the targets through their full height.
    #[allow(clippy::too_many_arguments)]
    pub fn trim_with(&self, plan: &mut Plan, scope: &str, name: &str, targets: Value, offset: f64, outer: f64, inner: f64) {
        let sketch = format!("{scope} {name} sketch");
        plan.push(format!("{name} sketch"), "sketch.create", json!({"plane": "XY", "name": sketch}));
        self.draw_with(plan, name, offset, outer, inner);
        // A frame as far again past the outline on every side; its region less the outline is cut.
        let [x0, y0, x1, y1] = self.extent(offset);
        let margin = (x1 - x0).max(y1 - y0);
        plan.push(
            format!("{name} frame"),
            "sketch.rectangle.two_point",
            json!({"p0": [Dim::length(x0 - margin).length_expr(), Dim::length(y0 - margin).length_expr()], "p1": [Dim::length(x1 + margin).length_expr(), Dim::length(y1 + margin).length_expr()]}),
        );
        plan.push(format!("{name} sketch finish"), "sketch.finish", json!({}));
        plan.push(
            name,
            "solid.extrude",
            json!({
                "sketch": sketch, "profiles": [{"point": [x0 - margin / 2.0, (y0 + y1) / 2.0]}],
                "distance": "1000 mm", "direction": "symmetric", "operation": "cut", "targets": targets, "name": format!("{scope} {name}"),
            }),
        );
    }

    /// The grid points where feet meet under the outer wall, and the inner corners with the
    /// direction of the empty cell beside them; only on the lines where feet meet.
    pub fn junctions(&self) -> (Vec<Cell>, Vec<(Cell, (i64, i64))>) {
        let on_lines = |(x, y): &Cell| self.foot_lines.0.contains(x) && self.foot_lines.1.contains(y);
        let openings = inner_corner_openings(&self.cells);
        let sides = wall_junctions(&self.cells).into_iter().filter(|p| on_lines(p) && !openings.contains_key(p)).collect();
        let inner = openings.into_iter().filter(|(p, _)| on_lines(p)).collect();
        (sides, inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::shape::foot_lines;

    fn l_shape() -> ShapeOutline {
        let cells = vec![(0, 0), (1, 0), (2, 0), (0, 1), (0, 2)];
        ShapeOutline::new(cells, Dim::parameter("W", 42.0), Dim::parameter("L", 42.0), 0.25, (foot_lines(3.0, 1), foot_lines(3.0, 1)))
    }

    #[test]
    fn corner_points_follow_the_base_units() {
        let shape = l_shape();
        let points: Vec<(String, String)> = shape.points(0.25).iter().map(|(x, y)| (x.length_expr(), y.length_expr())).collect();
        assert_eq!(points[0], ("0 mm".to_string(), "0 mm".to_string()));
        assert_eq!(points[1], ("(W * 3) - 0.5 mm".to_string(), "0 mm".to_string()));
        // The inner corner moves into the shape, away from the notch.
        assert_eq!(points[3], ("W - 0.5 mm".to_string(), "L - 0.5 mm".to_string()));
        assert_eq!(shape.extent(0.25), [0.0, 0.0, 125.5, 125.5]);
    }

    #[test]
    fn a_sketch_is_a_closed_line_with_its_outer_and_inner_corners_rounded() {
        let shape = l_shape();
        let mut plan = Plan::default();
        shape.sketch(&mut plan, "Trim", "gf_bin_1 Trim sketch", None, 0.25, 0.0);
        let names: Vec<&str> = plan.steps.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["Trim sketch", "Trim outline", "Trim outer corners", "Trim inner corners", "Trim sketch finish"]);
        let outer = &plan.steps[2].args;
        assert_eq!(outer["radius"], "3.75 mm");
        assert_eq!(outer["points"].as_array().unwrap().len(), 5);
        assert_eq!(outer["points"][0]["a"], reply_ref("Trim outline", "/created/curves/5"));
        let inner = &plan.steps[3].args;
        assert_eq!(inner["radius"], "4.25 mm");
        assert_eq!(inner["points"][0]["b"], reply_ref("Trim outline", "/created/curves/3"));
    }

    #[test]
    fn outer_corners_keep_a_least_radius() {
        let shape = l_shape();
        let mut plan = Plan::default();
        shape.sketch(&mut plan, "Cavity", "c", None, 1.45 + 1.5, 1.85);
        assert_eq!(plan.steps[2].args["radius"], "1.85 mm");
    }

    #[test]
    fn junctions_split_into_sides_and_inner_corners() {
        let (sides, inner) = l_shape().junctions();
        assert_eq!(sides, [(0, 1), (0, 2), (1, 0), (1, 2), (2, 0), (2, 1)]);
        assert_eq!(inner, [((1, 1), (1, 1))]);
    }
}
