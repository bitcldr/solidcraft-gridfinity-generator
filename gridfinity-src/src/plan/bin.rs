//! The bin plan: parameters, component, feet and body, in the Fusion add-in's order (`binBuilder.py`).

use super::body::{BodyInput, CavityInput, body_block, body_top_height, cavity, cavity_corner_radius};
use super::input::BinType;
use super::tab::{TabCavity, TabOpenings, TabShape, hollow_cuts, tab_body};
use super::label::{LabelInput, first_body, join_pieces, label, outline_labels};
use super::lid::{LidInput, lid};
use super::input::LabelStyle;
use super::compartments::{Pocket, is_uniform, normalize};
use super::lip::{LipInput, LipType, has_lip_bottom_chamfer, lip, lip_inner_inset, lip_support};
use super::pockets::{PocketInput, cut_shape_wall_junction_pockets, cut_wall_junction_pockets};
use super::consts::{BIN_COMPARTMENT_BOTTOM_THICKNESS, BIN_CORNER_FILLET_RADIUS, format_size};
use super::shell::{ShellInput, shell};
use super::dim::{Dim, format_number};
use super::foot::{FootGrid, cut_outside_rounded_rectangle, flatten_targets, foot_grid};
use super::grid::feet_per_unit;
use super::input::{BinInput, Placement};
use super::placement::find_placement;
use super::creases::{FoldInput, crease_walls};
use super::outline::ShapeOutline;
use super::shape::foot_lines;
use super::joints::{centers as joint_centers, joint_origins};
use super::grid::foot_spans;
use super::params::{BIN_BASE_NAME, BIN_OWN_NAMES, bin_parameters, next_free_prefix};
use super::{Plan, reply_ref};
use serde_json::json;

