//! The light lip (port of `binBodyLipGenerator.createGridfinityBinBodyLip` for plain bins).
//! A rounded block on the body top, less the socket the feet of a bin stacked on top sit in, less
//! the trim that flattens its sharp top, less the chamfer that widens the inside of the walls into
//! the lip.

use super::consts::{
    BIN_BASE_BOTTOM_SECTION_HEIGHT, BIN_BASE_HEIGHT, BIN_BASE_MID_SECTION_HEIGHT, BIN_BASE_TOP_SECTION_HEIGHT, BIN_BODY_CUTOUT_BOTTOM_FILLET_RADIUS, BIN_CORNER_FILLET_RADIUS,
    BIN_LIP_EXTRA_HEIGHT, BIN_LIP_SUPPORT_WALL_HEIGHT, BIN_LIP_TOP_RECESS_HEIGHT, BIN_LIP_WALL_THICKNESS, LIP_SHARP_TOP_STEP,
};
use super::dim::{Dim, format_number};
use super::foot::{FootShape, flatten_targets, foot_body, shape_foot_body};
use super::outline::ShapeOutline;
use super::pockets::{Junctions, place_at_shape_junctions, place_at_wall_junctions};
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

/// How far the inside of the lip bottom is in from the bin outline (`lipInnerInset`). A full
/// lip's socket narrows on through its bottom section to the inner tip, a light one stops at the
/// mid section.
pub fn lip_inner_inset(lip_type: LipType, xy_clearance: f64) -> Dim {
    match lip_type {
        LipType::Full => lip_socket_top(xy_clearance) - Dim::length(BIN_BASE_MID_SECTION_HEIGHT) - Dim::length(xy_clearance * 2.0),
        LipType::Light => Dim::length(BIN_LIP_WALL_THICKNESS - xy_clearance),
    }
}

