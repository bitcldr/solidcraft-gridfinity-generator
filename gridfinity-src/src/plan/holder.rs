//! Holders: a solid bin with a pocket for each battery, card or bit, as many as fit. An idea from
//! tharje's plugin; the Fusion add-in has none.
//!
//! The pockets stand on one even grid, drawn as one pocket and one sketch pattern, so a bin of
//! many pockets takes no more host calls than a bin of two. A custom shape keeps only the pockets
//! that lie wholly inside it.

use super::PlanError;
use super::consts::BIN_CORNER_FILLET_RADIUS;
use super::dim::{Dim, format_number};
use super::input::BinInput;
use super::lip::lip_inner_inset;
use super::{Plan, reply_ref};
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// The outline of a pocket, in mm.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Pocket {
    /// Its diameter.
    Round(f64),
    /// Along X and along Y.
    Rectangle(f64, f64),
    /// Across the flats, which face along X.
    Hexagon(f64),
}

/// A ready made holder: the item with room to lift it out, and a depth that leaves enough to grip.
#[derive(Debug, PartialEq)]
pub struct Preset {
    pub name: &'static str,
    pub pocket: Pocket,
    pub depth: f64,
}

pub const PRESETS: [Preset; 9] = [
    Preset { name: "AA batteries", pocket: Pocket::Round(15.0), depth: 25.0 },
    Preset { name: "AAA batteries", pocket: Pocket::Round(11.0), depth: 22.0 },
    Preset { name: "C batteries", pocket: Pocket::Round(26.8), depth: 25.0 },
    Preset { name: "D batteries", pocket: Pocket::Round(34.8), depth: 30.0 },
    Preset { name: "18650 cells", pocket: Pocket::Round(19.1), depth: 30.0 },
    Preset { name: "CR2032 coin cells", pocket: Pocket::Rectangle(20.6, 3.8), depth: 12.0 },
    Preset { name: "SD cards", pocket: Pocket::Rectangle(24.6, 2.7), depth: 16.0 },
    Preset { name: "microSD cards", pocket: Pocket::Rectangle(11.6, 1.4), depth: 8.0 },
    Preset { name: "Hex bits (1/4 in)", pocket: Pocket::Hexagon(6.75), depth: 12.0 },
];

/// What the dialog's Holder field chooses.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Holder {
    Preset(&'static Preset),
    /// A pocket of the user's own size.
    Round,
    Rectangle,
}

/// The thinnest wall between two pockets the dialog takes: two lines of a 0.4 mm nozzle.
pub const MIN_WALL: f64 = 0.8;

impl Pocket {
    /// Its size along X and along Y.
    pub fn size(self) -> [f64; 2] {
        match self {
            Pocket::Round(d) => [d, d],
            Pocket::Rectangle(w, l) => [w, l],
            Pocket::Hexagon(f) => [f, f * 2.0 / 3f64.sqrt()],
        }
    }
}

impl Holder {
    /// The holder of a name in the dialog, none for "None".
    pub fn parse(name: &str) -> Result<Option<Holder>, PlanError> {
        Ok(Some(match name {
            "None" => return Ok(None),
            "Round pocket" => Holder::Round,
            "Rectangular pocket" => Holder::Rectangle,
            _ => Holder::Preset(PRESETS.iter().find(|p| p.name == name).ok_or_else(|| PlanError::invalid("holder", format!("there is no holder `{name}`")))?),
        }))
    }
}

/// Where the pockets are: an even grid, and the ones of it to cut.
#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    pub count: [u32; 2],
    pub step: [f64; 2],
    /// The middle of the first pocket, in the bin's own coordinates.
    pub first: [f64; 2],
    /// The columns and rows to cut.
    pub kept: Vec<(u32, u32)>,
}

