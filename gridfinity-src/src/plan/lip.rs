//! The light lip (port of `binBodyLipGenerator.createGridfinityBinBodyLip` for plain bins).
//! A rounded block on the body top, less the socket the feet of a bin stacked on top sit in, less
//! the trim that flattens its sharp top, less the chamfer that widens the inside of the walls into
//! the lip.

use super::consts::{
    BIN_BASE_HEIGHT, BIN_BODY_CUTOUT_BOTTOM_FILLET_RADIUS, BIN_LIP_EXTRA_HEIGHT, BIN_LIP_TOP_RECESS_HEIGHT, BIN_LIP_WALL_THICKNESS, LIP_SHARP_TOP_STEP,
};
use super::dim::{Dim, format_number};
use super::foot::{FootShape, foot_body};
use super::{Plan, reply_ref};
use serde_json::{Value, json};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LipType {
    Light,
    Full,
}

/// How far the sharp top of the lip stands above the bin wall (`lipSharpTop`): the base height
/// less (1 + sqrt(2)) times the clearance, rounded to the nearest 0.1 mm. 4.4 mm by default.
pub fn lip_sharp_top(xy_clearance: f64) -> f64 {
    let exact = BIN_BASE_HEIGHT - (1.0 + 2f64.sqrt()) * xy_clearance;
    (exact / LIP_SHARP_TOP_STEP).round() * LIP_SHARP_TOP_STEP
}

/// Height of the lip socket top above the lip bottom (`lipSocketTop`): the sharp top and twice
/// the clearance above it.
pub fn lip_socket_top(xy_clearance: f64) -> Dim {
    Dim::length(lip_sharp_top(xy_clearance)).as_expression() + Dim::length(xy_clearance) * 2.0
}

/// How much is cut off the lip top to leave it flat; none leaves the sharp edge.
pub fn lip_top_trim_height(is_trimmed: bool) -> f64 {
    if is_trimmed { BIN_LIP_TOP_RECESS_HEIGHT } else { 0.0 }
}

pub struct LipInput<'a> {
    pub scope: &'a str,
    /// The bin's grid size along X and Y (cell size times cells).
    pub grid_width: &'a Dim,
    pub grid_length: &'a Dim,
    /// The body outline, the grid size less the clearance on both sides.
    pub width: &'a Dim,
    pub length: &'a Dim,
    pub top: &'a Dim,
    pub xy_clearance: f64,
    pub corner_radius: f64,
    pub wall_thickness: f64,
    pub is_trimmed: bool,
    /// The chamfer that widens the walls into the lip (light lip of a hollow bin with thin walls).
    pub bottom_chamfer: bool,
}

/// Whether the inside of the walls widens into the lip: a light lip on a hollow or shelled bin
/// whose walls are thinner than the lip.
pub fn has_lip_bottom_chamfer(lip_type: LipType, is_solid: bool, wall_thickness: f64) -> bool {
    !is_solid && lip_type == LipType::Light && wall_thickness < BIN_LIP_WALL_THICKNESS
}

pub fn rounded_sketch(plan: &mut Plan, step: &str, sketch: &str, z: &Dim, p0: [&Dim; 2], p1: [&Dim; 2], radius: f64) {
    plan.push(format!("{step} sketch"), "sketch.create", json!({"plane": "XY", "offset": z.length_expr(), "name": sketch}));
    let corners = json!({"p0": [p0[0].length_expr(), p0[1].length_expr()], "p1": [p1[0].length_expr(), p1[1].length_expr()]});
    if radius > 0.0 {
        let mut args = corners;
        args["radius"] = json!(format!("{} mm", format_number(radius)));
        plan.push(format!("{step} outline"), "sketch.rectangle.rounded", args);
    } else {
        plan.push(format!("{step} outline"), "sketch.rectangle.two_point", corners);
    }
    plan.push(format!("{step} sketch finish"), "sketch.finish", json!({}));
}

