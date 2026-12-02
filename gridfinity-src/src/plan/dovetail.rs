//! Dovetails that lock the pieces of a fill plate together. On every seam between two pieces, one
//! dovetail sits at the middle of each cell edge along it, low in the wall between the sockets,
//! where the wall is thickest. The piece before the seam (left, or front) carries the tabs; the
//! one after it gets their sockets, cut by the tabs grown by the clearance.

use super::dim::{Dim, format_number};
use super::foot::flatten_targets;
use super::{Plan, reply_ref};
use serde_json::{Value, json};

/// The tab's neck at the seam, its head and how far it reaches past the seam, in mm. The socket
/// leaves 0.8 mm of wall to a bin socket at the default clearances.
pub const DOVETAIL_NECK: f64 = 4.0;
pub const DOVETAIL_HEAD: f64 = 6.0;
pub const DOVETAIL_DEPTH: f64 = 1.2;
/// How far the tab reaches back into its own piece, across the seam gap.
pub const DOVETAIL_BACK: f64 = 1.0;
/// The tab's height, from the plate bottom: the wall's thickest part.
pub const DOVETAIL_HEIGHT: f64 = 1.8;

/// A seam between two pieces: along Y at `at` (between columns) or along X (between rows),
/// with a dovetail in each of `count` cells from `first`.
#[derive(Debug, Clone, PartialEq)]
pub struct Seam {
    pub along_y: bool,
    /// The cell border the seam follows, in cells.
    pub at: u32,
    pub first: u32,
    pub count: u32,
    /// The pieces before and after the seam, by index.
    pub before: usize,
    pub after: usize,
}

/// A fill's pieces as (column, row, first column, columns, first row, rows).
pub type PieceCells = (usize, usize, u32, u32, u32, u32);

/// The seams between neighbouring pieces: to the right of each piece and behind it.
pub fn seams(pieces: &[PieceCells]) -> Vec<Seam> {
    let find = |column: usize, row: usize| pieces.iter().position(|p| p.0 == column && p.1 == row);
    let mut out = vec![];
    for (i, &(column, row, first_column, columns, first_row, rows)) in pieces.iter().enumerate() {
        if let Some(j) = find(column + 1, row) {
            out.push(Seam { along_y: true, at: first_column + columns, first: first_row, count: rows, before: i, after: j });
        }
        if let Some(j) = find(column, row + 1) {
            out.push(Seam { along_y: false, at: first_row + rows, first: first_column, count: columns, before: i, after: j });
        }
    }
    out
}

/// The seams cut into runs of cells that are kept on both sides: no dovetail goes beside a cell
/// left out, filled solid and trimmed away.
pub fn split_seams(seams: &[Seam], kept: &[(u32, u32)]) -> Vec<Seam> {
    let mut out = vec![];
    for seam in seams {
        let both = |k: u32| {
            let (a, b) = if seam.along_y { ((seam.at - 1, k), (seam.at, k)) } else { ((k, seam.at - 1), (k, seam.at)) };
            kept.contains(&a) && kept.contains(&b)
        };
        let mut start = None;
        for k in seam.first..=seam.first + seam.count {
            let on = k < seam.first + seam.count && both(k);
            match (on, start) {
                (true, None) => start = Some(k),
                (false, Some(first)) => {
                    out.push(Seam { first, count: k - first, ..seam.clone() });
                    start = None;
                }
                _ => {}
            }
        }
    }
    out
}

/// The tab outline at a seam, in its sketch: across the seam (`u`, the seam at `seam`) and along
/// it (`v`, the cell middle at `middle`). The tab widens past the seam, so it cannot pull out.
fn outline(seam: &Dim, middle: &Dim) -> Vec<(Dim, Dim)> {
    let (n, h) = (DOVETAIL_NECK / 2.0, DOVETAIL_HEAD / 2.0);
    let at = |base: &Dim, d: f64| if d >= 0.0 { base + &Dim::length(d) } else { base - &Dim::length(-d) };
    vec![
        (at(seam, -DOVETAIL_BACK), at(middle, -n)),
        (seam.clone(), at(middle, -n)),
        (at(seam, DOVETAIL_DEPTH), at(middle, -h)),
        (at(seam, DOVETAIL_DEPTH), at(middle, h)),
        (seam.clone(), at(middle, n)),
        (at(seam, -DOVETAIL_BACK), at(middle, n)),
    ]
}

