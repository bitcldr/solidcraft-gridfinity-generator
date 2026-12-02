//! The parts the plugin made, kept in the design (`storage@0.1`), so a part can be edited later:
//! the `edit` entry takes a picked body, finds its part, and opens the part's form with the
//! values it was made with. Run there builds the part again in its place (`replace`).
//!
//! The design's plugin document holds `{"parts": {"<prefix>": part}}`, one entry per part, keyed
//! by its parameter prefix (`gf_bin_1`).

use serde_json::{Map, Value, json};

/// The input that tells a run to build the part with this prefix again, in place. It is a greyed
/// field of the form: Edit Part fills it, and nobody types it.
pub const REPLACE: &str = "replace";

/// A part as stored in the design.
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    /// The entry that made it: `bin` or `baseplate`.
    pub entry: String,
    pub prefix: String,
    /// The id of the component it was made in.
    pub component: u64,
    /// The id of the history folder of its features.
    pub folder: Option<u64>,
    /// The inputs it was made with, the entry's fields only.
    pub params: Value,
    /// The grid offset, in cells, it was moved by to a free spot; `None` for a part left where
    /// its parameters put it.
    pub spot: Option<(i64, i64)>,
}

impl Part {
    fn to_json(&self) -> Value {
        json!({
            "entry": self.entry,
            "prefix": self.prefix,
            "component": self.component,
            "folder": self.folder,
            "params": self.params,
            "spot": self.spot.map(|(x, y)| json!([x, y])),
        })
    }

    fn from_json(v: &Value) -> Option<Part> {
        let spot = match &v["spot"] {
            Value::Array(xy) if xy.len() == 2 => Some((xy[0].as_i64()?, xy[1].as_i64()?)),
            _ => None,
        };
        Some(Part {
            entry: v["entry"].as_str()?.into(),
            prefix: v["prefix"].as_str()?.into(),
            component: v["component"].as_u64()?,
            folder: v["folder"].as_u64(),
            params: v["params"].clone(),
            spot,
        })
    }
}

/// The parts in a `storage.get` reply.
pub fn parts(storage: &Value) -> Vec<Part> {
    let Some(map) = storage["document"]["parts"].as_object() else { return vec![] };
    map.values().filter_map(Part::from_json).collect()
}

/// The part with `prefix` in a `storage.get` reply.
pub fn find(storage: &Value, prefix: &str) -> Option<Part> {
    parts(storage).into_iter().find(|p| p.prefix == prefix)
}

/// The merge patch (`storage.patch`) that records `part`, and forgets the part it replaced when
/// that had another prefix.
pub fn record(part: &Part, replaced: Option<&str>) -> Value {
    let mut map = Map::new();
    if let Some(old) = replaced.filter(|old| *old != part.prefix) {
        map.insert(old.into(), Value::Null);
    }
    map.insert(part.prefix.clone(), part.to_json());
    json!({"parts": map})
}

/// The name of the body an `edit` pick names, if any.
pub fn picked_body(params: &Value) -> Option<String> {
    params["part"].as_array()?.first()?["name"].as_str().map(String::from)
}

/// The id of the component holding `body`, from a `component.list` reply made with `compact` and
/// `bodies`.
pub fn component_of(list: &Value, body: &str) -> Option<u64> {
    list["components"].as_array()?.iter().find(|c| c["bodies"].as_array().is_some_and(|b| b.iter().any(|n| n == body)))?["id"].as_u64()
}

/// The part that holds `body`.
pub fn part_of(storage: &Value, list: &Value, body: &str) -> Option<Part> {
    let component = component_of(list, body)?;
    parts(storage).into_iter().find(|p| p.component == component)
}

/// The values the part's form opens with: the inputs it was made with, and `replace`.
pub fn form_params(part: &Part) -> Value {
    let mut params = part.params.as_object().cloned().unwrap_or_default();
    params.insert(REPLACE.into(), json!(part.prefix));
    Value::Object(params)
}

/// The form fields that a part's user parameters set: the parameter name without the prefix, and
/// the field. A value changed in the Parameters table then shows in Edit Part.
const BIN_FIELDS: [(&str, &str); 6] =
    [("base_width", "baseWidth"), ("base_length", "baseLength"), ("width_u", "binWidth"), ("length_u", "binLength"), ("height_u", "binHeight"), ("height_unit", "heightUnit")];
const BASEPLATE_FIELDS: [(&str, &str); 8] = [
    ("base_width", "baseWidth"),
    ("base_length", "baseLength"),
    ("width_u", "plateWidth"),
    ("length_u", "plateLength"),
    ("padding_left", "paddingLeft"),
    ("padding_top", "paddingTop"),
    ("padding_right", "paddingRight"),
    ("padding_bottom", "paddingBottom"),
];

/// A parameter name without its prefix, in one form for both styles: `base_width` and the
/// `baseWidth` of parts made by 0.4.1 and earlier both read `basewidth`.
fn same_name(name: &str) -> String {
    name.chars().filter(|c| *c != '_').map(|c| c.to_ascii_lowercase()).collect()
}