pub struct BinPlan {
    pub prefix: String,
    pub plan: Plan,
    /// The grid offset, in cells, the bin was moved by to a free spot; `None` for a bin centred
    /// on the origin.
    pub spot: Option<(i64, i64)>,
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

/// The bin's outside size in mm, in the order of its name: length, width, and the height from
/// the bottom of the feet to the top of the lip.
pub fn outside_size(input: &BinInput) -> (f64, f64, f64) {
    use super::consts::{BIN_BASE_HEIGHT, BIN_LIP_EXTRA_HEIGHT};
    let clearance = input.xy_clearance * 2.0;
    let mut height = if input.generate_base { BIN_BASE_HEIGHT } else { 0.0 };
    if input.generate_body {
        let unit = input.height_unit;
        height += if unit >= BIN_BASE_HEIGHT { input.bin_height * unit - BIN_BASE_HEIGHT } else { (input.bin_height - 1.0) * unit };
        if input.has_lip {
            height += BIN_LIP_EXTRA_HEIGHT - super::lip::lip_top_trim_height(input.is_lip_top_trimmed);
        }
    }
    let o = input.overhang;
    (input.base_length * input.bin_length - clearance + o.front + o.back, input.base_width * input.bin_width - clearance + o.left + o.right, height)
}

/// The component's name: the bin's size in bases and its outside size in mm (`Bin 3x2x5 (125.5 x
/// 83.5 x 38.8 mm)`). The body keeps Fusion's name.
pub fn component_name(input: &BinInput) -> String {
    let mm = |v: f64| format_number((v * 10.0).round() / 10.0);
    let (l, w, h) = outside_size(input);
    format!("{} ({} x {} x {} mm)", bin_name(input).replacen("Gridfinity bin", "Bin", 1), mm(l), mm(w), mm(h))
}

/// The cavities of a hollow bin's compartments and the cut that lowers the dividers. A label tab is
/// cut out of its cavity, so cutting the cavity leaves it standing. Returns references to the
/// bodies to cut from the bin body, the label spots and the hollow tab cuts. A label spot is the
/// tab's X span, its back and the depth of its compartment.
#[allow(clippy::too_many_arguments)]
fn compartment_cavities(
    plan: &mut Plan,
    prefix: &str,
    input: &BinInput,
    grid: &FootGrid,
    width: &Dim,
    length: &Dim,
    top: &Dim,
    corner_radius: f64,
) -> (Vec<serde_json::Value>, Vec<(Dim, Dim, Dim, f64)>, Vec<serde_json::Value>) {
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
    let mut hollows = vec![];
    let uniform = is_uniform(&pockets);
    let built: Vec<&Pocket> = if uniform { pockets.iter().take(1).collect() } else { pockets.iter().collect() };
    // The tab in base units along X, as the body counts in feet.
    let feet = feet_per_unit(input.is_half_grid) as f64;
    let (bin_feet, tab_feet, tab_position) = (grid.columns, input.tab_length * feet, input.tab_position * feet);
    let tab_length = &grid.cell_width * tab_feet.min(bin_feet).max(0.0);
    let tab_offset = &grid.cell_width * tab_position.min(bin_feet - tab_feet).max(0.0);
    for (i, p) in built.iter().enumerate() {
        let compartment = if built.len() == 1 { "Compartment".to_string() } else { format!("Compartment {}", i + 1) };
        let name = format!("{compartment} cavity");
        let (x, y, w, l) = place(p);
        // Full depth compartments keep their floor, shallower ones keep their depth from the top.
        let depth = p.depth.filter(|d| *d < full_depth.value).map(Dim::length);
        let cavity_body = cavity(plan, &CavityInput { scope: prefix, name: &name, x: &x, y: &y, width: &w, length: &l, top, radius, depth: depth.clone(), bottom_fillet: true, scoop });
        if input.has_tab {
            let tab_name = format!("{compartment} label tab");
            let tab_x = &x + &tab_offset;
            let back = &y + &l;
            let tab = tab_body(plan, &TabShape {
                scope: prefix,
                name: &tab_name,
                x: &tab_x,
                length: &tab_length,
                back_y: &back,
                top,
                top_clearance: input.tab_top_clearance(),
                width: input.tab_width,
                overhang: input.tab_overhang_angle,
                label_angle: input.tab_top_angle,
            });
            // Trimmed to its compartment.
            plan.push(
                format!("{tab_name} trim"),
                "solid.combine",
                json!({"target": tab, "tools": [cavity_body.clone()], "operation": "intersect", "keep_tools": true, "name": format!("{prefix} {tab_name} trim")}),
            );
            if input.is_tab_hollow {
                // A single compartment's hollow tab opens through the bin's outer walls; with more
                // compartments the hollows stay closed.
                let openings = (pockets.len() == 1).then_some(TabOpenings {
                    depth: input.wall_thickness * 2.0,
                    back: true,
                    min_x_side: input.is_tab_open_through_sides,
                    max_x_side: input.is_tab_open_through_sides,
                });
                let end = &x + &w;
                let tab_end = &tab_x + &tab_length;
                let min_x = if tab_x.value >= x.value { tab_x.clone() } else { x.clone() };
                let max_x = if tab_end.value <= end.value { tab_end } else { end.clone() };
                let shape = TabShape {
                    scope: prefix, name: &tab_name, x: &tab_x, length: &tab_length, back_y: &back, top,
                    top_clearance: input.tab_top_clearance(), width: input.tab_width, overhang: input.tab_overhang_angle, label_angle: input.tab_top_angle,
                };
                let floor_z = top.value - depth.as_ref().map_or(full_depth.value, |d| d.value);
                let cavity_info = TabCavity { min_x: &x, max_x: &end, back_y: &back, corner_radius: radius, floor_z, body: &cavity_body };
                hollows.extend(hollow_cuts(plan, &shape, &min_x, &max_x, input.hollow_tab_skin(), &cavity_info, openings.as_ref()));
            }
            // The cavity leaves the tab standing: the same solid as joining the tab after the cut,
            // without a join against the whole bin, which is slow with many compartments.
            plan.push(
                format!("{tab_name} cavity notch"),
                "solid.combine",
                json!({"target": cavity_body.clone(), "tools": [tab], "operation": "cut", "name": format!("{prefix} {tab_name} cavity notch")}),
            );
        }
        cuts.push(cavity_body);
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
        if let Some(hollow) = hollows.first().cloned() {
            plan.push(
                "tab hollows pattern",
                "solid.pattern.rectangular",
                json!({"bodies": [hollow], "dir1": [1, 0, 0], "count1": nx, "spacing1": spacing_x.length_expr(), "dir2": [0, 1, 0], "count2": ny, "spacing2": spacing_y.length_expr(), "name": format!("{prefix} Label tab hollows pattern")}),
            );
            hollows.push(super::reply_ref("tab hollows pattern", "/created_bodies"));
        }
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
    // Where each compartment's label goes: the tab trimmed to its compartment.
    let spots = pockets
        .iter()
        .map(|p| {
            let (x, y, w, l) = place(p);
            let tab_x = &x + &tab_offset;
            let tab_end = &tab_x + &tab_length;
            let end = &x + &w;
            let min_x = if tab_x.value >= x.value { tab_x } else { x };
            let max_x = if tab_end.value <= end.value { tab_end } else { end };
            let depth = l.value;
            (min_x, max_x, &y + &l, depth)
        })
        .collect();
    (cuts, spots, hollows)
}

/// Each compartment's label text parameter: "label", or "label_1", "label_2"... with several.
fn label_parameter_name(index: usize, single: bool) -> String {
    if single { "label".into() } else { format!("label_{}", index + 1) }
}

/// The label text parameters of a hollow bin with a tab: names and texts. None for a blank text.
fn label_parameters(input: &BinInput) -> Vec<(String, String)> {
    if !input.has_tab || input.bin_type != BinType::Hollow || !input.generate_body {
        return vec![];
    }
    let labels = input.compartment_labels();
    let single = labels.len() == 1;
    labels.into_iter().enumerate().filter(|(_, (text, _))| !text.trim().is_empty()).map(|(i, (text, _))| (label_parameter_name(i, single), text)).collect()
}

/// The floor of a bin with one cavity, over the body bottom: raised when the cavity has a depth of
/// its own, as a solid bin filled part way has.
fn single_cavity_floor(input: &BinInput, top: &Dim) -> f64 {
    let single = input.compartments_x == 1 && input.compartments_y == 1 && input.compartment_pockets.len() == 1;
    match input.compartment_pockets.first().and_then(|p| p.depth).filter(|_| single) {
        Some(depth) => (top.value - depth).max(BIN_COMPARTMENT_BOTTOM_THICKNESS),
        None => BIN_COMPARTMENT_BOTTOM_THICKNESS,
    }
}

/// The cavity of a shaped hollow bin (`createShapeCavity`): the outline moved in by the clearance
/// and the wall, from the top down to the floor, rounded along the bottom like a plain bin's
/// compartment. A full lip's support is taken out of it before it is cut from the body.
fn shape_cavity(plan: &mut Plan, prefix: &str, input: &BinInput, shape: &ShapeOutline, top: &Dim, body: &serde_json::Value) {
    use super::consts::BIN_BODY_CUTOUT_BOTTOM_FILLET_RADIUS;
    let offset = input.xy_clearance + input.wall_thickness;
    let sketch = format!("{prefix} Cavity sketch");
    shape.sketch(plan, "Cavity", &sketch, Some(top), offset, BIN_BODY_CUTOUT_BOTTOM_FILLET_RADIUS);
    let floor = single_cavity_floor(input, top);
    let depth = top - &Dim::length(floor);
    plan.push("Cavity", "solid.extrude", json!({"sketch": sketch, "distance": depth.length_expr(), "direction": "negative", "operation": "new", "name": format!("{prefix} Cavity"), "body_name": "Cavity"}));
    let cavity = reply_ref("Cavity", "/created_bodies/0");
    // The same radius along the floor as up the outer corners, so they meet in a round corner.
    let radius = BIN_BODY_CUTOUT_BOTTOM_FILLET_RADIUS.max(super::shape::corner_radius(true, BIN_CORNER_FILLET_RADIUS, offset));
    let [x, y] = shape.first_side_point(offset);
    plan.push(
        "Cavity bottom fillet",
        "solid.fillet",
        json!({"edges": [[x, y, floor]], "body": cavity, "radius": format!("{} mm", super::dim::format_number(radius)), "tangent_chain": true, "name": format!("{prefix} Cavity bottom fillet")}),
    );
    if input.has_lip && input.lip_type == LipType::Full {
        let lip_input = shape_lip_input(prefix, input, shape, top);
        if let Some(support) = lip_support(plan, &lip_input, floor) {
            plan.push("Lip support from cavity cut", "solid.combine", json!({"target": cavity, "tools": [support], "operation": "cut", "name": format!("{prefix} Lip support from cavity cut")}));
        }
    }
    plan.push("Cavity cut", "solid.combine", json!({"target": body, "tools": [cavity], "operation": "cut", "name": format!("{prefix} Cavity cut")}));
}

/// A lip input for the parts of a shaped bin's lip made apart from the lip (its support).
fn shape_lip_input<'a>(prefix: &'a str, input: &BinInput, shape: &'a ShapeOutline, top: &'a Dim) -> LipInput<'a> {
    LipInput {
        scope: prefix, lip_type: input.lip_type, has_notches: false, cell_width: &shape.unit_width, cell_length: &shape.unit_length,
        columns: 0.0, rows: 0.0, grid_width: &shape.unit_width, grid_length: &shape.unit_length, width: &shape.unit_width, length: &shape.unit_length,
        top, xy_clearance: input.xy_clearance, corner_radius: BIN_CORNER_FILLET_RADIUS - input.xy_clearance, wall_thickness: input.wall_thickness,
        is_trimmed: input.is_lip_top_trimmed, bottom_chamfer: false, has_scoop: false, shape: Some(shape),
    }
}

