//! The user parameters of a body, named with the next free prefix as the Fusion add-in finds it
//! (`parameterUtils.nextFreePrefix`, `binBuilder.py`, `baseplateBuilder.py`). The names are in
//! lower case with underscores, `gf_bin_1_base_width`, where Fusion writes `gfBin1_baseWidth`.
//! Parts made before keep their names; see `parts::form_params_now`.

use super::dim::{Dim, format_number};
use serde_json::{Value, json};

pub const BIN_BASE_NAME: &str = "gf_bin_";
pub const BASEPLATE_BASE_NAME: &str = "gf_plate_";

/// The parameter names, without prefix, that decide whether a bin prefix is taken.
pub const BIN_OWN_NAMES: [&str; 4] = ["height_u", "height_unit", "base_width", "base_length"];
/// The same for a baseplate.
pub const BASEPLATE_OWN_NAMES: [&str; 6] = ["base_width", "base_length", "padding_left", "padding_top", "padding_right", "padding_bottom"];

pub fn parameter_name(prefix: &str, name: &str) -> String {
    format!("{prefix}_{name}")
}

/// The first numbered prefix for which none of the body's parameter names are taken yet.
pub fn next_free_prefix(base: &str, own_names: &[&str], existing: &[String]) -> String {
    (1..)
        .map(|i| format!("{base}{i}"))
        .find(|prefix| own_names.iter().all(|n| !existing.contains(&parameter_name(prefix, n))))
        .expect("an unbounded range always has a free prefix")
}

/// The names in a `parameters.list` reply.
pub fn names_from_list(reply: &Value) -> Vec<String> {
    reply["parameters"]
        .as_array()
        .map(|items| items.iter().filter_map(|p| p["name"].as_str().map(String::from)).collect())
        .unwrap_or_default()
}

#[derive(Debug, Clone, PartialEq)]
pub enum Unit {
    Length,
    Unitless,
    Text,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Parameter {
    pub name: String,
    pub value: f64,
    /// A text parameter's text.
    pub text: String,
    pub unit: Unit,
    pub comment: String,
}

impl Parameter {
    pub fn dim(&self) -> Dim {
        Dim::parameter(&self.name, self.value)
    }

    /// The `parameters.add` arguments.
    pub fn add_args(&self) -> Value {
        match self.unit {
            Unit::Length => json!({"name": self.name, "expression": format!("{} mm", format_number(self.value)), "unit": "mm", "comment": self.comment}),
            Unit::Unitless => json!({"name": self.name, "expression": format_number(self.value), "unit": "", "comment": self.comment}),
            Unit::Text => json!({"name": self.name, "expression": self.text, "unit": "text", "comment": self.comment}),
        }
    }
}

/// A body's parameters, each created with `parameters.add`. (`parameters.import` would take one
/// call, but it needs the `file` command group because it can read a file.)
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ParameterSet {
    pub prefix: String,
    pub parameters: Vec<Parameter>,
}

impl ParameterSet {
    pub fn new(prefix: &str) -> ParameterSet {
        ParameterSet { prefix: prefix.into(), parameters: vec![] }
    }

    pub fn add(&mut self, name: &str, value: f64, unit: Unit, comment: &str) -> Dim {
        let parameter = Parameter { name: parameter_name(&self.prefix, name), value, text: String::new(), unit, comment: comment.into() };
        let dim = parameter.dim();
        self.parameters.push(parameter);
        dim
    }

    /// Adds a text parameter. Returns its name.
    pub fn add_text(&mut self, name: &str, text: &str, comment: &str) -> String {
        let full = parameter_name(&self.prefix, name);
        // A text parameter's expression is its text; quotes would end it early.
        let text = text.replace('\'', "\u{2019}");
        self.parameters.push(Parameter { name: full.clone(), value: 0.0, text, unit: Unit::Text, comment: comment.into() });
        full
    }

