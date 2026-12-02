//! Magnet sockets and screw holes in the bottom of a bin foot (port of the holes part of
//! `baseGenerator.createSingleGridfinityBaseBody`). They are made in one corner of the first foot,
//! mirrored to the other corners and cut, before the foot pattern copies the foot.

use super::consts::{BIN_BASE_HEIGHT, BIN_MAGNET_HOLE_GROOVE_DEPTH, BIN_MAGNET_SOCKET_CHAMFER, DIMENSION_SCREW_HOLES_OFFSET};
use super::dim::{Dim, format_number};
use super::foot::flatten_targets;
use super::{Plan, reply_ref};
use serde_json::{Value, json};

#[derive(Debug, Clone, PartialEq)]
pub struct Holes {
    pub screws: bool,
    pub screw_diameter: f64,
    pub magnets: bool,
    /// Pull tabs: a small round notch beside each magnet socket, to lever the magnet out.
    pub magnet_tabs: bool,
    pub magnet_diameter: f64,
    pub magnet_depth: f64,
}

impl Holes {
    pub fn any(&self) -> bool {
        self.screws || self.magnets
    }

    /// The thin layers over a magnet socket that let a screw hole above it print without support.
    pub fn has_groove(&self) -> bool {
        self.magnets && self.screws && BIN_BASE_HEIGHT - self.magnet_depth > BIN_MAGNET_HOLE_GROOVE_DEPTH
    }
}

const BOTTOM: f64 = -BIN_BASE_HEIGHT;

/// A cylinder standing on the plane `z0`, `height` up (negative: down), as a new body.
pub(crate) fn cylinder(plan: &mut Plan, scope: &str, name: &str, center: [f64; 2], radius: f64, z0: f64, height: f64) -> Value {
    let sketch = format!("{scope} {name} sketch");
    plan.push(format!("{name} sketch"), "sketch.create", json!({"plane": "XY", "offset": format!("{} mm", format_number(z0)), "name": sketch}));
    plan.push(
        format!("{name} circle"),
        "sketch.circle.center",
        json!({"center": [format!("{} mm", format_number(center[0])), format!("{} mm", format_number(center[1]))], "radius": format!("{} mm", format_number(radius))}),
    );
    plan.push(format!("{name} sketch finish"), "sketch.finish", json!({}));
    let mut args = json!({"sketch": sketch, "distance": format!("{} mm", format_number(height.abs())), "operation": "new", "name": format!("{scope} {name}"), "body_name": name});
    if height < 0.0 {
        args["direction"] = json!("negative");
    }
    plan.push(name, "solid.extrude", args);
    reply_ref(name, "/created_bodies/0")
}

/// A box from (x0, y0) to (x1, y1), from `z0` up by `height`, as a new body.
fn block(plan: &mut Plan, scope: &str, name: &str, p0: [f64; 2], p1: [f64; 2], z0: f64, height: f64) -> Value {
    let sketch = format!("{scope} {name} sketch");
    let mm = |v: f64| format!("{} mm", format_number(v));
    plan.push(format!("{name} sketch"), "sketch.create", json!({"plane": "XY", "offset": mm(z0), "name": sketch}));
    plan.push(format!("{name} outline"), "sketch.rectangle.two_point", json!({"p0": [mm(p0[0]), mm(p0[1])], "p1": [mm(p1[0]), mm(p1[1])]}));
    plan.push(format!("{name} sketch finish"), "sketch.finish", json!({}));
    plan.push(name, "solid.extrude", json!({"sketch": sketch, "distance": mm(height), "operation": "new", "name": format!("{scope} {name}"), "body_name": name}));
    reply_ref(name, "/created_bodies/0")
}

