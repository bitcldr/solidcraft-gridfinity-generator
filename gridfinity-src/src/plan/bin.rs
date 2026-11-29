//! The bin plan: parameters, component, feet and body, in the Fusion add-in's order (`binBuilder.py`).

use super::consts::BIN_CORNER_FILLET_RADIUS;
use super::dim::Dim;
use super::foot::{FootGrid, cut_outside_rounded_rectangle, foot_grid};
use super::grid::feet_per_unit;
use super::input::BinInput;
use super::params::{BIN_BASE_NAME, BIN_OWN_NAMES, bin_parameters, next_free_prefix};
use super::Plan;
use serde_json::json;

pub struct BinPlan {
    pub prefix: String,
    pub plan: Plan,
}

/// `existing` is the names of the design's parameters, from `parameters.list`.
pub fn plan_bin(input: &BinInput, existing: &[String]) -> BinPlan {
    let prefix = next_free_prefix(BIN_BASE_NAME, &BIN_OWN_NAMES, existing);
    let height = input.generate_body.then_some((input.bin_height, input.height_unit));
    let (parameters, dims) = bin_parameters(&prefix, input.base_width, input.base_length, height);
    let mut plan = Plan::default();
    parameters.add_to(&mut plan);
    plan.push("component", "component.create", json!({"name": format!("Gridfinity bin {prefix}")}));

    let per_unit = feet_per_unit(input.is_half_grid) as f64;
    let (cell_width, cell_length) = if input.is_half_grid {
        (&dims.base_width / per_unit, &dims.base_length / per_unit)
    } else {
        (dims.base_width.clone(), dims.base_length.clone())
    };
    let grid = FootGrid {
        scope: prefix.clone(),
        cell_width,
        cell_length,
        xy_clearance: input.xy_clearance,
        columns: input.bin_width * per_unit,
        rows: input.bin_length * per_unit,
    };

    let mut bodies = vec![];
    if input.generate_base {
        bodies = foot_grid(&mut plan, &grid);
    }
    if let (true, Some(height_u), Some(height_unit)) = (input.generate_body, &dims.height_u, &dims.height_unit) {
        // Temporary body until the body task replaces it.
        let length = &dims.base_width * input.bin_width;
        let width = &dims.base_length * input.bin_length;
        let height = height_unit * height_u;
        plan.push("body", "solid.box", json!({"length": length.length_expr(), "width": width.length_expr(), "height": height.length_expr()}));
    }
    if input.generate_base && !input.generate_body {
        let clearance = Dim::length(input.xy_clearance * 2.0);
        let size_x = &grid.cell_width * grid.columns - &clearance;
        let size_y = &grid.cell_length * grid.rows - &clearance;
        cut_outside_rounded_rectangle(&mut plan, &prefix, "Outer clearance trim", &size_x, &size_y, BIN_CORNER_FILLET_RADIUS - input.xy_clearance, bodies);
    }
    BinPlan { prefix, plan }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_bin_starts_with_its_parameters_and_component() {
        let bin = plan_bin(&BinInput::default(), &[]);
        assert_eq!(bin.prefix, "gfBin1");
        assert_eq!(bin.plan.commands()[..5], ["parameters.add", "parameters.add", "parameters.add", "parameters.add", "component.create"]);
    }

    #[test]
    fn a_second_bin_takes_the_next_prefix() {
        let bin = plan_bin(&BinInput::default(), &["gfBin1_baseWidth".to_string()]);
        assert_eq!(bin.prefix, "gfBin2");
        assert_eq!(bin.plan.steps[2].args["name"], "gfBin2_heightU");
    }

    #[test]
    fn a_base_only_bin_is_feet_trimmed_to_the_outline() {
        let input = BinInput::parse(&json!({"binWidth": 2, "binLength": 1, "generateBody": false})).unwrap();
        let bin = plan_bin(&input, &[]);
        assert_eq!(bin.plan.commands().iter().filter(|c| **c == "parameters.add").count(), 2);
        let trim = bin.plan.steps.iter().find(|s| s.name == "Outer clearance trim outline").unwrap();
        assert_eq!(trim.args["p1"], json!(["(gfBin1_baseWidth * 2) - 0.5 mm", "(gfBin1_baseLength * 1) - 0.5 mm"]));
        assert_eq!(trim.args["radius"], "3.75 mm");
        assert_eq!(bin.plan.steps.last().unwrap().command, "solid.extrude");
    }

    #[test]
    fn a_half_grid_bin_has_half_size_feet() {
        let input = BinInput::parse(&json!({"binWidth": 1, "binLength": 1, "isHalfGrid": true, "generateBody": false})).unwrap();
        let bin = plan_bin(&input, &[]);
        let pattern = bin.plan.steps.iter().find(|s| s.name == "Foot pattern").unwrap();
        assert_eq!(pattern.args["spacing1"], "gfBin1_baseWidth / 2");
        assert_eq!(pattern.args["count1"], 2);
    }
}