/// The copies SolidCraft makes in one sketch pattern, the original included.
const MAX_POCKETS: u32 = 500;
/// The pockets one cut picks by a point: older versions take 128 picks.
const PICKS: usize = 100;
/// A pocket shallower than this holds nothing.
const MIN_DEPTH: f64 = 3.0;
/// How deep a pocket of the user's own size is, unless asked otherwise.
const OWN_DEPTH: f64 = 15.0;
/// How far the pockets stay from the lip and the walls, so an item goes in past them.
const MARGIN: f64 = 0.4;

/// How far the pockets stay in from the outside of the bin.
fn inset(input: &BinInput) -> f64 {
    let lip = if input.has_lip { lip_inner_inset(input.lip_type, input.xy_clearance).value } else { 1.0 };
    MARGIN + lip.max(input.wall_thickness)
}

/// The even spots along one axis: where the first pocket's middle is, the step and how many.
#[derive(Clone, Copy)]
struct Row {
    first: f64,
    step: f64,
    count: u32,
}

/// The most pockets of `size` between `from` and `to`, spread evenly.
fn spread(from: f64, to: f64, size: f64, wall: f64, is_round: bool) -> Row {
    let room = to - from;
    let mut count = (room / (size + wall) + 1e-9).floor().max(0.0) as u32;
    // A single round pocket needs no half wall on its sides: the rim of the bin is its wall. The
    // bin's round corners would cut into a rectangular one.
    if count == 0 && is_round && room >= size {
        count = 1;
    }
    let step = room / count.max(1) as f64;
    Row { first: from + step / 2.0, step, count }
}

/// The cells a custom shape leaves out matter to a pocket that comes within `keep` of them.
struct Shape {
    cells: BTreeSet<(i64, i64)>,
    unit: [f64; 2],
    clearance: f64,
    keep: f64,
}

impl Shape {
    fn holds(&self, middle: [f64; 2], size: [f64; 2]) -> bool {
        // The cells start a clearance before the origin.
        let cells = |i: usize| {
            let at = middle[i] + self.clearance;
            let reach = size[i] / 2.0 + self.keep - 1e-9;
            ((at - reach) / self.unit[i]).floor() as i64..=((at + reach) / self.unit[i]).floor() as i64
        };
        cells(0).all(|x| cells(1).all(|y| self.cells.contains(&(x, y))))
    }
}