/// Adds the dovetails of every seam. `pieces` are the piece bodies by index, `w` and `l` the cell
/// size, `bottom` the plate bottom's height.
#[allow(clippy::too_many_arguments)]
pub fn dovetails(plan: &mut Plan, scope: &str, seams: &[Seam], pieces: &[Value], w: &Dim, l: &Dim, xy_clearance: f64, clearance: f64, bottom: f64) {
    let c = Dim::length(xy_clearance);
    for (i, seam) in seams.iter().enumerate() {
        let n = i + 1;
        let (unit_across, unit_along) = if seam.along_y { (w, l) } else { (l, w) };
        let line = &(unit_across * seam.at as f64) - &c;
        let middle = &(unit_along * (seam.first as f64 + 0.5)) - &c;
        let points: Vec<Value> = outline(&line, &middle)
            .into_iter()
            .map(|(u, v)| if seam.along_y { json!([u.length_expr(), v.length_expr()]) } else { json!([v.length_expr(), u.length_expr()]) })
            .collect();
        let sketch = format!("{scope} Dovetail {n} sketch");
        plan.push(format!("dovetail {n} sketch"), "sketch.create", json!({"plane": "XY", "offset": format!("{} mm", format_number(bottom)), "name": sketch}));
        plan.push(format!("dovetail {n} outline"), "sketch.line", json!({"points": points, "closed": true}));
        plan.push(format!("dovetail {n} sketch finish"), "sketch.finish", json!({}));
        let tab = format!("dovetail {n}");
        plan.push(
            tab.clone(),
            "solid.extrude",
            json!({"sketch": sketch, "distance": format!("{} mm", format_number(DOVETAIL_HEIGHT)), "operation": "new", "name": format!("{scope} Dovetail {n}"), "body_name": "Dovetail"}),
        );
        let mut tabs = vec![reply_ref(&tab, "/created_bodies/0")];
        if seam.count > 1 {
            let dir = if seam.along_y { [0, 1, 0] } else { [1, 0, 0] };
            plan.push(
                format!("dovetail {n} pattern"),
                "solid.pattern.rectangular",
                json!({"bodies": [tabs[0].clone()], "dir1": dir, "count1": seam.count, "spacing1": unit_along.length_expr(), "name": format!("{scope} Dovetail {n} pattern")}),
            );
            tabs.push(reply_ref(&format!("dovetail {n} pattern"), "/created_bodies"));
        }
        let tools = flatten_targets(tabs);
        plan.push(
            format!("dovetail {n} socket cut"),
            "solid.combine",
            json!({"target": pieces[seam.after], "tools": tools, "operation": "cut", "keep_tools": true, "offset": format!("{} mm", format_number(clearance)), "name": format!("{scope} Dovetail {n} socket cut")}),
        );
        plan.push(format!("dovetail {n} join"), "solid.combine", json!({"target": pieces[seam.before], "tools": tools, "operation": "join", "name": format!("{scope} Dovetail {n} join")}));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neighbouring_pieces_share_a_seam_with_a_dovetail_per_cell() {
        // Two by two pieces: 5 + 4 cells across, 4 + 3 along.
        let pieces = [(0, 0, 0, 5, 0, 4), (1, 0, 5, 4, 0, 4), (0, 1, 0, 5, 4, 3), (1, 1, 5, 4, 4, 3)];
        let s = seams(&pieces);
        assert_eq!(
            s,
            [
                Seam { along_y: true, at: 5, first: 0, count: 4, before: 0, after: 1 },
                Seam { along_y: false, at: 4, first: 0, count: 5, before: 0, after: 2 },
                Seam { along_y: false, at: 4, first: 5, count: 4, before: 1, after: 3 },
                Seam { along_y: true, at: 5, first: 4, count: 3, before: 2, after: 3 },
            ]
        );
        assert!(seams(&[(0, 0, 0, 3, 0, 3)]).is_empty());
    }

    #[test]
    fn a_dovetail_widens_past_the_seam_and_is_patterned_along_it() {
        let (w, l) = (Dim::parameter("gf_plate_1_base_width", 42.0), Dim::parameter("gf_plate_1_base_length", 42.0));
        let mut plan = Plan::default();
        let seam = Seam { along_y: true, at: 5, first: 0, count: 4, before: 0, after: 1 };
        dovetails(&mut plan, "gf_plate_1", &[seam], &[json!("A"), json!("B")], &w, &l, 0.25, 0.15, -5.0);
        let points = &plan.steps.iter().find(|s| s.name == "dovetail 1 outline").unwrap().args["points"];
        let value = |p: &Value| p.as_str().unwrap().to_string();
        // Across the seam at x = 5 cells less the clearance, the head 1.2 mm past it.
        assert!(value(&points[2][0]).contains("+ 1.2 mm"), "{points}");
        assert!(value(&points[0][0]).contains("- 1 mm"), "{points}");
        let pattern = plan.steps.iter().find(|s| s.name == "dovetail 1 pattern").unwrap();
        assert_eq!((pattern.args["count1"].as_u64(), &pattern.args["dir1"]), (Some(4), &json!([0, 1, 0])));
        let cut = plan.steps.iter().find(|s| s.name == "dovetail 1 socket cut").unwrap();
        assert_eq!((&cut.args["target"], &cut.args["offset"], &cut.args["keep_tools"]), (&json!("B"), &json!("0.15 mm"), &json!(true)));
        assert_eq!(plan.steps.last().unwrap().args["target"], "A");
    }

    #[test]
    fn a_seam_beside_a_left_out_cell_is_cut_into_runs() {
        // A seam along Y at column 2, rows 0 to 3; cell (1, 1) is left out, and (2, 3).
        let seam = Seam { along_y: true, at: 2, first: 0, count: 4, before: 0, after: 1 };
        let kept: Vec<(u32, u32)> = vec![(1, 0), (2, 0), (2, 1), (1, 2), (2, 2), (1, 3)];
        let runs = split_seams(&[seam], &kept);
        assert_eq!(runs.iter().map(|s| (s.first, s.count)).collect::<Vec<_>>(), [(0, 1), (2, 1)]);
        assert!(split_seams(&[Seam { along_y: false, at: 1, first: 0, count: 2, before: 0, after: 1 }], &[]).is_empty());
    }
}
