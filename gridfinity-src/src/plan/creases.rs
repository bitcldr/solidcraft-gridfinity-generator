//! Wall creases (port of `wallCreases.py` and `wallCreaseGenerator.py`): long walls fold in
//! along ridges, origami style, which stiffens them. Each straight wall is split into panels; every
//! panel is pressed in along a ridge, which makes a triangle at each end and two trapezoids, the
//! larger one below the ridge. The panel edges stay in the wall, so the wall keeps its outline.

use super::consts::{BIN_BODY_CUTOUT_BOTTOM_FILLET_RADIUS, BIN_COMPARTMENT_BOTTOM_THICKNESS, BIN_CORNER_FILLET_RADIUS};
use super::dim::{Dim, format_number};
use super::foot::flatten_targets;
use super::{Plan, reply_ref};
use serde_json::{Value, json};

/// The ridge height up the panel; the lower trapezoid takes the larger part.
pub const RIDGE_HEIGHT_RATIO: f64 = 0.7;
/// The width of the triangle at each end of a panel, as a part of the panel width.
pub const TRIANGLE_WIDTH_RATIO: f64 = 0.25;

/// A straight side of the bin outline in grid cells: along `axis` ('x' or 'y'), on grid line
/// `line` of the other axis, from `start` to `end`. `inward` is the direction of the inside across
/// the line, 1 or -1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WallSide {
    pub axis: char,
    pub line: i64,
    pub inward: i64,
    pub start: i64,
    pub end: i64,
}

impl WallSide {
    fn cells(&self) -> i64 {
        self.end - self.start
    }

    /// The front wall of a plain bin, where the scoop is.
    pub fn is_front(&self) -> bool {
        self.axis == 'x' && self.line == 0 && self.inward == 1
    }
}

/// The sides of a rectangle of `columns` by `rows` cells, counterclockwise from the origin, as
/// `binShape.outline` gives them: front, right, back, left.
pub fn rectangle_sides(columns: i64, rows: i64) -> Vec<WallSide> {
    vec![
        WallSide { axis: 'x', line: 0, inward: 1, start: 0, end: columns },
        WallSide { axis: 'y', line: columns, inward: -1, start: 0, end: rows },
        WallSide { axis: 'x', line: rows, inward: -1, start: 0, end: columns },
        WallSide { axis: 'y', line: 0, inward: 1, start: 0, end: rows },
    ]
}

/// The sides around a shape's outline corners (`wallSides`): the outline runs counterclockwise,
/// the inside on its left.
pub fn shape_sides(corners: &[super::shape::Corner]) -> Vec<WallSide> {
    let n = corners.len();
    (0..n)
        .map(|i| {
            let (c, next) = (corners[i], corners[(i + 1) % n]);
            if c.y == next.y {
                WallSide { axis: 'x', line: c.y, inward: if next.x > c.x { 1 } else { -1 }, start: c.x.min(next.x), end: c.x.max(next.x) }
            } else {
                WallSide { axis: 'y', line: c.x, inward: if next.y < c.y { 1 } else { -1 }, start: c.y.min(next.y), end: c.y.max(next.y) }
            }
        })
        .collect()
}

/// The creased sides with their panel count, none when the longest wall is shorter than
/// `min_length` cells. Every wall is split into as few even panels as keep them under
/// `max_panel_length` cells, which sets the panel length of the longest; walls as long as that panel
/// or longer get creases too. The front is left out for a scoop, which braces it already.
pub fn crease_layout(sides: &[WallSide], unit_width: f64, unit_length: f64, min_length: f64, max_panel_length: f64, skip_front: bool) -> Vec<(WallSide, u32)> {
    let length = |s: &WallSide| s.cells() as f64 * if s.axis == 'x' { unit_width } else { unit_length };
    let count = |s: &WallSide| (s.cells() as f64 / max_panel_length).ceil() as u32;
    let sides: Vec<&WallSide> = sides.iter().filter(|s| !(skip_front && s.is_front())).collect();
    // The first of the longest, as Python's max picks it.
    let Some(reference) = sides.iter().copied().reduce(|best, s| if length(s) > length(best) { s } else { best }) else {
        return vec![];
    };
    if (reference.cells() as f64) < min_length {
        return vec![];
    }
    let panel = length(reference) / count(reference) as f64;
    sides.into_iter().filter(|s| length(s) >= panel - 1e-9).map(|s| (*s, count(s))).collect()
}