    /// One `parameters.add` step per parameter.
    pub fn add_to(&self, plan: &mut super::Plan) {
        for p in &self.parameters {
            plan.push(format!("parameter {}", p.name), "parameters.add", p.add_args());
        }
    }
}

/// The dims a bin is built from. A bin without a body has no height parameters, as in Fusion.
pub struct BinDims {
    pub base_width: Dim,
    pub base_length: Dim,
    /// The size in bases along X and Y, which Edit Part reads back from the Parameters table.
    pub width_u: Dim,
    pub length_u: Dim,
    pub height_u: Option<Dim>,
    pub height_unit: Option<Dim>,
}

/// A bin's parameters, in the Fusion order: base width, base length, then the size in bases (not
/// in Fusion), height, label texts, height unit. `labels` holds the label parameter names and texts.
pub fn bin_parameters(prefix: &str, base_width: f64, base_length: f64, size: (f64, f64), height: Option<(f64, f64)>, labels: &[(String, String)]) -> (ParameterSet, BinDims) {
    let mut set = ParameterSet::new(prefix);
    let base_width = set.add("base_width", base_width, Unit::Length, "Gridfinity bin base width unit");
    let base_length = set.add("base_length", base_length, Unit::Length, "Gridfinity bin base length unit");
    let width_u = set.add("width_u", size.0, Unit::Unitless, "Gridfinity bin width, in bases");
    let length_u = set.add("length_u", size.1, Unit::Unitless, "Gridfinity bin length, in bases");
    let (height_u, height_unit) = match height {
        Some((bin_height, height_unit)) => {
            let height_u = set.add("height_u", bin_height, Unit::Unitless, "Gridfinity bin height, in height units");
            for (name, text) in labels {
                set.add_text(name, text, "Gridfinity bin label text");
            }
            (Some(height_u), Some(set.add("height_unit", height_unit, Unit::Length, "Gridfinity bin height unit")))
        }
        None => (None, None),
    };
    (set, BinDims { base_width, base_length, width_u, length_u, height_u, height_unit })
}

/// Paddings per side: left, top, right, bottom.
#[derive(Debug, Clone, PartialEq)]
pub struct Paddings {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

pub struct BaseplateDims {
    pub base_width: Dim,
    pub base_length: Dim,
    /// A plate in grid units: its size in cells along X and Y, which Edit Part reads back.
    pub width_u: Option<Dim>,
    pub length_u: Option<Dim>,
    pub padding_left: Dim,
    pub padding_top: Dim,
    pub padding_right: Dim,
    pub padding_bottom: Dim,
}

/// A baseplate's parameters. Unused padding sides stay plain values, so no parameter is left
/// that drives nothing. `cells` is the size of a plate in grid units.
pub fn baseplate_parameters(prefix: &str, base_width: f64, base_length: f64, cells: Option<(u32, u32)>, paddings: Option<&Paddings>) -> (ParameterSet, BaseplateDims) {
    let mut set = ParameterSet::new(prefix);
    let base_width = set.add("base_width", base_width, Unit::Length, "Gridfinity baseplate base width unit");
    let base_length = set.add("base_length", base_length, Unit::Length, "Gridfinity baseplate base length unit");
    let (width_u, length_u) = match cells {
        Some((x, y)) => (
            Some(set.add("width_u", x as f64, Unit::Unitless, "Gridfinity baseplate width, in cells")),
            Some(set.add("length_u", y as f64, Unit::Unitless, "Gridfinity baseplate length, in cells")),
        ),
        None => (None, None),
    };
    let mut padding = |name: &str, label: &str, value: f64| -> Dim {
        if paddings.is_none() || value <= 0.0 {
            Dim::length(value.max(0.0))
        } else {
            set.add(name, value, Unit::Length, &format!("Gridfinity baseplate {label} padding"))
        }
    };
    let p = paddings.unwrap_or(&Paddings { left: 0.0, top: 0.0, right: 0.0, bottom: 0.0 });
    let dims = BaseplateDims {
        base_width,
        base_length,
        width_u,
        length_u,
        padding_left: padding("padding_left", "left", p.left),
        padding_top: padding("padding_top", "top", p.top),
        padding_right: padding("padding_right", "right", p.right),
        padding_bottom: padding("padding_bottom", "bottom", p.bottom),
    };
    (set, dims)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn first_prefix_in_an_empty_design() {
        assert_eq!(next_free_prefix(BIN_BASE_NAME, &BIN_OWN_NAMES, &[]), "gf_bin_1");
    }

    #[test]
    fn a_taken_prefix_is_skipped() {
        let existing = names(&["gf_bin_1_base_width", "Other"]);
        assert_eq!(next_free_prefix(BIN_BASE_NAME, &BIN_OWN_NAMES, &existing), "gf_bin_2");
    }

    #[test]
    fn a_gap_is_reused() {
        let existing = names(&["gf_bin_2_base_width"]);
        assert_eq!(next_free_prefix(BIN_BASE_NAME, &BIN_OWN_NAMES, &existing), "gf_bin_1");
    }

    #[test]
    fn bin_and_baseplate_prefixes_are_independent() {
        let existing = names(&["gf_bin_1_base_width"]);
        assert_eq!(next_free_prefix(BASEPLATE_BASE_NAME, &BASEPLATE_OWN_NAMES, &existing), "gf_plate_1");
    }

    #[test]
    fn names_come_from_a_list_reply() {
        let reply = json!({"parameters": [{"name": "a"}, {"name": "b"}], "count": 2});
        assert_eq!(names_from_list(&reply), names(&["a", "b"]));
        assert!(names_from_list(&json!({})).is_empty());
    }

    #[test]
    fn bin_parameters_in_fusion_order() {
        let (set, dims) = bin_parameters("gf_bin_1", 42.0, 42.0, (2.0, 1.5), Some((3.0, 7.0)), &[]);
        let listed: Vec<&str> = set.parameters.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(listed, ["gf_bin_1_base_width", "gf_bin_1_base_length", "gf_bin_1_width_u", "gf_bin_1_length_u", "gf_bin_1_height_u", "gf_bin_1_height_unit"]);
        assert_eq!(dims.height_u.unwrap().expression, "gf_bin_1_height_u");
        assert_eq!((dims.width_u.expression.as_str(), dims.length_u.value), ("gf_bin_1_width_u", 1.5));
        assert!(dims.base_width.is_expression);
        let mut plan = super::super::Plan::default();
        set.add_to(&mut plan);
        assert_eq!(plan.commands(), ["parameters.add"; 6]);
        assert_eq!(plan.steps[0].args, json!({"name": "gf_bin_1_base_width", "expression": "42 mm", "unit": "mm", "comment": "Gridfinity bin base width unit"}));
        assert_eq!(plan.steps[3].args["expression"], "1.5");
        assert_eq!(plan.steps[4].args["expression"], "3");
        assert_eq!(plan.steps[4].args["unit"], "");
    }

    #[test]
    fn a_bin_without_body_has_no_height_parameters() {
        let (set, dims) = bin_parameters("gf_bin_1", 42.0, 42.0, (1.0, 1.0), None, &[]);
        assert_eq!(set.parameters.len(), 4);
        assert!(dims.height_u.is_none());
    }

    #[test]
    fn label_texts_come_before_the_height_unit() {
        let (set, _) = bin_parameters("gf_bin_1", 42.0, 42.0, (1.0, 1.0), Some((3.0, 7.0)), &[("label".into(), "M3's".into())]);
        let listed: Vec<&str> = set.parameters.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(listed, ["gf_bin_1_base_width", "gf_bin_1_base_length", "gf_bin_1_width_u", "gf_bin_1_length_u", "gf_bin_1_height_u", "gf_bin_1_label", "gf_bin_1_height_unit"]);
        let mut plan = super::super::Plan::default();
        set.add_to(&mut plan);
        assert_eq!(plan.steps[5].args, json!({"name": "gf_bin_1_label", "expression": "M3\u{2019}s", "unit": "text", "comment": "Gridfinity bin label text"}));
    }

    #[test]
    fn baseplate_paddings_only_when_used() {
        let (set, dims) = baseplate_parameters("gf_plate_1", 42.0, 42.0, Some((3, 2)), Some(&Paddings { left: 5.0, top: 0.0, right: 0.0, bottom: 2.5 }));
        let listed: Vec<&str> = set.parameters.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(listed, ["gf_plate_1_base_width", "gf_plate_1_base_length", "gf_plate_1_width_u", "gf_plate_1_length_u", "gf_plate_1_padding_left", "gf_plate_1_padding_bottom"]);
        assert!(!dims.padding_top.is_expression);
        assert!(dims.padding_left.is_expression);
    }

    #[test]
    fn baseplate_without_padding_has_two_parameters() {
        let (set, dims) = baseplate_parameters("gf_plate_1", 42.0, 42.0, None, None);
        assert_eq!(set.parameters.len(), 2);
        assert!(dims.width_u.is_none());
        assert_eq!(dims.padding_right.value, 0.0);
    }
}
