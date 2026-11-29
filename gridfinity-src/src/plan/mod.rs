//! Pure planning: inputs to an ordered list of SolidCraft command steps. Nothing here calls
//! SolidCraft, so `cargo test` covers it.

pub mod consts;
pub mod dim;
pub mod input;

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

/// One SolidCraft command with its JSON arguments. `name` identifies the step in errors, and later
/// steps refer to its reply by that name (see [`reply_ref`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub name: String,
    pub command: String,
    pub args: Value,
}

impl Step {
    pub fn new(name: impl Into<String>, command: impl Into<String>, args: Value) -> Step {
        Step { name: name.into(), command: command.into(), args }
    }
}

/// A value taken from an earlier step's reply when the step runs: `pointer` is a JSON pointer into
/// the reply of the step called `step`. The executor replaces the whole object with that value.
pub fn reply_ref(step: &str, pointer: &str) -> Value {
    json!({"$reply": step, "pointer": pointer})
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Plan {
    pub steps: Vec<Step>,
}

impl Plan {
    pub fn push(&mut self, name: impl Into<String>, command: impl Into<String>, args: Value) {
        self.steps.push(Step::new(name, command, args));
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
    fn reply_refs_name_step_and_pointer() {
        assert_eq!(reply_ref("sketch", "/sketch"), json!({"$reply": "sketch", "pointer": "/sketch"}));
    }
}
