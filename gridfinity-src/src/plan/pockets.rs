//! Wall junction pockets (port of `baseGenerator.cutWallJunctionPockets`): where two feet meet at
//! an outer wall, the gap between them curves up instead of leaving a flat overhang.
//!
//! One cutter is a box around the junction less four cones, one per foot corner around it, that
//! continue the 45° chamfers of the corners above the feet top until they close the gap. It is
//! made once at the first junction of the front wall, copied to the left wall, and patterned
//! along the walls. It is symmetric, so one row serves both opposite walls.

use super::dim::Dim;
use super::foot::flatten_targets;
use super::{Plan, reply_ref};
use serde_json::{Value, json};

pub struct PocketInput<'a> {
    pub scope: &'a str,
    /// Grid cell size along X and Y.
    pub cell_width: &'a Dim,
    pub cell_length: &'a Dim,
    pub columns: f64,
    pub rows: f64,
    pub xy_clearance: f64,
    /// The foot corner radius.
    pub corner_radius: f64,
    /// Names the bodies and steps ("Wall junction pocket").
    pub name: &'a str,
    /// How much bigger than the pocket the cutter is: 0 for the pockets, the wall thickness for
    /// the part of a shelled bin's cavity that keeps the wall around them.
    pub grow: f64,
}

/// Junctions along a side of the given cells: feet meet on every grid line from the origin, and a
/// half cell adds one more before its half feet.
pub fn junctions(cells: f64) -> u32 {
    ((cells - 1e-6).ceil() as i64 - 1).max(0) as u32
}

/// Adds the cutter at the junction (`jx`, `jy`). Returns a reference to its body.
fn cutter(plan: &mut Plan, input: &PocketInput, jx: &Dim, jy: &Dim) -> Value {
    let (scope, name) = (input.scope, input.name);
    let corner_offset = Dim::length(input.corner_radius).as_expression();
    let clearance = Dim::length(input.xy_clearance).as_expression();
    let cone_radius = &corner_offset - &clearance;
    // Cones around the corner centres meet above the junction once they reach offset * sqrt(2).
    let sqrt2 = Dim::parameter("sqrt(2)", 2f64.sqrt());
    let rise = &(&corner_offset * &sqrt2) - &cone_radius;
    // The cones start where the clearance trim meets the foot chamfer, a clearance below the feet top.
    let mut z = Dim::length(0.0) - clearance.clone();
    let cx = jx - &corner_offset;
    let cy = jy - &corner_offset;
    let side = &corner_offset * 2.0;
    let mut box_height = &rise * 1.5;
    let mut cone_height = &rise * 2.5;
    let (mut x0, mut y0, mut box_side, mut cone_r) = (cx.clone(), cy.clone(), side.clone(), cone_radius.clone());
    if input.grow > 0.0 {
        // Grown by `grow` all round: the box outwards, the 45° cones inwards (by grow * sqrt(2)
        // across), starting `grow` lower.
        let g = Dim::length(input.grow);
        x0 = &cx - &g;
        y0 = &cy - &g;
        box_side = &side + &(&g * 2.0);
        z = &z - &g;
        box_height = &box_height + &(&g * 2.0);
        cone_r = &(&cone_radius - &Dim::length(input.grow * 2f64.sqrt())) - &g;
        cone_height = &cone_height + &(&g * 2.0);
    }

    let box_sketch = format!("{scope} {name} sketch");
    plan.push(format!("{name} box sketch"), "sketch.create", json!({"plane": "XY", "offset": z.length_expr(), "name": box_sketch}));
    plan.push(
        format!("{name} box outline"),
        "sketch.rectangle.two_point",
        json!({"p0": [x0.length_expr(), y0.length_expr()], "p1": [(&x0 + &box_side).length_expr(), (&y0 + &box_side).length_expr()]}),
    );
    plan.push(format!("{name} box sketch finish"), "sketch.finish", json!({}));
    // Taller than the pocket, so its top closes inside the box.
    plan.push(
        format!("{name} box"),
        "solid.extrude",
        json!({"sketch": box_sketch, "distance": box_height.length_expr(), "operation": "new", "name": format!("{scope} {name} box"), "body_name": name}),
    );
    let pocket = reply_ref(&format!("{name} box"), "/created_bodies/0");

    let cone_sketch = format!("{scope} {name} cone sketch");
    plan.push(format!("{name} cone sketch"), "sketch.create", json!({"plane": "XY", "offset": z.length_expr(), "name": cone_sketch}));
    plan.push(format!("{name} cone circle"), "sketch.circle.center", json!({"center": [cx.length_expr(), cy.length_expr()], "radius": cone_r.length_expr()}));
    plan.push(format!("{name} cone sketch finish"), "sketch.finish", json!({}));
    // Past the box top, widening upwards like the chamfer it continues.
    plan.push(
        format!("{name} cone"),
        "solid.extrude",
        json!({"sketch": cone_sketch, "distance": cone_height.length_expr(), "taper": "45 deg", "operation": "new", "name": format!("{scope} {name} cone"), "body_name": format!("{name} cone")}),
    );
    let cone = reply_ref(&format!("{name} cone"), "/created_bodies/0");
    plan.push(
        format!("{name} cones pattern"),
        "solid.pattern.rectangular",
        json!({"bodies": [cone.clone()], "dir1": [1, 0, 0], "count1": 2, "spacing1": side.length_expr(), "dir2": [0, 1, 0], "count2": 2, "spacing2": side.length_expr(), "name": format!("{scope} {name} cones pattern")}),
    );
    plan.push(
        format!("{name} shape"),
        "solid.combine",
        json!({"target": pocket, "tools": flatten_targets(vec![cone, reply_ref(&format!("{name} cones pattern"), "/created_bodies")]), "operation": "cut", "name": format!("{scope} {name} shape")}),
    );
    pocket
}