/// Where the folds go: from the floor fillet up to the body top.
pub struct FoldInput<'a> {
    pub scope: &'a str,
    pub unit_width: &'a Dim,
    pub unit_length: &'a Dim,
    pub xy_clearance: f64,
    pub wall_thickness: f64,
    pub depth: f64,
    pub top: &'a Dim,
    /// The bin's size in cells as expressions when it follows its size parameters, with the
    /// longest panel in cells: each creased wall then keeps one row of folds that stretches and
    /// adds panels with it.
    pub counts: Option<(&'a Dim, &'a Dim, f64)>,
}

impl FoldInput<'_> {
    /// Where the panels start: above the floor and its fillet.
    pub fn bottom(&self) -> f64 {
        let inner_corner = BIN_CORNER_FILLET_RADIUS - (self.xy_clearance + self.wall_thickness);
        BIN_COMPARTMENT_BOTTOM_THICKNESS + BIN_BODY_CUTOUT_BOTTOM_FILLET_RADIUS.max(inner_corner)
    }
}

/// The coordinate of grid line `index` of `unit`, moved by `shift`.
fn line(unit: &Dim, index: i64, shift: f64) -> Dim {
    let at = match index {
        0 => return Dim::length(shift),
        1 => unit.clone(),
        _ => unit * index as f64,
    };
    if shift == 0.0 {
        at
    } else if shift < 0.0 {
        &at - &Dim::length(-shift)
    } else {
        &at + &Dim::length(shift)
    }
}