/// Adds the lip. Returns a reference to the lip body, to join to the bin body.
pub fn light_lip(plan: &mut Plan, input: &LipInput) -> Value {
    let scope = input.scope;
    let zero = Dim::length(0.0);
    let height = Dim::length(BIN_LIP_EXTRA_HEIGHT);

    rounded_sketch(plan, "lip body", &format!("{scope} Lip body sketch"), input.top, [&zero, &zero], [input.width, input.length], input.corner_radius);
    plan.push(
        "lip body",
        "solid.extrude",
        json!({"sketch": format!("{scope} Lip body sketch"), "distance": height.length_expr(), "operation": "new", "name": format!("{scope} Lip body"), "body_name": "Lip body"}),
    );
    let lip = reply_ref("lip body", "/created_bodies/0");
    let mut tools = vec![];

    // The socket starts twice the clearance outside the body, one clearance outside the grid lines.
    let socket_x = Dim::length(-input.xy_clearance * 2.0);
    let socket_width = input.grid_width + &Dim::length(input.xy_clearance * 2.0);
    let socket_length = input.grid_length + &Dim::length(input.xy_clearance * 2.0);
    let socket_top = input.top + &lip_socket_top(input.xy_clearance);
    tools.push(foot_body(plan, &FootShape {
        scope,
        name: "Lip cutout",
        x: &socket_x,
        y: &socket_x,
        width: &socket_width,
        length: &socket_length,
        z_top: Some(&socket_top),
        radius: input.corner_radius + input.xy_clearance * 2.0,
        bottom_chamfer: false,
    }));

    let trim = lip_top_trim_height(input.is_trimmed);
    if trim > 0.0 {
        let lip_top = input.top + &height;
        rounded_sketch(plan, "lip top trim", &format!("{scope} Lip top chamfer sketch"), &lip_top, [&zero, &zero], [input.width, input.length], 0.0);
        plan.push(
            "lip top trim",
            "solid.extrude",
            json!({"sketch": format!("{scope} Lip top chamfer sketch"), "distance": format!("{} mm", format_number(trim)), "direction": "negative", "operation": "new", "name": format!("{scope} Lip top chamfer"), "body_name": "Lip top chamfer"}),
        );
        tools.push(reply_ref("lip top trim", "/created_bodies/0"));
    }

    if input.bottom_chamfer {
        // A rounded block as tall as its corner radius, its top edges chamfered all the way down:
        // a 45° taper whose corners close to points.
        let size = BIN_BODY_CUTOUT_BOTTOM_FILLET_RADIUS.max(input.corner_radius - input.wall_thickness);
        let wall = Dim::length(input.wall_thickness);
        let x1 = input.width - &wall;
        let y1 = input.length - &wall;
        rounded_sketch(plan, "lip bottom chamfer", &format!("{scope} Lip bottom chamfer sketch"), input.top, [&wall, &wall], [&x1, &y1], size);
        plan.push(
            "lip bottom chamfer",
            "solid.extrude",
            json!({"sketch": format!("{scope} Lip bottom chamfer sketch"), "distance": format!("{} mm", format_number(size)), "taper": "-45 deg", "operation": "new", "name": format!("{scope} Lip bottom chamfer"), "body_name": "Lip bottom chamfer"}),
        );
        tools.push(reply_ref("lip bottom chamfer", "/created_bodies/0"));
    }

    plan.push("lip cut", "solid.combine", json!({"target": lip, "tools": tools, "operation": "cut", "name": format!("{scope} Lip cutouts cut")}));
    lip
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sharp_top_is_on_a_round_height() {
        assert!((lip_sharp_top(0.25) - 4.4).abs() < 1e-9);
        assert!((lip_sharp_top(0.5) - 3.8).abs() < 1e-9);
        assert!((lip_sharp_top(0.1) - 4.8).abs() < 1e-9);
    }

    #[test]
    fn socket_top_is_twice_the_clearance_above_the_sharp_top() {
        let d = lip_socket_top(0.25);
        assert!((d.value - 4.9).abs() < 1e-9);
        assert_eq!(d.expression, "4.4 mm + (0.25 mm * 2)");
    }

    #[test]
    fn a_trimmed_lip_loses_0_6_mm() {
        assert_eq!(lip_top_trim_height(true), 0.6);
        assert_eq!(lip_top_trim_height(false), 0.0);
    }

    #[test]
    fn the_bottom_chamfer_is_for_thin_light_lips_of_hollow_bins() {
        assert!(has_lip_bottom_chamfer(LipType::Light, false, 1.2));
        assert!(!has_lip_bottom_chamfer(LipType::Light, false, 2.15));
        assert!(!has_lip_bottom_chamfer(LipType::Full, false, 1.2));
        assert!(!has_lip_bottom_chamfer(LipType::Light, true, 1.2));
    }

    #[test]
    fn the_lip_is_a_block_less_socket_trim_and_chamfer() {
        let mut plan = Plan::default();
        let (gw, gl) = (Dim::parameter("W", 42.0), Dim::parameter("L", 42.0));
        let (w, l) = (&gw - &Dim::length(0.5), &gl - &Dim::length(0.5));
        let top = Dim::parameter("top", 16.0);
        light_lip(&mut plan, &LipInput {
            scope: "gfBin1", grid_width: &gw, grid_length: &gl, width: &w, length: &l, top: &top,
            xy_clearance: 0.25, corner_radius: 3.75, wall_thickness: 1.2, is_trimmed: true, bottom_chamfer: true,
        });
        let socket = plan.steps.iter().find(|s| s.name == "Lip cutout rectangle").unwrap();
        assert_eq!(socket.args["p0"], json!(["-0.5 mm", "-0.5 mm"]));
        assert_eq!(socket.args["radius"], "4.25 mm");
        let socket_sketch = plan.steps.iter().find(|s| s.name == "Lip cutout sketch").unwrap();
        assert_eq!(socket_sketch.args["offset"], "top + (4.4 mm + (0.25 mm * 2))");
        assert!(!plan.steps.iter().any(|s| s.name == "Lip cutout bottom section"));
        let chamfer = plan.steps.iter().find(|s| s.name == "lip bottom chamfer").unwrap();
        assert_eq!(chamfer.args["distance"], "2.55 mm");
        let cut = plan.steps.last().unwrap();
        assert_eq!(cut.args["tools"].as_array().unwrap().len(), 3);
    }
}
