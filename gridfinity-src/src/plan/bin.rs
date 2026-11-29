//! The bin plan: parameters, component, feet and body, in the Fusion add-in's order (`binBuilder.py`).

use super::body::{BodyInput, CavityInput, body_block, body_top_height, cavity, cavity_corner_radius};
use super::input::BinType;
use super::compartments::{Pocket, is_uniform, normalize};
use super::lip::{LipInput, LipType, has_lip_bottom_chamfer, lip, lip_inner_inset, lip_support};
use super::pockets::{PocketInput, cut_wall_junction_pockets};
use super::consts::{BIN_COMPARTMENT_BOTTOM_THICKNESS, BIN_CORNER_FILLET_RADIUS, format_size};
use super::shell::{ShellInput, shell};
use super::dim::Dim;
use super::foot::{FootGrid, cut_outside_rounded_rectangle, flatten_targets, foot_grid};
use super::grid::feet_per_unit;
use super::input::BinInput;
use super::params::{BIN_BASE_NAME, BIN_OWN_NAMES, bin_parameters, next_free_prefix};
use super::Plan;
use serde_json::json;
#[cfg(test)]
use super::reply_ref;

pub struct BinPlan {
    pub prefix: String,
    pub plan: Plan,
}

/// "Gridfinity bin 1x2x3": length, width and height, as the Fusion add-in names it, with
/// " half grid" for a bin on half size feet.
pub fn bin_name(input: &BinInput) -> String {
    format!(
        "Gridfinity bin {}x{}x{}{}",
        format_size(input.bin_length),
        format_size(input.bin_width),
        input.bin_height.trunc(),
        if input.is_half_grid { " half grid" } else { "" }
    )
}

/// The cavities of a hollow bin's compartments, and the cut that lowers the dividers. Returns
/// references to the bodies to cut from the bin body.
fn compartment_cavities(plan: &mut Plan, prefix: &str, input: &BinInput, width: &Dim, length: &Dim, top: &Dim, corner_radius: f64) -> Vec<serde_json::Value> {
    let wall = Dim::length(input.wall_thickness);
    let (nx, ny) = (input.compartments_x, input.compartments_y);
    let min = wall.clone();
    // The scoop wall runs up into the inside of the lip.
    let min_y = if input.has_lip && input.has_scoop { lip_inner_inset(input.lip_type, input.xy_clearance) } else { wall.clone() };
    let scoop = input.has_scoop.then_some(input.scoop_max_radius);
    let max_x = width - &wall;
    let max_y = length - &wall;
    let unit_x = &(&(&max_x - &min) - &(&wall * (nx - 1) as f64)) / nx as f64;
    let unit_y = &(&(&max_y - &min_y) - &(&wall * (ny - 1) as f64)) / ny as f64;
    let radius = cavity_corner_radius(corner_radius, input.wall_thickness);
    let full_depth = top - &Dim::length(BIN_COMPARTMENT_BOTTOM_THICKNESS);
    let pockets = normalize(&input.compartment_pockets, nx, ny);
    let place = |p: &Pocket| {
        let x = &min + &(&(&unit_x + &wall) * p.x as f64);
        let y = &min_y + &(&(&unit_y + &wall) * p.y as f64);
        let w = &(&unit_x * p.width as f64) + &(&wall * (p.width - 1) as f64);
        let l = &(&unit_y * p.length as f64) + &(&wall * (p.length - 1) as f64);
        (x, y, w, l)
    };
    let mut cuts = vec![];
    let uniform = is_uniform(&pockets);
    let built: Vec<&Pocket> = if uniform { pockets.iter().take(1).collect() } else { pockets.iter().collect() };
    for (i, p) in built.iter().enumerate() {
        let name = if built.len() == 1 { "Compartment cavity".to_string() } else { format!("Compartment {} cavity", i + 1) };
        let (x, y, w, l) = place(p);
        // Full depth compartments keep their floor, shallower ones keep their depth from the top.
        let depth = p.depth.filter(|d| *d < full_depth.value).map(Dim::length);
        cuts.push(cavity(plan, &CavityInput { scope: prefix, name: &name, x: &x, y: &y, width: &w, length: &l, top, radius, depth, bottom_fillet: true, scoop }));
    }
    if uniform && pockets.len() > 1 {
        let spacing_x = &unit_x + &wall;
        let spacing_y = &unit_y + &wall;
        plan.push(
            "compartments pattern",
            "solid.pattern.rectangular",
            json!({"bodies": [cuts[0].clone()], "dir1": [1, 0, 0], "count1": nx, "spacing1": spacing_x.length_expr(), "dir2": [0, 1, 0], "count2": ny, "spacing2": spacing_y.length_expr(), "name": format!("{prefix} Compartment cavities pattern")}),
        );
        cuts.push(super::reply_ref("compartments pattern", "/created_bodies"));
    }
    // Dividers are lowered as far as the tabs.
    if pockets.len() > 1 && input.tab_top_offset > 0.0 {
        let w = width - &(&wall * 2.0);
        let l = &(length - &wall) - &min_y;
        cuts.push(cavity(plan, &CavityInput {
            scope: prefix,
            name: "Compartments top clearance",
            x: &min,
            y: &min_y,
            width: &w,
            length: &l,
            top,
            radius,
            depth: Some(Dim::length(input.tab_top_offset)),
            bottom_fillet: false,
            scoop: None,
        }));
    }
    cuts
}