/// The cutters at every wall junction, `input.grow` bigger than the pockets.
pub fn wall_junction_cutters(plan: &mut Plan, input: &PocketInput) -> Vec<Value> {
    let at = Junctions {
        scope: input.scope,
        name: input.name,
        cell_width: input.cell_width,
        cell_length: input.cell_length,
        columns: input.columns,
        rows: input.rows,
        xy_clearance: input.xy_clearance,
    };
    place_at_wall_junctions(plan, &at, |plan, jx, jy| cutter(plan, input, jx, jy))
}

/// Where the walls of a bin of `columns` by `rows` cells meet the grid lines.
pub struct Junctions<'a> {
    pub scope: &'a str,
    /// The kind of body placed, in feature names ("Wall junction pocket", "Lip notch").
    pub name: &'a str,
    pub cell_width: &'a Dim,
    pub cell_length: &'a Dim,
    pub columns: f64,
    pub rows: f64,
    pub xy_clearance: f64,
}

/// Puts a body at every point along the outer walls where feet meet (`placeAtWallJunctions`):
/// `make` builds it at the first junction of the front wall, it is copied to the left wall, and
/// both are patterned along the walls. Returns references to every body, empty for a bin one cell
/// wide and long.
pub fn place_at_wall_junctions(plan: &mut Plan, at: &Junctions, make: impl FnOnce(&mut Plan, &Dim, &Dim) -> Value) -> Vec<Value> {
    let (junctions_x, junctions_y) = (junctions(at.columns), junctions(at.rows));
    if junctions_x == 0 && junctions_y == 0 {
        return vec![];
    }
    let (scope, name) = (at.scope, at.name);
    let (w, l) = (at.cell_width.as_expression(), at.cell_length.as_expression());
    let origin = Dim::length(-at.xy_clearance);
    let front = make(plan, &(&origin + &w), &origin);
    let mut bodies = vec![];
    if junctions_y > 0 {
        // The first left wall junction is one cell back and up from the first front one.
        let side = if junctions_x > 0 {
            plan.push(format!("{name} copy"), "component.copy_bodies", json!({"bodies": [front]}));
            reply_ref(&format!("{name} copy"), "/bodies/0")
        } else {
            front.clone()
        };
        plan.push(
            format!("{name} move to left wall"),
            "solid.move",
            json!({"bodies": [side.clone()], "translate": [(&w * -1.0).length_expr(), l.length_expr(), "0 mm"], "name": format!("{scope} {name} move to left wall")}),
        );
        let pattern = format!("{name}s left and right");
        plan.push(
            pattern.clone(),
            "solid.pattern.rectangular",
            json!({"bodies": [side.clone()], "dir1": [1, 0, 0], "count1": 2, "spacing1": (&w * at.columns).length_expr(), "dir2": [0, 1, 0], "count2": junctions_y, "spacing2": l.length_expr(), "name": format!("{scope} {pattern} pattern")}),
        );
        bodies.push(side);
        bodies.push(reply_ref(&pattern, "/created_bodies"));
    }
    if junctions_x > 0 {
        let pattern = format!("{name}s front and back");
        plan.push(
            pattern.clone(),
            "solid.pattern.rectangular",
            json!({"bodies": [front.clone()], "dir1": [1, 0, 0], "count1": junctions_x, "spacing1": w.length_expr(), "dir2": [0, 1, 0], "count2": 2, "spacing2": (&l * at.rows).length_expr(), "name": format!("{scope} {pattern} pattern")}),
        );
        bodies.push(front);
        bodies.push(reply_ref(&pattern, "/created_bodies"));
    }
    bodies
}

