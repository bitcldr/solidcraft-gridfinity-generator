//! Bin feet (port of `baseGenerator.createSingleGridfinityBaseBody` and `createFootGrid`).
//!
//! Fusion extrudes a rounded rectangle down, fillets its corners and chamfers it. SolidCraft
//! builds the same profile with three extrudes: 2.4 mm tapered 45° inward, 1.8 mm straight, and
//! 0.8 mm tapered 45° inward. Each foot starts a clearance before its grid cell, so neighbouring
//! feet touch; the outer clearance trim cuts the outside back to the bin's outline.

use super::consts::{BIN_BASE_BOTTOM_SECTION_HEIGHT, BIN_BASE_MID_SECTION_HEIGHT, BIN_BASE_TOP_SECTION_HEIGHT, BIN_CORNER_FILLET_RADIUS};
use super::dim::{Dim, format_number, pick};
use super::grid::split_half;
use super::{Plan, reply_ref};
use serde_json::{Value, json};

/// The grid the feet stand on.
pub struct FootGrid {
    /// Put before every feature and sketch name: SolidCraft names are unique in the design, so
    /// each bin's features carry its parameter prefix ("gf_bin_1 Foot sketch").
    pub scope: String,
    /// Foot size and spacing along X and Y (the base unit, or half of it on a half grid).
    pub cell_width: Dim,
    pub cell_length: Dim,
    pub xy_clearance: f64,
    /// Grid cells along X and Y, whole or ending in a half.
    pub columns: f64,
    pub rows: f64,
    /// Holes in every whole foot; half feet have no room for them.
    pub holes: Option<super::holes::Holes>,
    /// The size in cells as expressions of the bin's size parameters, when the bin follows them
    /// (see `BinInput::follows_size`); `None` keeps the plain `columns` and `rows`.
    pub counts: Option<(Dim, Dim)>,
}

impl FootGrid {
    /// The width of the grid along X: its cells times the cell width.
    pub fn span_x(&self) -> Dim {
        match &self.counts {
            Some((x, _)) => &self.cell_width * x,
            None => &self.cell_width * self.columns,
        }
    }

    /// The length of the grid along Y.
    pub fn span_y(&self) -> Dim {
        match &self.counts {
            Some((_, y)) => &self.cell_length * y,
            None => &self.cell_length * self.rows,
        }
    }
}

/// One foot-shaped body: a rounded rectangle at `z_top`, 2.4 mm tapered 45° inward going down,
/// then straight, and with `bottom_chamfer` the last 0.8 mm tapered 45° inward again. Bin feet
/// use it, and so does the lip socket, the shape of the feet of a bin stacked on top.
pub struct FootShape<'a> {
    pub scope: &'a str,
    pub name: &'a str,
    pub x: &'a Dim,
    pub y: &'a Dim,
    pub width: &'a Dim,
    pub length: &'a Dim,
    /// Height of the top face; `None` for the XY plane.
    pub z_top: Option<&'a Dim>,
    pub radius: f64,
    pub bottom_chamfer: bool,
}

/// Adds the steps of a foot-shaped body. Returns a reference to its body name in the reply of
/// its first extrude.
pub fn foot_body(plan: &mut Plan, shape: &FootShape) -> Value {
    let (scope, name) = (shape.scope, shape.name);
    let sketch = format!("{scope} {name} sketch");
    let mut sketch_args = json!({"plane": "XY", "name": sketch});
    if let Some(z) = shape.z_top {
        sketch_args["offset"] = json!(z.length_expr());
    }
    plan.push(format!("{name} sketch"), "sketch.create", sketch_args);
    let x1 = shape.x + shape.width;
    let y1 = shape.y + shape.length;
    plan.push(
        format!("{name} rectangle"),
        "sketch.rectangle.rounded",
        json!({
            "p0": [shape.x.length_expr(), shape.y.length_expr()],
            "p1": [x1.length_expr(), y1.length_expr()],
            "radius": format!("{} mm", format_number(shape.radius)),
        }),
    );
    plan.push(format!("{name} sketch finish"), "sketch.finish", json!({}));
    let center = [(shape.x.value + x1.value) / 2.0, (shape.y.value + y1.value) / 2.0];
    foot_extrudes(plan, scope, name, &sketch, center, shape.z_top.map_or(0.0, |z| z.value), shape.bottom_chamfer)
}