/// Adds the holes to `foot`, whose grid cell is `cell_width` by `cell_length` and starts a
/// clearance before the origin.
pub fn foot_holes(plan: &mut Plan, scope: &str, foot: &Value, holes: &Holes, cell_width: &Dim, cell_length: &Dim, xy_clearance: f64) {
    if !holes.any() {
        return;
    }
    let c = DIMENSION_SCREW_HOLES_OFFSET - xy_clearance;
    let center = [c, c];
    let magnet_r = holes.magnet_diameter / 2.0;
    let mut cutters = vec![];
    if holes.screws {
        cutters.push(cylinder(plan, scope, "Foot screw hole", center, holes.screw_diameter / 2.0, BOTTOM, BIN_BASE_HEIGHT));
    }
    if holes.magnets {
        cutters.push(cylinder(plan, scope, "Foot magnet socket", center, magnet_r, BOTTOM, holes.magnet_depth));
        // As wide as the chamfered mouth, from below the bottom up to the chamfer's height,
        // chamfered at the top down to the socket.
        let m = BIN_MAGNET_SOCKET_CHAMFER;
        let mouth = cylinder(plan, scope, "Foot magnet socket mouth", center, magnet_r + m, BOTTOM - m, m * 2.0);
        plan.push(
            "Foot magnet socket chamfer",
            "solid.chamfer",
            json!({"edges": [[c + magnet_r + m, c, BOTTOM + m]], "body": mouth, "distance": format!("{} mm", format_number(m)), "name": format!("{scope} Foot magnet socket chamfer")}),
        );
        cutters.push(mouth);
        if holes.magnet_tabs {
            // A circle half the socket's size, centred on the socket's edge towards the foot centre.
            let d = magnet_r / 2f64.sqrt();
            cutters.push(cylinder(plan, scope, "Foot magnet tab", [c + d, c + d], magnet_r / 2.0, BOTTOM, holes.magnet_depth));
        }
        if holes.has_groove() {
            let z = BOTTOM + holes.magnet_depth;
            let g = BIN_MAGNET_HOLE_GROOVE_DEPTH;
            let groove = cylinder(plan, scope, "Foot groove", center, magnet_r, z, g);
            let s = holes.screw_diameter / 2.0;
            let layer1 = block(plan, scope, "Foot groove layer 1", [c - magnet_r, c - s], [c + magnet_r, c + s], z, g / 2.0);
            let layer2 = block(plan, scope, "Foot groove layer 2", [c - s, c - s], [c + s, c + s], z + g / 2.0, g / 2.0);
            plan.push("Foot groove layers join", "solid.combine", json!({"target": layer1, "tools": [layer2], "operation": "join", "name": format!("{scope} Foot groove layers join")}));
            plan.push("Foot groove shape", "solid.combine", json!({"target": groove, "tools": [layer1], "operation": "intersect", "name": format!("{scope} Foot groove shape")}));
            plan.push(
                "Foot groove rotation",
                "solid.move",
                json!({"bodies": [groove], "axis": [0, 0, 1], "angle": "-45 deg", "origin": [c, c, 0], "name": format!("{scope} Foot groove rotation")}),
            );
            cutters.push(groove);
        }
    }
    let first = cutters[0].clone();
    if cutters.len() > 1 {
        plan.push("Foot holes join", "solid.combine", json!({"target": first, "tools": cutters[1..].to_vec(), "operation": "join", "name": format!("{scope} Foot holes join")}));
    }
    // Mirroring instead of a circular pattern keeps the holes in the corners of non square bases.
    let mid_x = &(cell_width / 2.0) - &Dim::length(xy_clearance);
    let mid_y = &(cell_length / 2.0) - &Dim::length(xy_clearance);
    plan.push(
        "Foot holes mirror X",
        "solid.mirror",
        json!({"bodies": [first], "plane": {"origin": [mid_x.length_expr(), "0 mm", "0 mm"], "normal": [1, 0, 0]}, "name": format!("{scope} Foot holes mirror X")}),
    );
    let mirrored_x = reply_ref("Foot holes mirror X", "/created_bodies");
    plan.push(
        "Foot holes mirror Y",
        "solid.mirror",
        json!({"bodies": flatten_targets(vec![first.clone(), mirrored_x.clone()]), "plane": {"origin": ["0 mm", mid_y.length_expr(), "0 mm"], "normal": [0, 1, 0]}, "name": format!("{scope} Foot holes mirror Y")}),
    );
    let tools = flatten_targets(vec![first, mirrored_x, reply_ref("Foot holes mirror Y", "/created_bodies")]);
    plan.push("Foot holes cut", "solid.combine", json!({"target": foot, "tools": tools, "operation": "cut", "name": format!("{scope} Foot holes cut")}));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn holes(screws: bool, magnets: bool) -> Holes {
        Holes { screws, screw_diameter: 3.0, magnets, magnet_tabs: false, magnet_diameter: 6.5, magnet_depth: 2.4 }
    }

    fn plan_for(h: &Holes) -> Plan {
        let mut plan = Plan::default();
        foot_holes(&mut plan, "gf_bin_1", &json!("Foot"), h, &Dim::parameter("W", 42.0), &Dim::parameter("L", 42.0), 0.25);
        plan
    }

    #[test]
    fn no_holes_add_nothing() {
        assert!(plan_for(&holes(false, false)).steps.is_empty());
    }

    #[test]
    fn a_screw_hole_goes_through_the_foot_at_the_corner() {
        let plan = plan_for(&holes(true, false));
        let circle = plan.steps.iter().find(|s| s.name == "Foot screw hole circle").unwrap();
        assert_eq!(circle.args["center"], json!(["7.75 mm", "7.75 mm"]));
        assert_eq!(circle.args["radius"], "1.5 mm");
        let extrude = plan.steps.iter().find(|s| s.name == "Foot screw hole").unwrap();
        assert_eq!(extrude.args["distance"], "5 mm");
        assert!(!plan.steps.iter().any(|s| s.name == "Foot holes join"));
        let mirror = plan.steps.iter().find(|s| s.name == "Foot holes mirror X").unwrap();
        assert_eq!(mirror.args["plane"]["origin"][0], "(W / 2) - 0.25 mm");
        assert_eq!(plan.steps.last().unwrap().name, "Foot holes cut");
    }

    #[test]
    fn magnets_and_screws_get_the_groove() {
        let h = holes(true, true);
        assert!(h.has_groove());
        let plan = plan_for(&h);
        let layer1 = plan.steps.iter().find(|s| s.name == "Foot groove layer 1 outline").unwrap();
        assert_eq!(layer1.args["p0"], json!(["4.5 mm", "6.25 mm"]));
        let rotation = plan.steps.iter().find(|s| s.name == "Foot groove rotation").unwrap();
        assert_eq!(rotation.args["angle"], "-45 deg");
        let join = plan.steps.iter().find(|s| s.name == "Foot holes join").unwrap();
        assert_eq!(join.args["tools"].as_array().unwrap().len(), 3);
    }

    #[test]
    fn a_deep_socket_leaves_no_room_for_the_groove() {
        let h = Holes { magnet_depth: 4.5, ..holes(true, true) };
        assert!(!h.has_groove());
    }

    #[test]
    fn the_mouth_starts_below_the_bottom() {
        let plan = plan_for(&holes(false, true));
        let mouth = plan.steps.iter().find(|s| s.name == "Foot magnet socket mouth sketch").unwrap();
        assert_eq!(mouth.args["offset"], "-5.5 mm");
        let tab = plan.steps.iter().any(|s| s.name.starts_with("Foot magnet tab"));
        assert!(!tab);
    }
}
