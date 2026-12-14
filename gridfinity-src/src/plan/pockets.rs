//! Wall junction pockets (port of `baseGenerator.cutWallJunctionPockets`): where two feet meet at
//! an outer wall, the gap between them curves up instead of leaving a flat overhang.
//!
//! One cutter is a box around the junction less four cones, one per foot corner around it, that
//! continue the 45° chamfers of the corners above the feet top until they close the gap. It is
//! made once at the first junction of the front wall, copied to the left wall, and patterned
//! along the walls. It is symmetric, so one row serves both opposite walls.

use super::dim::Dim;
use super::foot::flatten_targets;
use super::outline::{ShapeOutline, grid_line};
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
    /// The size in cells as expressions, when the bin follows its size parameters.
    pub counts: Option<(&'a Dim, &'a Dim)>,
}

/// Junctions along a side of the given cells: feet meet on every grid line from the origin, and a
/// half cell adds one more before its half feet.
pub fn junctions(cells: f64) -> u32 {
    ((cells - 1e-6).ceil() as i64 - 1).max(0) as u32
}

/// Adds the cutter at the junction (`jx`, `jy`). Returns a reference to its body.
fn cutter(plan: &mut Plan, input: &PocketInput, jx: &Dim, jy: &Dim) -> Value {
    open_cutter(plan, input, jx, jy, None)
}

