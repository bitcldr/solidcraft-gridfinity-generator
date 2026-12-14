//! The last used values of each entry, kept in the user's plugin settings (`user-storage@0.1`) and
//! offered back as the dialog's defaults by the dialog hook (`dialog@0.1`).
//!
//! A run that is kept saves its inputs under the entry's name. The hook reads them and replies
//! with a `default` patch for each field. The host runs the hook before scripted and MCP calls
//! too, with the schema defaults filled in, so a call that leaves a field out gets its last used
//! value as well. A saved value that no longer fits its field (an older version's choice, say) is
//! left out, because the host ignores a reply with any invalid patch whole.

use serde_json::{Map, Value, json};

/// The manifest, for the entries' fields and their schemas.
const MANIFEST: &str = include_str!("../../gridfinity-generator/plugin.json");

/// An entry's fields with their schemas, `$ref`s to the top-level `$defs` resolved.
pub fn fields(entry: &str) -> Map<String, Value> {
    let manifest: Value = serde_json::from_str(MANIFEST).expect("the manifest is JSON");
    let Some(schema) = manifest["runtime"]["entries"].as_array().and_then(|e| e.iter().find(|e| e["name"] == entry)) else {
        return Map::new();
    };
    let mut out = Map::new();
    for (key, property) in schema["input_schema"]["properties"].as_object().into_iter().flatten() {
        // Which part a run builds again is no choice to remember, and a pick belongs to its design.
        if key == crate::parts::REPLACE || property.get("x-solidcraft-selection").is_some() {
            continue;
        }
        let mut property = property.clone();
        if let Some(name) = property.get("$ref").and_then(Value::as_str).and_then(|r| r.strip_prefix("#/$defs/")) {
            let mut resolved = manifest["$defs"][name].clone();
            for (k, v) in property.as_object().unwrap() {
                if k != "$ref" {
                    resolved[k] = v.clone();
                }
            }
            property = resolved;
        }
        out.insert(key.clone(), property);
    }
    out
}

/// Whether `value` fits the field's schema: its type, its choices, its bounds and its length.
pub fn fits(schema: &Value, value: &Value) -> bool {
    let typed = match schema["type"].as_str() {
        Some("number") => value.is_number(),
        Some("integer") => value.as_f64().is_some_and(|n| n.fract() == 0.0),
        Some("string") => value.is_string(),
        Some("boolean") => value.is_boolean(),
        _ => true,
    };
    if !typed {
        return false;
    }
    if let Some(options) = schema["oneOf"].as_array() {
        if !options.iter().any(|o| &o["const"] == value) {
            return false;
        }
    }
    if let Some(options) = schema["enum"].as_array() {
        if !options.contains(value) {
            return false;
        }
    }
    if let Some(n) = value.as_f64() {
        if schema["minimum"].as_f64().is_some_and(|m| n < m) || schema["maximum"].as_f64().is_some_and(|m| n > m) {
            return false;
        }
    }
    if let (Some(s), Some(max)) = (value.as_str(), schema["maxLength"].as_u64()) {
        if s.chars().count() as u64 > max {
            return false;
        }
    }
    true
}

/// What a run saves: its inputs, only the entry's fields.
pub fn to_save(entry: &str, params: &Value) -> Value {
    let fields = fields(entry);
    let kept: Map<String, Value> = params.as_object().into_iter().flatten().filter(|(k, _)| fields.contains_key(*k)).map(|(k, v)| (k.clone(), v.clone())).collect();
    Value::Object(kept)
}

/// Whether the field is free text that is empty by default, such as a label or a layout. Empty is
/// how a user says "none" there. But the dialog leaves an empty text field out of the run, and
/// the host then fills it from the hook's patch, so a remembered text could never be cleared.
fn clears_to_empty(schema: &Value) -> bool {
    schema["type"] == "string" && schema.get("enum").is_none() && schema.get("oneOf").is_none() && schema["default"] == ""
}

/// The hook's reply: a `default` patch for each saved value that fits its field; empty when
/// nothing is saved. Free text that is empty by default is not offered again, see
/// `clears_to_empty`.
pub fn hook_reply(entry: &str, saved: Option<&Value>) -> Value {
    // Most entries save nothing: they skip parsing the manifest, which a listener cannot afford.
    let Some(Value::Object(saved)) = saved else { return json!({}) };
    let fields = fields(entry);
    let patches: Map<String, Value> = saved
        .iter()
        .filter(|(k, v)| fields.get(*k).is_some_and(|schema| fits(schema, v) && !clears_to_empty(schema)))
        .map(|(k, v)| (k.clone(), json!({"default": v})))
        .collect();
    Value::Object(patches)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_run_saves_only_the_entrys_fields() {
        let saved = to_save("bin", &json!({"binWidth": 3, "labelText": "Screws", "unknown": 1, "replace": "gf_bin_1"}));
        assert_eq!(saved, json!({"binWidth": 3, "labelText": "Screws"}));
    }

    #[test]
    fn the_saved_values_become_defaults() {
        let saved = json!({"binWidth": 3, "labelFont": "Verdana"});
        assert_eq!(hook_reply("bin", Some(&saved)), json!({"binWidth": {"default": 3}, "labelFont": {"default": "Verdana"}}));
        assert_eq!(hook_reply("bin", None), json!({}));
        // Another entry's fields are not this entry's.
        assert_eq!(hook_reply("baseplate", Some(&saved)), json!({}));
    }

    #[test]
    fn labels_layouts_and_shapes_are_not_offered_again() {
        // An emptied Label text is left out of the run, so a remembered one would come back.
        let saved = json!({"binWidth": 3, "labelText": "M3; M4", "compartmentPockets": "AAB/CDB", "shapeCells": "#./##"});
        assert_eq!(hook_reply("bin", Some(&saved)), json!({"binWidth": {"default": 3}}));
        assert_eq!(hook_reply("baseplate", Some(&json!({"shapeCells": "#./##", "plateWidth": 4}))), json!({"plateWidth": {"default": 4}}));
        // A part's record still keeps them, for Edit Part.
        assert_eq!(to_save("bin", &saved)["labelText"], "M3; M4");
    }

    #[test]
    fn saved_values_that_no_longer_fit_are_left_out() {
        let saved = json!({"binType": "Gone", "binWidth": 0.1, "plateType": "Full", "labelText": 7, "binLength": 4});
        let reply = hook_reply("bin", Some(&saved));
        assert_eq!(reply, json!({"binLength": {"default": 4}}));
    }

    #[test]
    fn fits_checks_type_choices_bounds_and_length() {
        let bins = fields("baseplate");
        assert!(fits(&bins["plateWidth"], &json!(3)));
        assert!(!fits(&bins["plateWidth"], &json!(2.5)));
        assert!(!fits(&bins["plateWidth"], &json!(0)));
        assert!(fits(&bins["printBed"], &json!("Prusa XL")));
        assert!(!fits(&bins["printBed"], &json!("Unknown printer")));
        // A $ref field keeps its own bounds.
        assert!(!fits(&bins["baseWidth"], &json!(5)));
    }
}
