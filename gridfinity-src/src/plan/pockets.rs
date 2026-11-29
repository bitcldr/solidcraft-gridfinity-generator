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
}

/// Junctions along a side of the given cells: feet meet on every grid line from the origin, and a
/// half cell adds one more before its half feet.
pub fn junctions(cells: f64) -> u32 {
    ((cells - 1e-6).ceil() as i64 - 1).max(0) as u32
}

/// Adds the cutter at the junction (`jx`, `jy`). Returns a reference to its body.
fn cutter(plan: &mut Plan, input: &PocketInput, jx: &Dim, jy: &Dim) -> Value {
    let scope = input.scope;
    let corner_offset = Dim::length(input.corner_radius).as_expression();
    let clearance = Dim::length(input.xy_clearance).as_expression();
    let cone_radius = &corner_offset - &clearance;
    // Cones around the corner centres meet above the junction once they reach offset * sqrt(2).
    let sqrt2 = Dim::parameter("sqrt(2)", 2f64.sqrt());
    let rise = &(&corner_offset * &sqrt2) - &cone_radius;
    // The cones start where the clearance trim meets the foot chamfer, a clearance below the feet top.
    let z = Dim::length(0.0) - clearance.clone();
    let cx = jx - &corner_offset;
    let cy = jy - &corner_offset;

    let box_sketch = format!("{scope} Wall junction pocket sketch");
    plan.push("pocket box sketch", "sketch.create", json!({"plane": "XY", "offset": z.length_expr(), "name": box_sketch}));
    let side = &corner_offset * 2.0;
    plan.push(
        "pocket box outline",
        "sketch.rectangle.two_point",
        json!({"p0": [cx.length_expr(), cy.length_expr()], "p1": [(&cx + &side).length_expr(), (&cy + &side).length_expr()]}),
    );
    plan.push("pocket box sketch finish", "sketch.finish", json!({}));
    // Taller than the pocket, so its top closes inside the box.
    plan.push(
        "pocket box",
        "solid.extrude",
        json!({"sketch": box_sketch, "distance": (&rise * 1.5).length_expr(), "operation": "new", "name": format!("{scope} Wall junction pocket box"), "body_name": "Wall junction pocket"}),
    );
    let pocket = reply_ref("pocket box", "/created_bodies/0");

    let cone_sketch = format!("{scope} Wall junction pocket cone sketch");
    plan.push("pocket cone sketch", "sketch.create", json!({"plane": "XY", "offset": z.length_expr(), "name": cone_sketch}));
    plan.push("pocket cone circle", "sketch.circle.center", json!({"center": [cx.length_expr(), cy.length_expr()], "radius": cone_radius.length_expr()}));
    plan.push("pocket cone sketch finish", "sketch.finish", json!({}));
    // Past the box top, widening upwards like the chamfer it continues.
    plan.push(
        "pocket cone",
        "solid.extrude",
        json!({"sketch": cone_sketch, "distance": (&rise * 2.5).length_expr(), "taper": "45 deg", "operation": "new", "name": format!("{scope} Wall junction pocket cone"), "body_name": "Wall junction pocket cone"}),
    );
    let cone = reply_ref("pocket cone", "/created_bodies/0");
    plan.push(
        "pocket cones pattern",
        "solid.pattern.rectangular",
        json!({"bodies": [cone.clone()], "dir1": [1, 0, 0], "count1": 2, "spacing1": side.length_expr(), "dir2": [0, 1, 0], "count2": 2, "spacing2": side.length_expr(), "name": format!("{scope} Wall junction pocket cones pattern")}),
    );
    plan.push(
        "pocket shape",
        "solid.combine",
        json!({"target": pocket, "tools": flatten_targets(vec![cone, reply_ref("pocket cones pattern", "/created_bodies")]), "operation": "cut", "name": format!("{scope} Wall junction pocket shape")}),
    );
    pocket
}