pub struct LipInput<'a> {
    pub scope: &'a str,
    pub lip_type: LipType,
    pub has_notches: bool,
    /// The grid: cell size and cells, for the notches.
    pub cell_width: &'a Dim,
    pub cell_length: &'a Dim,
    pub columns: f64,
    pub rows: f64,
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
    /// A scoop runs up into the lip at the front, so the chamfer leaves the front wall out.
    pub has_scoop: bool,
    /// A shaped bin's outline: the socket, the notches, the middle cutout, the bottom chamfer and
    /// the support follow it. The lip body itself is the whole grid, trimmed with the bin.
    pub shape: Option<&'a ShapeOutline>,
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
pub fn lip(plan: &mut Plan, input: &LipInput) -> Value {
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
    let socket = if let Some(shape) = input.shape {
        // Like the plain one it starts a clearance outside the cell lines.
        shape_foot_body(plan, scope, "Lip cutout", shape, -input.xy_clearance, &socket_top, input.lip_type == LipType::Full)
    } else { foot_body(plan, &FootShape {
        scope,
        name: "Lip cutout",
        x: &socket_x,
        y: &socket_x,
        width: &socket_width,
        length: &socket_length,
        z_top: Some(&socket_top),
        radius: input.corner_radius + input.xy_clearance * 2.0,
        bottom_chamfer: input.lip_type == LipType::Full,
    }) };
    tools.push(socket.clone());

    if input.has_notches {
        // The lip is left a wall, standing up to its full width where feet of a bin stacked on top meet.
        let at = Junctions {
            scope,
            name: "Lip notch",
            cell_width: input.cell_width,
            cell_length: input.cell_length,
            columns: input.columns,
            rows: input.rows,
            xy_clearance: input.xy_clearance,
        };
        let notches = match input.shape {
            Some(shape) => place_at_shape_junctions(plan, scope, "Lip notch", shape, |plan, jx, jy, open, name| lip_notch(plan, input, jx, jy, open, name)),
            None => place_at_wall_junctions(plan, &at, |plan, jx, jy| lip_notch(plan, input, jx, jy, None, "Lip notch")),
        };
        if !notches.is_empty() {
            plan.push("lip notches cut", "solid.combine", json!({"target": socket, "tools": flatten_targets(notches), "operation": "cut", "name": format!("{scope} Lip notches cut")}));
        }
        // The inside of the lip wall between the notches. Fusion leaves the lip its own wall
        // thickness here, whatever the bin's walls.
        if let Some(shape) = input.shape {
            shape.sketch(plan, "lip middle cutout", &format!("{scope} Lip middle cutout sketch"), Some(input.top), BIN_LIP_WALL_THICKNESS, BIN_BODY_CUTOUT_BOTTOM_FILLET_RADIUS);
        } else {
            let inset = Dim::length(BIN_LIP_WALL_THICKNESS - input.xy_clearance);
            let x1 = input.width - &inset;
            let y1 = input.length - &inset;
            let radius = input.corner_radius - BIN_LIP_WALL_THICKNESS + input.xy_clearance;
            rounded_sketch(plan, "lip middle cutout", &format!("{scope} Lip middle cutout sketch"), input.top, [&inset, &inset], [&x1, &y1], radius);
        }
        plan.push(
            "lip middle cutout",
            "solid.extrude",
            json!({"sketch": format!("{scope} Lip middle cutout sketch"), "distance": height.length_expr(), "operation": "new", "name": format!("{scope} Lip middle cutout"), "body_name": "Lip middle cutout"}),
        );
        tools.push(reply_ref("lip middle cutout", "/created_bodies/0"));
    }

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

    if let (true, Some(shape)) = (input.bottom_chamfer, input.shape) {
        // The inside of the walls narrowing at 45° into the lip, as tall as a plain bin's, a hair
        // less: the taper would close the outer corner arcs to points.
        let offset = input.xy_clearance + input.wall_thickness;
        let height = BIN_BODY_CUTOUT_BOTTOM_FILLET_RADIUS.max(super::shape::corner_radius(true, BIN_CORNER_FILLET_RADIUS, offset)) - 0.001;
        shape.sketch(plan, "lip bottom chamfer", &format!("{scope} Lip bottom chamfer sketch"), Some(input.top), offset, BIN_BODY_CUTOUT_BOTTOM_FILLET_RADIUS);
        plan.push(
            "lip bottom chamfer",
            "solid.extrude",
            json!({"sketch": format!("{scope} Lip bottom chamfer sketch"), "distance": format!("{} mm", format_number(height)), "taper": "-45 deg", "operation": "new", "name": format!("{scope} Lip bottom chamfer"), "body_name": "Lip bottom chamfer"}),
        );
        tools.push(reply_ref("lip bottom chamfer", "/created_bodies/0"));
    } else if input.bottom_chamfer {
        // A rounded block as tall as its corner radius, its top edges chamfered all the way down:
        // a 45° taper whose corners close to points.
        let size = BIN_BODY_CUTOUT_BOTTOM_FILLET_RADIUS.max(input.corner_radius - input.wall_thickness);
        let wall = Dim::length(input.wall_thickness);
        let x1 = input.width - &wall;
        let y1 = input.length - &wall;
        // With a scoop the box starts at the inside of the lip, and its front stays upright: the
        // chamfered block starts further forward and is cut back to the box.
        let y0 = if input.has_scoop { Dim::length(BIN_LIP_WALL_THICKNESS - input.xy_clearance) } else { wall.clone() };
        let y_taper = if input.has_scoop { &y0 - &Dim::length(size) } else { y0.clone() };
        rounded_sketch(plan, "lip bottom chamfer", &format!("{scope} Lip bottom chamfer sketch"), input.top, [&wall, &y_taper], [&x1, &y1], size);
        plan.push(
            "lip bottom chamfer",
            "solid.extrude",
            json!({"sketch": format!("{scope} Lip bottom chamfer sketch"), "distance": format!("{} mm", format_number(size)), "taper": "-45 deg", "operation": "new", "name": format!("{scope} Lip bottom chamfer"), "body_name": "Lip bottom chamfer"}),
        );
        let chamfer = reply_ref("lip bottom chamfer", "/created_bodies/0");
        if input.has_scoop {
            rounded_sketch(plan, "lip bottom chamfer box", &format!("{scope} Lip bottom chamfer box sketch"), input.top, [&wall, &y0], [&x1, &y1], size);
            plan.push(
                "lip bottom chamfer box",
                "solid.extrude",
                json!({"sketch": format!("{scope} Lip bottom chamfer box sketch"), "distance": format!("{} mm", format_number(size)), "operation": "new", "name": format!("{scope} Lip bottom chamfer box"), "body_name": "Lip bottom chamfer box"}),
            );
            plan.push(
                "lip bottom chamfer front",
                "solid.combine",
                json!({"target": chamfer, "tools": [reply_ref("lip bottom chamfer box", "/created_bodies/0")], "operation": "intersect", "name": format!("{scope} Lip bottom chamfer front")}),
            );
        }
        tools.push(chamfer);
    }

    plan.push("lip cut", "solid.combine", json!({"target": lip, "tools": tools, "operation": "cut", "name": format!("{scope} Lip cutouts cut")}));
    lip
}