/// The folds of one side against a wall face `offset` in from its grid line. Returns references
/// to their bodies.
fn side_folds(plan: &mut Plan, input: &FoldInput, side: &WallSide, count: u32, offset: f64, name: &str) -> Vec<Value> {
    let scope = input.scope;
    let c = input.xy_clearance;
    let along_x = side.axis == 'x';
    let (along_unit, across_unit) = if along_x { (input.unit_width, input.unit_length) } else { (input.unit_length, input.unit_width) };
    // A following bin's far walls stand on the grid line of its size parameter, and its walls
    // are as long as the parameter; the panels then come from the parameter too.
    let (along_count, across_count) = match input.counts {
        Some((x, y, _)) if along_x => (Some(x), Some(y)),
        Some((x, y, _)) => (Some(y), Some(x)),
        None => (None, None),
    };
    let at_line = |unit: &Dim, index: i64, count: Option<&Dim>, shift: f64| match count {
        Some(count) if index > 0 => &(unit * count) + &Dim::length(shift),
        _ => line(unit, index, shift),
    };
    let inward = side.inward as f64;
    let wall = at_line(across_unit, side.line, across_count, -c + inward * offset);
    let ridge = at_line(across_unit, side.line, across_count, -c + inward * (offset + input.depth));
    let r = BIN_CORNER_FILLET_RADIUS;
    let start = line(along_unit, side.start, -c + r);
    let length = &at_line(along_unit, side.cells(), along_count, 0.0) - &Dim::length(r * 2.0);
    let panels = match (input.counts, along_count) {
        (Some((_, _, max_panel)), Some(cells)) => Dim::parameter(&format!("ceil({} / {})", cells.number_expr(), format_number(max_panel)), count as f64),
        _ => Dim::number(count as f64),
    };
    let width = if input.counts.is_some() { &length / &panels } else if count > 1 { &length / count as f64 } else { length.clone() };
    let triangle = &width * TRIANGLE_WIDTH_RATIO;
    let bottom = Dim::length(input.bottom());
    let ridge_z = &bottom + &(&(input.top - &bottom) * RIDGE_HEIGHT_RATIO);

    // Across the wall: the fold from the panel bottom in to the ridge and out to its top.
    // On the YZ plane the sketch x runs along world Y and its y along world Z; on the XZ plane the
    // sketch x runs along world X and its y along world -Z.
    let (plane, z) = if along_x { ("YZ", 1.0) } else { ("XZ", -1.0) };
    let up = |d: &Dim| if z > 0.0 { d.length_expr() } else { (d * -1.0).length_expr() };
    let profile = format!("{scope} {name} profile sketch");
    plan.push(format!("{name} profile sketch"), "sketch.create", json!({"plane": plane, "name": profile}));
    plan.push(
        format!("{name} profile outline"),
        "sketch.line",
        json!({"points": [[wall.length_expr(), up(&bottom)], [ridge.length_expr(), up(&ridge_z)], [wall.length_expr(), up(input.top)]], "closed": true}),
    );
    plan.push(format!("{name} profile sketch finish"), "sketch.finish", json!({}));
    plan.push(
        format!("{name} profile"),
        "solid.extrude",
        json!({"sketch": profile, "distance": "2000 mm", "direction": "symmetric", "operation": "new", "name": format!("{scope} {name} profile"), "body_name": format!("{name} profile")}),
    );

    // Along the wall: the first panel's fold from its ends in to the ridge, as tall as the profile.
    let point = |a: &Dim, b: &Dim| if along_x { json!([a.length_expr(), b.length_expr()]) } else { json!([b.length_expr(), a.length_expr()]) };
    let panel = format!("{scope} {name} panel sketch");
    plan.push(format!("{name} panel sketch"), "sketch.create", json!({"plane": "XY", "name": panel}));
    plan.push(
        format!("{name} panel outline"),
        "sketch.line",
        json!({"points": [
            point(&start, &wall),
            point(&(&start + &triangle), &ridge),
            point(&(&(&start + &width) - &triangle), &ridge),
            point(&(&start + &width), &wall),
        ], "closed": true}),
    );
    plan.push(format!("{name} panel sketch finish"), "sketch.finish", json!({}));
    plan.push(
        name,
        "solid.extrude",
        json!({"sketch": panel, "distance": "1000 mm", "operation": "new", "name": format!("{scope} {name} panel"), "body_name": name}),
    );
    let fold = reply_ref(name, "/created_bodies/0");
    // Where both meet, the panel folds in along its creases.
    plan.push(
        format!("{name} shape"),
        "solid.combine",
        json!({"target": fold, "tools": [reply_ref(&format!("{name} profile"), "/created_bodies/0")], "operation": "intersect", "name": format!("{scope} {name} shape")}),
    );
    let mut folds = vec![fold.clone()];
    if input.counts.is_some() {
        // A bar along the panel's wall face, on the side away from the ridge, as long as the
        // panel: the copies' bars meet end to end, so the pattern joins the panels into one
        // body at any count. It lies outside the bin for the dents and inside the wall for the
        // folds that join it, so it changes nothing.
        let outside = &wall - &Dim::length(inward * FOLD_BAR);
        let bar = format!("{scope} {name} bar sketch");
        plan.push(format!("{name} bar sketch"), "sketch.create", json!({"plane": "XY", "offset": bottom.length_expr(), "name": bar}));
        plan.push(format!("{name} bar outline"), "sketch.rectangle.two_point", json!({"p0": point(&start, &outside), "p1": point(&(&start + &width), &wall)}));
        plan.push(format!("{name} bar sketch finish"), "sketch.finish", json!({}));
        plan.push(
            format!("{name} bar"),
            "solid.extrude",
            json!({"sketch": bar, "distance": format!("{} mm", format_number(FOLD_BAR)), "operation": "join", "targets": [fold.clone()], "name": format!("{scope} {name} bar")}),
        );
        let pattern = format!("{name} pattern");
        plan.push(
            pattern.clone(),
            "solid.pattern.rectangular",
            json!({"bodies": [fold], "dir1": if along_x { [1, 0, 0] } else { [0, 1, 0] }, "count1": panels.number_expr(), "spacing1": width.length_expr(), "join": true, "name": format!("{scope} {pattern}")}),
        );
    } else if count > 1 {
        let pattern = format!("{name} pattern");
        plan.push(
            pattern.clone(),
            "solid.pattern.rectangular",
            json!({"bodies": [fold], "dir1": if along_x { [1, 0, 0] } else { [0, 1, 0] }, "count1": count, "spacing1": width.length_expr(), "name": format!("{scope} {pattern}")}),
        );
        folds.push(reply_ref(&pattern, "/created_bodies"));
    }
    folds
}

/// How thick the bar is that joins the panels of a following bin's creased wall, in mm.
const FOLD_BAR: f64 = 0.2;

/// The folds of the creased walls against a wall face `offset` in from the grid lines.
pub fn folds(plan: &mut Plan, input: &FoldInput, sides: &[(WallSide, u32)], offset: f64, name: &str) -> Vec<Value> {
    sides.iter().enumerate().flat_map(|(i, (side, count))| side_folds(plan, input, side, *count, offset, &format!("{name} {}", i + 1))).collect()
}

