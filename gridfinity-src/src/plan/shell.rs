//! The shell of a shelled bin, built from pieces. SolidCraft's `solid.shell` cannot offset the
//! small corner cones of the feet as far as a usual wall, so the cavity is made here as the
//! inside of the bin moved in by the wall:
//!
//! - an inner foot per foot: the foot moved in by the wall. Its 45° faces move in by the wall
//!   times sqrt(2) across, its floor up by the wall, and above the foot top its top section widens
//!   on, until the body's inside takes over;
//! - the body's inside, starting where neighbouring inner feet meet;
//! - all of it cut back to the outline moved in by the wall;
//! - less the wall junction pockets grown by the wall, so the wall follows them.
//!
//! This is the sharp shell of Fusion (`isShellRounded` off): faces moved in until they meet.

use super::consts::{BIN_BASE_BOTTOM_SECTION_HEIGHT, BIN_BASE_MID_SECTION_HEIGHT, BIN_BASE_TOP_SECTION_HEIGHT, BIN_CORNER_FILLET_RADIUS};
use super::dim::{Dim, format_number, pick};
use super::foot::{FootGrid, flatten_targets, foot_grid_with};
use super::lip::rounded_sketch;
use super::outline::ShapeOutline;
use super::pockets::{PocketInput, open_cutter, place_at_shape_junctions, wall_junction_cutters};
use super::{Plan, reply_ref};
use serde_json::{Value, json};

pub struct ShellInput<'a> {
    pub scope: &'a str,
    pub grid: &'a FootGrid,
    /// The body outline.
    pub width: &'a Dim,
    pub length: &'a Dim,
    pub top: &'a Dim,
    pub corner_radius: f64,
    pub wall_thickness: f64,
    pub has_feet: bool,
    /// A shaped bin's outline: the inside, the cut back and the pockets follow it.
    pub shape: Option<&'a ShapeOutline>,
}

/// The thickest wall the inner feet can take: their mid section corners close at 1.6 mm.
pub const MAX_SHELL_WALL: f64 = BIN_CORNER_FILLET_RADIUS - BIN_BASE_TOP_SECTION_HEIGHT;

/// Heights of an inner foot below the foot top: tapered, straight, tapered.
pub fn inner_foot_sections(wall: f64) -> (f64, f64, f64) {
    let across = wall * 2f64.sqrt();
    let top = BIN_BASE_TOP_SECTION_HEIGHT - (across - wall);
    let floor = BIN_BASE_TOP_SECTION_HEIGHT + BIN_BASE_MID_SECTION_HEIGHT + BIN_BASE_BOTTOM_SECTION_HEIGHT - wall;
    let straight = BIN_BASE_MID_SECTION_HEIGHT.min(floor - top);
    (top, straight, (floor - top - straight).max(0.0))
}

fn inner_foot(plan: &mut Plan, scope: &str, name: &str, x: &Dim, y: &Dim, width: &Dim, length: &Dim, wall: f64) -> Value {
    let across = wall * 2f64.sqrt();
    let s = Dim::length(across);
    let x0 = x + &s;
    let y0 = y + &s;
    let x1 = &(x + width) - &s;
    let y1 = &(y + length) - &s;
    let sketch = format!("{scope} {name} sketch");
    rounded_sketch(plan, name, &sketch, &Dim::length(0.0), [&x0, &y0], [&x1, &y1], BIN_CORNER_FILLET_RADIUS - across);
    let (top, straight, bottom) = inner_foot_sections(wall);
    let first = format!("{name} top section");
    plan.push(
        first.clone(),
        "solid.extrude",
        json!({"sketch": sketch, "distance": format!("{} mm", format_number(top)), "direction": "negative", "taper": "-45 deg", "operation": "new", "name": format!("{scope} {first}"), "body_name": name}),
    );
    let body = reply_ref(&first, "/created_bodies/0");
    // Above the foot top the top section widens on, up to where the body's inside starts.
    plan.push(
        format!("{name} widening"),
        "solid.extrude",
        json!({"sketch": sketch, "distance": format!("{} mm", format_number(across + 0.1)), "taper": "45 deg", "operation": "join", "targets": [body], "name": format!("{scope} {name} widening")}),
    );
    let (cx, cy) = ((x0.value + x1.value) / 2.0, (y0.value + y1.value) / 2.0);
    plan.push(
        format!("{name} mid section"),
        "solid.extrude",
        json!({"face": pick([cx, cy, -top]), "face_body": body, "distance": format!("{} mm", format_number(straight)), "operation": "join", "targets": [body], "name": format!("{scope} {name} mid section")}),
    );
    if bottom > 1e-6 {
        plan.push(
            format!("{name} bottom section"),
            "solid.extrude",
            json!({"face": pick([cx, cy, -top - straight]), "face_body": body, "distance": format!("{} mm", format_number(bottom)), "taper": "-45 deg", "operation": "join", "targets": [body], "name": format!("{scope} {name} bottom section")}),
        );
    }
    body
}