/// A foot-shaped body on a shaped outline: the outline sketched at `z_top`, moved in by `offset`
/// from the cell lines, then the foot's sections.
pub fn shape_foot_body(plan: &mut Plan, scope: &str, name: &str, outline: &super::outline::ShapeOutline, offset: f64, z_top: &Dim, bottom_chamfer: bool) -> Value {
    let sketch = format!("{scope} {name} sketch");
    outline.sketch(plan, name, &sketch, Some(z_top), offset, 0.0);
    foot_extrudes(plan, scope, name, &sketch, outline.inside_point(), z_top.value, bottom_chamfer)
}

/// The sections of a foot from its top sketch: 2.4 mm tapered 45° inward going down, then
/// straight, and with `bottom_chamfer` the last 0.8 mm tapered again. `center` is a point inside
/// the outline, for the face picks.
fn foot_extrudes(plan: &mut Plan, scope: &str, name: &str, sketch: &str, center: [f64; 2], z0: f64, bottom_chamfer: bool) -> Value {
    let top = format!("{name} top section");
    plan.push(
        top.clone(),
        "solid.extrude",
        json!({
            "sketch": sketch, "distance": format!("{} mm", format_number(BIN_BASE_TOP_SECTION_HEIGHT)),
            "direction": "negative", "taper": "-45 deg", "operation": "new", "name": format!("{scope} {top}"), "body_name": name,
        }),
    );
    let body = reply_ref(&top, "/created_bodies/0");
    let [cx, cy] = center;
    let mid_z = z0 - BIN_BASE_TOP_SECTION_HEIGHT;
    let lower = BIN_BASE_MID_SECTION_HEIGHT + BIN_BASE_BOTTOM_SECTION_HEIGHT;
    let straight = if bottom_chamfer { BIN_BASE_MID_SECTION_HEIGHT } else { lower };
    plan.push(
        format!("{name} mid section"),
        "solid.extrude",
        json!({
            "face": pick([cx, cy, mid_z]), "face_body": body, "distance": format!("{} mm", format_number(straight)),
            "operation": "join", "targets": [body], "name": format!("{scope} {name} mid section"),
        }),
    );
    if bottom_chamfer {
        plan.push(
            format!("{name} bottom section"),
            "solid.extrude",
            json!({
                "face": pick([cx, cy, mid_z - straight]), "face_body": body, "distance": format!("{} mm", format_number(BIN_BASE_BOTTOM_SECTION_HEIGHT)),
                "taper": "-45 deg", "operation": "join", "targets": [body], "name": format!("{scope} {name} bottom section"),
            }),
        );
    }
    body
}

fn single_foot(plan: &mut Plan, scope: &str, name: &str, x: &Dim, y: &Dim, width: &Dim, length: &Dim) -> Value {
    foot_body(plan, &FootShape { scope, name, x, y, width, length, z_top: None, radius: BIN_CORNER_FILLET_RADIUS, bottom_chamfer: true })
}

/// Adds a rectangular pattern of `body` when there is more than one copy. Returns references to
/// every resulting body: the source, and the copies (a pattern's `bodies` reply lists every body
/// of the component, so the copies come from `created_bodies`).
fn pattern(plan: &mut Plan, scope: &str, name: &str, body: Value, counts: (u32, u32), spacing: (&Dim, &Dim)) -> Vec<Value> {
    if counts.0 * counts.1 <= 1 {
        return vec![body];
    }
    plan.push(
        name,
        "solid.pattern.rectangular",
        json!({
            "bodies": [body], "dir1": [1, 0, 0], "count1": counts.0, "spacing1": spacing.0.length_expr(),
            "dir2": [0, 1, 0], "count2": counts.1, "spacing2": spacing.1.length_expr(), "name": format!("{scope} {name}"),
        }),
    );
    vec![body, reply_ref(name, "/created_bodies")]
}

