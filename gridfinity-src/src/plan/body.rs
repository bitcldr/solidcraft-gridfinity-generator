//! The bin body (port of `binBodyGenerator.createGridfinityBinBody`). Later tasks add the lip,
//! the cut-out, compartments, scoop and tab.

use super::consts::{BIN_BASE_HEIGHT, BIN_BODY_CUTOUT_BOTTOM_FILLET_RADIUS, BIN_COMPARTMENT_BOTTOM_THICKNESS, BIN_SCOOP_TOP_MARGIN};
use super::lip::rounded_sketch;
use super::dim::{Dim, format_number, pick};
use super::{Plan, reply_ref};
use serde_json::{Value, json};

pub struct BodyInput<'a> {
    pub scope: &'a str,
    pub name: String,
    /// Outline size: the bin's grid size less the clearance on both sides.
    pub width: Dim,
    pub length: Dim,
    pub height_u: &'a Dim,
    pub height_unit: &'a Dim,
    pub corner_radius: f64,
}

/// Height of the body top above the base top (`binBodyTopHeight`). The first unit holds the
/// base, so only its part above the base belongs to the body. A unit lower than the base
/// leaves out the whole first unit.
pub fn body_top_height(height_u: &Dim, height_unit: &Dim) -> Dim {
    if height_unit.value >= BIN_BASE_HEIGHT {
        height_u * height_unit - Dim::length(BIN_BASE_HEIGHT)
    } else {
        (height_u - &Dim::number(1.0)) * height_unit
    }
}

/// Adds the body block: a rounded rectangle from the origin, extruded up to the body top.
/// Returns a reference to the body's name.
pub fn body_block(plan: &mut Plan, input: &BodyInput) -> Value {
    let scope = input.scope;
    let sketch = format!("{scope} Bin body sketch");
    plan.push("body sketch", "sketch.create", json!({"plane": "XY", "name": sketch}));
    plan.push(
        "body outline",
        "sketch.rectangle.rounded",
        json!({"p0": ["0 mm", "0 mm"], "p1": [input.width.length_expr(), input.length.length_expr()], "radius": format!("{} mm", format_number(input.corner_radius))}),
    );
    plan.push("body sketch finish", "sketch.finish", json!({}));
    let height = body_top_height(input.height_u, input.height_unit);
    plan.push(
        "body",
        "solid.extrude",
        json!({"sketch": sketch, "distance": height.length_expr(), "operation": "new", "name": format!("{scope} Bin body"), "body_name": input.name}),
    );
    reply_ref("body", "/created_bodies/0")
}

/// Corner radius of a compartment cavity (`compartmentCutoutFilletRadius`): concentric with the
/// bin corners, but no less than the inside radius of the lip.
pub fn cavity_corner_radius(corner_radius: f64, wall_thickness: f64) -> f64 {
    BIN_BODY_CUTOUT_BOTTOM_FILLET_RADIUS.max(corner_radius - wall_thickness)
}

pub struct CavityInput<'a> {
    pub scope: &'a str,
    pub name: &'a str,
    pub x: &'a Dim,
    pub y: &'a Dim,
    pub width: &'a Dim,
    pub length: &'a Dim,
    pub top: &'a Dim,
    pub radius: f64,
    /// Depth from the top; `None` down to the floor.
    pub depth: Option<Dim>,
    pub bottom_fillet: bool,
    /// A scoop along the front wall, rounded up to this radius at most.
    pub scoop: Option<f64>,
}

/// Adds a compartment cavity (`createGridfinityBinBodyCutout` without scoop): a rounded rectangle
/// at the body top, cut down to the floor, its floor edge rounded as its corners. Returns a
/// reference to the cavity body, to cut from the bin body.
pub fn cavity(plan: &mut Plan, input: &CavityInput) -> Value {
    if let Some(scoop_max) = input.scoop {
        return scooped_cavity(plan, input, scoop_max);
    }
    let (scope, name) = (input.scope, input.name);
    let sketch = format!("{scope} {name} sketch");
    let depth = input.depth.clone().unwrap_or_else(|| input.top - &Dim::length(BIN_COMPARTMENT_BOTTOM_THICKNESS));
    // A floor fillet taller than the cavity (a bin one unit high) has no wall to end on. Fusion
    // then rounds the floor up to the top edge of the wall: the round is tangent to the floor and
    // ends on that edge. The same round comes from a cavity as much wider as the round is in from
    // the wall at the top, made taller to give the fillet its wall, its part above the top cut off.
    let (grow, extension) = if input.bottom_fillet && input.radius - depth.value > -1e-9 {
        let r = input.radius;
        let h = depth.value;
        (r - (r * r - (r - h) * (r - h)).sqrt(), Some(r - h + 0.5))
    } else {
        (0.0, None)
    };
    let g = Dim::length(grow);
    let x0 = input.x - &g;
    let y0 = input.y - &g;
    let x1 = &(input.x + input.width) + &g;
    let y1 = &(input.y + input.length) + &g;
    rounded_sketch(plan, name, &sketch, input.top, [&x0, &y0], [&x1, &y1], input.radius + grow);
    let mut extrude = json!({"sketch": sketch, "distance": depth.length_expr(), "direction": "negative", "operation": "new", "name": format!("{scope} {name}"), "body_name": name});
    if let Some(up) = extension {
        extrude["distance2"] = json!(format!("{} mm", format_number(up)));
    }
    plan.push(format!("{name} extrude"), "solid.extrude", extrude);
    let body = reply_ref(&format!("{name} extrude"), "/created_bodies/0");
    // The floor edge: a point on the middle of the back bottom edge; its tangent chain is the
    // whole floor outline.
    let floor_z = input.top.value - depth.value;
    if !input.bottom_fillet {
        return body;
    }
    plan.push(
        format!("{name} bottom fillet"),
        "solid.fillet",
        json!({"edges": [pick([(x0.value + x1.value) / 2.0, y1.value, floor_z])], "body": body, "radius": format!("{} mm", format_number(input.radius)), "name": format!("{scope} {name} bottom fillet")}),
    );
    if let Some(up) = extension {
        plan.push(
            format!("{name} top trim"),
            "solid.extrude",
            json!({"sketch": sketch, "distance": format!("{} mm", format_number(up)), "operation": "cut", "targets": [body], "name": format!("{scope} {name} top trim")}),
        );
    }
    body
}

