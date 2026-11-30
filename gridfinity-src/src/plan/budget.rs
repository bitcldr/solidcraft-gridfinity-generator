//! The host calls a run may make, checked before the run starts. A run that would go past its
//! budget stops part way and leaves nothing behind, after a long wait. So the plugin counts the
//! plan's commands first, and refuses a plan that does not fit with what to turn off.

use super::PlanError;
use serde_json::{Map, Value};

/// The host calls of an ordinary run: SolidCraft's default, and its default ceiling.
pub const RUN_CALLS: usize = 256;
/// The host calls of a long job (`"job": true`), at least.
pub const JOB_CALLS: usize = 1_048_576;

/// The boolean fields that are on in `params` (or on by default), each with its title and the
/// number of calls turning it off saves (`count` gives a changed input's calls, `None` when it is
/// no valid input), the biggest saving first. Fields that save nothing are left out.
pub fn savings(params: &Value, fields: &Map<String, Value>, needed: usize, count: impl Fn(&Value) -> Option<usize>) -> Vec<(String, String, usize)> {
    let mut out: Vec<(String, String, usize)> = fields
        .iter()
        .filter(|(_, schema)| schema["type"] == "boolean")
        .filter(|(key, schema)| params.get(key.as_str()).or(schema.get("default")).and_then(Value::as_bool) == Some(true))
        .filter_map(|(key, schema)| {
            let mut changed = params.clone();
            changed[key.as_str()] = Value::Bool(false);
            let saved = needed.saturating_sub(count(&changed)?);
            let title = schema["title"].as_str().unwrap_or(key).to_string();
            (saved > 0).then(|| (key.clone(), title, saved))
        })
        .collect();
    out.sort_by(|a, b| b.2.cmp(&a.2).then(a.0.cmp(&b.0)));
    out
}

/// Refuses a run of `what` that needs more host calls than its budget, naming the fields that
/// save the most (at most three) and `elsewhere`, another way to make it, if any.
pub fn check(what: &str, needed: usize, budget: usize, savings: &[(String, String, usize)], elsewhere: Option<&str>) -> Result<(), PlanError> {
    if needed <= budget {
        return Ok(());
    }
    let mut ways: Vec<String> = savings.iter().take(3).map(|(_, title, saved)| format!("turn off {title} (saves {saved})")).collect();
    if let Some(other) = elsewhere {
        ways.push(other.to_string());
    }
    let mut reason = format!("this {what} needs {needed} host calls, and one run may use {budget}");
    if !ways.is_empty() {
        let last = ways.pop().unwrap();
        let joined = if ways.is_empty() { last } else { format!("{}, or {last}", ways.join(", ")) };
        reason = format!("{reason}: {joined}");
    }
    let field = savings.first().map_or("", |s| s.0.as_str());
    Err(PlanError::invalid(field, reason))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn fields() -> Map<String, Value> {
        serde_json::from_value(json!({
            "hasJointOrigins": {"type": "boolean", "title": "Joint origins", "default": false},
            "hasMagnetSockets": {"type": "boolean", "title": "Magnet sockets", "default": true},
            "hasScrewHoles": {"type": "boolean", "title": "Screw holes", "default": true},
            "plateWidth": {"type": "number", "default": 2}
        }))
        .unwrap()
    }

    /// 100 calls, and 50, 30 and 0 more for each field on.
    fn count(params: &Value) -> Option<usize> {
        let on = |k: &str, d: bool| params.get(k).and_then(Value::as_bool).unwrap_or(d);
        Some(100 + if on("hasJointOrigins", false) { 50 } else { 0 } + if on("hasMagnetSockets", true) { 30 } else { 0 })
    }

    #[test]
    fn the_fields_that_are_on_are_ranked_by_what_they_save() {
        let params = json!({"hasJointOrigins": true});
        let s = savings(&params, &fields(), count(&params).unwrap(), count);
        assert_eq!(s, [("hasJointOrigins".to_string(), "Joint origins".to_string(), 50), ("hasMagnetSockets".to_string(), "Magnet sockets".to_string(), 30)]);
        // Off by default and not given: nothing to turn off.
        let s = savings(&json!({}), &fields(), 130, count);
        assert_eq!(s.iter().map(|s| s.0.as_str()).collect::<Vec<_>>(), ["hasMagnetSockets"]);
    }

    #[test]
    fn a_plan_over_its_budget_is_refused_with_what_to_turn_off() {
        let s = vec![("hasJointOrigins".to_string(), "Joint origins".to_string(), 120), ("hasMagnetSockets".to_string(), "Magnet sockets".to_string(), 60)];
        assert!(check("baseplate", 256, 256, &s, None).is_ok());
        let err = check("baseplate", 300, 256, &s, Some("make it with Large baseplate, a long job")).unwrap_err();
        assert_eq!(
            err,
            PlanError::invalid(
                "hasJointOrigins",
                "this baseplate needs 300 host calls, and one run may use 256: turn off Joint origins (saves 120), turn off Magnet sockets (saves 60), or make it with Large baseplate, a long job"
            )
        );
        assert_eq!(check("bin", 300, 256, &[], None).unwrap_err(), PlanError::invalid("", "this bin needs 300 host calls, and one run may use 256"));
        assert_eq!(check("bin", 300, 256, &s[..1], None).unwrap_err(), PlanError::invalid("hasJointOrigins", "this bin needs 300 host calls, and one run may use 256: turn off Joint origins (saves 120)"));
    }
}