/// Where the holder's pockets go in `input`, or why none fits.
pub fn layout(input: &BinInput) -> Result<Layout, PlanError> {
    let pocket = input.holder_pocket().ok_or_else(|| PlanError::invalid("holder", "a holder is a solid bin"))?;
    let (size, wall, inset) = (pocket.size(), input.holder_wall, inset(input));
    let is_round = matches!(pocket, Pocket::Round(_));
    let over = input.overhang;
    let body = [
        input.base_width * input.bin_width - input.xy_clearance * 2.0 + over.left + over.right,
        input.base_length * input.bin_length - input.xy_clearance * 2.0 + over.front + over.back,
    ];
    let whole = [0, 1].map(|i| spread(inset, body[i] - inset, size[i], wall, is_round));
    let too_many = |n: u32| PlanError::invalid("holder", format!("{n} pockets are more than the {MAX_POCKETS} one bin can have: make the wall between them thicker or the bin smaller"));
    let mm = |v: f64| format_number((v * 10.0).round() / 10.0);
    let pocket_size = format!("a pocket is {} x {} mm", mm(size[0]), mm(size[1]));

    let Some(cells) = input.shape_outline_cells() else {
        let count = whole.map(|r| r.count);
        if count.contains(&0) {
            return Err(PlanError::invalid("holder", format!("no pocket fits, the bin must be wider or longer: {pocket_size}, and the bin has {} x {} mm inside its rim", mm(body[0] - inset * 2.0), mm(body[1] - inset * 2.0))));
        }
        if count[0] * count[1] > MAX_POCKETS {
            return Err(too_many(count[0] * count[1]));
        }
        let kept = (0..count[1]).flat_map(|r| (0..count[0]).map(move |c| (c, r))).collect();
        return Ok(Layout { count, step: whole.map(|r| r.step), first: whole.map(|r| r.first), kept });
    };

    let divisions = input.outline_divisions();
    let shape = Shape {
        cells: cells.into_iter().collect(),
        unit: [input.base_width / divisions as f64, input.base_length / divisions as f64],
        clearance: input.xy_clearance,
        keep: inset + input.xy_clearance,
    };
    let end = |i: usize| body[i] + input.xy_clearance;
    // A grid over the whole bin can lose a row along an inner edge, where one that steps with the
    // cells does not. So the pockets also try the densest steps that divide a cell.
    let in_step = |i: usize| -> Vec<Row> {
        let mut rows = vec![whole[i]];
        for cell in (1..=divisions).map(|m| shape.unit[i] * m as f64) {
            let most = (cell / (size[i] + wall) + 1e-9).floor() as u32;
            for n in (1..=most).rev().take(3) {
                let step = cell / n as f64;
                rows.push(Row { first: step / 2.0 - input.xy_clearance, step, count: ((end(i) + input.xy_clearance) / step + 1e-9).floor() as u32 });
            }
        }
        rows
    };
    // For a pocket no such grid fits, wider than a cell say: rows that start or end at a cell line.
    let at_lines = |i: usize| -> Vec<Row> {
        let step = size[i] + wall;
        let lines = (end(i) / shape.unit[i]).round() as i64;
        (0..=lines)
            .flat_map(|line| {
                let at = line as f64 * shape.unit[i] - input.xy_clearance;
                [at + shape.keep + size[i] / 2.0, at - shape.keep - size[i] / 2.0]
            })
            .map(|middle| {
                let first = middle.rem_euclid(step);
                Row { first, step, count: (body[i] / step).ceil() as u32 }
            })
            .collect()
    };
    let mut most = 0;
    let best = |rows: [Vec<Row>; 2], most: &mut u32| {
        let mut best: Option<Layout> = None;
        for x in &rows[0] {
            for y in &rows[1] {
                let spots = (0..y.count).flat_map(|r| (0..x.count).map(move |c| (c, r)));
                let kept: Vec<(u32, u32)> = spots.filter(|(c, r)| shape.holds([x.first + *c as f64 * x.step, y.first + *r as f64 * y.step], size)).collect();
                if kept.is_empty() {
                    continue;
                }
                // The pattern spans only the columns and rows with a pocket.
                let span = |v: Vec<u32>| (*v.iter().min().unwrap(), *v.iter().max().unwrap());
                let ((c0, c1), (r0, r1)) = (span(kept.iter().map(|k| k.0).collect()), span(kept.iter().map(|k| k.1).collect()));
                let count = [c1 - c0 + 1, r1 - r0 + 1];
                if count[0] * count[1] > MAX_POCKETS {
                    *most = (*most).max(count[0] * count[1]);
                    continue;
                }
                if best.as_ref().is_none_or(|b| kept.len() > b.kept.len()) {
                    best = Some(Layout {
                        count,
                        step: [x.step, y.step],
                        first: [x.first + c0 as f64 * x.step, y.first + r0 as f64 * y.step],
                        kept: kept.into_iter().map(|(c, r)| (c - c0, r - r0)).collect(),
                    });
                }
            }
        }
        best
    };
    let found = best([in_step(0), in_step(1)], &mut most);
    // Too many is too many: a sparser grid would leave part of the bin empty without a word.
    if most > 0 {
        return Err(too_many(most));
    }
    found.or_else(|| best([at_lines(0), at_lines(1)], &mut most)).ok_or_else(|| PlanError::invalid("holder", format!("no pocket fits wholly inside the shape: {pocket_size}, and needs a wider part")))
}

