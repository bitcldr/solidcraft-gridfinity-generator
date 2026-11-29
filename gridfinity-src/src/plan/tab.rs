//! The label tab (port of `binBodyTabGenerator.createGridfinityBinBodyTab`): a triangular profile
//! on the back wall of a compartment, its top tilted down to the front by the label angle, its
//! underside sloping back at the overhang angle, extruded along X, with its front edge rounded.

use super::consts::BIN_TAB_EDGE_FILLET_RADIUS;
use super::dim::{Dim, format_number, pick};
use super::{Plan, reply_ref};
use serde_json::{Value, json};

/// How much wider the profile is than the tab: the front edge is rounded off between the top and
/// the overhang (`tabFilletAllowance`). Angles in degrees.
pub fn fillet_allowance(overhang: f64, label_angle: f64) -> f64 {
    let tip = (90.0 - overhang + label_angle).to_radians();
    BIN_TAB_EDGE_FILLET_RADIUS / (tip / 2.0).tan()
}

/// Width, height at the wall and top drop of the tab profile (`tabProfileSize`).
pub fn profile_size(width: f64, overhang: f64, label_angle: f64) -> (f64, f64, f64) {
    let profile_width = width + fillet_allowance(overhang, label_angle);
    let drop = profile_width * label_angle.to_radians().tan();
    (profile_width, profile_width / overhang.to_radians().tan() + drop, drop)
}

pub struct TabShape<'a> {
    pub scope: &'a str,
    pub name: &'a str,
    /// Where the tab starts along X, and its length.
    pub x: &'a Dim,
    pub length: &'a Dim,
    /// The wall the tab stands on.
    pub back_y: &'a Dim,
    /// The bin body top, and how far below it the tab top is.
    pub top: &'a Dim,
    pub top_clearance: f64,
    pub width: f64,
    /// Degrees.
    pub overhang: f64,
    pub label_angle: f64,
}

/// Adds the tab body. Returns a reference to it.
pub fn tab_body(plan: &mut Plan, shape: &TabShape) -> Value {
    let (scope, name) = (shape.scope, shape.name);
    let (profile_width, height, drop) = profile_size(shape.width, shape.overhang, shape.label_angle);
    let sketch = format!("{scope} {name} sketch");
    plan.push(format!("{name} sketch"), "sketch.create", json!({"plane": "YZ", "offset": shape.x.length_expr(), "name": sketch}));
    // On the YZ plane the sketch x runs along world Y and its y along world Z.
    let z_top = shape.top - &Dim::length(shape.top_clearance);
    let y = shape.back_y;
    let points = [
        [y.length_expr(), z_top.length_expr()],
        [y.length_expr(), (&z_top - &Dim::length(height)).length_expr()],
        [(y - &Dim::length(profile_width)).length_expr(), (&z_top - &Dim::length(drop)).length_expr()],
    ];
    plan.push(format!("{name} profile"), "sketch.line", json!({"points": points, "closed": true}));
    plan.push(format!("{name} sketch finish"), "sketch.finish", json!({}));
    plan.push(
        name,
        "solid.extrude",
        json!({"sketch": sketch, "distance": shape.length.length_expr(), "operation": "new", "name": format!("{scope} {name}"), "body_name": name}),
    );
    let body = reply_ref(name, "/created_bodies/0");
    // The front edge, where the top meets the overhang.
    let tip = pick([shape.x.value + shape.length.value / 2.0, y.value - profile_width, z_top.value - drop]);
    plan.push(
        format!("{name} edge fillet"),
        "solid.fillet",
        json!({"edges": [tip], "body": body, "radius": format!("{} mm", format_number(BIN_TAB_EDGE_FILLET_RADIUS)), "tangent_chain": false, "name": format!("{scope} {name} edge fillet")}),
    );
    body
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_profile_is_wider_by_the_fillet_allowance() {
        let (w, h, drop) = profile_size(13.0, 45.0, 0.0);
        let allowance = 0.6 / (45f64.to_radians() / 2.0).tan();
        assert!((w - (13.0 + allowance)).abs() < 1e-9);
        assert!((h - w).abs() < 1e-9);
        assert_eq!(drop, 0.0);
    }

    #[test]
    fn a_tilted_top_drops_to_the_front() {
        let (w, h, drop) = profile_size(20.0, 30.0, 45.0);
        assert!((drop - w).abs() < 1e-9);
        assert!((h - (w / 30f64.to_radians().tan() + drop)).abs() < 1e-9);
    }

    #[test]
    fn the_tab_is_a_triangle_on_the_back_wall() {
        let mut plan = Plan::default();
        let (x, len, back, top) = (Dim::length(1.2), Dim::parameter("L", 39.1), Dim::parameter("b", 40.3), Dim::parameter("top", 16.0));
        tab_body(&mut plan, &TabShape { scope: "gfBin1", name: "Label tab", x: &x, length: &len, back_y: &back, top: &top, top_clearance: 0.5, width: 13.0, overhang: 45.0, label_angle: 0.0 });
        assert_eq!(plan.commands(), ["sketch.create", "sketch.line", "sketch.finish", "solid.extrude", "solid.fillet"]);
        assert_eq!(plan.steps[0].args["plane"], "YZ");
        assert_eq!(plan.steps[1].args["points"][0], json!(["b", "top - 0.5 mm"]));
        assert_eq!(plan.steps[4].args["tangent_chain"], false);
    }
}
