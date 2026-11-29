//! The bin body (port of `binBodyGenerator.createGridfinityBinBody`). Later tasks add the lip,
//! the cut-out, compartments, scoop and tab.

use super::consts::BIN_BASE_HEIGHT;
use super::dim::{Dim, format_number};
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
    fn the_block_is_a_rounded_rectangle_extruded_up() {
        let mut plan = Plan::default();
        let (u, hu) = (Dim::parameter("u", 2.0), Dim::parameter("hu", 7.0));
        let body = body_block(&mut plan, &BodyInput {
            scope: "gfBin1",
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
