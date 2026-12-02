//! Pure planning: inputs to an ordered list of SolidCraft command steps. Nothing here calls
//! SolidCraft, so `cargo test` covers it.

pub mod baseplate;
pub mod bin;
pub mod body;
pub mod budget;
pub mod compartments;
pub mod consts;
pub mod creases;
pub mod dim;
pub mod dovetail;
pub mod floor;
pub mod foot;
pub mod grid;
pub mod holes;
pub mod icons;
pub mod label;
pub mod layout;
pub mod input;
pub mod joints;
pub mod lid;
pub mod lip;
pub mod outline;
pub mod params;
pub mod placement;
pub mod pockets;
pub mod shape;
pub mod shell;
pub mod tab;

use serde_json::{Value, json};

/// Why a plan or a run failed, before it becomes a WIT `plugin-error`.
#[derive(Debug, Clone, PartialEq)]
pub enum PlanError {
    /// An input is out of range or malformed: the field and the reason.
    InvalidInput { field: String, reason: String },
    /// A command failed: the step's name, the command and SolidCraft's message.
    CommandFailed { step: String, command: String, message: String },
}

impl PlanError {
    pub fn invalid(field: &str, reason: impl Into<String>) -> PlanError {
        PlanError::InvalidInput { field: field.into(), reason: reason.into() }
    }
}

/// Turns a step's arguments, with earlier replies filled in, into the arguments it sends: for a
/// step that depends on something only a reply can tell, such as the size of a text.
pub type Compute = fn(&Value) -> Result<Value, String>;

/// One SolidCraft command with its JSON arguments. `name` identifies the step in errors, and later
/// steps refer to its reply by that name (see [`reply_ref`]).
#[derive(Debug, Clone)]
pub struct Step {
    pub name: String,
    pub command: String,
    pub args: Value,
    /// A JSON pointer into the reply that must be absent or an empty list, for commands that
    /// report problems in their reply instead of failing (`parameters.import`'s `errors`).
    pub empty: Option<String>,
    pub compute: Option<Compute>,
}

impl PartialEq for Step {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name && self.command == other.command && self.args == other.args && self.empty == other.empty
    }
}

impl Step {
    pub fn new(name: impl Into<String>, command: impl Into<String>, args: Value) -> Step {
        Step { name: name.into(), command: command.into(), args, empty: None, compute: None }
    }
}

/// The `timeline.group` arguments for the features from `first` to `last`, by id.
pub fn feature_range(args: &Value) -> Result<Value, String> {
    let id = |key: &str| args[key].as_u64().ok_or_else(|| format!("no feature id at `{key}`: {}", args[key]));
    let (first, last) = (id("first")?, id("last")?);
    if last < first {
        return Err(format!("the last feature ({last}) comes before the first ({first})"));
    }
    Ok(json!({"name": args["name"], "features": (first..=last).collect::<Vec<u64>>()}))
}

