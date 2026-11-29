//! Entry parameters to typed inputs. Property names are the Fusion add-in's setting keys and the
//! defaults are its `lib/defaultSettings.py` values. Fields are added task by task.

use super::PlanError;
use super::consts::{BASE_UNIT_MIN, HEIGHT_UNIT_MIN};
use serde_json::{Map, Value};

#[derive(Debug, Clone, PartialEq)]
pub struct BinInput {
    pub base_width: f64,
    pub base_length: f64,
    pub height_unit: f64,
    pub xy_clearance: f64,
    /// Along X, in bases (whole or half).
    pub bin_width: f64,
    /// Along Y, in bases (whole or half).
    pub bin_length: f64,
    /// In height units, without the base.
    pub bin_height: f64,
    pub is_half_grid: bool,
    pub generate_base: bool,
    pub generate_body: bool,
}

impl Default for BinInput {
    fn default() -> Self {
        BinInput {
            base_width: 42.0,
            base_length: 42.0,
            height_unit: 7.0,
            xy_clearance: 0.25,
            bin_width: 2.0,
            bin_length: 3.0,
            bin_height: 5.0,
            is_half_grid: false,
            generate_base: true,
            generate_body: true,
        }
    }
}

/// Reads entry parameters. Absent keys take the defaults, unknown keys are ignored.
struct Reader<'a> {
    params: &'a Map<String, Value>,
}

impl Reader<'_> {
    fn boolean(&self, key: &str, default: bool) -> Result<bool, PlanError> {
        match self.params.get(key) {
            None | Some(Value::Null) => Ok(default),
            Some(v) => v.as_bool().ok_or_else(|| PlanError::invalid(key, format!("must be true or false, got {v}"))),
        }
    }

    fn number(&self, key: &str, default: f64) -> Result<f64, PlanError> {
        match self.params.get(key) {
            None | Some(Value::Null) => Ok(default),
            Some(v) => v
                .as_f64()
                .filter(|n| n.is_finite())
                .ok_or_else(|| PlanError::invalid(key, format!("must be a number, got {v}"))),
        }
    }
}

fn at_least(field: &str, value: f64, min: f64) -> Result<f64, PlanError> {
    if value < min {
        return Err(PlanError::invalid(field, format!("must be at least {min}, got {value}")));
    }
    Ok(value)
}

/// A size in bases: more than 0, in steps of a half.
fn half_steps(field: &str, value: f64) -> Result<f64, PlanError> {
    if value <= 0.0 || (value * 2.0).fract() != 0.0 {
        return Err(PlanError::invalid(field, format!("must be a positive multiple of 0.5, got {value}")));
    }
    Ok(value)
}

pub fn parse_object(params: &Value) -> Result<&Map<String, Value>, PlanError> {
    params.as_object().ok_or_else(|| PlanError::invalid("params", "must be a JSON object"))
}

impl BinInput {
    pub fn parse(params: &Value) -> Result<BinInput, PlanError> {
        let r = Reader { params: parse_object(params)? };
        let d = BinInput::default();
        let input = BinInput {
            base_width: at_least("baseWidth", r.number("baseWidth", d.base_width)?, BASE_UNIT_MIN)?,
            base_length: at_least("baseLength", r.number("baseLength", d.base_length)?, BASE_UNIT_MIN)?,
            height_unit: at_least("heightUnit", r.number("heightUnit", d.height_unit)?, HEIGHT_UNIT_MIN)?,
            xy_clearance: at_least("xyClearance", r.number("xyClearance", d.xy_clearance)?, 0.0)?,
            bin_width: half_steps("binWidth", r.number("binWidth", d.bin_width)?)?,
            bin_length: half_steps("binLength", r.number("binLength", d.bin_length)?)?,
            bin_height: at_least("binHeight", r.number("binHeight", d.bin_height)?, 0.0)?,
            is_half_grid: r.boolean("isHalfGrid", d.is_half_grid)?,
            generate_base: r.boolean("generateBase", d.generate_base)?,
            generate_body: r.boolean("generateBody", d.generate_body)?,
        };
        if !input.generate_base && !input.generate_body {
            return Err(PlanError::invalid("generateBody", "a bin needs its base, its body or both"));
        }
        if input.xy_clearance * 2.0 >= input.base_width.min(input.base_length) {
            return Err(PlanError::invalid("xyClearance", "leaves no room for the bin"));
        }
        Ok(input)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn field_of(err: PlanError) -> String {
        match err {
            PlanError::InvalidInput { field, .. } => field,
            other => panic!("expected invalid input, got {other:?}"),
        }
    }

    #[test]
    fn empty_params_take_the_defaults() {
        assert_eq!(BinInput::parse(&json!({})).unwrap(), BinInput::default());
    }

    #[test]
    fn given_values_win_and_unknown_keys_are_ignored() {
        let input = BinInput::parse(&json!({"binWidth": 1.5, "binHeight": 3, "labelText": "x"})).unwrap();
        assert_eq!(input.bin_width, 1.5);
        assert_eq!(input.bin_height, 3.0);
        assert_eq!(input.base_width, 42.0);
    }

    #[test]
    fn zero_bases_are_refused() {
        assert_eq!(field_of(BinInput::parse(&json!({"binWidth": 0})).unwrap_err()), "binWidth");
    }

    #[test]
    fn non_half_steps_are_refused() {
        assert_eq!(field_of(BinInput::parse(&json!({"binLength": 1.25})).unwrap_err()), "binLength");
    }

    #[test]
    fn negative_clearance_is_refused() {
        assert_eq!(field_of(BinInput::parse(&json!({"xyClearance": -0.1})).unwrap_err()), "xyClearance");
    }

    #[test]
    fn small_base_unit_is_refused() {
        assert_eq!(field_of(BinInput::parse(&json!({"baseWidth": 5})).unwrap_err()), "baseWidth");
    }

    #[test]
    fn non_numbers_are_refused() {
        assert_eq!(field_of(BinInput::parse(&json!({"heightUnit": "7"})).unwrap_err()), "heightUnit");
    }

    #[test]
    fn a_bin_needs_base_or_body() {
        let err = BinInput::parse(&json!({"generateBase": false, "generateBody": false})).unwrap_err();
        assert_eq!(field_of(err), "generateBody");
        assert!(!BinInput::parse(&json!({"generateBody": false})).unwrap().generate_body);
    }

    #[test]
    fn booleans_must_be_booleans() {
        assert_eq!(field_of(BinInput::parse(&json!({"isHalfGrid": 1})).unwrap_err()), "isHalfGrid");
    }

    #[test]
    fn non_object_params_are_refused() {
        assert_eq!(field_of(BinInput::parse(&json!([1])).unwrap_err()), "params");
    }
}
