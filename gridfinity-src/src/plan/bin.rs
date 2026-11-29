//! The bin plan: parameters, component and body steps, in the Fusion add-in's order.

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
    let (parameters, dims) = bin_parameters(&prefix, input.base_width, input.base_length, input.bin_height, input.height_unit);
    let mut plan = Plan::default();
    parameters.add_to(&mut plan);
    plan.push("component", "component.create", json!({"name": format!("Gridfinity bin {prefix}")}));
    // Temporary body until the foot and the body tasks replace it.
    let length = &dims.base_width * input.bin_width;
    let width = &dims.base_length * input.bin_length;
    let height = &dims.height_unit * &dims.height_u;
    plan.push("body", "solid.box", json!({"length": length.length_expr(), "width": width.length_expr(), "height": height.length_expr()}));
    BinPlan { prefix, plan }
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