/// Adds the feet of a bin `grid.columns` by `grid.rows` cells big. Returns references to the foot
/// bodies; a reference may stand for a list of bodies (a pattern's), see [`flatten_targets`].
pub fn foot_grid(plan: &mut Plan, grid: &FootGrid) -> Vec<Value> {
    if let Some(counts) = &grid.counts {
        return following_feet(plan, grid, counts);
    }
    foot_grid_with(plan, grid, "Foot", &mut |plan, name, x, y, width, length| {
        let foot = single_foot(plan, &grid.scope, name, x, y, width, length);
        if let (true, Some(holes)) = (name == "Foot", &grid.holes) {
            super::holes::foot_holes(plan, &grid.scope, &foot, holes, &grid.cell_width, &grid.cell_length, grid.xy_clearance);
        }
        foot
    })
}

/// The feet of a bin whose size follows its parameters, as one body: the first foot, with its
/// holes and a thin web over its whole cell, patterned with the counts as expressions and joined.
/// Neighbouring feet touch only along an edge; their webs share a face, so the pattern joins them
/// at any count, and the steps after it keep naming one body. The web lies where the bin body
/// goes, so it leaves no trace once the feet join the body.
fn following_feet(plan: &mut Plan, grid: &FootGrid, counts: &(Dim, Dim)) -> Vec<Value> {
    let scope = &grid.scope;
    let clearance = Dim::length(-grid.xy_clearance);
    let (w, l) = (&grid.cell_width, &grid.cell_length);
    let foot = single_foot(plan, scope, "Foot", &clearance, &clearance, w, l);
    if let Some(holes) = &grid.holes {
        super::holes::foot_holes(plan, scope, &foot, holes, w, l, grid.xy_clearance);
    }
    let web = format!("{scope} Foot web sketch");
    plan.push("Foot web sketch", "sketch.create", json!({"plane": "XY", "name": web}));
    plan.push("Foot web outline", "sketch.rectangle.two_point", json!({"p0": [clearance.length_expr(), clearance.length_expr()], "p1": [(&clearance + w).length_expr(), (&clearance + l).length_expr()]}));
    plan.push("Foot web sketch finish", "sketch.finish", json!({}));
    plan.push("Foot web", "solid.extrude", json!({"sketch": web, "distance": format!("{} mm", super::dim::format_number(FOOT_WEB)), "operation": "join", "targets": [foot.clone()], "name": format!("{scope} Foot web")}));
    plan.push(
        "Foot pattern",
        "solid.pattern.rectangular",
        json!({
            "bodies": [foot.clone()], "dir1": [1, 0, 0], "count1": counts.0.number_expr(), "spacing1": w.length_expr(),
            "dir2": [0, 1, 0], "count2": counts.1.number_expr(), "spacing2": l.length_expr(), "join": true, "name": format!("{scope} Foot pattern"),
        }),
    );
    vec![foot]
}

/// How high the web that joins the feet of a following bin reaches into the bin body, in mm.
const FOOT_WEB: f64 = 0.5;

/// One body per foot of the grid, made by `make(plan, name, x, y, width, length)` for the
/// rectangle of a whole foot and of each kind of half foot, and patterned. `base_name` starts the
/// names ("Foot", "Foot half width"...).
pub type MakeFoot<'a> = dyn FnMut(&mut Plan, &str, &Dim, &Dim, &Dim, &Dim) -> Value + 'a;

pub fn foot_grid_with(plan: &mut Plan, grid: &FootGrid, base_name: &str, make: &mut MakeFoot) -> Vec<Value> {
    let (whole_x, has_half_x) = split_half(grid.columns);
    let (whole_y, has_half_y) = split_half(grid.rows);
    let clearance = Dim::length(-grid.xy_clearance);
    let (w, l) = (&grid.cell_width, &grid.cell_length);
    let mut bodies = vec![];
    if whole_x > 0 && whole_y > 0 {
        let foot = make(plan, base_name, &clearance, &clearance, w, l);
        bodies.extend(pattern(plan, &grid.scope, &format!("{base_name} pattern"), foot, (whole_x, whole_y), (w, l)));
    }
    let half_width = w / 2.0;
    let half_length = l / 2.0;
    let half_x = &clearance + &(w * whole_x as f64);
    let half_y = &clearance + &(l * whole_y as f64);
    let halves = [
        (has_half_x, "half width", &half_width, l, &half_x, &clearance, (1, whole_y)),
        (has_half_y, "half length", w, &half_length, &clearance, &half_y, (whole_x, 1)),
        (has_half_x && has_half_y, "half corner", &half_width, &half_length, &half_x, &half_y, (1, 1)),
    ];
    for (has_half, kind, width, length, x, y, counts) in halves {
        if !has_half || counts.0 * counts.1 == 0 {
            continue;
        }
        let name = format!("{base_name} {kind}");
        let name = name.as_str();
        let foot = make(plan, name, x, y, width, length);
        bodies.extend(pattern(plan, &grid.scope, &format!("{name} pattern"), foot, counts, (w, l)));
    }
    bodies
}