/// How deep the pockets are: as asked, or as suits the holder, always above the floor a hollow
/// bin has, which keeps them clear of the holes in the feet.
pub fn pocket_depth(input: &BinInput) -> Result<f64, PlanError> {
    let fill = if input.fill_height > 0.0 { input.fill_height } else { input.wall_top_height() };
    let most = fill - input.lowest_fill_height();
    if most < MIN_DEPTH {
        return Err(PlanError::invalid("holder", format!("the bin is too low for pockets: its fill must be at least {} mm high", format_number(input.lowest_fill_height() + MIN_DEPTH))));
    }
    if input.holder_depth > most + 1e-9 {
        return Err(PlanError::invalid("holderDepth", format!("must be at most {} mm, to leave the bin its floor", format_number((most * 100.0).floor() / 100.0))));
    }
    if input.holder_depth > 0.0 {
        return Ok(input.holder_depth);
    }
    Ok(match input.holder {
        Some(Holder::Preset(preset)) => preset.depth,
        _ => OWN_DEPTH,
    }
    .min(most))
}

/// Cuts the holder's pockets into `body`, whose walls end at `top`. `input` is the bin as given,
/// checked when it was parsed.
pub fn cut_pockets(plan: &mut Plan, scope: &str, input: &BinInput, top: &Dim, body: &Value) {
    let (Some(pocket), Ok(l), Ok(depth)) = (input.holder_pocket(), layout(input), pocket_depth(input)) else { return };
    let mm = |v: f64| format!("{} mm", format_number(v));
    // Above a fill part way up, the cut starts over the rounded bottom edge of the space.
    let (z, over) = match input.fill_depth() {
        Some(down) => {
            let over = down.min(BIN_CORNER_FILLET_RADIUS);
            (top - &Dim::length(down - over), over)
        }
        None => (top.clone(), 0.0),
    };
    let sketch = format!("{scope} Holder sketch");
    plan.push("Holder sketch", "sketch.create", json!({"plane": "XY", "offset": z.length_expr(), "name": sketch}));
    let [x, y] = l.first;
    match pocket {
        Pocket::Round(d) => plan.push("Holder pocket", "sketch.circle.center", json!({"center": [mm(x), mm(y)], "radius": mm(d / 2.0)})),
        Pocket::Rectangle(w, h) => plan.push("Holder pocket", "sketch.rectangle.two_point", json!({"p0": [mm(x - w / 2.0), mm(y - h / 2.0)], "p1": [mm(x + w / 2.0), mm(y + h / 2.0)]})),
        Pocket::Hexagon(flats) => {
            let r = flats / 3f64.sqrt();
            let points: Vec<[String; 2]> = (0..6)
                .map(|i| {
                    let a = (30.0 + 60.0 * i as f64).to_radians();
                    [mm(x + r * a.cos()), mm(y + r * a.sin())]
                })
                .collect();
            plan.push("Holder pocket", "sketch.line", json!({"points": points, "closed": true}));
        }
    }
    let [columns, rows] = l.count;
    if columns * rows > 1 {
        let mut args = json!({"entities": reply_ref("Holder pocket", "/created/curves")});
        // One row, or one column, or both.
        if columns > 1 {
            args["count"] = json!(columns);
            args["spacing"] = json!(mm(l.step[0]));
            args["dir"] = json!([1, 0]);
            if rows > 1 {
                args["count2"] = json!(rows);
                args["spacing2"] = json!(mm(l.step[1]));
                args["dir2"] = json!([0, 1]);
            }
        } else {
            args["count"] = json!(rows);
            args["spacing"] = json!(mm(l.step[1]));
            args["dir"] = json!([0, 1]);
        }
        plan.push("Holder pattern", "sketch.pattern.rectangular", args);
    }
    plan.push("Holder sketch finish", "sketch.finish", json!({}));
    let cut = |name: &str| json!({"sketch": sketch, "distance": mm(depth + over), "direction": "negative", "operation": "cut", "targets": [body], "name": format!("{scope} {name}")});
    if input.shape_feet().is_none() {
        plan.push("Holder pockets", "solid.extrude", cut("Holder pockets"));
        return;
    }
    for (i, some) in l.kept.chunks(PICKS).enumerate() {
        let name = if i == 0 { "Holder pockets".to_string() } else { format!("Holder pockets {}", i + 1) };
        let mut args = cut(&name);
        args["profiles"] = some.iter().map(|(c, r)| json!({"point": [x + *c as f64 * l.step[0], y + *r as f64 * l.step[1]]})).collect();
        plan.push(name, "solid.extrude", args);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::bin::plan_bin;
    use serde_json::json;

    fn bin(extra: Value) -> Result<BinInput, PlanError> {
        let mut params = json!({"binWidth": 2, "binLength": 2, "binHeight": 6, "binType": "Solid", "holder": "AA batteries"});
        for (k, v) in extra.as_object().unwrap() {
            params[k] = v.clone();
        }
        BinInput::parse(&params)
    }

    fn pockets(extra: Value) -> usize {
        layout(&bin(extra).unwrap()).unwrap().kept.len()
    }

    fn refused(extra: Value) -> (String, String) {
        match bin(extra).unwrap_err() {
            PlanError::InvalidInput { field, reason } => (field, reason),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_rectangular_bin_takes_as_many_pockets_as_fit() {
        assert_eq!(pockets(json!({})), 16);
        assert_eq!(pockets(json!({"binWidth": 1})), 8);
        assert_eq!(pockets(json!({"holder": "D batteries"})), 4);
        // A wider wall leaves room for fewer.
        assert_eq!(pockets(json!({"holderWall": 8})), 9);
        // An overhang is solid too, and gives room.
        assert!(pockets(json!({"hasOverhang": true, "overhangRight": 20})) > 16);
    }

    #[test]
    fn pockets_keep_the_wall_between_them_and_stay_clear_of_the_lip() {
        for name in PRESETS.iter().map(|p| p.name) {
            for shape in [json!({}), json!({"hasCustomShape": true, "shapeCells": "#./##"})] {
                let mut extra = shape;
                extra["holder"] = json!(name);
                let input = bin(extra).unwrap();
                let l = layout(&input).unwrap();
                let [w, d] = input.holder_pocket().unwrap().size();
                assert!(l.count[0] == 1 || l.step[0] >= w + 2.0 - 1e-9, "{name}");
                assert!(l.count[1] == 1 || l.step[1] >= d + 2.0 - 1e-9, "{name}");
                for (c, r) in &l.kept {
                    let (x, y) = (l.first[0] + *c as f64 * l.step[0], l.first[1] + *r as f64 * l.step[1]);
                    // The light lip is 1.9 mm in from the outline of the 83.5 mm bin.
                    assert!(x - w / 2.0 > 1.9 && x + w / 2.0 < 83.5 - 1.9 && y - d / 2.0 > 1.9 && y + d / 2.0 < 83.5 - 1.9, "{name}: {x}, {y}");
                    // The L leaves out the cell at the back right.
                    assert!(input.shape_feet().is_none() || x + w / 2.0 < 41.5 - 1.9 || y + d / 2.0 < 41.5 - 1.9, "{name}: {x}, {y}");
                }
            }
        }
    }

    #[test]
    fn a_shape_keeps_the_pockets_wholly_inside_it() {
        // Four in each of the L's three cells: a grid over the whole bin would lose a row.
        assert_eq!(pockets(json!({"hasCustomShape": true, "shapeCells": "#./##"})), 12);
        assert_eq!(pockets(json!({"hasCustomShape": true, "shapeCells": "#./##", "holder": "D batteries"})), 3);
        // A shape of every cell is a plain bin.
        assert_eq!(pockets(json!({"hasCustomShape": true, "shapeCells": "##/##"})), 16);
        // Half feet.
        assert!(pockets(json!({"isHalfGrid": true, "hasCustomShape": true, "shapeCells": "##../##../####/####"})) >= 12);
    }

    #[test]
    fn a_pocket_that_fits_nowhere_is_refused() {
        let (field, reason) = refused(json!({"holder": "D batteries", "binWidth": 0.5}));
        assert_eq!(field, "holder");
        assert!(reason.contains("34.8") && reason.contains("wider"), "{reason}");
        let (field, reason) = refused(json!({"holder": "Rectangular pocket", "holderWidth": 60, "holderLength": 60, "hasCustomShape": true, "shapeCells": "#./##"}));
        assert_eq!(field, "holder");
        assert!(reason.contains("shape"), "{reason}");
    }

    #[test]
    fn the_depth_stays_above_the_floor() {
        // 6 units: the walls end at 42 mm, the floor is 6 mm.
        assert_eq!(pocket_depth(&bin(json!({})).unwrap()), Ok(25.0));
        assert_eq!(pocket_depth(&bin(json!({"holderDepth": 36})).unwrap()), Ok(36.0));
        let (field, reason) = refused(json!({"holderDepth": 36.5}));
        assert_eq!((field.as_str(), reason.contains("36 mm")), ("holderDepth", true), "{reason}");
        // A preset is made shallower in a low bin.
        assert_eq!(pocket_depth(&bin(json!({"binHeight": 3})).unwrap()), Ok(15.0));
        // From the fill, when the bin is filled part way.
        assert_eq!(pocket_depth(&bin(json!({"solidFillHeight": 20})).unwrap()), Ok(14.0));
        assert_eq!(refused(json!({"solidFillHeight": 7})).0, "holder");
    }

    #[test]
    fn only_a_solid_bin_with_a_body_is_a_holder() {
        for extra in [json!({"binType": "Hollow"}), json!({"binType": "Shelled"}), json!({"generateBody": false})] {
            assert_eq!(bin(extra).unwrap().holder_pocket(), None);
        }
        assert_eq!(bin(json!({"holder": "None"})).unwrap().holder_pocket(), None);
        assert_eq!(refused(json!({"holder": "Bananas"})).0, "holder");
    }

    #[test]
    fn more_pockets_than_a_sketch_pattern_takes_are_refused() {
        let (field, reason) = refused(json!({"binWidth": 8, "binLength": 8, "holder": "microSD cards"}));
        assert_eq!(field, "holder");
        assert!(reason.contains("500"), "{reason}");
    }

    #[test]
    fn many_pockets_take_no_more_steps_than_two() {
        let steps = |extra: Value| plan_bin(&bin(extra).unwrap(), &[]).plan.steps.into_iter().filter(|s| s.name.starts_with("Holder")).collect::<Vec<_>>();
        let small = steps(json!({"binWidth": 1, "binLength": 1}));
        assert_eq!(small.iter().map(|s| s.command.as_str()).collect::<Vec<_>>(), ["sketch.create", "sketch.circle.center", "sketch.pattern.rectangular", "sketch.finish", "solid.extrude"]);
        assert_eq!(steps(json!({"binWidth": 5, "binLength": 5})).len(), small.len());
        // A shape's cut picks its pockets by a point inside each, a hundred to a cut at most.
        let shaped = steps(json!({"hasCustomShape": true, "shapeCells": "#./##"}));
        assert_eq!(shaped.last().unwrap().args["profiles"].as_array().unwrap().len(), 12);
        let many = steps(json!({"holder": "microSD cards", "hasCustomShape": true, "shapeCells": "#./##"}));
        assert!(many.iter().filter(|s| s.command == "solid.extrude").all(|s| s.args["profiles"].as_array().unwrap().len() <= 100));
        // One pocket needs no pattern.
        assert_eq!(steps(json!({"binWidth": 1, "binLength": 1, "holder": "D batteries"})).len(), 4);
    }

    #[test]
    fn a_dialog_choice_is_every_preset_or_a_size_of_your_own() {
        let manifest: Value = serde_json::from_str(include_str!("../../../gridfinity-generator/plugin.json")).unwrap();
        let entry = manifest["runtime"]["entries"].as_array().unwrap().iter().find(|e| e["name"] == "bin").unwrap();
        let mut names = vec!["None"];
        names.extend(PRESETS.iter().map(|p| p.name));
        names.extend(["Round pocket", "Rectangular pocket"]);
        assert_eq!(entry["input_schema"]["properties"]["holder"]["enum"], json!(names));
        assert!(names[1..].iter().all(|n| matches!(Holder::parse(n), Ok(Some(_)))));
    }
}