/// Creases the walls of `body`: on a hollow or shelled bin the inside follows the dent first, so
/// the wall keeps its thickness, then the dent is cut from the outside.
pub fn crease_walls(plan: &mut Plan, input: &FoldInput, sides: &[(WallSide, u32)], body: &Value) {
    let scope = input.scope;
    // Joined before the dent is cut: the dent goes deeper than the wall and would fill back in.
    let inner = folds(plan, input, sides, input.xy_clearance + input.wall_thickness, "Wall crease inside");
    plan.push("Wall creases inside join", "solid.combine", json!({"target": body, "tools": flatten_targets(inner), "operation": "join", "name": format!("{scope} Wall creases inside join")}));
    let outer = folds(plan, input, sides, input.xy_clearance, "Wall crease");
    plan.push("Wall creases cut", "solid.combine", json!({"target": body, "tools": flatten_targets(outer), "operation": "cut", "name": format!("{scope} Wall creases cut")}));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout(columns: i64, rows: i64, min: f64, max: f64, skip_front: bool) -> Vec<(WallSide, u32)> {
        crease_layout(&rectangle_sides(columns, rows), 42.0, 42.0, min, max, skip_front)
    }

    #[test]
    fn long_walls_get_creases_and_short_ones_do_not() {
        // 1 by 4: the two long walls, in one panel each.
        let creased = layout(1, 4, 2.85, 4.75, false);
        assert_eq!(creased.iter().map(|(s, n)| (s.axis, s.line, *n)).collect::<Vec<_>>(), [('y', 1, 1), ('y', 0, 1)]);
    }

    #[test]
    fn a_rectangle_outline_gives_the_rectangle_sides() {
        let corners = crate::plan::shape::outline(&crate::plan::shape::rectangle(3, 2));
        assert_eq!(shape_sides(&corners), rectangle_sides(3, 2));
    }

    #[test]
    fn nothing_is_creased_below_the_min_length() {
        assert!(layout(2, 2, 2.85, 4.75, false).is_empty());
    }

    #[test]
    fn walls_split_into_even_panels_under_the_max() {
        let creased = layout(1, 4, 2.0, 2.0, false);
        assert_eq!(creased.iter().map(|(_, n)| *n).collect::<Vec<_>>(), [2, 2]);
        // A 6 by 3 bin: panels of 3 cells on the long walls, and the short walls are as long as one.
        let creased = layout(6, 3, 2.85, 4.75, false);
        assert_eq!(creased.iter().map(|(s, n)| (s.axis, *n)).collect::<Vec<_>>(), [('x', 2), ('y', 1), ('x', 2), ('y', 1)]);
    }

    #[test]
    fn a_scoop_leaves_the_front_out() {
        let creased = layout(6, 1, 2.85, 4.75, true);
        assert_eq!(creased.iter().map(|(s, _)| (s.axis, s.line)).collect::<Vec<_>>(), [('x', 1)]);
    }

    #[test]
    fn panels_start_above_the_floor_fillet() {
        let (w, l, top) = (Dim::length(42.0), Dim::length(42.0), Dim::length(70.0));
        let input = FoldInput { scope: "gf_bin_1", unit_width: &w, unit_length: &l, xy_clearance: 0.25, wall_thickness: 1.2, depth: 2.0, top: &top, counts: None };
        assert!((input.bottom() - 3.55).abs() < 1e-9);
    }

    #[test]
    fn a_fold_is_a_panel_intersected_with_the_profile_and_patterned_along_the_wall() {
        let (w, l, top) = (Dim::parameter("W", 42.0), Dim::parameter("L", 42.0), Dim::parameter("T", 68.8));
        let input = FoldInput { scope: "gf_bin_1", unit_width: &w, unit_length: &l, xy_clearance: 0.25, wall_thickness: 1.2, depth: 2.0, top: &top, counts: None };
        let mut plan = Plan::default();
        let side = WallSide { axis: 'y', line: 1, inward: -1, start: 0, end: 4 };
        let folds = side_folds(&mut plan, &input, &side, 2, 0.25, "Wall crease 1");
        assert_eq!(folds.len(), 2);
        let step = |name: &str| plan.steps.iter().find(|s| s.name == name).unwrap();
        assert_eq!(step("Wall crease 1 profile sketch").args["plane"], "XZ");
        // The right wall's outer face, a clearance in from its grid line, and the ridge the depth further in.
        let panel = &step("Wall crease 1 panel outline").args["points"];
        assert_eq!(panel[0], json!(["W - 0.5 mm", "3.75 mm"]));
        assert_eq!(panel[1][0], "W - 2.5 mm");
        assert_eq!(step("Wall crease 1 pattern").args["spacing1"], "((L * 4) - 8 mm) / 2");
    }
}