/// Cuts everything outside the rounded rectangle from (0, 0) to (`size_x`, `size_y`) from the
/// targets, through their full height (port of `cutOutsideRoundedRectangle`).
pub fn cut_outside_rounded_rectangle(plan: &mut Plan, scope: &str, name: &str, size_x: &Dim, size_y: &Dim, radius: f64, targets: Vec<Value>) {
    let origin = Dim::length(0.0);
    cut_outside_rounded_rectangle_at(plan, scope, name, [&origin, &origin, size_x, size_y], radius, targets);
}

/// Cuts everything outside the rounded rectangle from `corners` (min x, min y, max x, max y) off
/// the targets, through their full height.
pub fn cut_outside_rounded_rectangle_at(plan: &mut Plan, scope: &str, name: &str, corners: [&Dim; 4], radius: f64, targets: Vec<Value>) {
    let [x0, y0, x1, y1] = corners;
    let sketch = format!("{scope} {name} sketch");
    plan.push(format!("{name} sketch"), "sketch.create", json!({"plane": "XY", "name": sketch}));
    plan.push(
        format!("{name} outline"),
        "sketch.rectangle.rounded",
        json!({"p0": [x0.length_expr(), y0.length_expr()], "p1": [x1.length_expr(), y1.length_expr()], "radius": format!("{} mm", format_number(radius))}),
    );
    // A frame as far again past the outline on every side, so it stays clear of it when the
    // parameters grow the part. The region between the frame and the outline is cut.
    let margin = Dim::length((x1.value - x0.value).max(y1.value - y0.value));
    let low_x = x0 - &margin;
    let low_y = y0 - &margin;
    plan.push(
        format!("{name} frame"),
        "sketch.rectangle.two_point",
        json!({"p0": [low_x.length_expr(), low_y.length_expr()], "p1": [(x1 + &margin).length_expr(), (y1 + &margin).length_expr()]}),
    );
    plan.push(format!("{name} sketch finish"), "sketch.finish", json!({}));
    plan.push(
        name,
        "solid.extrude",
        json!({
            "sketch": sketch, "profiles": [{"point": [x0.value - margin.value / 2.0, (y0.value + y1.value) / 2.0]}],
            "distance": "1000 mm", "direction": "symmetric", "operation": "cut", "targets": flatten_targets(targets), "name": format!("{scope} {name}"),
        }),
    );
}