/// The part of the lip socket where two feet of a bin stacked on top meet (`createLipNotch`): a
/// box around the junction less the socket corners of the feet around it. Cut from the socket, it
/// leaves the lip standing between the feet.
fn lip_notch(plan: &mut Plan, input: &LipInput, jx: &Dim, jy: &Dim, open: Option<(i64, i64)>, name: &str) -> Value {
    let scope = input.scope;
    let clearance = Dim::length(input.xy_clearance).as_expression();
    // The bin corners are the bin corner radius in from the outline, a clearance in from the grid lines.
    let corner_offset = Dim::length(input.corner_radius).as_expression() + clearance.clone();
    let top_section = Dim::length(BIN_BASE_TOP_SECTION_HEIGHT);
    let lower = Dim::length(BIN_BASE_MID_SECTION_HEIGHT + BIN_BASE_BOTTOM_SECTION_HEIGHT);
    // The socket starts a clearance outside the grid lines, its corners narrow by the top section height.
    let cone_radius = &(&corner_offset + &clearance) - &top_section;
    let cx = jx - &corner_offset;
    let cy = jy - &corner_offset;
    // Where the socket's top section ends; box and cones start there.
    let z = &(input.top + &lip_socket_top(input.xy_clearance)) - &top_section;
    let side = &corner_offset * 2.0;

    let box_sketch = format!("{scope} {name} sketch");
    plan.push(format!("{name} box sketch"), "sketch.create", json!({"plane": "XY", "offset": z.length_expr(), "name": box_sketch}));
    plan.push(
        format!("{name} box outline"),
        "sketch.rectangle.two_point",
        json!({"p0": [cx.length_expr(), cy.length_expr()], "p1": [(&cx + &side).length_expr(), (&cy + &side).length_expr()]}),
    );
    plan.push(format!("{name} box sketch finish"), "sketch.finish", json!({}));
    // Down to the socket bottom and past the socket top.
    plan.push(
        format!("{name} box"),
        "solid.extrude",
        json!({"sketch": box_sketch, "distance": (&top_section * 1.5).length_expr(), "distance2": lower.length_expr(), "operation": "new", "name": format!("{scope} {name} box"), "body_name": name}),
    );
    let notch = reply_ref(&format!("{name} box"), "/created_bodies/0");

    let cone_sketch = format!("{scope} {name} cone sketch");
    plan.push(format!("{name} cone sketch"), "sketch.create", json!({"plane": "XY", "offset": z.length_expr(), "name": cone_sketch}));
    plan.push(format!("{name} cone circle"), "sketch.circle.center", json!({"center": [cx.length_expr(), cy.length_expr()], "radius": cone_radius.length_expr()}));
    plan.push(format!("{name} cone sketch finish"), "sketch.finish", json!({}));
    // Widening upwards like the socket corner, and straight below like the socket, past the box bottom.
    // (A taper takes one side only, so the straight part is a second extrude from the cone's base.)
    plan.push(
        format!("{name} cone"),
        "solid.extrude",
        json!({"sketch": cone_sketch, "distance": (&top_section * 2.0).length_expr(), "taper": "45 deg", "operation": "new", "name": format!("{scope} {name} cone"), "body_name": "Lip notch cone"}),
    );
    let cone = reply_ref(&format!("{name} cone"), "/created_bodies/0");
    plan.push(
        format!("{name} cone bottom"),
        "solid.extrude",
        json!({"face": super::dim::pick([cx.value, cy.value, z.value]), "face_body": cone, "distance": (&lower + &top_section).length_expr(), "operation": "join", "targets": [cone], "name": format!("{scope} {name} cone bottom")}),
    );
    let cones = match open {
        None => {
            plan.push(
                format!("{name} cones pattern"),
                "solid.pattern.rectangular",
                json!({"bodies": [cone.clone()], "dir1": [1, 0, 0], "count1": 2, "spacing1": side.length_expr(), "dir2": [0, 1, 0], "count2": 2, "spacing2": side.length_expr(), "name": format!("{scope} {name} cones pattern")}),
            );
            flatten_targets(vec![cone, reply_ref(&format!("{name} cones pattern"), "/created_bodies")])
        }
        Some(open) => {
            // The other three corners, one cone each; the one at the open side has no foot.
            let mut cones = vec![];
            for (i, j) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                if (i * 2 - 1, j * 2 - 1) == open {
                    continue;
                }
                if (i, j) == (0, 0) {
                    cones.push(cone.clone());
                    continue;
                }
                let step = format!("{name} cone {i}{j}");
                plan.push(
                    step.clone(),
                    "solid.move",
                    json!({"bodies": [cone.clone()], "translate": [(&side * i as f64).length_expr(), (&side * j as f64).length_expr(), "0 mm"], "copy": true, "name": format!("{scope} {step}")}),
                );
                cones.push(reply_ref(&step, "/created_bodies/0"));
            }
            if open == (-1, -1) {
                plan.push(format!("{name} open cone remove"), "solid.remove", json!({"bodies": [cone], "name": format!("{scope} {name} open cone remove")}));
            }
            json!(cones)
        }
    };
    plan.push(
        format!("{name} shape"),
        "solid.combine",
        json!({"target": notch, "tools": cones, "operation": "cut", "name": format!("{scope} {name} shape")}),
    );
    notch
}

