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

/// The cavity a tab sits in: its x range, the y of the wall behind the tab, its corner radius,
/// and the height of its floor.
pub struct TabCavity<'a> {
    pub min_x: &'a Dim,
    pub max_x: &'a Dim,
    pub back_y: &'a Dim,
    pub corner_radius: f64,
    pub floor_z: f64,
    pub body: &'a Value,
}

/// Walls a hollow tab is opened through, this deep from their inner face.
pub struct TabOpenings {
    pub depth: f64,
    pub back: bool,
    pub min_x_side: bool,
    pub max_x_side: bool,
}

/// The bodies that hollow out a joined tab running from `min_x` to `max_x` (port of
/// `createTabHollowCuts`), cut after the join so the wall behind the tab closes the hollow. The
/// hollow is a smaller tab keeping a skin thick top and overhang, trimmed to the cavity; openings
/// carry it on through the walls.
#[allow(clippy::too_many_arguments)]
pub fn hollow_cuts(plan: &mut Plan, tab: &TabShape, min_x: &Dim, max_x: &Dim, skin: f64, cavity: &TabCavity, openings: Option<&TabOpenings>) -> Vec<Value> {
    let (scope, name) = (tab.scope, tab.name);
    let (profile_width, profile_height, _) = profile_size(tab.width, tab.overhang, tab.label_angle);
    let (overhang, tilt) = (tab.overhang.to_radians(), tab.label_angle.to_radians());
    let top_inset = skin / tilt.cos();
    let bottom_inset = skin / overhang.sin();
    let hollow_height = profile_height - top_inset - bottom_inset;
    let allowance = fillet_allowance(tab.overhang, tab.label_angle);
    let hollow_width = profile_width * hollow_height / profile_height - allowance;
    let tolerance = 1e-5;
    let on_min_side = min_x.value <= cavity.min_x.value + tolerance;
    let on_max_side = max_x.value >= cavity.max_x.value - tolerance;
    let s = Dim::length(skin);
    let hollow_min_x = if on_min_side { min_x.clone() } else { min_x + &s };
    let hollow_max_x = if on_max_side { max_x.clone() } else { max_x - &s };
    let hollow_length = &hollow_max_x - &hollow_min_x;
    if hollow_height <= 0.0 || hollow_width <= 0.0 || hollow_length.value <= 0.0 {
        return vec![];
    }
    let hollow_name = format!("{name} hollow");
    let hollow_clearance = tab.top_clearance + top_inset;
    let hollow = tab_body(plan, &TabShape {
        scope, name: &hollow_name, x: &hollow_min_x, length: &hollow_length, back_y: tab.back_y, top: tab.top,
        top_clearance: hollow_clearance, width: hollow_width, overhang: tab.overhang, label_angle: tab.label_angle,
    });
    plan.push(
        format!("{hollow_name} trim"),
        "solid.combine",
        json!({"target": hollow, "tools": [cavity.body], "operation": "intersect", "keep_tools": true, "name": format!("{scope} {hollow_name} trim")}),
    );
    let mut cuts = vec![hollow];
    let Some(openings) = openings else { return cuts };

    let y0 = tab.back_y.value;
    let top_z = tab.top.value;
    let hollow_top = top_z - hollow_clearance;
    let hollow_bottom_at_back = top_z - tab.top_clearance - profile_height + bottom_inset;
    let overhang_z = |y: f64| hollow_bottom_at_back - (y - y0) / overhang.tan();
    // A shallow cavity's floor can cut the hollow short; openings following the overhang would run
    // on below it and through the walls, so such a hollow is left closed.
    if cavity.floor_z > overhang_z(cavity.back_y.value) + tolerance {
        return cuts;
    }
    let depth = Dim::length(openings.depth);
    let min_side_opened = openings.min_x_side && on_min_side;
    let max_side_opened = openings.max_x_side && on_max_side;
    // The hollow profile running back to a given y, cut back or carried on to it.
    let profile = |plan: &mut Plan, from: &Dim, to: &Dim, back: &Dim, label: &str| -> Value {
        let top = hollow_top + (back.value - y0) * tilt.tan();
        let height = top - overhang_z(back.value);
        let width = height / (1.0 / overhang.tan() + tilt.tan());
        let length = to - from;
        tab_body(plan, &TabShape {
            scope, name: &format!("{name} {label}"), x: from, length: &length, back_y: back, top: tab.top,
            top_clearance: top_z - top, width: width - allowance, overhang: tab.overhang, label_angle: tab.label_angle,
        })
    };
    // The back opening is the profile running back to the cut depth, less the one running back to
    // the wall face: the part within the wall.
    let opening_back = cavity.back_y + &depth;
    let back_opening = |plan: &mut Plan, from: &Dim, to: &Dim, label: &str| -> Value {
        let opening = profile(plan, from, to, &opening_back, label);
        // Wider than the opening, so the two do not share their end faces.
        let margin = Dim::length(0.1);
        let front = profile(plan, &(from - &margin), &(to + &margin), cavity.back_y, &format!("{label} front"));
        plan.push(
            format!("{name} {label} trim"),
            "solid.combine",
            json!({"target": opening, "tools": [front], "operation": "cut", "name": format!("{scope} {name} {label} trim")}),
        );
        opening
    };
    let r = Dim::length(cavity.corner_radius);
    let flat_min = cavity.min_x + &r;
    let flat_max = cavity.max_x - &r;
    let opening_min = if hollow_min_x.value >= flat_min.value { hollow_min_x.clone() } else { flat_min.clone() };
    let opening_max = if hollow_max_x.value <= flat_max.value { hollow_max_x.clone() } else { flat_max.clone() };
    if openings.back && (&opening_max - &opening_min).value > 0.0 {
        cuts.push(back_opening(plan, &opening_min, &opening_max, "back opening"));
    }
    // A side opened along with the back also takes the back wall at the corner between them.
    if openings.back && min_side_opened {
        cuts.push(back_opening(plan, &(cavity.min_x - &depth), &flat_min, "min x corner opening"));
    }
    if openings.back && max_side_opened {
        cuts.push(back_opening(plan, &flat_max, &(cavity.max_x + &depth), "max x corner opening"));
    }
    // Side openings: the hollow profile carried on through the side walls, reaching into the
    // cavity by its corner radius.
    let side_length = &depth + &r;
    if min_side_opened {
        let from = cavity.min_x - &depth;
        cuts.push(profile(plan, &from, &(&from + &side_length), cavity.back_y, "min x side opening"));
    }
    if max_side_opened {
        let from = cavity.max_x - &r;
        cuts.push(profile(plan, &from, &(&from + &side_length), cavity.back_y, "max x side opening"));
    }
    cuts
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
    fn a_hollow_tab_opened_at_the_back_and_sides() {
        let mut plan = Plan::default();
        let (x, len, back, top) = (Dim::length(1.2), Dim::parameter("L", 81.1), Dim::parameter("b", 40.3), Dim::parameter("top", 23.0));
        let tab = TabShape { scope: "gf_bin_1", name: "Label tab", x: &x, length: &len, back_y: &back, top: &top, top_clearance: 0.5, width: 13.0, overhang: 45.0, label_angle: 0.0 };
        let end = &x + &len;
        let body = json!("cavity");
        let cavity = TabCavity { min_x: &x, max_x: &end, back_y: &back, corner_radius: 2.55, floor_z: 1.0, body: &body };
        let openings = TabOpenings { depth: 2.4, back: true, min_x_side: true, max_x_side: true };
        let cuts = hollow_cuts(&mut plan, &tab, &x, &end, 1.2, &cavity, Some(&openings));
        assert_eq!(cuts.len(), 6);
        assert!(plan.steps.iter().any(|s| s.name == "Label tab back opening trim"));
        assert!(plan.steps.iter().any(|s| s.name == "Label tab max x side opening"));
    }

    #[test]
    fn a_closed_hollow_inside_a_compartment_keeps_its_ends() {
        let mut plan = Plan::default();
        let (x, len, back, top) = (Dim::length(10.0), Dim::length(20.0), Dim::length(40.3), Dim::length(23.0));
        let tab = TabShape { scope: "gf_bin_1", name: "Label tab", x: &x, length: &len, back_y: &back, top: &top, top_clearance: 0.5, width: 13.0, overhang: 45.0, label_angle: 0.0 };
        let (cmin, cmax) = (Dim::length(1.2), Dim::length(82.3));
        let body = json!("cavity");
        let cavity = TabCavity { min_x: &cmin, max_x: &cmax, back_y: &back, corner_radius: 2.55, floor_z: 1.0, body: &body };
        let end = &x + &len;
        let cuts = hollow_cuts(&mut plan, &tab, &x, &end, 1.2, &cavity, None);
        assert_eq!(cuts.len(), 1);
        let sketch = plan.steps.iter().find(|s| s.name == "Label tab hollow sketch").unwrap();
        assert_eq!(sketch.args["offset"], "11.2 mm");
    }

    #[test]
    fn the_tab_is_a_triangle_on_the_back_wall() {
        let mut plan = Plan::default();
        let (x, len, back, top) = (Dim::length(1.2), Dim::parameter("L", 39.1), Dim::parameter("b", 40.3), Dim::parameter("top", 16.0));
        tab_body(&mut plan, &TabShape { scope: "gf_bin_1", name: "Label tab", x: &x, length: &len, back_y: &back, top: &top, top_clearance: 0.5, width: 13.0, overhang: 45.0, label_angle: 0.0 });
        assert_eq!(plan.commands(), ["sketch.create", "sketch.line", "sketch.finish", "solid.extrude", "solid.fillet"]);
        assert_eq!(plan.steps[0].args["plane"], "YZ");
        assert_eq!(plan.steps[1].args["points"][0], json!(["b", "top - 0.5 mm"]));
        assert_eq!(plan.steps[4].args["tangent_chain"], false);
    }
}