/// A targets list made of body references; a reference to a list of bodies (a pattern's
/// `created_bodies`) is marked so the executor splices it in (see `exec::substitute`).
pub fn flatten_targets(targets: Vec<Value>) -> Value {
    Value::Array(targets.into_iter().map(|t| if t.get("pointer").and_then(Value::as_str) == Some("/created_bodies") { json!({"$splice": t}) } else { t }).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid(columns: f64, rows: f64) -> FootGrid {
        FootGrid {
            scope: "gf_bin_1".into(),
            cell_width: Dim::parameter("W", 42.0),
            cell_length: Dim::parameter("L", 42.0),
            xy_clearance: 0.25,
            columns,
            rows,
            holes: None,
            counts: None,
        }
    }

    #[test]
    fn one_foot_is_a_sketch_and_three_extrudes() {
        let mut plan = Plan::default();
        let bodies = foot_grid(&mut plan, &grid(1.0, 1.0));
        assert_eq!(bodies.len(), 1);
        assert_eq!(
            plan.commands(),
            ["sketch.create", "sketch.rectangle.rounded", "sketch.finish", "solid.extrude", "solid.extrude", "solid.extrude"]
        );
        let rect = &plan.steps[1].args;
        assert_eq!(rect["p0"], json!(["-0.25 mm", "-0.25 mm"]));
        assert_eq!(rect["p1"], json!(["-0.25 mm + W", "-0.25 mm + L"]));
        assert_eq!(rect["radius"], "4 mm");
        assert_eq!(plan.steps[0].args["name"], "gf_bin_1 Foot sketch");
        assert_eq!(plan.steps[3].args["name"], "gf_bin_1 Foot top section");
        assert_eq!(plan.steps[3].args["body_name"], "Foot");
        assert_eq!(plan.steps[3].args["taper"], "-45 deg");
        assert_eq!(plan.steps[3].args["distance"], "2.4 mm");
        assert_eq!(plan.steps[4].args["face"], json!([20.75, 20.75, -2.4]));
        assert_eq!(plan.steps[5].args["face"], json!([20.75, 20.75, -4.2]));
    }

    #[test]
    fn whole_feet_are_patterned() {
        let mut plan = Plan::default();
        let bodies = foot_grid(&mut plan, &grid(2.0, 3.0));
        assert_eq!(plan.commands().last(), Some(&"solid.pattern.rectangular"));
        let p = &plan.steps.last().unwrap().args;
        assert_eq!((p["count1"].clone(), p["count2"].clone()), (json!(2), json!(3)));
        assert_eq!(p["spacing1"], "W");
        assert_eq!(bodies, vec![reply_ref("Foot top section", "/created_bodies/0"), reply_ref("Foot pattern", "/created_bodies")]);
    }

    #[test]
    fn a_half_column_adds_a_row_of_half_feet() {
        let mut plan = Plan::default();
        let bodies = foot_grid(&mut plan, &grid(1.5, 2.0));
        assert_eq!(bodies.len(), 4);
        let rects: Vec<&Value> = plan.steps.iter().filter(|s| s.command == "sketch.rectangle.rounded").map(|s| &s.args).collect();
        assert_eq!(rects[1]["p0"], json!(["-0.25 mm + (W * 1)", "-0.25 mm"]));
        assert_eq!(rects[1]["p1"], json!(["(-0.25 mm + (W * 1)) + (W / 2)", "-0.25 mm + L"]));
        let last = &plan.steps.last().unwrap();
        assert_eq!(last.name, "Foot half width pattern");
        assert_eq!((last.args["count1"].clone(), last.args["count2"].clone()), (json!(1), json!(2)));
    }

    #[test]
    fn half_both_ways_adds_a_corner_foot() {
        let mut plan = Plan::default();
        let bodies = foot_grid(&mut plan, &grid(1.5, 1.5));
        assert_eq!(bodies.len(), 4);
        assert!(plan.steps.iter().any(|s| s.name == "Foot half corner top section"));
        assert!(!plan.commands().contains(&"solid.pattern.rectangular"));
    }

    #[test]
    fn a_half_only_bin_has_one_half_foot() {
        let mut plan = Plan::default();
        let bodies = foot_grid(&mut plan, &grid(0.5, 1.0));
        assert_eq!(bodies.len(), 1);
        assert!(plan.steps[0].name.starts_with("Foot half width"));
    }

    #[test]
    fn the_trim_cuts_the_ring_between_frame_and_outline() {
        let mut plan = Plan::default();
        let size_x = Dim::parameter("W", 42.0) * 2.0 - Dim::length(0.5);
        let size_y = Dim::parameter("L", 42.0) * 1.0 - Dim::length(0.5);
        cut_outside_rounded_rectangle(&mut plan, "gf_bin_1", "Outer clearance trim", &size_x, &size_y, 3.75, vec![reply_ref("Foot pattern", "/created_bodies")]);
        let cut = &plan.steps.last().unwrap().args;
        assert_eq!(cut["profiles"], json!([{"point": [-41.75, 20.75]}]));
        assert_eq!(cut["targets"], json!([{"$splice": reply_ref("Foot pattern", "/created_bodies")}]));
        assert_eq!(plan.steps[1].args["radius"], "3.75 mm");
        assert_eq!(plan.steps[2].args["p0"], json!(["-83.5 mm", "-83.5 mm"]));
    }
}