/// Support under the inner tip of a full lip (`createLipSupport` for a plain bin), so it does not
/// overhang the cavity: straight down from the tip, then out at 45° into the wall. It starts half
/// the wall in from the outline, so it ends inside the wall, and stops at the floor of a low bin.
/// Returns a reference to the support body, or `None` when there is no room for it.
pub fn lip_support(plan: &mut Plan, input: &LipInput, floor_z: f64) -> Option<Value> {
    let scope = input.scope;
    let c = input.xy_clearance;
    let tip = (lip_inner_inset(input.lip_type, c) + Dim::length(c)).value;
    let outer = c + input.wall_thickness / 2.0;
    let slope = tip - outer;
    let full_depth = BIN_LIP_SUPPORT_WALL_HEIGHT + slope;
    let depth = if full_depth < input.top.value - floor_z { Dim::length(full_depth) } else { input.top - &Dim::length(floor_z) };
    if slope <= 0.0 || depth.value <= 1e-5 {
        return None;
    }
    // Outlines a clearance before the origin, moved in by the offset; corners stay concentric
    // with the bin's.
    let outline = |plan: &mut Plan, step: &str, sketch: &str, z: &Dim, offset: f64| {
        if let Some(shape) = input.shape {
            shape.sketch(plan, step, sketch, Some(z), offset, 0.0);
            return;
        }
        let start = Dim::length(-c + offset);
        let x1 = &(input.grid_width - &Dim::length(c)) - &Dim::length(offset);
        let y1 = &(input.grid_length - &Dim::length(c)) - &Dim::length(offset);
        rounded_sketch(plan, step, sketch, z, [&start, &start], [&x1, &y1], BIN_CORNER_FILLET_RADIUS - offset);
    };
    let sketch = format!("{scope} Lip support sketch");
    outline(plan, "lip support", &sketch, input.top, outer);
    plan.push(
        "lip support",
        "solid.extrude",
        json!({"sketch": sketch, "distance": depth.length_expr(), "direction": "negative", "operation": "new", "name": format!("{scope} Lip support"), "body_name": "Lip support"}),
    );
    let support = reply_ref("lip support", "/created_bodies/0");
    // The inside, narrowing at 45° up to the tip and straight above. It starts a bit further out
    // and lower, so it meets the outside of the support in an edge.
    let margin = BIN_LIP_SUPPORT_WALL_HEIGHT / 10.0;
    let inside_z = input.top - &Dim::length(full_depth + margin);
    let inside_sketch = format!("{scope} Lip support inside sketch");
    outline(plan, "lip support inside", &inside_sketch, &inside_z, outer - margin);
    plan.push(
        "lip support inside",
        "solid.extrude",
        json!({"sketch": inside_sketch, "distance": format!("{} mm", format_number(slope + margin)), "taper": "-45 deg", "operation": "new", "name": format!("{scope} Lip support inside slope"), "body_name": "Lip support inside"}),
    );
    let inside = reply_ref("lip support inside", "/created_bodies/0");
    let wall_top = inside_z.value + slope + margin;
    let center = pick_center(input, wall_top);
    plan.push(
        "lip support inside wall",
        "solid.extrude",
        json!({"face": center, "face_body": inside, "distance": format!("{} mm", format_number(BIN_LIP_SUPPORT_WALL_HEIGHT)), "operation": "join", "targets": [inside], "name": format!("{scope} Lip support inside wall")}),
    );
    plan.push("lip support shape", "solid.combine", json!({"target": support, "tools": [inside], "operation": "cut", "name": format!("{scope} Lip support shape")}));
    Some(support)
}

