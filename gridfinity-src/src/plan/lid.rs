//! A lid for a bin with a lip, built beside the bin. Its plug is one foot over the bin's whole
//! footprint, trimmed to the bin outline as the bin's own feet are, so it sits in the lip socket
//! as the feet of a stacked bin do. The plug is hollow from below and closed by a plate. A
//! stackable lid has the sockets of a light baseplate on its plate, so bins stand on it.

use super::consts::{BIN_BASE_HEIGHT, BIN_CORNER_FILLET_RADIUS};
use super::dim::{Dim, format_number};
use super::foot::{FootShape, cut_outside_rounded_rectangle, flatten_targets, foot_body};
use super::{Plan, reply_ref};
use serde_json::{Value, json};

/// The plate over the plug, in mm.
pub const LID_PLATE_THICKNESS: f64 = 2.0;
/// How far the hollow under the plate is in from the bin outline: the plug's bottom edge is 2.95
/// mm in at the default clearance, which leaves walls of 1.25 mm.
pub const LID_HOLLOW_INSET: f64 = 4.2;
const LID_HOLLOW_RADIUS: f64 = 1.0;
/// How far a baseplate socket's top stands above its walls (the baseplate's vertical clearance).
const SOCKET_TOP_ABOVE_WALLS: f64 = 0.5;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LidType {
    None,
    Flat,
    Stackable,
}

pub struct LidInput<'a> {
    pub scope: &'a str,
    pub lid_type: LidType,
    pub name: &'a str,
    /// The grid cell and the cells along X and Y.
    pub cell_width: &'a Dim,
    pub cell_length: &'a Dim,
    pub columns: f64,
    pub rows: f64,
    pub xy_clearance: f64,
}

/// The lid's height above the bin's bottom plane: the plug, the plate and, stackable, the sockets.
pub fn lid_height(lid_type: LidType) -> f64 {
    BIN_BASE_HEIGHT + LID_PLATE_THICKNESS + if lid_type == LidType::Stackable { BIN_BASE_HEIGHT - SOCKET_TOP_ABOVE_WALLS } else { 0.0 }
}

/// A rectangle from `p0` to `p1` across, its corners `radius` round (0: square), extruded up from `z` by `height`, as a new body.
#[allow(clippy::too_many_arguments)]
fn rounded_block(plan: &mut Plan, scope: &str, name: &str, p0: [&Dim; 2], p1: [&Dim; 2], radius: f64, z: f64, height: f64) -> Value {
    let sketch = format!("{scope} {name} sketch");
    plan.push(format!("{name} sketch"), "sketch.create", json!({"plane": "XY", "offset": format!("{} mm", format_number(z)), "name": sketch}));
    let mut outline = json!({"p0": [p0[0].length_expr(), p0[1].length_expr()], "p1": [p1[0].length_expr(), p1[1].length_expr()]});
    let command = if radius > 0.0 {
        outline["radius"] = json!(format!("{} mm", format_number(radius)));
        "sketch.rectangle.rounded"
    } else {
        "sketch.rectangle.two_point"
    };
    plan.push(format!("{name} outline"), command, outline);
    plan.push(format!("{name} sketch finish"), "sketch.finish", json!({}));
    plan.push(name, "solid.extrude", json!({"sketch": sketch, "distance": format!("{} mm", format_number(height)), "operation": "new", "name": format!("{scope} {name}"), "body_name": name}));
    reply_ref(name, "/created_bodies/0")
}