/// The cutter with the cone on the `open` side left out: at an inner corner of a shaped bin, the
/// direction of the empty cell, which has no foot to curve around.
pub fn open_cutter(plan: &mut Plan, input: &PocketInput, jx: &Dim, jy: &Dim, open: Option<(i64, i64)>) -> Value {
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
    if let Some(open) = open {
        // The other three foot corners, one cone each: the first is made above, at (0, 0).
        let mut cones = vec![];
        for (i, j) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            let on_open_side = (i * 2 - 1) == open.0 && (j * 2 - 1) == open.1;
            if on_open_side {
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
        // The first cone, at i = 0 and j = 0, is on the side (-1, -1).
        if (-1, -1) == open {
            // The first cone is on the open side: its copies are made, then it goes.
            cones.retain(|c| c != &cone);
            plan.push(format!("{name} open cone remove"), "solid.remove", json!({"bodies": [cone.clone()], "name": format!("{scope} {name} open cone remove")}));
        }
        plan.push(
            format!("{name} shape"),
            "solid.combine",
            json!({"target": pocket, "tools": cones, "operation": "cut", "name": format!("{scope} {name} shape")}),
        );
        return pocket;
    }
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
    if let Some(counts) = input.counts {
        return following_cutters(plan, input, counts);
    }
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

/// A body at every point of a shaped bin's outline where feet meet (`placeAtShapeWallJunctions`):
/// `make` builds one at the grid origin, which is copied and moved by base units to each side
/// junction, and inner corners get one each, made with the direction of the empty cell beside them.
/// `make` gets the junction, the open side and a name of its own for its steps.
pub fn place_at_shape_junctions(
    plan: &mut Plan,
    scope: &str,
    name: &str,
    shape: &ShapeOutline,
    mut make: impl FnMut(&mut Plan, &Dim, &Dim, Option<(i64, i64)>, &str) -> Value,
) -> Vec<Value> {
    let (sides, inner) = shape.junctions();
    let c = shape.xy_clearance;
    let mut bodies = vec![];
    if !sides.is_empty() {
        let origin = Dim::length(-c);
        let source = make(plan, &origin, &origin, None, name);
        let last = sides.len() - 1;
        for (i, &(x, y)) in sides.iter().enumerate() {
            let translate = json!([grid_line(&shape.unit_width, x, 0.0).length_expr(), grid_line(&shape.unit_length, y, 0.0).length_expr(), "0 mm"]);
            // One call each: a moved copy of the source, and the source itself to the last one.
            let step = format!("{name} at {x}, {y}");
            if i == last {
                if (x, y) != (0, 0) {
                    plan.push(step.clone(), "solid.move", json!({"bodies": [source.clone()], "translate": translate, "name": format!("{scope} {step}")}));
                }
                bodies.push(source.clone());
            } else {
                plan.push(step.clone(), "solid.move", json!({"bodies": [source.clone()], "translate": translate, "copy": true, "name": format!("{scope} {step}")}));
                bodies.push(reply_ref(&step, "/created_bodies/0"));
            }
        }
    }
    for ((x, y), open) in inner {
        let jx = grid_line(&shape.unit_width, x, -c);
        let jy = grid_line(&shape.unit_length, y, -c);
        bodies.push(make(plan, &jx, &jy, Some(open), &format!("{name} at {x}, {y}")));
    }
    bodies
}

/// The pockets of a shaped bin, cut from `body`.
pub fn cut_shape_wall_junction_pockets(plan: &mut Plan, input: &PocketInput, shape: &ShapeOutline, body: &Value) {
    let cutters = place_at_shape_junctions(plan, input.scope, input.name, shape, |plan, jx, jy, open, name| {
        open_cutter(plan, &PocketInput { name, ..*input }, jx, jy, open)
    });
    if cutters.is_empty() {
        return;
    }
    plan.push("pockets cut", "solid.combine", json!({"target": body, "tools": flatten_targets(cutters), "operation": "cut", "name": format!("{} Wall junction pockets cut", input.scope)}));
}

/// How thick the bar is that joins a row of a following bin's cutters, in mm.
const ROW_BAR: f64 = 0.2;

/// A row of cutters along one wall of a bin that follows its size parameters, as one body: the
/// first cutter at (`jx`, `jy`) with a thin bar to where the next one starts, patterned `count`
/// times by `step` and joined. The bar runs along the bin's outline, just outside it and below
/// the feet top, so it cuts nothing.
#[allow(clippy::too_many_arguments)]
fn following_row(plan: &mut Plan, input: &PocketInput, jx: &Dim, jy: &Dim, along_x: bool, count: &Dim, step: &Dim, name: &str) -> Value {
    let scope = input.scope;
    let first = cutter(plan, &PocketInput { name, ..*input }, jx, jy);
    let r = Dim::length(input.corner_radius).as_expression();
    let half = Dim::length(ROW_BAR / 2.0);
    let z = Dim::length(-input.xy_clearance - input.grow);
    // From this cutter's box side to the next one's, along the junctions' line.
    let (p0, p1) = if along_x {
        ([jx + &r, jy - &half], [&(jx - &r) + step, jy + &half])
    } else {
        ([jx - &half, jy + &r], [jx + &half, &(jy - &r) + step])
    };
    let bar = format!("{scope} {name} bar sketch");
    plan.push(format!("{name} bar sketch"), "sketch.create", json!({"plane": "XY", "offset": z.length_expr(), "name": bar}));
    plan.push(format!("{name} bar outline"), "sketch.rectangle.two_point", json!({"p0": [p0[0].length_expr(), p0[1].length_expr()], "p1": [p1[0].length_expr(), p1[1].length_expr()]}));
    plan.push(format!("{name} bar sketch finish"), "sketch.finish", json!({}));
    plan.push(
        format!("{name} bar"),
        "solid.extrude",
        json!({"sketch": bar, "distance": format!("{} mm", super::dim::format_number(ROW_BAR)), "operation": "join", "targets": [first.clone()], "name": format!("{scope} {name} bar")}),
    );
    plan.push(
        format!("{name} row"),
        "solid.pattern.rectangular",
        json!({"bodies": [first.clone()], "dir1": if along_x { [1, 0, 0] } else { [0, 1, 0] }, "count1": count.number_expr(), "spacing1": step.length_expr(), "join": true, "name": format!("{scope} {name} row")}),
    );
    first
}

/// The cutters of a bin that follows its size parameters: one body per wall, whatever the size.
/// A wall gets a row when the bin was made with junctions along it; a bin made one cell wide
/// keeps none, and one made wider needs to stay at least two cells wide.
fn following_cutters(plan: &mut Plan, input: &PocketInput, (width_u, length_u): (&Dim, &Dim)) -> Vec<Value> {
    let scope = input.scope;
    let (w, l) = (input.cell_width.as_expression(), input.cell_length.as_expression());
    let origin = Dim::length(-input.xy_clearance);
    let one = Dim::number(1.0);
    let mut bodies = vec![];
    let mut opposite = |plan: &mut Plan, body: Value, name: &str, translate: [Dim; 2]| {
        let step = format!("{name} opposite");
        plan.push(
            step.clone(),
            "solid.move",
            json!({"bodies": [body.clone()], "translate": [translate[0].length_expr(), translate[1].length_expr(), "0 mm"], "copy": true, "name": format!("{scope} {step}")}),
        );
        bodies.push(body);
        bodies.push(reply_ref(&step, "/created_bodies/0"));
    };
    if junctions(input.columns) > 0 {
        let name = format!("{} front", input.name);
        let front = following_row(plan, input, &(&origin + &w), &origin, true, &(width_u - &one), &w, &name);
        opposite(plan, front, &name, [Dim::length(0.0), &l * length_u]);
    }
    if junctions(input.rows) > 0 {
        let name = format!("{} left", input.name);
        let left = following_row(plan, input, &origin, &(&origin + &l), false, &(length_u - &one), &l, &name);
        opposite(plan, left, &name, [&w * width_u, Dim::length(0.0)]);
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
        cut_wall_junction_pockets(&mut plan, &PocketInput { scope: "gf_bin_1", cell_width: &w, cell_length: &l, columns: c, rows: r, xy_clearance: 0.25, corner_radius: 4.0, name: "Wall junction pocket", grow: 0.0, counts: None }, &json!("Bin"));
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