/// Adds the pockets and cuts them from `body`. Adds nothing for a bin one cell wide and long.
pub fn cut_wall_junction_pockets(plan: &mut Plan, input: &PocketInput, body: &Value) {
    let cutters = wall_junction_cutters(plan, input);
    if cutters.is_empty() {
        return;
    }
    plan.push(
        "pockets cut",
        "solid.combine",
        json!({"target": body, "tools": flatten_targets(cutters), "operation": "cut", "name": format!("{} Wall junction pockets cut", input.scope)}),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(columns: f64, rows: f64) -> (Dim, Dim, f64, f64) {
        (Dim::parameter("W", 42.0), Dim::parameter("L", 42.0), columns, rows)
    }

    fn plan_for(columns: f64, rows: f64) -> Plan {
        let (w, l, c, r) = input(columns, rows);
        let mut plan = Plan::default();
        cut_wall_junction_pockets(&mut plan, &PocketInput { scope: "gfBin1", cell_width: &w, cell_length: &l, columns: c, rows: r, xy_clearance: 0.25, corner_radius: 4.0, name: "Wall junction pocket", grow: 0.0 }, &json!("Bin"));
        plan
    }

    #[test]
    fn junctions_per_side() {
        assert_eq!(junctions(1.0), 0);
        assert_eq!(junctions(2.0), 1);
        assert_eq!(junctions(2.5), 2);
        assert_eq!(junctions(0.5), 0);
    }

    #[test]
    fn a_single_cell_bin_has_no_pockets() {
        assert!(plan_for(1.0, 1.0).steps.is_empty());
    }

    #[test]
    fn a_long_bin_has_pockets_on_its_sides_only() {
        let plan = plan_for(1.0, 4.0);
        assert!(!plan.commands().contains(&"component.copy_bodies"));
        let side = plan.steps.iter().find(|s| s.name == "Wall junction pockets left and right").unwrap();
        assert_eq!(side.args["count2"], 3);
        assert_eq!(side.args["spacing1"], "W * 1");
        assert!(!plan.steps.iter().any(|s| s.name == "Wall junction pockets front and back"));
        assert_eq!(plan.steps.last().unwrap().command, "solid.combine");
    }

    #[test]
    fn the_cutter_sits_at_the_first_front_junction() {
        let plan = plan_for(2.0, 1.0);
        let outline = plan.steps.iter().find(|s| s.name == "Wall junction pocket box outline").unwrap();
        assert_eq!(outline.args["p0"], json!(["(-0.25 mm + W) - 4 mm", "-0.25 mm - 4 mm"]));
        let cone = plan.steps.iter().find(|s| s.name == "Wall junction pocket cone circle").unwrap();
        assert_eq!(cone.args["radius"], "4 mm - 0.25 mm");
        let sketch = plan.steps.iter().find(|s| s.name == "Wall junction pocket box sketch").unwrap();
        assert_eq!(sketch.args["offset"], "0 mm - 0.25 mm");
        let front = plan.steps.iter().find(|s| s.name == "Wall junction pockets front and back").unwrap();
        assert_eq!((front.args["count1"].clone(), front.args["count2"].clone()), (json!(1), json!(2)));
    }

    #[test]
    fn both_walls_copy_the_cutter() {
        let plan = plan_for(2.0, 2.0);
        assert!(plan.commands().contains(&"component.copy_bodies"));
        let mv = plan.steps.iter().find(|s| s.name == "Wall junction pocket move to left wall").unwrap();
        assert_eq!(mv.args["translate"], json!(["W * -1", "L", "0 mm"]));
    }
}