/// Adds the pockets and cuts them from `body`. Adds nothing for a bin one cell wide and long.
pub fn cut_wall_junction_pockets(plan: &mut Plan, input: &PocketInput, body: &Value) {
    let (junctions_x, junctions_y) = (junctions(input.columns), junctions(input.rows));
    if junctions_x == 0 && junctions_y == 0 {
        return;
    }
    let scope = input.scope;
    let (w, l) = (input.cell_width.as_expression(), input.cell_length.as_expression());
    let origin = Dim::length(-input.xy_clearance);
    let front = cutter(plan, input, &(&origin + &w), &origin);
    let mut cutters = vec![];
    if junctions_y > 0 {
        // The first left wall junction is one cell back and up from the first front one.
        let side = if junctions_x > 0 {
            plan.push("pocket copy", "component.copy_bodies", json!({"bodies": [front]}));
            reply_ref("pocket copy", "/bodies/0")
        } else {
            front.clone()
        };
        plan.push(
            "pocket move to left wall",
            "solid.move",
            json!({"bodies": [side.clone()], "translate": [(&w * -1.0).length_expr(), l.length_expr(), "0 mm"], "name": format!("{scope} Wall junction pocket move to left wall")}),
        );
        plan.push(
            "pockets left and right",
            "solid.pattern.rectangular",
            json!({"bodies": [side.clone()], "dir1": [1, 0, 0], "count1": 2, "spacing1": (&w * input.columns).length_expr(), "dir2": [0, 1, 0], "count2": junctions_y, "spacing2": l.length_expr(), "name": format!("{scope} Wall junction pockets left and right pattern")}),
        );
        cutters.push(side.clone());
        cutters.push(reply_ref("pockets left and right", "/created_bodies"));
    }
    if junctions_x > 0 {
        plan.push(
            "pockets front and back",
            "solid.pattern.rectangular",
            json!({"bodies": [front.clone()], "dir1": [1, 0, 0], "count1": junctions_x, "spacing1": w.length_expr(), "dir2": [0, 1, 0], "count2": 2, "spacing2": (&l * input.rows).length_expr(), "name": format!("{scope} Wall junction pockets front and back pattern")}),
        );
        cutters.push(front.clone());
        cutters.push(reply_ref("pockets front and back", "/created_bodies"));
    }
    plan.push(
        "pockets cut",
        "solid.combine",
        json!({"target": body, "tools": flatten_targets(cutters), "operation": "cut", "name": format!("{scope} Wall junction pockets cut")}),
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
        cut_wall_junction_pockets(&mut plan, &PocketInput { scope: "gfBin1", cell_width: &w, cell_length: &l, columns: c, rows: r, xy_clearance: 0.25, corner_radius: 4.0 }, &json!("Bin"));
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
        let side = plan.steps.iter().find(|s| s.name == "pockets left and right").unwrap();
        assert_eq!(side.args["count2"], 3);
        assert_eq!(side.args["spacing1"], "W * 1");
        assert!(!plan.steps.iter().any(|s| s.name == "pockets front and back"));
        assert_eq!(plan.steps.last().unwrap().command, "solid.combine");
    }

    #[test]
    fn the_cutter_sits_at_the_first_front_junction() {
        let plan = plan_for(2.0, 1.0);
        let outline = plan.steps.iter().find(|s| s.name == "pocket box outline").unwrap();
        assert_eq!(outline.args["p0"], json!(["(-0.25 mm + W) - 4 mm", "-0.25 mm - 4 mm"]));
        let cone = plan.steps.iter().find(|s| s.name == "pocket cone circle").unwrap();
        assert_eq!(cone.args["radius"], "4 mm - 0.25 mm");
        let sketch = plan.steps.iter().find(|s| s.name == "pocket box sketch").unwrap();
        assert_eq!(sketch.args["offset"], "0 mm - 0.25 mm");
        let front = plan.steps.iter().find(|s| s.name == "pockets front and back").unwrap();
        assert_eq!((front.args["count1"].clone(), front.args["count2"].clone()), (json!(1), json!(2)));
    }

    #[test]
    fn both_walls_copy_the_cutter() {
        let plan = plan_for(2.0, 2.0);
        assert!(plan.commands().contains(&"component.copy_bodies"));
        let mv = plan.steps.iter().find(|s| s.name == "pocket move to left wall").unwrap();
        assert_eq!(mv.args["translate"], json!(["W * -1", "L", "0 mm"]));
    }
}