/// Adds the cavity and cuts it from `body`.
pub fn shell(plan: &mut Plan, input: &ShellInput, body: &Value) {
    let scope = input.scope;
    let wall = input.wall_thickness;
    let w = Dim::length(wall);
    let x1 = input.width - &w;
    let y1 = input.length - &w;
    let inside_radius = input.corner_radius - wall;
    let across = if input.has_feet { wall * 2f64.sqrt() } else { 0.0 };
    let start = Dim::length(if input.has_feet { across } else { wall });

    // The body's inside, from where the inner feet meet (or the floor) up past the top.
    let sketch = format!("{scope} Shell inside sketch");
    let inset = input.grid.xy_clearance + wall;
    match input.shape {
        Some(shape) => shape.sketch(plan, "shell inside", &sketch, Some(&start), inset, 0.0),
        None => rounded_sketch(plan, "shell inside", &sketch, &start, [&w, &w], [&x1, &y1], inside_radius),
    }
    let height = &(input.top - &start) + &Dim::length(1.0);
    plan.push(
        "shell inside",
        "solid.extrude",
        json!({"sketch": sketch, "distance": height.length_expr(), "operation": "new", "name": format!("{scope} Shell inside"), "body_name": "Shell inside"}),
    );
    let cavity = reply_ref("shell inside", "/created_bodies/0");

    if input.has_feet {
        let feet = foot_grid_with(plan, input.grid, "Inner foot", &mut |plan, name, x, y, width, length| inner_foot(plan, scope, name, x, y, width, length, wall));
        plan.push("shell inner feet join", "solid.combine", json!({"target": cavity, "tools": flatten_targets(feet), "operation": "join", "touching": "one_body", "name": format!("{scope} Shell inner feet join")}));

        // Cut back to the outline moved in by the wall.
        let outline = format!("{scope} Shell outline sketch");
        let bottom = Dim::length(-6.0);
        // Inner feet under cells a shape leaves out lie outside it, and go.
        match input.shape {
            Some(shape) => shape.sketch(plan, "shell outline", &outline, Some(&bottom), inset, 0.0),
            None => rounded_sketch(plan, "shell outline", &outline, &bottom, [&w, &w], [&x1, &y1], inside_radius),
        }
        plan.push(
            "shell outline",
            "solid.extrude",
            json!({"sketch": outline, "distance": (&(input.top - &bottom) + &Dim::length(2.0)).length_expr(), "operation": "new", "name": format!("{scope} Shell outline"), "body_name": "Shell outline"}),
        );
        plan.push("shell outline trim", "solid.combine", json!({"target": cavity, "tools": [reply_ref("shell outline", "/created_bodies/0")], "operation": "intersect", "name": format!("{scope} Shell outline trim")}));

        // The wall follows the wall junction pockets.
        let pocket = PocketInput {
            scope,
            cell_width: &input.grid.cell_width,
            cell_length: &input.grid.cell_length,
            columns: input.grid.columns,
            rows: input.grid.rows,
            xy_clearance: input.grid.xy_clearance,
            corner_radius: BIN_CORNER_FILLET_RADIUS,
            name: "Shell pocket",
            grow: wall,
            counts: None,
        };
        let pockets = match input.shape {
            Some(shape) => place_at_shape_junctions(plan, scope, "Shell pocket", shape, |plan, jx, jy, open, name| open_cutter(plan, &PocketInput { name, ..pocket }, jx, jy, open)),
            None => wall_junction_cutters(plan, &pocket),
        };
        if !pockets.is_empty() {
            plan.push("shell pockets cut", "solid.combine", json!({"target": cavity, "tools": flatten_targets(pockets), "operation": "cut", "name": format!("{scope} Shell pockets cut")}));
        }
    }
    plan.push("shell cut", "solid.combine", json!({"target": body, "tools": [cavity], "operation": "cut", "name": format!("{scope} Shell")}));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inner_foot_sections_for_the_default_wall() {
        let (top, straight, bottom) = inner_foot_sections(1.2);
        assert!((top - 1.902944).abs() < 1e-6);
        assert!((straight - 1.8).abs() < 1e-9);
        assert!((bottom - 0.097056).abs() < 1e-6);
        assert!((top + straight + bottom - 3.8).abs() < 1e-9);
    }

    #[test]
    fn a_thick_wall_ends_in_the_straight_section() {
        let (top, straight, bottom) = inner_foot_sections(1.5);
        assert_eq!(bottom, 0.0);
        assert!((top + straight - 3.5).abs() < 1e-9);
    }

    #[test]
    fn the_cavity_is_inner_feet_and_inside_trimmed_less_pockets() {
        let grid = FootGrid { scope: "gf_bin_1".into(), cell_width: Dim::parameter("W", 42.0), cell_length: Dim::parameter("L", 42.0), xy_clearance: 0.25, columns: 2.0, rows: 1.0, holes: None, counts: None };
        let (w, l) = (Dim::parameter("W", 42.0) * 2.0 - Dim::length(0.5), Dim::parameter("L", 42.0) - Dim::length(0.5));
        let top = Dim::parameter("top", 16.0);
        let mut plan = Plan::default();
        shell(&mut plan, &ShellInput { scope: "gf_bin_1", grid: &grid, width: &w, length: &l, top: &top, corner_radius: 3.75, wall_thickness: 1.2, has_feet: true, shape: None }, &json!("Bin"));
        let rect = plan.steps.iter().find(|s| s.name == "Inner foot outline").unwrap();
        assert_eq!(rect.args["radius"], "2.302944 mm");
        let inside = plan.steps.iter().find(|s| s.name == "shell inside sketch").unwrap();
        assert_eq!(inside.args["offset"], "1.697056 mm");
        assert!(plan.steps.iter().any(|s| s.name == "Shell pocket box"));
        assert_eq!(plan.steps.last().unwrap().args["operation"], "cut");
    }
}