/// A cavity with a scoop along its front wall, built in Fusion's order so the rounds meet the same
/// way: a sharp block, the scoop round on the front floor edge, the corner rounds, then the floor
/// round from the back edge on.
fn scooped_cavity(plan: &mut Plan, input: &CavityInput, scoop_max: f64) -> Value {
    let (scope, name) = (input.scope, input.name);
    let sketch = format!("{scope} {name} sketch");
    let depth = input.depth.clone().unwrap_or_else(|| input.top - &Dim::length(BIN_COMPARTMENT_BOTTOM_THICKNESS));
    let margin = Dim::length(BIN_SCOOP_TOP_MARGIN);
    // No deeper than the cavity less a margin, and as round as its corners at least; expressions
    // of the depth, so they still fit when the height changes.
    let scoop = Dim::max(&Dim::min(&Dim::length(scoop_max), &(&depth - &margin)), &Dim::length(input.radius));
    // A scoop rounder than the cavity is deep takes the whole front wall: Fusion runs it up to
    // the top edge of the wall. As for the floor round, the block is made deeper at the front and
    // taller, and cut back to the top afterwards.
    let (grow, extension) = if scoop.value - depth.value > -1e-9 {
        let (r, h) = (scoop.value, depth.value);
        (r - (r * r - (r - h) * (r - h)).sqrt(), Some(r - h + 0.5))
    } else {
        (0.0, None)
    };
    let y_front = input.y - &Dim::length(grow);
    let x1 = input.x + input.width;
    let y1 = input.y + input.length;
    rounded_sketch(plan, name, &sketch, input.top, [input.x, &y_front], [&x1, &y1], 0.0);
    let mut extrude = json!({"sketch": sketch, "distance": depth.length_expr(), "direction": "negative", "operation": "new", "name": format!("{scope} {name}"), "body_name": name});
    if let Some(up) = extension {
        extrude["distance2"] = json!(format!("{} mm", format_number(up)));
    }
    plan.push(format!("{name} extrude"), "solid.extrude", extrude);
    let body = reply_ref(&format!("{name} extrude"), "/created_bodies/0");
    let (x0, y0) = (input.x.value, y_front.value);
    let cx = (x0 + x1.value) / 2.0;
    let floor = input.top.value - depth.value;
    plan.push(
        format!("{name} scoop"),
        "solid.fillet",
        json!({"edges": [pick([cx, y0, floor])], "body": body, "radius": scoop.length_expr(), "tangent_chain": false, "name": format!("{scope} {name} scoop")}),
    );
    let mid = (floor + input.top.value) / 2.0;
    let mut corners = vec![pick([x0, y1.value, mid]), pick([x1.value, y1.value, mid])];
    if extension.is_none() {
        // The front corners stand above the scoop.
        let above = (floor + scoop.value + input.top.value) / 2.0;
        corners.push(pick([x0, y0, above]));
        corners.push(pick([x1.value, y0, above]));
    }
    plan.push(
        format!("{name} corner fillets"),
        "solid.fillet",
        json!({"edges": corners, "body": body, "radius": format!("{} mm", format_number(input.radius)), "name": format!("{scope} {name} corner fillets")}),
    );
    if input.bottom_fillet {
        // Opposite the scoop the floor round is no deeper than the cavity either.
        let floor_radius = Dim::min(&Dim::length(input.radius), &(&depth - &margin));
        plan.push(
            format!("{name} bottom fillet"),
            "solid.fillet",
            json!({"edges": [pick([cx, y1.value, floor])], "body": body, "radius": floor_radius.length_expr(), "name": format!("{scope} {name} bottom fillet")}),
        );
    }
    if let Some(up) = extension {
        plan.push(
            format!("{name} top trim"),
            "solid.extrude",
            json!({"sketch": sketch, "distance": format!("{} mm", format_number(up)), "operation": "cut", "targets": [body], "name": format!("{scope} {name} top trim")}),
        );
    }
    body
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn body_top_leaves_out_the_base() {
        let h = body_top_height(&Dim::parameter("u", 3.0), &Dim::parameter("hu", 7.0));
        assert_eq!(h.value, 16.0);
        assert_eq!(h.expression, "(u * hu) - 5 mm");
    }

    #[test]
    fn a_unit_lower_than_the_base_leaves_out_the_first_unit() {
        let h = body_top_height(&Dim::parameter("u", 3.0), &Dim::parameter("hu", 4.0));
        assert_eq!(h.value, 8.0);
        assert_eq!(h.expression, "(u - 1) * hu");
    }

    #[test]
    fn cavity_corners_follow_the_wall_down_to_the_lip_radius() {
        assert!((cavity_corner_radius(3.75, 1.2) - 2.55).abs() < 1e-9);
        assert!((cavity_corner_radius(3.75, 3.0) - 1.85).abs() < 1e-9);
    }

    #[test]
    fn the_cavity_is_cut_down_to_the_floor_and_rounded() {
        let mut plan = Plan::default();
        let (x, w) = (Dim::length(1.2), Dim::parameter("w", 39.1));
        let top = Dim::parameter("top", 16.0);
        cavity(&mut plan, &CavityInput { scope: "gf_bin_1", name: "Compartment cavity", x: &x, y: &x, width: &w, length: &w, top: &top, radius: 2.55, depth: None, bottom_fillet: true, scoop: None });
        assert_eq!(plan.commands(), ["sketch.create", "sketch.rectangle.rounded", "sketch.finish", "solid.extrude", "solid.fillet"]);
        assert_eq!(plan.steps[3].args["distance"], "top - 1 mm");
        assert_eq!(plan.steps[4].args["edges"], json!([[20.75, 40.3, 1.0]]));
    }

    #[test]
    fn a_floor_fillet_taller_than_the_cavity_gets_a_wall_above_the_top() {
        let mut plan = Plan::default();
        let (x, w) = (Dim::length(1.2), Dim::parameter("w", 39.1));
        let top = Dim::parameter("top", 2.0);
        cavity(&mut plan, &CavityInput { scope: "gf_bin_1", name: "Compartment cavity", x: &x, y: &x, width: &w, length: &w, top: &top, radius: 2.55, depth: None, bottom_fillet: true, scoop: None });
        assert_eq!(plan.steps[3].args["distance2"], "2.05 mm");
        let trim = plan.steps.last().unwrap();
        assert_eq!(trim.args["operation"], "cut");
        assert_eq!(trim.args["distance"], "2.05 mm");
    }

    #[test]
    fn a_scoop_rounds_the_front_floor_edge_first() {
        let mut plan = Plan::default();
        let (x, w) = (Dim::length(1.2), Dim::parameter("w", 39.1));
        let top = Dim::parameter("top", 16.0);
        cavity(&mut plan, &CavityInput { scope: "gf_bin_1", name: "Compartment cavity", x: &x, y: &x, width: &w, length: &w, top: &top, radius: 2.55, depth: None, bottom_fillet: true, scoop: Some(25.0) });
        let names: Vec<&str> = plan.steps.iter().filter(|s| s.command == "solid.fillet").map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["Compartment cavity scoop", "Compartment cavity corner fillets", "Compartment cavity bottom fillet"]);
        let scoop = plan.steps.iter().find(|s| s.name == "Compartment cavity scoop").unwrap();
        assert_eq!(scoop.args["radius"], "max(min(25 mm, (top - 1 mm) - 0.1 mm), 2.55 mm)");
        assert_eq!(scoop.args["tangent_chain"], false);
        let floor = plan.steps.iter().find(|s| s.name == "Compartment cavity bottom fillet").unwrap();
        assert_eq!(floor.args["radius"], "min(2.55 mm, (top - 1 mm) - 0.1 mm)");
    }

    #[test]
    fn the_block_is_a_rounded_rectangle_extruded_up() {
        let mut plan = Plan::default();
        let (u, hu) = (Dim::parameter("u", 2.0), Dim::parameter("hu", 7.0));
        let body = body_block(&mut plan, &BodyInput {
            scope: "gf_bin_1",
            name: "Gridfinity bin 1x1x2".into(),
            width: Dim::parameter("W", 42.0) - Dim::length(0.5),
            length: Dim::parameter("L", 42.0) - Dim::length(0.5),
            height_u: &u,
            height_unit: &hu,
            corner_radius: 3.75,
        });
        assert_eq!(plan.commands(), ["sketch.create", "sketch.rectangle.rounded", "sketch.finish", "solid.extrude"]);
        assert_eq!(plan.steps[1].args["p1"], json!(["W - 0.5 mm", "L - 0.5 mm"]));
        assert_eq!(plan.steps[3].args["distance"], "(u * hu) - 5 mm");
        assert_eq!(plan.steps[3].args["body_name"], "Gridfinity bin 1x1x2");
        assert_eq!(body, reply_ref("body", "/created_bodies/0"));
    }
}
