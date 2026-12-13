//! Labels on the tab (port of `labelGenerator.createLabel` and `binBodyGenerator.createTabLabel`):
//! an icon at the left as tall as the letters can be at most, the text after it standing on the
//! icon's bottom; text alone is centred. Outlined labels are walls 1 µm thin that split the tab
//! face into regions a slicer can colour; engraved ones are cut, embossed ones stand up.
//!
//! The text's size is only known once SolidCraft draws it, so a computed step measures it
//! (`sketch.inspect`) and sizes and places it (`sketch.edit_text`). The label is drawn where it
//! is now and moved by expressions, so it follows the parameters as Fusion's does.

use super::consts::{BIN_LABEL_DEPTH, BIN_LABEL_ICON_GAP, BIN_LABEL_MARGIN, BIN_LABEL_SIDE_MARGIN, BIN_LABEL_TEXT_HEIGHT_RATIO};
use super::dim::{Dim, format_number};
use super::foot::flatten_targets;
use super::icons::{Icon, Shape};
use super::input::LabelStyle;
use super::{Plan, reply_ref};
use serde_json::{Value, json};

pub struct LabelInput<'a> {
    pub scope: &'a str,
    pub name: &'a str,
    /// The text parameter, `None` for an icon alone.
    pub text_parameter: Option<&'a str>,
    pub icon: Option<&'static Icon>,
    pub style: LabelStyle,
    pub bold: bool,
    pub font: &'a str,
    /// The text's size in mm; zero makes it as big as the label takes.
    pub text_size: f64,
    /// The tab between these x, its back top corner at `back_y` and `top`.
    pub min_x: &'a Dim,
    pub max_x: &'a Dim,
    pub back_y: &'a Dim,
    pub top: &'a Dim,
    pub tab_width: f64,
    /// Degrees.
    pub tilt: f64,
    pub body: &'a Value,
}

/// The label box and how its content is laid out, in the current values.
#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    pub z: f64,
    pub origin_y: f64,
    pub length: f64,
    pub content_min_x: f64,
    pub content_min_y: f64,
    pub content_width: f64,
    pub content_height: f64,
    pub icon_size: f64,
    pub icon_min_y: f64,
}

/// The label area on a tab: on a tilted top as long as the slope.
pub fn layout(min_x: f64, max_x: f64, back_y: f64, z: f64, tab_width: f64, tilt: f64, icon: Option<&Icon>, has_text: bool) -> Layout {
    let length = tab_width / tilt.to_radians().cos();
    let origin_y = back_y - length;
    let content_width = max_x - min_x - BIN_LABEL_SIDE_MARGIN * 2.0;
    let content_height = length - BIN_LABEL_MARGIN * 2.0;
    let mut icon_size = content_height * BIN_LABEL_TEXT_HEIGHT_RATIO;
    if let Some(icon) = icon {
        icon_size = icon_size.min(content_width / icon.aspect());
        if !has_text {
            icon_size = content_height.min(content_width / icon.aspect());
        }
    }
    Layout {
        z,
        origin_y,
        length,
        content_min_x: min_x + BIN_LABEL_SIDE_MARGIN,
        content_min_y: origin_y + BIN_LABEL_MARGIN,
        content_width,
        content_height,
        icon_size,
        icon_min_y: origin_y + BIN_LABEL_MARGIN + (content_height - icon_size) / 2.0,
    }
}

/// Bounds of the drawn curves in a `sketch.inspect` reply's `curves`: lines, and conics (exact
/// for parabolic ones, their control polygon otherwise).
pub fn curve_bounds(curves: &Value) -> Option<[f64; 4]> {
    let mut b = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
    let mut add = |p: [f64; 2]| {
        b[0] = b[0].min(p[0]);
        b[1] = b[1].min(p[1]);
        b[2] = b[2].max(p[0]);
        b[3] = b[3].max(p[1]);
    };
    let point = |v: &Value| -> Option<[f64; 2]> { Some([v.get(0)?.as_f64()?, v.get(1)?.as_f64()?]) };
    for c in curves.as_array()? {
        if c["construction"].as_bool() == Some(true) {
            continue;
        }
        let (Some(s), Some(e)) = (point(&c["start_at"]), point(&c["end_at"])) else { continue };
        add(s);
        add(e);
        if let Some(a) = point(&c["apex_at"]) {
            if (c["rho"].as_f64().unwrap_or(0.5) - 0.5).abs() < 1e-9 {
                // A quadratic Bezier: its extremes where the derivative is zero, per axis.
                for axis in 0..2 {
                    let d = s[axis] - 2.0 * a[axis] + e[axis];
                    if d.abs() > 1e-12 {
                        let t = (s[axis] - a[axis]) / d;
                        if t > 0.0 && t < 1.0 {
                            let q = |i: usize| (1.0 - t) * (1.0 - t) * s[i] + 2.0 * t * (1.0 - t) * a[i] + t * t * e[i];
                            add([q(0), q(1)]);
                        }
                    }
                }
            } else {
                add(a);
            }
        }
    }
    b[0].is_finite().then_some(b)
}