/// `existing` is the names of the design's parameters, from `parameters.list`.
pub fn plan_bin(input: &BinInput, existing: &[String]) -> BinPlan {
    // A solid bin filled part way is built as a hollow one, so its pockets come from the input as given.
    let given = input;
    let built = input.as_built();
    let input = &built;
    let creases = input.crease_sides();
    let prefix = next_free_prefix(BIN_BASE_NAME, &BIN_OWN_NAMES, existing);
    let height = input.generate_body.then_some((input.bin_height, input.height_unit));
    let labels = label_parameters(input);
    let (parameters, dims) = bin_parameters(&prefix, input.base_width, input.base_length, (input.bin_width, input.bin_length), height, &labels);
    let mut plan = Plan::default();
    parameters.add_to(&mut plan);
    plan.anchor = Some(dims.base_width.expression.clone());
    // Under the design root, not under whatever component is active.
    // The component is named for the bin's size; the body keeps Fusion's name.
    let component = component_name(input);
    // The bodies of labels that are bodies of their own.
    let mut label_bodies: Vec<serde_json::Value> = vec![];
    plan.push("component", "component.create", json!({"name": component, "parent": 0}));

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
        counts: input.follows_size().then(|| (dims.width_u.clone(), dims.length_u.clone())),
    };

    let clearance = Dim::length(input.xy_clearance * 2.0);
    let size_x = &grid.span_x() - &clearance;
    let size_y = &grid.span_y() - &clearance;
    // The body reaches past the feet over a baseplate's padding: it is built from the origin, the
    // feet moved in by the left and front overhang, and the whole bin moved back at the end.
    let over = input.overhang;
    let grow = |size: &Dim, a: f64, b: f64| if a + b > 0.0 { size + &Dim::length(a + b) } else { size.clone() };
    let body_x = grow(&size_x, over.left, over.right);
    let body_y = grow(&size_y, over.front, over.back);
    let corner_radius = BIN_CORNER_FILLET_RADIUS - input.xy_clearance;

    // A shaped bin: its outline on a grid of half cells when the grid or a size has halves.
    let shape = input.shape_outline_cells().map(|cells| {
        let div = input.outline_divisions();
        let per_foot = div / per_unit as i64;
        let unit = |base: &Dim| if div == 1 { base.clone() } else { base / div as f64 };
        let (feet_x, feet_y) = (input.bin_width * per_unit, input.bin_length * per_unit);
        ShapeOutline::new(cells, unit(&dims.base_width), unit(&dims.base_length), input.xy_clearance, (foot_lines(feet_x, per_foot), foot_lines(feet_y, per_foot)))
    });
    let mut feet = vec![];
    if input.generate_base {
        feet = foot_grid(&mut plan, &grid);
        // The outer feet reach a clearance past the outline. The body is built inside it, so only
        // the feet are trimmed, before the join, which is far cheaper than trimming the whole bin.
        // A shaped bin is built over the whole grid and trimmed to its shape once joined.
        if shape.is_none() {
            cut_outside_rounded_rectangle(&mut plan, &prefix, "Outer clearance trim", &size_x, &size_y, corner_radius, feet.clone());
        }
        if over.left > 0.0 || over.front > 0.0 {
            let mm = |v: f64| format!("{} mm", format_number(v));
            plan.push("feet under overhang", "solid.move", json!({"bodies": flatten_targets(feet.clone()), "translate": [mm(over.left), mm(over.front), "0 mm"], "name": format!("{prefix} Feet under overhang")}));
        }
    }
    let mut bin_body = None;
    let mut body_top: Option<Dim> = None;
    // For a shelled bin: its lip, to join after the shell, and its body top.
    let mut shell_after: Option<(Option<serde_json::Value>, Dim)> = None;
    if let (true, Some(height_u), Some(height_unit)) = (input.generate_body, &dims.height_u, &dims.height_unit) {
        let body = body_block(&mut plan, &BodyInput {
            scope: &prefix,
            // A body without feet keeps the name of the body alone, as in Fusion.
            name: if input.generate_base { bin_name(input) } else { "Bin body".into() },
            width: body_x.clone(),
            length: body_y.clone(),
            height_u,
            height_unit,
            corner_radius,
        });
        let top = body_top_height(height_u, height_unit);
        body_top = Some(top.clone());
        let is_solid = input.bin_type == BinType::Solid;
        let is_shelled = input.bin_type == BinType::Shelled;
        let grid_width = grid.span_x();
        let grid_length = grid.span_y();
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
            width: &body_x,
            length: &body_y,
            top: &top,
            xy_clearance: input.xy_clearance,
            corner_radius,
            wall_thickness: input.wall_thickness,
            is_trimmed: input.is_lip_top_trimmed,
            bottom_chamfer: has_lip_bottom_chamfer(input.lip_type, is_solid, input.wall_thickness),
            has_scoop: input.has_scoop,
            shape: shape.as_ref(),
        };
        let mut lip_body = None;
        let mut merges = vec![];
        if input.has_lip {
            lip_body = Some(lip(&mut plan, &lip_input));
            // A shaped bin's support is taken out of its cavity instead, see below.
            if input.lip_type == LipType::Full && input.bin_type == BinType::Hollow && shape.is_none() {
                merges.extend(lip_support(&mut plan, &lip_input, single_cavity_floor(input, &top)));
            }
        }
        let mut spots = vec![];
        let mut hollows = vec![];
        if input.bin_type == BinType::Hollow && shape.is_none() {
            let (cuts, label_spots, hollow_cuts) = compartment_cavities(&mut plan, &prefix, input, &grid, &body_x, &body_y, &top, corner_radius);
            plan.push("cavities cut", "solid.combine", json!({"target": body, "tools": flatten_targets(cuts), "operation": "cut", "name": format!("{prefix} Bin body cutouts cut")}));
            spots = label_spots;
            hollows = hollow_cuts;
        }
        // A shelled bin is shelled once its feet and pockets are in; its lip joins after that.
        if !is_shelled {
            let mut tools: Vec<serde_json::Value> = lip_body.iter().cloned().collect();
            tools.append(&mut merges);
            if !tools.is_empty() {
                plan.push("lip join", "solid.combine", json!({"target": body, "tools": flatten_targets(tools), "operation": "join", "name": format!("{prefix} Bin body lip join")}));
            }
        }
        // Hollow tabs are cut once joined, so the walls behind them close the hollows.
        if !hollows.is_empty() {
            plan.push("tab hollows cut", "solid.combine", json!({"target": body, "tools": flatten_targets(hollows), "operation": "cut", "name": format!("{prefix} Label tab hollows cut")}));
        }
        // Every compartment gets its own label, also where the tabs come from a pattern.
        if input.has_tab && input.bin_type == BinType::Hollow {
            let compartment_labels = input.compartment_labels();
            let label_top = &top - &Dim::length(input.tab_top_clearance());
            let single = spots.len() == 1;
            let names: Vec<(String, Option<String>, Option<&'static super::icons::Icon>)> = compartment_labels
                .iter()
                .enumerate()
                .map(|(i, (text, icon))| {
                    let name = if single { "Label".to_string() } else { format!("Compartment {} label", i + 1) };
                    (name, (!text.trim().is_empty()).then(|| format!("{prefix}_{}", label_parameter_name(i, single))), *icon)
                })
                .collect();
            let mut inputs = vec![];
            for ((min_x, max_x, back_y, depth), (name, parameter, icon)) in spots.iter().zip(&names) {
                let icon = *icon;
                if parameter.is_none() && icon.is_none() {
                    continue;
                }
                inputs.push(LabelInput {
                    scope: &prefix,
                    name,
                    text_parameter: parameter.as_deref(),
                    icon,
                    style: input.label_style,
                    bold: input.is_label_bold,
                    font: &input.label_font,
                    text_size: input.label_text_size,
                    min_x,
                    max_x,
                    back_y,
                    top: &label_top,
                    // The tab is trimmed to its compartment, so a label on a shallow one is too.
                    tab_width: input.tab_width.min(*depth),
                    tilt: input.tab_top_angle,
                    body: &body,
                });
            }
            if input.label_style == LabelStyle::Outline {
                outline_labels(&mut plan, &prefix, &inputs, &body);
            } else {
                for label_input in &inputs {
                    label_bodies.extend(label(&mut plan, label_input));
                }
                // A bin's label bodies, letters and icons, become one body.
                if let Some(first) = label_bodies.first().map(first_body) {
                    plan.push_computed("label join", "solid.combine", json!({"bodies": flatten_targets(label_bodies.clone()), "name": format!("{prefix} Label join")}), join_pieces);
                    plan.push("label rename", "body.rename", json!({"bodies": [first], "name": "Bin label"}));
                    label_bodies = vec![reply_ref("label rename", "/name")];
                }
            }
        }
        if is_shelled {
            shell_after = Some((lip_body.clone(), top.clone()));
        }
        if input.generate_base {
            plan.push(
                "body and feet join",
                "solid.combine",
                json!({"target": body, "tools": flatten_targets(feet.clone()), "operation": "join", "name": format!("{prefix} Bin body and feet join")}),
            );
        }
        if let Some(shape) = &shape {
            // The body is built over the whole grid; the outline trims it down to the shape. A
            // shelled bin's lip joins after the shell, so it is trimmed with the body.
            let mut targets = vec![body.clone()];
            if is_shelled {
                targets.extend(lip_body.iter().cloned());
            }
            shape.trim(&mut plan, &prefix, "Outer clearance trim", json!(targets));
        }
        bin_body = Some(body);
    } else if let (Some(shape), true) = (&shape, input.generate_base) {
        shape.trim(&mut plan, &prefix, "Outer clearance trim", flatten_targets(feet.clone()));
    }
    // A shelled bin needs them: its shell keeps a wall around them.
    // Not under an overhanging body, whose walls are off the grid lines on its wide sides.
    let pockets = input.generate_base && !over.any() && !(input.is_preview && input.bin_type != BinType::Shelled);
    if let (true, Some(body), Some(shape)) = (pockets, &bin_body, &shape) {
        // Shaped bins need them at the inner corners too.
        cut_shape_wall_junction_pockets(&mut plan, &PocketInput {
            scope: &prefix,
            cell_width: &grid.cell_width,
            cell_length: &grid.cell_length,
            columns: grid.columns,
            rows: grid.rows,
            xy_clearance: input.xy_clearance,
            corner_radius: BIN_CORNER_FILLET_RADIUS,
            name: "Wall junction pocket",
            grow: 0.0,
            counts: None,
        }, shape, body);
    } else if let (true, Some(body)) = (pockets, &bin_body) {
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
            counts: grid.counts.as_ref().map(|(x, y)| (x, y)),
        }, body);
    }
    if let (Some(shape), Some(body), Some(top), true) = (&shape, &bin_body, &body_top, input.bin_type == BinType::Hollow) {
        shape_cavity(&mut plan, &prefix, input, shape, top, body);
    }
    let fold_input = body_top.as_ref().map(|top| FoldInput {
        scope: &prefix,
        unit_width: &grid.cell_width,
        unit_length: &grid.cell_length,
        xy_clearance: input.xy_clearance,
        wall_thickness: input.wall_thickness,
        depth: input.crease_depth,
        top,
        counts: grid.counts.as_ref().map(|(x, y)| (x, y, input.crease_max_panel_length)),
    });
    // Folded before a shell, as in Fusion, so the shell follows the dents. The plugin's shell is
    // built from pieces and cannot follow them, so a shelled bin is folded after it instead.
    // Not on an overhanging body either: its walls are off the grid lines the creases follow.
    if let (false, Some(folds), Some(body), false) = (creases.is_empty() || over.any(), &fold_input, &bin_body, input.bin_type == BinType::Shelled) {
        crease_walls(&mut plan, folds, &creases, body);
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
            shape: shape.as_ref(),
        }, body);
        if let Some(lip) = lip_body {
            let lip_input = LipInput {
                scope: &prefix, lip_type: input.lip_type, has_notches: false, cell_width: &grid.cell_width, cell_length: &grid.cell_length,
                columns: grid.columns, rows: grid.rows, grid_width: &(&grid.cell_width * grid.columns), grid_length: &(&grid.cell_length * grid.rows),
                width: &size_x, length: &size_y, top: &top, xy_clearance: input.xy_clearance, corner_radius,
                wall_thickness: input.wall_thickness, is_trimmed: input.is_lip_top_trimmed, bottom_chamfer: false, has_scoop: false,
                shape: shape.as_ref(),
            };
            let mut tools = vec![lip];
            if input.lip_type == LipType::Full {
                // The shell has the wall thickness for a floor.
                tools.extend(lip_support(&mut plan, &lip_input, input.wall_thickness));
            }
            plan.push("shell and lip join", "solid.combine", json!({"target": body, "tools": tools, "operation": "join", "name": format!("{prefix} Shell and lip join")}));
        }
        if let (false, Some(folds)) = (creases.is_empty(), &fold_input) {
            crease_walls(&mut plan, folds, &creases, body);
        }
    }
    if let (true, Some(body), Some(top)) = (given.holder_pocket().is_some(), &bin_body, &body_top) {
        super::holder::cut_pockets(&mut plan, &prefix, given, top, body);
    }
    let mut moved = match bin_body {
        Some(body) if input.generate_base => {
            // An extrude whose body name is taken calls the body "Body1"; a rename gives "name (2)".
            // The list form gives a taken name a number; the single form refuses it.
            plan.push("body rename", "body.rename", json!({"bodies": [body], "name": bin_name(input)}));
            vec![reply_ref("body rename", "/name")]
        }
        Some(body) => vec![body],
        None => feet,
    };
    // Label bodies of their own go where the bin goes.
    moved.extend(label_bodies);
    // The lid beside the bin, one bin width along X; it goes where the bin goes.
    let lid_body = lid(&mut plan, &LidInput {
        scope: &prefix,
        lid_type: input.lid_type,
        name: &bin_name(input).replacen("Gridfinity bin", "Gridfinity lid", 1),
        cell_width: &grid.cell_width,
        cell_length: &grid.cell_length,
        columns: grid.columns,
        rows: grid.rows,
        xy_clearance: input.xy_clearance,
        fit: input.lid_fit,
    });
    let lid_shift = &grid.cell_width * grid.columns;
    if let Some(body) = &lid_body {
        plan.push("lid beside", "solid.move", json!({"bodies": [body], "translate": [lid_shift.length_expr(), "0 mm", "0 mm"], "name": format!("{prefix} Lid beside")}));
        moved.push(body.clone());
    }
    // Last, so the bin is built where its parameters put it and only then moved as a whole.
    let mut spot = None;
    let translate = match input.placement {
        Placement::CenterOnOrigin => Some([&size_x * -0.5, &size_y * -0.5]),
        Placement::FreeSpot => {
            // With a lid, the spot takes both, the lid one bin width along X; and the overhang.
            let extent = [-over.left, -over.front, size_x.value + over.right + if lid_body.is_some() { lid_shift.value } else { 0.0 }, size_y.value + over.back];
            let (x, y) = input.spot.unwrap_or_else(|| find_placement(extent, &input.occupied, input.base_width, input.base_length));
            spot = Some((x, y));
            ((x, y) != (0, 0)).then(|| [&dims.base_width * x as f64, &dims.base_length * y as f64])
        }
    };
    // The move puts the feet where the placement says, the overhang back off the origin.
    let back = |at: Option<&Dim>, by: f64| match (at, by > 0.0) {
        (Some(at), true) => Some(at - &Dim::length(by)),
        (Some(at), false) => Some(at.clone()),
        (None, true) => Some(Dim::length(-by)),
        (None, false) => None,
    };
    let (move_x, move_y) = (back(translate.as_ref().map(|t| &t[0]), over.left), back(translate.as_ref().map(|t| &t[1]), over.front));
    if move_x.is_some() || move_y.is_some() {
        let zero = Dim::length(0.0);
        let (x, y) = (move_x.unwrap_or(zero.clone()), move_y.unwrap_or(zero));
        plan.push("placement", "solid.move", json!({"bodies": flatten_targets(moved), "translate": [x.length_expr(), y.length_expr(), "0 mm"], "name": format!("{prefix} Bin placement")}));
    }
    // After the placement, which the points take in: they do not follow body moves.
    if input.generate_base && input.has_joint_origins && !input.is_preview {
        let mut centers = joint_centers(&foot_spans(grid.columns), &foot_spans(grid.rows), &grid.cell_width, &grid.cell_length, input.xy_clearance, translate.as_ref());
        if let Some(feet) = input.shape_feet() {
            centers.retain(|(c, r, _, _)| feet.contains(&(*c as i64, *r as i64)));
        }
        joint_origins(&mut plan, &prefix, "Foot joint origin", &centers);
    }
    // The run's features in one folder of the history, named like the component.
    plan.group_features(&component);
    plan.push("activate root", "component.activate", json!({"component": 0}));
    plan.push("view fit", "view.fit", json!({}));
    BinPlan { prefix, plan, spot }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    #[test]
    fn a_bin_starts_with_its_parameters_and_component() {
        let bin = plan_bin(&BinInput::default(), &[]);
        assert_eq!(bin.prefix, "gf_bin_1");
        assert_eq!(bin.plan.commands()[..7], ["parameters.add", "parameters.add", "parameters.add", "parameters.add", "parameters.add", "parameters.add", "component.create"]);
    }

    #[test]
    fn a_preview_leaves_out_the_wall_junction_pockets_except_on_a_shelled_bin() {
        let has_pockets = |params: Value, preview: bool| {
            let input = BinInput { is_preview: preview, ..BinInput::parse(&params).unwrap() };
            plan_bin(&input, &[]).plan.steps.iter().any(|s| s.name == "pockets cut")
        };
        assert!(has_pockets(json!({}), false));
        assert!(!has_pockets(json!({}), true));
        assert!(has_pockets(json!({"binType": "Shelled", "wallThickness": 1.2}), true));
    }

    #[test]
    fn a_label_on_a_shallow_compartment_stays_on_its_trimmed_tab() {
        // One base long in three rows: each row is 12.23 mm deep, less than the 13 mm tab.
        let input = BinInput::parse(&json!({"binLength": 1, "compartmentsY": 3, "hasTab": true, "labelText": "A;B;C"})).unwrap();
        let plan = plan_bin(&input, &[]).plan;
        let split = plan.steps.iter().find(|s| s.name == "labels split 1").unwrap();
        let rows = [(1.2, 13.433333), (14.633333, 26.866667), (28.066667, 40.3)];
        let ys: Vec<f64> = split.args["faces"].as_array().unwrap().iter().map(|f| f[1].as_f64().unwrap()).collect();
        assert_eq!(ys.len(), 3);
        for (y, (front, back)) in ys.iter().zip(rows) {
            assert!(*y > front && *y < back, "the split pick at y {y} is off its row from {front} to {back}");
        }
    }

    #[test]
    fn the_component_is_named_with_the_outside_size() {
        let name = |params: Value| component_name(&BinInput::parse(&params).unwrap());
        // 2 wide, 3 long, 5 units: the feet, the body to 30 mm and the lip.
        assert_eq!(name(json!({})), "Bin 3x2x5 (125.5 x 83.5 x 38.8 mm)");
        assert_eq!(name(json!({"binWidth": 1, "binLength": 1, "binHeight": 3, "hasLip": false})), "Bin 1x1x3 (41.5 x 41.5 x 21 mm)");
        assert_eq!(name(json!({"binWidth": 2, "binLength": 1, "generateBody": false})), "Bin 1x2x5 (41.5 x 83.5 x 5 mm)");
    }

    #[test]
    fn the_outside_size_is_the_bounding_box_of_every_bin_case() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../gridfinity-generator/tests");
        let mut checked = 0;
        for entry in std::fs::read_dir(dir).unwrap() {
            let case: Value = serde_json::from_str(&std::fs::read_to_string(entry.unwrap().path()).unwrap()).unwrap();
            let bodies = &case["expect"]["model"]["bodies"];
            if case["entry"] != "bin" || bodies.as_array().is_none_or(|b| b.len() != 1) {
                continue;
            }
            let input = BinInput::parse(&case["params"]).unwrap();
            let (l, w, h) = outside_size(&input);
            let (min, max) = (&bodies[0]["bbox"]["min"], &bodies[0]["bbox"]["max"]);
            let size = |i: usize| max[i].as_f64().unwrap() - min[i].as_f64().unwrap();
            for (axis, want, got) in [("y", size(1), l), ("x", size(0), w), ("z", size(2), h)] {
                assert!((want - got).abs() < 1e-3, "{}: {axis} is {want}, outside_size says {got}", case["description"]);
            }
            checked += 1;
        }
        assert!(checked > 40, "only {checked} cases checked");
    }

    #[test]
    fn a_second_bin_takes_the_next_prefix() {
        let bin = plan_bin(&BinInput::default(), &["gf_bin_1_base_width".to_string()]);
        assert_eq!(bin.prefix, "gf_bin_2");
        assert_eq!(bin.plan.steps[2].args["name"], "gf_bin_2_width_u");
        assert_eq!(bin.plan.steps[4].args["name"], "gf_bin_2_height_u");
    }

    #[test]
    fn a_base_only_bin_is_feet_trimmed_to_the_outline() {
        let input = BinInput::parse(&json!({"binWidth": 2, "binLength": 1, "generateBody": false})).unwrap();
        let bin = plan_bin(&input, &[]);
        assert_eq!(bin.plan.commands().iter().filter(|c| **c == "parameters.add").count(), 4);
        let trim = bin.plan.steps.iter().find(|s| s.name == "Outer clearance trim outline").unwrap();
        assert_eq!(trim.args["p1"], json!(["(gf_bin_1_base_width * 2) - 0.5 mm", "(gf_bin_1_base_length * 1) - 0.5 mm"]));
        assert_eq!(trim.args["radius"], "3.75 mm");
        assert_eq!(bin.plan.commands()[bin.plan.steps.len() - 2..], ["component.activate", "view.fit"]);
        assert_eq!(bin.plan.steps[4].args["parent"], 0);
    }

    #[test]
    fn a_bin_with_base_and_body_trims_the_feet_then_joins_them() {
        let input = BinInput::parse(&json!({"binWidth": 1, "binLength": 1, "binHeight": 2, "binType": "Solid", "hasLip": false})).unwrap();
        let bin = plan_bin(&input, &[]);
        let position = |name: &str| bin.plan.steps.iter().position(|s| s.name == name).unwrap();
        let join = &bin.plan.steps[position("body and feet join")];
        assert_eq!(join.args["target"], reply_ref("body", "/created_bodies/0"));
        let trim = &bin.plan.steps[position("Outer clearance trim")];
        assert_eq!(trim.args["targets"], join.args["tools"]);
        assert!(position("Outer clearance trim") < position("body and feet join"));
        assert_eq!(bin.plan.commands()[bin.plan.steps.len() - 4..], ["body.rename", "timeline.group", "component.activate", "view.fit"]);
    }

    #[test]
    fn a_bin_in_whole_bases_follows_its_size_parameters() {
        let plan_of = |extra: serde_json::Value| {
            let mut params = json!({"binWidth": 2, "binLength": 3, "binHeight": 10});
            params.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
            plan_bin(&BinInput::parse(&params).unwrap(), &[]).plan
        };
        let plan = plan_of(json!({}));
        let step = |name: &str| plan.steps.iter().find(|s| s.name == name).unwrap_or_else(|| panic!("no step {name}")).clone();
        // The feet: one pattern of the first foot, joined, counted by the parameters.
        let feet = step("Foot pattern");
        assert_eq!((feet.args["count1"].clone(), feet.args["count2"].clone(), feet.args["join"].clone()), (json!("gf_bin_1_width_u"), json!("gf_bin_1_length_u"), json!(true)));
        assert_eq!(step("Outer clearance trim outline").args["p1"], json!(["(gf_bin_1_base_width * gf_bin_1_width_u) - 0.5 mm", "(gf_bin_1_base_length * gf_bin_1_length_u) - 0.5 mm"]));
        // The pockets: a row per wall, the far wall a copy.
        assert_eq!(step("Wall junction pocket front row").args["count1"], "gf_bin_1_width_u - 1");
        assert_eq!(step("Wall junction pocket left opposite").args["translate"][0], "gf_bin_1_base_width * gf_bin_1_width_u");
        // The creases: as many panels as the wall needs at its new length.
        let folds: Vec<_> = plan.steps.iter().filter(|s| s.name.starts_with("Wall crease") && s.name.ends_with("pattern")).collect();
        assert!(!folds.is_empty());
        assert!(folds.iter().all(|s| s.args["join"] == true && s.args["count1"].as_str().is_some_and(|c| c.starts_with("ceil("))));
        // Options laid out for one size keep it fixed.
        for extra in [json!({"isHalfGrid": true}), json!({"binWidth": 1.5}), json!({"hasCustomShape": true, "shapeCells": "#./##"}), json!({"lidType": "Flat"}), json!({"hasLipNotches": true}), json!({"hasJointOrigins": true}), json!({"binType": "Shelled"}), json!({"hasOverhang": true, "overhangRight": 10})] {
            let input = BinInput::parse(&{
                let mut params = json!({"binWidth": 2, "binLength": 3, "binHeight": 10});
                params.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
                params
            });
            let Ok(input) = input else { continue };
            assert!(!input.follows_size(), "{extra} follows");
            let plan = plan_bin(&input, &[]).plan;
            assert!(plan.steps.iter().all(|s| s.args["count1"] != "gf_bin_1_width_u"), "{extra} patterns by the parameter");
        }
    }

    #[test]
    fn a_bin_goes_to_the_free_spot_nearest_the_origin() {
        let place = |occupied: Vec<[f64; 4]>, extra: serde_json::Value| {
            let mut params = json!({"binWidth": 2, "binLength": 3});
            params.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
            let input = BinInput { occupied, ..BinInput::parse(&params).unwrap() };
            plan_bin(&input, &[]).plan.steps.into_iter().find(|s| s.name == "placement")
        };
        // The first bin stays where it is built.
        assert!(place(vec![], json!({})).is_none());
        // A second one goes beside the first, the renamed bin moved as a whole.
        let step = place(vec![[0.0, 0.0, 83.5, 125.5]], json!({})).unwrap();
        assert_eq!(step.args["translate"], json!(["gf_bin_1_base_width * 2", "gf_bin_1_base_length * 0", "0 mm"]));
        assert_eq!(step.args["bodies"], json!([reply_ref("body rename", "/name")]));
        // Centred on the origin, wherever the other bins are, and kept there as its size changes.
        let step = place(vec![[0.0, 0.0, 83.5, 125.5]], json!({"placement": "Center on origin"})).unwrap();
        assert_eq!(step.args["translate"], json!(["((gf_bin_1_base_width * gf_bin_1_width_u) - 0.5 mm) * -0.5", "((gf_bin_1_base_length * gf_bin_1_length_u) - 0.5 mm) * -0.5", "0 mm"]));
        // Feet alone move as they are.
        let step = place(vec![[0.0, 0.0, 83.5, 125.5]], json!({"generateBody": false})).unwrap();
        assert_eq!(step.args["bodies"][0], reply_ref("Foot top section", "/created_bodies/0"));
    }

    #[test]
    fn label_bodies_of_their_own_move_with_the_bin_and_lower_the_tab() {
        let params = json!({"binWidth": 2, "binLength": 3, "hasTab": true, "labelText": "A", "labelStyle": "Raised body"});
        let input = BinInput { occupied: vec![[0.0, 0.0, 83.5, 125.5]], ..BinInput::parse(&params).unwrap() };
        let plan = plan_bin(&input, &[]).plan;
        let placement = plan.steps.iter().find(|s| s.name == "placement").unwrap();
        assert_eq!(placement.args["bodies"], json!([reply_ref("body rename", "/name"), reply_ref("label rename", "/name")]));
        let join = plan.steps.iter().find(|s| s.name == "label join").unwrap();
        assert_eq!(join.args["bodies"], json!([{"$splice": reply_ref("Label extrude 1", "/created_bodies")}]));
        let parse = |style: &str| BinInput::parse(&json!({"labelStyle": style})).unwrap().tab_top_clearance();
        assert_eq!(parse("Raised body"), parse("Embossed"));
        assert_eq!(parse("Inlaid body"), parse("Engraved"));
    }

    #[test]
    fn a_lid_goes_beside_the_bin_and_the_spot_takes_both() {
        let params = json!({"binWidth": 2, "binLength": 1, "lidType": "Flat"});
        // A bin of 2 by 1 already at the origin: bin and lid, 4 cells along X, go above it.
        let input = BinInput { occupied: vec![[0.0, 0.0, 83.5, 41.5]], ..BinInput::parse(&params).unwrap() };
        let bin = plan_bin(&input, &[]);
        assert_eq!(bin.spot, Some((0, 1)));
        let beside = bin.plan.steps.iter().find(|s| s.name == "lid beside").unwrap();
        assert_eq!(beside.args["translate"][0], "gf_bin_1_base_width * 2");
        let placement = bin.plan.steps.iter().find(|s| s.name == "placement").unwrap();
        assert_eq!(placement.args["bodies"], json!([reply_ref("body rename", "/name"), reply_ref("lid rename", "/name")]));
        let rename = bin.plan.steps.iter().find(|s| s.name == "lid rename").unwrap();
        assert_eq!(rename.args["name"], "Gridfinity lid 1x2x5");
    }

    #[test]
    fn a_lid_needs_a_lip_and_a_rectangular_bin() {
        let refused = |params: serde_json::Value| match BinInput::parse(&params) {
            Err(crate::plan::PlanError::InvalidInput { field, reason }) => format!("{field}: {reason}"),
            other => format!("{other:?}"),
        };
        assert_eq!(refused(json!({"lidType": "Flat", "hasLip": false})), "lidType: a lid sits on the lip: turn on the lip");
        assert_eq!(refused(json!({"lidType": "Flat", "binWidth": 2, "binLength": 2, "hasCustomShape": true, "shapeCells": "#./##"})), "lidType: a lid needs a rectangular bin");
        assert_eq!(refused(json!({"lidType": "Stackable", "binWidth": 1.5})), "lidType: a stackable lid needs a bin of whole bases");
        assert!(BinInput::parse(&json!({"lidType": "Flat", "binWidth": 1.5})).is_ok());
    }

    #[test]
    fn an_overhanging_body_is_built_wide_and_moved_back_onto_the_feet() {
        let params = json!({"binWidth": 2, "binLength": 1, "hasOverhang": true, "overhangLeft": 10, "overhangBack": 7.5});
        let input = BinInput::parse(&params).unwrap();
        let bin = plan_bin(&input, &[]);
        let step = |name: &str| bin.plan.steps.iter().find(|s| s.name == name).unwrap_or_else(|| panic!("no {name}"));
        // The feet move in by the left overhang, the body is that much wider and 7.5 mm longer.
        assert_eq!(step("feet under overhang").args["translate"], json!(["10 mm", "0 mm", "0 mm"]));
        assert_eq!(step("body outline").args["p1"], json!(["((gf_bin_1_base_width * 2) - 0.5 mm) + 10 mm", "((gf_bin_1_base_length * 1) - 0.5 mm) + 7.5 mm"]));
        // The first bin stays on its spot: the move only takes the overhang back off the origin.
        assert_eq!(step("placement").args["translate"], json!(["-10 mm", "0 mm", "0 mm"]));
        assert!(bin.plan.steps.iter().all(|s| !s.name.starts_with("Wall junction pocket")));
        // Creases are on by default, and left out.
        assert!(input.has_creases && bin.plan.steps.iter().all(|s| !s.name.contains("rease")));
        assert_eq!(outside_size(&input), (49.0, 93.5, 26.8 + 7.0 + 5.0));
        // A second one keeps clear of the overhang: the 10 mm on the left takes a cell.
        let next = plan_bin(&BinInput { occupied: vec![[0.0, 0.0, 83.5, 41.5]], ..input }, &[]);
        assert_eq!(next.spot, Some((0, 1)));
    }

    #[test]
    fn an_overhang_refuses_what_follows_the_grid_lines() {
        let field = |extra: serde_json::Value| {
            let mut params = json!({"binWidth": 2, "binLength": 2, "hasOverhang": true, "overhangRight": 5});
            params.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
            match BinInput::parse(&params) {
                Err(crate::plan::PlanError::InvalidInput { field, .. }) => field,
                other => format!("{other:?}"),
            }
        };
        assert_eq!(field(json!({"lidType": "Flat"})), "lidType");
        assert_eq!(field(json!({"hasLipNotches": true})), "hasLipNotches");
        assert_eq!(field(json!({"binType": "Shelled"})), "binType");
        assert_eq!(field(json!({"hasCustomShape": true, "shapeCells": "#./##"})), "hasOverhang");
        assert_eq!(field(json!({"overhangRight": 43})), "overhangRight");
        // Off, the sides are ignored.
        assert_eq!(BinInput::parse(&json!({"overhangRight": 5})).unwrap().overhang, crate::plan::input::Overhang::default());
    }

    #[test]
    fn a_bin_built_again_keeps_its_spot_and_reports_it() {
        let input = |spot| BinInput { occupied: vec![[0.0, 0.0, 83.5, 125.5]], spot, ..BinInput::parse(&json!({"binWidth": 2, "binLength": 3})).unwrap() };
        assert_eq!(plan_bin(&input(None), &[]).spot, Some((2, 0)));
        let bin = plan_bin(&input(Some((0, 0))), &[]);
        assert_eq!(bin.spot, Some((0, 0)));
        assert!(bin.plan.steps.iter().all(|s| s.name != "placement"));
        let centred = BinInput { placement: crate::plan::input::Placement::CenterOnOrigin, ..input(Some((4, 4))) };
        assert_eq!(plan_bin(&centred, &[]).spot, None);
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
        assert_eq!(pattern.args["spacing1"], "gf_bin_1_base_width / 2");
        assert_eq!(pattern.args["count1"], 2);
    }
}