fn pick_center(input: &LipInput, z: f64) -> Value {
    if let Some(shape) = input.shape {
        let [x, y] = shape.inside_point();
        return super::dim::pick([x, y, z]);
    }
    super::dim::pick([input.width.value / 2.0, input.length.value / 2.0, z])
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
    fn a_full_lip_reaches_further_in() {
        assert!((lip_inner_inset(LipType::Full, 0.25).value - 2.6).abs() < 1e-9);
        assert!((lip_inner_inset(LipType::Light, 0.25).value - 1.9).abs() < 1e-9);
    }

    fn full_input<'a>(gw: &'a Dim, gl: &'a Dim, w: &'a Dim, l: &'a Dim, top: &'a Dim, notches: bool) -> LipInput<'a> {
        LipInput {
            scope: "gf_bin_1", lip_type: LipType::Full, has_notches: notches, cell_width: gw, cell_length: gl, columns: 2.0, rows: 1.0,
            grid_width: gw, grid_length: gl, width: w, length: l, top, xy_clearance: 0.25, corner_radius: 3.75, wall_thickness: 1.2,
            is_trimmed: true, bottom_chamfer: false, has_scoop: false, shape: None,
        }
    }

    #[test]
    fn a_full_lip_socket_has_its_bottom_chamfer_and_notches_cut() {
        let (gw, gl) = (Dim::parameter("W", 84.0), Dim::parameter("L", 42.0));
        let (w, l) = (&gw - &Dim::length(0.5), &gl - &Dim::length(0.5));
        let top = Dim::parameter("top", 16.0);
        let mut plan = Plan::default();
        lip(&mut plan, &full_input(&gw, &gl, &w, &l, &top, true));
        assert!(plan.steps.iter().any(|s| s.name == "Lip cutout bottom section"));
        let cone = plan.steps.iter().find(|s| s.name == "Lip notch cone circle").unwrap();
        assert_eq!(cone.args["radius"], "((3.75 mm + 0.25 mm) + 0.25 mm) - 2.4 mm");
        assert!(plan.steps.iter().any(|s| s.name == "lip notches cut"));
        let middle = plan.steps.iter().find(|s| s.name == "lip middle cutout outline").unwrap();
        assert_eq!(middle.args["radius"], "1.85 mm");
    }

    #[test]
    fn the_support_goes_down_from_the_tip_then_out_into_the_wall() {
        let (gw, gl) = (Dim::parameter("W", 84.0), Dim::parameter("L", 42.0));
        let (w, l) = (&gw - &Dim::length(0.5), &gl - &Dim::length(0.5));
        let top = Dim::parameter("top", 16.0);
        let mut plan = Plan::default();
        lip_support(&mut plan, &full_input(&gw, &gl, &w, &l, &top, false), 1.0).unwrap();
        let support = plan.steps.iter().find(|s| s.name == "lip support").unwrap();
        assert_eq!(support.args["distance"], "3.2 mm");
        let outline = plan.steps.iter().find(|s| s.name == "lip support outline").unwrap();
        assert_eq!(outline.args["p0"], json!(["0.6 mm", "0.6 mm"]));
        assert_eq!(outline.args["radius"], "3.15 mm");
    }

    #[test]
    fn a_low_bin_cuts_the_support_at_its_floor() {
        let (gw, gl) = (Dim::parameter("W", 84.0), Dim::parameter("L", 42.0));
        let (w, l) = (&gw - &Dim::length(0.5), &gl - &Dim::length(0.5));
        let top = Dim::parameter("top", 2.0);
        let mut plan = Plan::default();
        lip_support(&mut plan, &full_input(&gw, &gl, &w, &l, &top, false), 1.0).unwrap();
        let support = plan.steps.iter().find(|s| s.name == "lip support").unwrap();
        assert_eq!(support.args["distance"], "top - 1 mm");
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
        lip(&mut plan, &LipInput {
            scope: "gf_bin_1", lip_type: LipType::Light, has_notches: false, cell_width: &gw, cell_length: &gl, columns: 1.0, rows: 1.0, grid_width: &gw, grid_length: &gl, width: &w, length: &l, top: &top,
            xy_clearance: 0.25, corner_radius: 3.75, wall_thickness: 1.2, is_trimmed: true, bottom_chamfer: true, has_scoop: false, shape: None,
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