/// A value taken from an earlier step's reply when the step runs: `pointer` is a JSON pointer into
/// the reply of the step called `step`. The executor replaces the whole object with that value.
pub fn reply_ref(step: &str, pointer: &str) -> Value {
    json!({"$reply": step, "pointer": pointer})
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Plan {
    pub steps: Vec<Step>,
    /// A user parameter sketch coordinates are tied to (see [`Plan::push`]).
    pub anchor: Option<String>,
}

/// A sketch coordinate that names no parameter is not fixed: SolidCraft's solver may move it when
/// the parameters change. Tied to the anchor parameter with "+ 0 * anchor", it stays put.
fn fix_coordinate(value: &Value, anchor: &str) -> Value {
    match value {
        Value::String(s) if !s.chars().any(|c| c.is_ascii_alphabetic() && c != 'm') => json!(format!("{s} + 0 * {anchor}")),
        Value::Number(n) => json!(format!("{n} mm + 0 * {anchor}")),
        other => other.clone(),
    }
}

impl Plan {
    /// Adds a step. With an anchor, the corner and centre coordinates of sketch rectangles and
    /// circles that name no parameter are tied to it (see `fix_coordinate`).
    pub fn push(&mut self, name: impl Into<String>, command: impl Into<String>, args: Value) {
        let command = command.into();
        let mut args = args;
        if let Some(anchor) = &self.anchor {
            if command.starts_with("sketch.rectangle") || command.starts_with("sketch.circle") {
                for key in ["p0", "p1", "center"] {
                    if let Some(Value::Array(coords)) = args.get(key) {
                        let fixed: Vec<Value> = coords.iter().map(|c| fix_coordinate(c, anchor)).collect();
                        args[key] = Value::Array(fixed);
                    }
                }
            }
            if command == "sketch.line" {
                if let Some(Value::Array(points)) = args.get("points") {
                    let fixed: Vec<Value> = points
                        .iter()
                        .map(|p| match p {
                            Value::Array(coords) => Value::Array(coords.iter().map(|c| fix_coordinate(c, anchor)).collect()),
                            other => other.clone(),
                        })
                        .collect();
                    args["points"] = Value::Array(fixed);
                }
            }
        }
        self.steps.push(Step::new(name, command, args));
    }

    /// Adds a step whose arguments `compute` makes from `args` once earlier replies are filled in.
    pub fn push_computed(&mut self, name: impl Into<String>, command: impl Into<String>, args: Value, compute: Compute) {
        let mut step = Step::new(name, command, args);
        step.compute = Some(compute);
        self.steps.push(step);
    }

    /// Puts every feature the plan made so far into one timeline folder called `name`. A folder
    /// holds one unbroken run of the history, and the extrudes from a face add sketches of their
    /// own between the named features, so the folder takes every feature from the first one the
    /// plan made to the last, by id.
    pub fn group_features(&mut self, name: &str) {
        let feature = |s: &Step| match s.command.as_str() {
            "sketch.create" => Some(reply_ref(&s.name, "/sketch")),
            c if c.starts_with("solid.") || c == "component.copy_bodies" => Some(reply_ref(&s.name, "/feature")),
            _ => None,
        };
        let (Some(first), Some(last)) = (self.steps.iter().find_map(feature), self.steps.iter().rev().find_map(feature)) else {
            return;
        };
        self.push_computed("folder", "timeline.group", json!({"name": name, "first": first, "last": last}), feature_range);
    }

    /// Adds a step whose reply must have nothing at `pointer` (see [`Step::empty`]).
    pub fn push_checked(&mut self, name: impl Into<String>, command: impl Into<String>, args: Value, pointer: &str) {
        let mut step = Step::new(name, command, args);
        step.empty = Some(pointer.into());
        self.steps.push(step);
    }

    /// The command ids in order, for tests and diagnostics.
    pub fn commands(&self) -> Vec<&str> {
        self.steps.iter().map(|s| s.command.as_str()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plan_keeps_steps_in_order() {
        let mut plan = Plan::default();
        plan.push("component", "component.create", json!({"name": "Gridfinity bin"}));
        plan.push("box", "solid.box", json!({"length": "42 mm", "width": "42 mm", "height": "7 mm"}));
        assert_eq!(plan.commands(), ["component.create", "solid.box"]);
        assert_eq!(plan.steps[1].args["height"], "7 mm");
    }

    #[test]
    fn plain_sketch_coordinates_are_tied_to_the_anchor() {
        let mut plan = Plan { anchor: Some("W".into()), ..Plan::default() };
        plan.push("r", "sketch.rectangle.rounded", json!({"p0": ["1.2 mm", "W - 1 mm"], "p1": [3, "2 mm"], "radius": "2 mm"}));
        assert_eq!(plan.steps[0].args["p0"], json!(["1.2 mm + 0 * W", "W - 1 mm"]));
        assert_eq!(plan.steps[0].args["p1"], json!(["3 mm + 0 * W", "2 mm + 0 * W"]));
        assert_eq!(plan.steps[0].args["radius"], "2 mm");
        plan.push("e", "solid.extrude", json!({"p0": ["1 mm"]}));
        assert_eq!(plan.steps[1].args["p0"], json!(["1 mm"]));
    }

    #[test]
    fn reply_refs_name_step_and_pointer() {
        assert_eq!(reply_ref("sketch", "/sketch"), json!({"$reply": "sketch", "pointer": "/sketch"}));
    }

    #[test]
    fn a_folder_takes_every_feature_from_the_first_to_the_last() {
        let mut plan = Plan::default();
        plan.push("parameter", "parameters.add", json!({"name": "gf_bin_1_base_width"}));
        plan.push("s", "sketch.create", json!({"name": "gf_bin_1 Foot sketch"}));
        plan.push("e", "solid.extrude", json!({"name": "gf_bin_1 Foot top section"}));
        plan.push("r", "body.rename", json!({"name": "Gridfinity bin"}));
        plan.group_features("Bin 1x1x3");
        let folder = plan.steps.last().unwrap();
        assert_eq!(folder.command, "timeline.group");
        assert_eq!(folder.args["first"], reply_ref("s", "/sketch"));
        assert_eq!(folder.args["last"], reply_ref("e", "/feature"));
        let compute = folder.compute.unwrap();
        assert_eq!(compute(&json!({"name": "Bin 1x1x3", "first": 3, "last": 6})).unwrap(), json!({"name": "Bin 1x1x3", "features": [3, 4, 5, 6]}));
        assert!(compute(&json!({"name": "B", "first": 6, "last": 3})).is_err());
    }
}