/// The computed step that sizes and places the text: from the text drawn at the content height
/// and its measured curves, the height that fits the letters into the label and where they go.
fn place_text(args: &Value) -> Result<Value, String> {
    let link = args["text"]["link"].as_str().ok_or("the text has no link id")?;
    // The sketch may hold other labels' texts: measure this text's own curves.
    let own: Vec<&str> = args["text"]["curves"].as_array().map(|c| c.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
    let curves: Vec<Value> = args["curves"]
        .as_array()
        .map(|all| all.iter().filter(|c| own.is_empty() || c["id"].as_str().is_some_and(|id| own.contains(&id))).cloned().collect())
        .unwrap_or_default();
    let [x0, y0, x1, y1] = curve_bounds(&Value::Array(curves)).ok_or("the text has no curves")?;
    let (w, h) = (x1 - x0, y1 - y0);
    if w <= 0.0 || h <= 0.0 {
        return Err("the text has no size".into());
    }
    let f = |k: &str| args["layout"][k].as_f64().unwrap_or(0.0);
    let (height0, content_w, content_h, min_x, min_y) = (f("drawn_height"), f("content_width"), f("content_height"), f("content_min_x"), f("content_min_y"));
    let (icon_w, gap, icon_min_y) = (f("icon_width"), f("gap"), f("icon_min_y"));
    let has_icon = args["layout"]["has_icon"].as_bool().unwrap_or(false);
    let mut scale = (content_h * BIN_LABEL_TEXT_HEIGHT_RATIO / h).min((content_w - icon_w - gap).max(0.0) / w);
    // A set size, unless the text does not fit the label at it.
    let text_size = f("text_size");
    if text_size > 0.0 && height0 > 0.0 {
        scale = scale.min(text_size / height0);
    }
    // The text was drawn at the origin; its curves scale about it.
    let at = if has_icon {
        // After the icon and the gap, standing on the icon's bottom.
        [min_x + icon_w + gap - x0 * scale, icon_min_y - y0 * scale]
    } else {
        // In the middle of the label.
        [min_x + content_w / 2.0 - (x0 + x1) / 2.0 * scale, min_y + content_h / 2.0 - (y0 + y1) / 2.0 * scale]
    };
    // Relative to the tab's corner expressions, so the text follows the parameters.
    let relative = |value: f64, expr: &Value, at: f64| -> Value {
        match expr.as_str() {
            Some(e) if !e.is_empty() => json!(format!("({e}) + ({} mm)", super::dim::format_number(value - at))),
            _ => json!(value),
        }
    };
    let at = [
        relative(at[0], &args["layout"]["x_expr"], f("x_value")),
        relative(at[1], &args["layout"]["y_expr"], f("y_value")),
    ];
    Ok(json!({"link": link, "height": height0 * scale, "at": at}))
}

/// SolidCraft's built-in font, which a plugin run can always use. It has no bold face.
pub const BUILT_IN_FONT: &str = "Liberation Sans";

/// Whether `font` names the built-in font: SolidCraft refuses it bold.
fn is_built_in(font: &str) -> bool {
    font.is_empty() || font.eq_ignore_ascii_case(BUILT_IN_FONT)
}

/// Draws the text of a label into the active sketch, sized and placed by a computed step.
fn draw_text(plan: &mut Plan, input: &LabelInput, parameter: &str, sketch: &str, lay: &Layout, icon_width: f64, gap: f64) {
    let name = input.name;
    let bold = input.bold && !is_built_in(input.font);
    let mut text = json!({"text_expression": parameter, "at": [0, 0], "height": lay.content_height, "bold": bold});
    if !input.font.is_empty() {
        text["font"] = json!(input.font);
    }
    plan.push(format!("{name} text"), "sketch.text", text);
    plan.push(format!("{name} text measure"), "sketch.inspect", json!({"sketch": sketch}));
    plan.push_computed(
        format!("{name} text place"),
        "sketch.edit_text",
        json!({
            "text": reply_ref(&format!("{name} text"), ""),
            "curves": reply_ref(&format!("{name} text measure"), "/curves"),
            "layout": {
                "drawn_height": lay.content_height, "content_width": lay.content_width, "content_height": lay.content_height,
                "content_min_x": lay.content_min_x, "content_min_y": lay.content_min_y,
                "icon_width": icon_width, "gap": gap, "icon_min_y": lay.icon_min_y, "has_icon": input.icon.is_some(), "text_size": input.text_size,
                "x_expr": input.min_x.length_expr(), "x_value": input.min_x.value,
                "y_expr": input.back_y.length_expr(), "y_value": input.back_y.value,
            },
        }),
        place_text,
    );
}

/// Draws the icon of a label into the active sketch, scaled to the icon size, its bottom left
/// corner at the start of the content, y flipped.
fn draw_icon(plan: &mut Plan, input: &LabelInput, icon: &Icon, lay: &Layout) {
    let name = input.name;
    let b = icon.bounds();
    let s = lay.icon_size / (b[3] - b[1]);
    // Relative to the tab's corner expressions, so the icon follows the parameters.
    let (x_expr, y_expr) = (input.min_x.length_expr(), input.back_y.length_expr());
    let (x0, y0) = (input.min_x.value, input.back_y.value);
    let to_sketch = |p: [f64; 2]| {
        let (x, y) = (lay.content_min_x + (p[0] - b[0]) * s, lay.icon_min_y + (b[3] - p[1]) * s);
        [format!("({x_expr}) + ({} mm)", format_number(x - x0)), format!("({y_expr}) + ({} mm)", format_number(y - y0))]
    };
    for (i, shape) in icon.shapes().iter().enumerate() {
        match shape {
            Shape::Polygon(points) => {
                let points: Vec<[String; 2]> = points.iter().map(|p| to_sketch(*p)).collect();
                plan.push(format!("{name} icon loop {}", i + 1), "sketch.line", json!({"points": points, "closed": true, "infer": false}));
            }
            Shape::Circle { center, radius } => {
                plan.push(format!("{name} icon loop {}", i + 1), "sketch.circle.center", json!({"center": to_sketch(*center), "radius": radius * s}));
            }
        }
    }
}

fn label_layout(input: &LabelInput) -> (Layout, f64, f64) {
    let lay = layout(input.min_x.value, input.max_x.value, input.back_y.value, input.top.value, input.tab_width, input.tilt, input.icon, input.text_parameter.is_some());
    let gap = if input.icon.is_some() { BIN_LABEL_ICON_GAP } else { 0.0 };
    let icon_width = input.icon.map_or(0.0, |i| lay.icon_size * i.aspect());
    (lay, icon_width, gap)
}

/// Outlined labels. Fusion cuts walls 1 µm thin along them, only to split the tab tops into
/// regions a slicer can colour. SolidCraft's thin extrude takes one loop only, so the tab tops are
/// split along the labels' curves instead: the same regions, without the walls. All of a bin's
/// labels go into one text sketch and one icon sketch, split in one go each: a split after
/// another cannot always find its face again.
pub fn outline_labels(plan: &mut Plan, scope: &str, inputs: &[LabelInput], body: &Value) {
    let Some(first) = inputs.first() else { return };
    let z = first.top.value;
    let mut faces = vec![];
    for input in inputs {
        let (lay, _, _) = label_layout(input);
        // A point on the tab top in the label's front margin, clear of the wall and lip behind it.
        let front = lay.origin_y + BIN_LABEL_MARGIN / 2.0;
        let z_at = z - (input.back_y.value - front) * input.tilt.to_radians().tan();
        faces.push(super::dim::pick([(input.min_x.value + input.max_x.value) / 2.0, front, z_at]));
    }
    let mut sketches = vec![];
    if inputs.iter().any(|i| i.text_parameter.is_some()) {
        let sketch = format!("{scope} Labels text sketch");
        // At the tab top's expression, so the sketch follows the height parameters.
        plan.push("labels text sketch", "sketch.create", json!({"plane": "XY", "offset": first.top.length_expr(), "name": sketch}));
        for input in inputs {
            if let Some(parameter) = input.text_parameter {
                let (lay, icon_width, gap) = label_layout(input);
                draw_text(plan, input, parameter, &sketch, &lay, icon_width, gap);
            }
        }
        plan.push("labels text sketch finish", "sketch.finish", json!({}));
        sketches.push(sketch);
    }
    if inputs.iter().any(|i| i.icon.is_some()) {
        let sketch = format!("{scope} Labels icon sketch");
        plan.push("labels icon sketch", "sketch.create", json!({"plane": "XY", "offset": first.top.length_expr(), "name": sketch}));
        for input in inputs {
            if let Some(icon) = input.icon {
                let (lay, _, _) = label_layout(input);
                draw_icon(plan, input, icon, &lay);
            }
        }
        plan.push("labels icon sketch finish", "sketch.finish", json!({}));
        sketches.push(sketch);
    }
    for (i, sketch) in sketches.iter().enumerate() {
        plan.push(
            format!("labels split {}", i + 1),
            "solid.split_face",
            json!({"faces": faces, "body": body, "sketch": sketch, "loops": true, "name": format!("{scope} Labels split {}", i + 1)}),
        );
    }
}

/// Adds an engraved or embossed label and cuts it from the body or joins it to it. A label body
/// of its own stands on the tab (raised), or fills the cut it makes (inlaid, flush). Returns the
/// label's own bodies, which move with the bin.
pub fn label(plan: &mut Plan, input: &LabelInput) -> Vec<Value> {
    let (scope, name) = (input.scope, input.name);
    let width = input.max_x - input.min_x;
    let z = input.top.value;
    let (lay, icon_width, gap) = label_layout(input);
    let mut sketches: Vec<String> = vec![];
    if let Some(parameter) = input.text_parameter {
        let sketch = format!("{scope} {name} text sketch");
        plan.push(format!("{name} text sketch"), "sketch.create", json!({"plane": "XY", "offset": format!("{} mm", format_number(z)), "name": sketch}));
        draw_text(plan, input, parameter, &sketch, &lay, icon_width, gap);
        plan.push(format!("{name} text sketch finish"), "sketch.finish", json!({}));
        sketches.push(sketch);
    }
    if let Some(icon) = input.icon {
        let sketch = format!("{scope} {name} icon sketch");
        plan.push(format!("{name} icon sketch"), "sketch.create", json!({"plane": "XY", "offset": format!("{} mm", format_number(z)), "name": sketch}));
        draw_icon(plan, input, icon, &lay);
        plan.push(format!("{name} icon sketch finish"), "sketch.finish", json!({}));
        sketches.push(sketch);
    }
    if sketches.is_empty() {
        return vec![];
    }
    let mut bodies = vec![];
    for (i, sketch) in sketches.iter().enumerate() {
        let step = format!("{name} extrude {}", i + 1);
        let kind = if i == 0 && input.text_parameter.is_some() { "text" } else { "icon" };
        // Each extrude its own body name: SolidCraft 0.53 calls a body whose name is taken
        // "Body1", and a rename after the run cannot find it again.
        let mut extrude = json!({
            "sketch": sketch, "distance": format!("{} mm", format_number(BIN_LABEL_DEPTH)), "operation": "new",
            "name": format!("{scope} {name} {kind}"), "body_name": format!("{name} {kind}"),
        });
        match input.style {
            LabelStyle::Embossed | LabelStyle::RaisedBody => {}
            LabelStyle::Engraved | LabelStyle::InlaidBody => extrude["direction"] = json!("negative"),
            LabelStyle::Outline => unreachable!("outline labels split the face, see outline_labels"),
        }
        plan.push(step.clone(), "solid.extrude", extrude);
        bodies.push(reply_ref(&step, "/created_bodies"));
    }
    let bodies_list = flatten_targets(bodies.clone());
    if input.tilt != 0.0 {
        // Turning about +X takes the front edge down.
        plan.push(
            format!("{name} tilt"),
            "solid.move",
            json!({"bodies": bodies_list, "axis": [1, 0, 0], "angle": format!("{} deg", format_number(input.tilt)), "origin": [0, lay.origin_y + lay.length, z], "name": format!("{scope} {name} tilt")}),
        );
    }
    // Drawn where the label is now; the move follows the parameters from there. Text alone stays in
    // the middle of the label, an icon and its text at its left.
    let shift_x = if input.icon.is_none() {
        &(input.min_x + &(&width / 2.0)) - &Dim::length(input.min_x.value + width.value / 2.0)
    } else {
        input.min_x - &Dim::length(input.min_x.value)
    };
    let shift_y = input.back_y - &Dim::length(input.back_y.value);
    let shift_z = input.top - &Dim::length(input.top.value);
    if shift_x.is_expression || shift_y.is_expression || shift_z.is_expression {
        plan.push(
            format!("{name} placement"),
            "solid.move",
            json!({"bodies": bodies_list, "translate": [shift_x.length_expr(), shift_y.length_expr(), shift_z.length_expr()], "name": format!("{scope} {name} placement")}),
        );
    }
    match input.style {
        LabelStyle::RaisedBody => bodies,
        LabelStyle::InlaidBody => {
            plan.push(
                format!("{name} inlay cut"),
                "solid.combine",
                json!({"target": input.body, "tools": bodies_list, "operation": "cut", "keep_tools": true, "name": format!("{scope} {name} inlay cut")}),
            );
            bodies
        }
        _ => {
            let operation = if input.style == LabelStyle::Embossed { "join" } else { "cut" };
            plan.push(format!("{name} {operation}"), "solid.combine", json!({"target": input.body, "tools": bodies_list, "operation": operation, "name": format!("{scope} {name} {operation}")}));
            vec![]
        }
    }
}

/// The `solid.combine` arguments that join a bin's label pieces (`bodies`) into the first one,
/// letters that touch nothing included; `null`, which leaves the step out, for a single piece.
pub fn join_pieces(args: &Value) -> Result<Value, String> {
    let bodies = args["bodies"].as_array().ok_or("no label bodies")?;
    if bodies.len() < 2 {
        return Ok(Value::Null);
    }
    Ok(json!({"target": bodies[0], "tools": bodies[1..], "operation": "join", "touching": "one_body", "name": args["name"]}))
}

/// The first body of a step's `created_bodies`, from a reference to the whole list.
pub fn first_body(bodies: &Value) -> Value {
    let pointer = bodies["pointer"].as_str().unwrap_or("");
    reply_ref(bodies["$reply"].as_str().unwrap_or(""), &format!("{pointer}/0"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::icons::icon;

    #[test]
    fn an_engraved_label_is_cut_and_moved_with_the_parameters() {
        let mut plan = Plan::default();
        let (min, max, back, top) = (Dim::length(1.2), Dim::parameter("x", 82.3), Dim::parameter("b", 40.3), Dim::parameter("t", 15.5));
        label(&mut plan, &LabelInput {
            scope: "gf_bin_1", name: "Label", text_parameter: Some("gf_bin_1_label"), icon: None, style: LabelStyle::Engraved, bold: true, font: "Arial", text_size: 0.0,
            min_x: &min, max_x: &max, back_y: &back, top: &top, tab_width: 13.0, tilt: 0.0, body: &json!("Bin"),
        });
        assert_eq!(plan.steps.iter().find(|s| s.name == "Label extrude 1").unwrap().args["direction"], "negative");
        assert!(plan.steps.iter().any(|s| s.name == "Label placement"));
        assert_eq!(plan.steps.last().unwrap().args["operation"], "cut");
    }

    #[test]
    fn the_built_in_font_is_never_asked_for_bold() {
        let (min, max, back, top) = (Dim::length(1.2), Dim::parameter("x", 82.3), Dim::parameter("b", 40.3), Dim::parameter("t", 15.5));
        let bold_sent = |font| {
            let mut plan = Plan::default();
            label(&mut plan, &LabelInput {
                scope: "gf_bin_1", name: "Label", text_parameter: Some("gf_bin_1_label"), icon: None, style: LabelStyle::Engraved, bold: true, font, text_size: 0.0,
                min_x: &min, max_x: &max, back_y: &back, top: &top, tab_width: 13.0, tilt: 0.0, body: &json!("Bin"),
            });
            plan.steps.iter().find(|s| s.name == "Label text").unwrap().args["bold"].clone()
        };
        assert_eq!(bold_sent("Arial"), json!(true));
        assert_eq!(bold_sent(BUILT_IN_FONT), json!(false));
        assert_eq!(bold_sent("liberation sans"), json!(false));
        assert_eq!(bold_sent(""), json!(false));
    }

    #[test]
    fn a_labels_pieces_are_joined_into_one_body_unless_there_is_one() {
        let joined = join_pieces(&json!({"bodies": ["A", "A (2)", "Body1"], "name": "gf_bin_1 Label join"})).unwrap();
        assert_eq!(joined, json!({"target": "A", "tools": ["A (2)", "Body1"], "operation": "join", "touching": "one_body", "name": "gf_bin_1 Label join"}));
        assert_eq!(join_pieces(&json!({"bodies": ["A"]})).unwrap(), Value::Null);
        assert_eq!(first_body(&reply_ref("Label extrude 1", "/created_bodies")), reply_ref("Label extrude 1", "/created_bodies/0"));
    }

    #[test]
    fn a_label_body_of_its_own_stands_on_the_tab_or_fills_its_cut() {
        let (min, max, back, top) = (Dim::length(1.2), Dim::parameter("x", 82.3), Dim::parameter("b", 40.3), Dim::parameter("t", 15.5));
        let run = |style| {
            let mut plan = Plan::default();
            let bodies = label(&mut plan, &LabelInput {
                scope: "gf_bin_1", name: "Label", text_parameter: Some("gf_bin_1_label"), icon: icon("Hex nut"), style, bold: true, font: "Arial", text_size: 0.0,
                min_x: &min, max_x: &max, back_y: &back, top: &top, tab_width: 13.0, tilt: 0.0, body: &json!("Bin"),
            });
            (plan, bodies)
        };
        // Raised: extruded up, and never joined to the bin.
        let (plan, bodies) = run(LabelStyle::RaisedBody);
        assert!(plan.steps.iter().find(|s| s.name == "Label extrude 1").unwrap().args.get("direction").is_none());
        assert!(plan.steps.iter().all(|s| s.command != "solid.combine"));
        assert_eq!(bodies, [reply_ref("Label extrude 1", "/created_bodies"), reply_ref("Label extrude 2", "/created_bodies")]);
        // Inlaid: extruded down, cut from the bin, and kept.
        let (plan, bodies) = run(LabelStyle::InlaidBody);
        assert_eq!(plan.steps.iter().find(|s| s.name == "Label extrude 1").unwrap().args["direction"], "negative");
        let cut = plan.steps.last().unwrap();
        assert_eq!((cut.args["operation"].as_str(), cut.args["keep_tools"].as_bool()), (Some("cut"), Some(true)));
        assert_eq!(bodies.len(), 2);
        // The other styles leave no body of their own.
        assert!(run(LabelStyle::Engraved).1.is_empty());
        assert!(run(LabelStyle::Embossed).1.is_empty());
    }

    #[test]
    fn the_default_tab_label_is_7_9_mm_tall() {
        let lay = layout(1.2, 82.3, 40.3, 15.5, 13.0, 0.0, None, true);
        assert!((lay.content_height - 11.0).abs() < 1e-9);
        assert!((lay.icon_size - 7.9).abs() < 1e-9);
        assert!((lay.content_min_y - 28.3).abs() < 1e-9);
    }

    #[test]
    fn a_tilted_label_is_as_long_as_the_slope() {
        let lay = layout(0.0, 50.0, 40.0, 10.0, 20.0, 45.0, None, true);
        assert!((lay.length - 20.0 * 2f64.sqrt()).abs() < 1e-9);
    }

    #[test]
    fn an_icon_alone_takes_the_label_height() {
        let lay = layout(0.0, 50.0, 40.0, 10.0, 13.0, 0.0, icon("Hex nut"), false);
        assert!((lay.icon_size - 11.0).abs() < 1e-9);
    }

    #[test]
    fn parabolic_curves_are_bounded_exactly() {
        let curves = json!([
            {"type": "line", "start_at": [0.0, 0.0], "end_at": [1.0, 0.0]},
            {"type": "conic", "start_at": [1.0, 0.0], "apex_at": [2.0, 1.0], "end_at": [1.0, 2.0], "rho": 0.5},
            {"type": "line", "construction": true, "start_at": [9.0, 9.0], "end_at": [9.0, 9.0]}
        ]);
        let b = curve_bounds(&curves).unwrap();
        assert!((b[2] - 1.5).abs() < 1e-9);
        assert_eq!(b[3], 2.0);
    }

    #[test]
    fn text_alone_is_centred_and_fits_the_height() {
        let args = json!({
            "text": {"link": "j1"},
            "curves": [{"start_at": [1.0, 0.0], "end_at": [21.0, 10.0]}],
            "layout": {"drawn_height": 11.0, "content_width": 77.5, "content_height": 11.0, "content_min_x": 3.0, "content_min_y": 28.3, "icon_width": 0.0, "gap": 0.0, "icon_min_y": 0.0, "has_icon": false},
        });
        let out = place_text(&args).unwrap();
        assert_eq!(out["link"], "j1");
        assert!((out["height"].as_f64().unwrap() - 11.0 * 0.79).abs() < 1e-9);
        let at = out["at"].as_array().unwrap();
        assert!((at[0].as_f64().unwrap() - (3.0 + 77.5 / 2.0 - 11.0 * 0.79)).abs() < 1e-9);
        let mut with_expr = args.clone();
        with_expr["layout"]["x_expr"] = json!("W");
        with_expr["layout"]["x_value"] = json!(1.0);
        let out = place_text(&with_expr).unwrap();
        assert!(out["at"][0].as_str().unwrap().starts_with("(W) + ("));
    }

    #[test]
    fn a_text_size_is_kept_unless_the_text_does_not_fit() {
        let args = |size: f64, end_x: f64| {
            json!({
                "text": {"link": "j1"},
                "curves": [{"start_at": [1.0, 0.0], "end_at": [end_x, 10.0]}],
                "layout": {"drawn_height": 11.0, "content_width": 77.5, "content_height": 11.0, "content_min_x": 3.0, "content_min_y": 28.3, "icon_width": 0.0, "gap": 0.0, "icon_min_y": 0.0, "has_icon": false, "text_size": size},
            })
        };
        let height = |size, end_x| place_text(&args(size, end_x)).unwrap()["height"].as_f64().unwrap();
        // Smaller than the tab takes: kept.
        assert!((height(5.0, 21.0) - 5.0).abs() < 1e-9);
        // Larger than the tab takes: as big as fits, as with no size.
        assert!((height(20.0, 21.0) - 11.0 * 0.79).abs() < 1e-9);
        // A long text still shrinks to the tab's width.
        assert!((height(5.0, 201.0) - 11.0 * 77.5 / 200.0).abs() < 1e-9);
    }

    #[test]
    fn an_outline_label_splits_the_tab_top() {
        let mut plan = Plan::default();
        let (min, max, back, top) = (Dim::length(1.2), Dim::parameter("x", 82.3), Dim::parameter("b", 40.3), Dim::parameter("t", 15.5));
        let body = json!("Bin");
        outline_labels(&mut plan, "gf_bin_1", &[LabelInput {
            scope: "gf_bin_1", name: "Label", text_parameter: Some("gf_bin_1_label"), icon: icon("Hex nut"), style: LabelStyle::Outline, bold: true, font: "Arial", text_size: 0.0,
            min_x: &min, max_x: &max, back_y: &back, top: &top, tab_width: 13.0, tilt: 0.0, body: &body,
        }], &body);
        let splits: Vec<&str> = plan.steps.iter().filter(|s| s.command == "solid.split_face").map(|s| s.name.as_str()).collect();
        assert_eq!(splits, ["labels split 1", "labels split 2"]);
        assert!(!plan.commands().contains(&"solid.extrude"));
        assert!(plan.steps.iter().find(|s| s.name == "Label text place").unwrap().compute.is_some());
    }
}