/// Adds the lid where the bin is, its bottom on the bin's top plane of the feet (z = 0). Returns
/// its body, or `None` without a lid.
pub fn lid(plan: &mut Plan, input: &LidInput) -> Option<Value> {
    if input.lid_type == LidType::None {
        return None;
    }
    let scope = input.scope;
    let c = input.xy_clearance;
    let (w, l) = (input.cell_width, input.cell_length);
    let size_x = &(w * input.columns) - &Dim::length(c * 2.0);
    let size_y = &(l * input.rows) - &Dim::length(c * 2.0);
    let radius = BIN_CORNER_FILLET_RADIUS - c;
    let zero = Dim::length(0.0);

    // The plug: a foot over the whole grid, as tall as a foot, trimmed to the bin outline.
    let start = Dim::length(-c);
    let plug_top = Dim::length(BIN_BASE_HEIGHT);
    let plug = foot_body(plan, &FootShape {
        scope,
        name: "Lid plug",
        x: &start,
        y: &start,
        width: &(w * input.columns),
        length: &(l * input.rows),
        z_top: Some(&plug_top),
        radius: BIN_CORNER_FILLET_RADIUS,
        bottom_chamfer: true,
    });
    cut_outside_rounded_rectangle(plan, scope, "Lid plug trim", &size_x, &size_y, radius, vec![plug.clone()]);
    let inset = Dim::length(LID_HOLLOW_INSET);
    let hollow = rounded_block(plan, scope, "Lid hollow", [&inset, &inset], [&(&size_x - &inset), &(&size_y - &inset)], LID_HOLLOW_RADIUS, 0.0, BIN_BASE_HEIGHT);
    plan.push("Lid hollow cut", "solid.combine", json!({"target": plug, "tools": [hollow], "operation": "cut", "name": format!("{scope} Lid hollow cut")}));

    let plate = rounded_block(plan, scope, "Lid plate", [&zero, &zero], [&size_x, &size_y], radius, BIN_BASE_HEIGHT, LID_PLATE_THICKNESS);
    let mut tools = vec![plug];

    if input.lid_type == LidType::Stackable {
        // A light baseplate's socket cell, on the plate, patterned over the grid.
        let plate_top = BIN_BASE_HEIGHT + LID_PLATE_THICKNESS;
        let walls = BIN_BASE_HEIGHT - SOCKET_TOP_ABOVE_WALLS;
        let socket_top = Dim::length(plate_top + BIN_BASE_HEIGHT);
        let (grow, socket_start) = (Dim::length(c * 2.0), Dim::length(-c * 2.0));
        let socket = foot_body(plan, &FootShape {
            scope,
            name: "Lid socket",
            x: &socket_start,
            y: &socket_start,
            width: &(w + &grow),
            length: &(l + &grow),
            z_top: Some(&socket_top),
            radius: BIN_CORNER_FILLET_RADIUS + c,
            bottom_chamfer: true,
        });
        let cell_end_x = w - &Dim::length(c);
        let cell_end_y = l - &Dim::length(c);
        let cell = rounded_block(plan, scope, "Lid socket cell", [&start, &start], [&cell_end_x, &cell_end_y], 0.0, plate_top, walls);
        plan.push("Lid socket cell cut", "solid.combine", json!({"target": cell, "tools": [socket], "operation": "cut", "name": format!("{scope} Lid socket cell cut")}));
        let mut cells = vec![cell.clone()];
        let (columns, rows) = (input.columns as u32, input.rows as u32);
        if columns * rows > 1 {
            plan.push(
                "Lid socket grid",
                "solid.pattern.rectangular",
                json!({
                    "bodies": [cell], "dir1": [1, 0, 0], "count1": columns, "spacing1": w.length_expr(),
                    "dir2": [0, 1, 0], "count2": rows, "spacing2": l.length_expr(), "name": format!("{scope} Lid socket grid"),
                }),
            );
            cells.push(reply_ref("Lid socket grid", "/created_bodies"));
        }
        cut_outside_rounded_rectangle(plan, scope, "Lid socket trim", &size_x, &size_y, radius, cells.clone());
        tools.extend(cells);
    }
    plan.push("Lid join", "solid.combine", json!({"target": plate, "tools": flatten_targets(tools), "operation": "join", "name": format!("{scope} Lid join")}));
    plan.push("lid rename", "body.rename", json!({"bodies": [plate], "name": input.name}));
    Some(reply_ref("lid rename", "/name"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(lid_type: LidType) -> (Dim, Dim, LidType) {
        (Dim::parameter("gf_bin_1_base_width", 42.0), Dim::parameter("gf_bin_1_base_length", 42.0), lid_type)
    }

    fn plan_of(lid_type: LidType) -> (Plan, Option<Value>) {
        let (w, l, lid_type) = input(lid_type);
        let mut plan = Plan::default();
        let body = lid(&mut plan, &LidInput { scope: "gf_bin_1", lid_type, name: "Gridfinity lid 3x2", cell_width: &w, cell_length: &l, columns: 2.0, rows: 3.0, xy_clearance: 0.25 });
        (plan, body)
    }

    #[test]
    fn no_lid_adds_nothing() {
        let (plan, body) = plan_of(LidType::None);
        assert!(plan.steps.is_empty() && body.is_none());
    }

    #[test]
    fn a_flat_lid_is_a_hollow_plug_under_a_plate() {
        let (plan, body) = plan_of(LidType::Flat);
        assert_eq!(body, Some(reply_ref("lid rename", "/name")));
        let names: Vec<&str> = plan.steps.iter().map(|s| s.name.as_str()).collect();
        for step in ["Lid plug top section", "Lid plug trim", "Lid hollow cut", "Lid plate", "Lid join", "lid rename"] {
            assert!(names.contains(&step), "no {step}");
        }
        assert!(!names.iter().any(|n| n.starts_with("Lid socket")));
        // The plug covers the whole grid, from a clearance before the origin.
        let outline = plan.steps.iter().find(|s| s.name == "Lid plug rectangle").unwrap();
        assert_eq!(outline.args["p1"][0], "-0.25 mm + (gf_bin_1_base_width * 2)");
        assert_eq!(lid_height(LidType::Flat), 7.0);
    }

    #[test]
    fn a_stackable_lid_has_a_socket_on_every_cell() {
        let (plan, _) = plan_of(LidType::Stackable);
        let grid = plan.steps.iter().find(|s| s.name == "Lid socket grid").unwrap();
        assert_eq!((grid.args["count1"].as_u64(), grid.args["count2"].as_u64()), (Some(2), Some(3)));
        let join = plan.steps.iter().find(|s| s.name == "Lid join").unwrap();
        assert_eq!(join.args["tools"].as_array().unwrap().len(), 3);
        assert_eq!(lid_height(LidType::Stackable), 11.5);
    }
}