/// The form values of `part` (see [`form_params`]) with the current values of its user
/// parameters, from a `parameters.list` reply. A parameter the part does not have leaves its
/// field as recorded.
pub fn form_params_now(part: &Part, list: &Value) -> Value {
    let mut params = form_params(part);
    let fields: &[(&str, &str)] = if part.entry == "bin" { &BIN_FIELDS } else { &BASEPLATE_FIELDS };
    for item in list["parameters"].as_array().into_iter().flatten() {
        let Some(name) = item["name"].as_str().and_then(|n| n.strip_prefix(&format!("{}_", part.prefix))) else { continue };
        let Some(field) = fields.iter().find(|(p, _)| same_name(p) == same_name(name)).map(|(_, f)| *f) else { continue };
        if let Some(value) = item["value"].as_f64().filter(|v| v.is_finite()) {
            // Whole numbers go as integers, which the integer fields need.
            params[field] = if value.fract() == 0.0 && value.abs() < 1e15 { json!(value as i64) } else { json!(value) };
        }
    }
    params
}

/// The names of the user parameters with `prefix`, from the design's parameter names.
pub fn own_parameters(names: &[String], prefix: &str) -> Vec<String> {
    let start = format!("{prefix}_");
    names.iter().filter(|n| n.starts_with(&start)).cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edit_part_takes_the_sizes_from_the_parameters_table() {
        let list = json!({"parameters": [
            {"name": "gf_bin_1_width_u", "value": 4.0}, {"name": "gf_bin_1_height_u", "value": 6.0}, {"name": "gf_bin_1_base_width", "value": 40.5},
            {"name": "gf_bin_2_width_u", "value": 9.0}, {"name": "gf_bin_1_label", "value": 0.0}, {"name": "other", "value": 1.0},
        ]});
        let values = form_params_now(&part(), &list);
        assert_eq!(values["binWidth"], json!(4));
        assert_eq!(values["binHeight"], json!(6));
        assert_eq!(values["baseWidth"], json!(40.5));
        // Not a size, and another part's: as recorded.
        assert_eq!(values["labelText"], "A");
        assert_eq!(values[REPLACE], "gf_bin_1");
        let plate = Part { entry: "baseplate".into(), prefix: "gf_plate_1".into(), component: 3, folder: None, params: json!({"plateWidth": 2}), spot: None };
        let values = form_params_now(&plate, &json!({"parameters": [{"name": "gf_plate_1_width_u", "value": 5.0}, {"name": "gf_plate_1_padding_left", "value": 7.5}]}));
        assert_eq!((values["plateWidth"].clone(), values["paddingLeft"].clone()), (json!(5), json!(7.5)));
        // A part made by 0.4.1 or earlier has the parameters in Fusion's style.
        let old = Part { prefix: "gfBin1".into(), ..part() };
        let list = json!({"parameters": [{"name": "gfBin1_heightU", "value": 7.0}, {"name": "gfBin1_baseWidth", "value": 40.0}, {"name": "gf_bin_1_height_u", "value": 2.0}]});
        let values = form_params_now(&old, &list);
        assert_eq!((values["binHeight"].clone(), values["baseWidth"].clone()), (json!(7), json!(40)));
    }

    fn part() -> Part {
        Part { entry: "bin".into(), prefix: "gf_bin_1".into(), component: 7, folder: Some(31), params: json!({"binWidth": 3, "labelText": "A"}), spot: Some((2, 0)) }
    }

    #[test]
    fn a_part_round_trips_through_the_design_document() {
        let storage = json!({"document": record(&part(), None)});
        assert_eq!(parts(&storage), [part()]);
        assert_eq!(find(&storage, "gf_bin_1"), Some(part()));
        assert_eq!(find(&storage, "gf_bin_2"), None);
        let centred = Part { spot: None, folder: None, ..part() };
        assert_eq!(parts(&json!({"document": record(&centred, None)})), [centred]);
        assert!(parts(&json!({"document": null})).is_empty());
    }

    #[test]
    fn a_rebuilt_part_with_a_new_prefix_forgets_the_old_one() {
        let patch = record(&Part { prefix: "gf_bin_2".into(), ..part() }, Some("gf_bin_1"));
        assert_eq!(patch["parts"]["gf_bin_1"], Value::Null);
        assert_eq!(patch["parts"]["gf_bin_2"]["prefix"], "gf_bin_2");
        // The same prefix: the entry is written over.
        assert_eq!(record(&part(), Some("gf_bin_1"))["parts"].as_object().unwrap().len(), 1);
    }

    #[test]
    fn a_picked_body_finds_its_part_through_its_component() {
        let storage = json!({"document": record(&part(), None)});
        let list = json!({"components": [{"id": 0, "bodies": ["Body1"]}, {"id": 7, "bodies": ["Gridfinity bin 1x3x5"]}]});
        let body = picked_body(&json!({"part": [{"type": "body", "name": "Gridfinity bin 1x3x5"}]})).unwrap();
        assert_eq!(part_of(&storage, &list, &body), Some(part()));
        // A body the plugin did not make.
        assert_eq!(part_of(&storage, &list, "Body1"), None);
        assert_eq!(part_of(&storage, &list, "Gone"), None);
        assert_eq!(picked_body(&json!({"part": []})), None);
    }

    #[test]
    fn the_form_opens_with_the_stored_inputs_and_the_part_to_replace() {
        assert_eq!(form_params(&part()), json!({"binWidth": 3, "labelText": "A", "replace": "gf_bin_1"}));
    }

    #[test]
    fn a_parts_own_parameters_are_those_with_its_prefix() {
        let names: Vec<String> = ["gf_bin_1_base_width", "gf_bin_10_base_width", "gf_bin_1_label_1", "Width"].iter().map(|s| s.to_string()).collect();
        assert_eq!(own_parameters(&names, "gf_bin_1"), ["gf_bin_1_base_width", "gf_bin_1_label_1"]);
    }
}