/// `existing` is the names of the design's parameters, from `parameters.list`.
pub fn plan_bin(input: &BinInput, existing: &[String]) -> BinPlan {
    let prefix = next_free_prefix(BIN_BASE_NAME, &BIN_OWN_NAMES, existing);
    let height = input.generate_body.then_some((input.bin_height, input.height_unit));
    let (parameters, dims) = bin_parameters(&prefix, input.base_width, input.base_length, height);
    let mut plan = Plan::default();
    parameters.add_to(&mut plan);
    plan.anchor = Some(dims.base_width.expression.clone());
    // Under the design root, not under whatever component is active.
    plan.push("component", "component.create", json!({"name": format!("Gridfinity bin {prefix}"), "parent": 0}));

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
        // Half feet have no room for holes, and a shelled bin has none.
        holes: (!input.is_half_grid && input.bin_type != BinType::Shelled && input.holes.any()).then(|| input.holes.clone()),
    };

    let clearance = Dim::length(input.xy_clearance * 2.0);
    let size_x = &grid.cell_width * grid.columns - &clearance;
    let size_y = &grid.cell_length * grid.rows - &clearance;
    let corner_radius = BIN_CORNER_FILLET_RADIUS - input.xy_clearance;

    let mut feet = vec![];
    if input.generate_base {
        feet = foot_grid(&mut plan, &grid);
    }
    let mut trim_targets = feet.clone();
    let mut bin_body = None;
    // For a shelled bin: its lip, to join after the shell, and its body top.
    let mut shell_after: Option<(Option<serde_json::Value>, Dim)> = None;
    if let (true, Some(height_u), Some(height_unit)) = (input.generate_body, &dims.height_u, &dims.height_unit) {
        let body = body_block(&mut plan, &BodyInput {
            scope: &prefix,
            // A body without feet keeps the name of the body alone, as in Fusion.
            name: if input.generate_base { bin_name(input) } else { "Bin body".into() },
            width: size_x.clone(),
            length: size_y.clone(),
            height_u,
            height_unit,
            corner_radius,
        });
        let top = body_top_height(height_u, height_unit);
        let is_solid = input.bin_type == BinType::Solid;
        let is_shelled = input.bin_type == BinType::Shelled;
        let grid_width = &grid.cell_width * grid.columns;
        let grid_length = &grid.cell_length * grid.rows;
        let lip_input = LipInput {
            scope: &prefix,
            lip_type: input.lip_type,
            has_notches: input.has_lip_notches,
            cell_width: &grid.cell_width,
            cell_length: &grid.cell_length,
            columns: grid.columns,
            rows: grid.rows,
            grid_width: &grid_width,
            grid_length: &grid_length,
            width: &size_x,
            length: &size_y,
            top: &top,
            xy_clearance: input.xy_clearance,
            corner_radius,
            wall_thickness: input.wall_thickness,
            is_trimmed: input.is_lip_top_trimmed,
            bottom_chamfer: has_lip_bottom_chamfer(input.lip_type, is_solid, input.wall_thickness),
            has_scoop: input.has_scoop,
        };
        let mut lip_body = None;
        let mut merges = vec![];
        if input.has_lip {
            lip_body = Some(lip(&mut plan, &lip_input));
            if input.lip_type == LipType::Full && input.bin_type == BinType::Hollow {
                merges.extend(lip_support(&mut plan, &lip_input, BIN_COMPARTMENT_BOTTOM_THICKNESS));
            }
        }
        if input.bin_type == BinType::Hollow {
            let cuts = compartment_cavities(&mut plan, &prefix, input, &size_x, &size_y, &top, corner_radius);
            plan.push("cavities cut", "solid.combine", json!({"target": body, "tools": flatten_targets(cuts), "operation": "cut", "name": format!("{prefix} Bin body cutouts cut")}));
        }
        // A shelled bin is shelled once its feet and pockets are in; its lip joins after that.
        if let (false, Some(lip)) = (is_shelled, &lip_body) {
            let mut tools = vec![lip.clone()];
            tools.extend(merges.drain(..));
            plan.push("lip join", "solid.combine", json!({"target": body, "tools": tools, "operation": "join", "name": format!("{prefix} Bin body lip and tabs join")}));
        }
        if is_shelled {
            shell_after = Some((lip_body.clone(), top.clone()));
        }
        if input.generate_base {
            // Merge everything before the clearance trim, so the trim only has to name the body.
            plan.push(
                "body and feet join",
                "solid.combine",
                json!({"target": body, "tools": flatten_targets(feet), "operation": "join", "name": format!("{prefix} Bin body and feet join")}),
            );
        }
        trim_targets = vec![body.clone()];
        bin_body = Some(body);
    }
    if input.generate_base {
        // A body alone is built inside the clearance already, so it has nothing to trim.
        cut_outside_rounded_rectangle(&mut plan, &prefix, "Outer clearance trim", &size_x, &size_y, corner_radius, trim_targets);
    }
    if let (true, Some(body)) = (input.generate_base, &bin_body) {
        // Curve up the gaps between feet along the walls instead of leaving flat overhangs.
        cut_wall_junction_pockets(&mut plan, &PocketInput {
            scope: &prefix,
            cell_width: &grid.cell_width,
            cell_length: &grid.cell_length,
            columns: grid.columns,
            rows: grid.rows,
            xy_clearance: input.xy_clearance,
            corner_radius: BIN_CORNER_FILLET_RADIUS,
            name: "Wall junction pocket",
            grow: 0.0,
        }, body);
    }
    if let (Some((lip_body, top)), Some(body)) = (shell_after, &bin_body) {
        // Open at the top; the shell keeps the outer size.
        shell(&mut plan, &ShellInput {
            scope: &prefix,
            grid: &grid,
            width: &size_x,
            length: &size_y,
            top: &top,
            corner_radius,
            wall_thickness: input.wall_thickness,
            has_feet: input.generate_base,
        }, body);
        if let Some(lip) = lip_body {
            let lip_input = LipInput {
                scope: &prefix, lip_type: input.lip_type, has_notches: false, cell_width: &grid.cell_width, cell_length: &grid.cell_length,
                columns: grid.columns, rows: grid.rows, grid_width: &(&grid.cell_width * grid.columns), grid_length: &(&grid.cell_length * grid.rows),
                width: &size_x, length: &size_y, top: &top, xy_clearance: input.xy_clearance, corner_radius,
                wall_thickness: input.wall_thickness, is_trimmed: input.is_lip_top_trimmed, bottom_chamfer: false, has_scoop: false,
            };
            let mut tools = vec![lip];
            if input.lip_type == LipType::Full {
                // The shell has the wall thickness for a floor.
                tools.extend(lip_support(&mut plan, &lip_input, input.wall_thickness));
            }
            plan.push("shell and lip join", "solid.combine", json!({"target": body, "tools": tools, "operation": "join", "name": format!("{prefix} Shell and lip join")}));
        }
    }
    if let (true, Some(body)) = (input.generate_base, bin_body) {
        // An extrude whose body name is taken calls the body "Body1"; a rename gives "name (2)".
        // The list form gives a taken name a number; the single form refuses it.
        plan.push("body rename", "body.rename", json!({"bodies": [body], "name": bin_name(input)}));
    }
    plan.push("activate root", "component.activate", json!({"component": 0}));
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
        assert_eq!(bin.plan.steps.last().unwrap().command, "component.activate");
        assert_eq!(bin.plan.steps[2].args["parent"], 0);
    }

    #[test]
    fn a_bin_with_base_and_body_joins_then_trims_the_body() {
        let input = BinInput::parse(&json!({"binWidth": 1, "binLength": 1, "binHeight": 2, "binType": "Solid", "hasLip": false})).unwrap();
        let bin = plan_bin(&input, &[]);
        let join = bin.plan.steps.iter().find(|s| s.command == "solid.combine").unwrap();
        assert_eq!(join.args["target"], reply_ref("body", "/created_bodies/0"));
        let trim = bin.plan.steps.iter().find(|s| s.name == "Outer clearance trim").unwrap();
        assert_eq!(trim.args["targets"], json!([reply_ref("body", "/created_bodies/0")]));
        assert_eq!(bin.plan.commands()[bin.plan.steps.len() - 2..], ["body.rename", "component.activate"]);
    }

    #[test]
    fn a_body_alone_is_not_trimmed() {
        let input = BinInput::parse(&json!({"generateBase": false})).unwrap();
        let bin = plan_bin(&input, &[]);
        assert!(!bin.plan.steps.iter().any(|s| s.name.starts_with("Outer clearance trim")));
        assert!(!bin.plan.steps.iter().any(|s| s.name == "body and feet join"));
    }

    #[test]
    fn uniform_compartments_are_one_cavity_patterned() {
        let input = BinInput::parse(&json!({"binWidth": 2, "binLength": 1, "compartmentsX": 2})).unwrap();
        let bin = plan_bin(&input, &[]);
        let pattern = bin.plan.steps.iter().find(|s| s.name == "compartments pattern").unwrap();
        assert_eq!(pattern.args["count1"], 2);
        assert!(bin.plan.steps.iter().any(|s| s.name == "Compartments top clearance extrude"));
        assert!(!bin.plan.steps.iter().any(|s| s.name == "Compartments top clearance bottom fillet"));
    }

    #[test]
    fn merged_compartments_are_built_one_by_one() {
        let input = BinInput::parse(&json!({"binWidth": 3, "binLength": 2, "compartmentsX": 3, "compartmentsY": 2, "compartmentPockets": "0,0,2,1; 2,0,1,2,10"})).unwrap();
        let bin = plan_bin(&input, &[]);
        assert!(bin.plan.steps.iter().any(|s| s.name == "Compartment 4 cavity extrude"));
        let shallow = bin.plan.steps.iter().find(|s| s.name == "Compartment 4 cavity extrude").unwrap();
        assert_eq!(shallow.args["distance"], "10 mm");
    }

    #[test]
    fn bins_are_named_length_first() {
        let input = BinInput::parse(&json!({"binWidth": 2, "binLength": 1, "binHeight": 3})).unwrap();
        assert_eq!(bin_name(&input), "Gridfinity bin 1x2x3");
        let half = BinInput::parse(&json!({"binWidth": 1.5, "binLength": 2.5, "binHeight": 3, "isHalfGrid": true})).unwrap();
        assert_eq!(bin_name(&half), "Gridfinity bin 2.5x1.5x3 half grid");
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
