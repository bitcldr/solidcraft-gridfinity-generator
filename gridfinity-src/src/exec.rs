//! Runs a plan's steps in order. The command runner is a trait so the substitution and error
//! mapping are tested without SolidCraft.

use crate::plan::{Plan, PlanError};
use serde_json::Value;
use std::collections::HashMap;

pub trait Runner {
    /// Runs one SolidCraft command; `Err` holds SolidCraft's message.
    fn run(&mut self, command: &str, args: &str) -> Result<String, String>;

    /// Called before step `index` of `total`, named `name`: a long job reports its progress here.
    fn starting(&mut self, _index: usize, _total: usize, _name: &str) {}
}

/// What a finished run gives back: each step's reply by step name, and the command count.
#[derive(Debug, Default)]
pub struct Outcome {
    pub replies: HashMap<String, Value>,
    pub commands: usize,
}

pub fn execute(plan: &Plan, runner: &mut impl Runner) -> Result<Outcome, PlanError> {
    let mut outcome = Outcome::default();
    for (index, step) in plan.steps.iter().enumerate() {
        runner.starting(index, plan.steps.len(), &step.name);
        let args = substitute(&step.args, &outcome.replies).map_err(|message| PlanError::CommandFailed {
            step: step.name.clone(),
            command: step.command.clone(),
            message,
        })?;
        let args = match step.compute {
            Some(compute) => compute(&args).map_err(|message| PlanError::CommandFailed {
                step: step.name.clone(),
                command: step.command.clone(),
                message,
            })?,
            None => args,
        };
        // A computed step with nothing to do (a join of one body) is left out.
        if args.is_null() {
            outcome.replies.insert(step.name.clone(), Value::Null);
            continue;
        }
        let args = args.to_string();
        let reply = runner.run(&step.command, &args).map_err(|message| PlanError::CommandFailed {
            step: step.name.clone(),
            command: step.command.clone(),
            // The arguments as sent, with earlier replies filled in, say what the step worked on.
            message: format!("{message} (arguments: {})", shorten(&args, 600)),
        })?;
        outcome.commands += 1;
        let reply: Value = serde_json::from_str(&reply).unwrap_or(Value::String(reply));
        if let Some(pointer) = &step.empty {
            match reply.pointer(pointer) {
                None | Some(Value::Null) => {}
                Some(Value::Array(items)) if items.is_empty() => {}
                Some(problems) => {
                    return Err(PlanError::CommandFailed {
                        step: step.name.clone(),
                        command: step.command.clone(),
                        message: problems.to_string(),
                    });
                }
            }
        }
        outcome.replies.insert(step.name.clone(), reply);
    }
    Ok(outcome)
}

fn shorten(text: &str, max: usize) -> String {
    if text.len() <= max {
        return text.to_string();
    }
    let mut end = max;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}…", &text[..end])
}

/// Replaces every `{"$reply": step, "pointer": p}` object with that value from the step's reply.
fn substitute(value: &Value, replies: &HashMap<String, Value>) -> Result<Value, String> {
    match value {
        Value::Object(map) => {
            if let (Some(Value::String(step)), Some(Value::String(pointer))) = (map.get("$reply"), map.get("pointer")) {
                let reply = replies.get(step).ok_or_else(|| format!("no earlier step named `{step}`"))?;
                return reply
                    .pointer(pointer)
                    .cloned()
                    .ok_or_else(|| format!("the reply of `{step}` has nothing at `{pointer}`: {reply}"));
            }
            map.iter()
                .map(|(k, v)| Ok((k.clone(), substitute(v, replies)?)))
                .collect::<Result<_, String>>()
                .map(Value::Object)
        }
        Value::Array(items) => {
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                // `{"$splice": ref}` puts the items of the list the reference names in its place.
                if let Some(inner) = item.get("$splice") {
                    match substitute(inner, replies)? {
                        Value::Array(list) => out.extend(list),
                        other => return Err(format!("`$splice` needs a list, got {other}")),
                    }
                } else {
                    out.push(substitute(item, replies)?);
                }
            }
            Ok(Value::Array(out))
        }
        other => Ok(other.clone()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::reply_ref;
    use serde_json::json;

    /// Records calls and answers from a script of replies.
    struct Fake {
        calls: Vec<(String, Value)>,
        replies: Vec<Result<String, String>>,
    }

    impl Runner for Fake {
        fn run(&mut self, command: &str, args: &str) -> Result<String, String> {
            self.calls.push((command.into(), serde_json::from_str(args).unwrap()));
            self.replies.remove(0)
        }
    }

    #[test]
    fn substitutes_values_from_earlier_replies() {
        let mut plan = Plan::default();
        plan.push("sketch", "sketch.create", json!({"plane": "XY"}));
        plan.push("extrude", "solid.extrude", json!({"sketch": reply_ref("sketch", "/sketch"), "distance": "5 mm"}));
        let mut fake = Fake { calls: vec![], replies: vec![Ok(r#"{"sketch": 3}"#.into()), Ok("{}".into())] };
        let outcome = execute(&plan, &mut fake).unwrap();
        assert_eq!(outcome.commands, 2);
        assert_eq!(fake.calls[1].1, json!({"sketch": 3, "distance": "5 mm"}));
        assert_eq!(outcome.replies["sketch"], json!({"sketch": 3}));
    }

    #[test]
    fn splices_lists_from_earlier_replies() {
        let mut plan = Plan::default();
        plan.push("pattern", "solid.pattern.rectangular", json!({}));
        plan.push("cut", "solid.extrude", json!({"targets": [{"$splice": reply_ref("pattern", "/bodies")}, "Other"]}));
        let mut fake = Fake { calls: vec![], replies: vec![Ok(r#"{"bodies": ["Foot", "Foot (2)"]}"#.into()), Ok("{}".into())] };
        execute(&plan, &mut fake).unwrap();
        assert_eq!(fake.calls[1].1, json!({"targets": ["Foot", "Foot (2)", "Other"]}));
    }

    #[test]
    fn computed_steps_make_their_arguments_from_replies() {
        fn double(args: &Value) -> Result<Value, String> {
            Ok(json!({"size": args["measured"].as_f64().unwrap() * 2.0}))
        }
        let mut plan = Plan::default();
        plan.push("measure", "x.measure", json!({}));
        plan.push_computed("resize", "x.resize", json!({"measured": reply_ref("measure", "/size")}), double);
        let mut fake = Fake { calls: vec![], replies: vec![Ok(r#"{"size": 3}"#.into()), Ok("{}".into())] };
        execute(&plan, &mut fake).unwrap();
        assert_eq!(fake.calls[1].1, json!({"size": 6.0}));
    }

    #[test]
    fn a_computed_step_that_gives_null_is_left_out() {
        let mut plan = Plan::default();
        plan.push_computed("skip", "x.one", json!({}), |_| Ok(Value::Null));
        plan.push("b", "x.two", json!({}));
        let mut fake = Fake { calls: vec![], replies: vec![Ok("{}".into())] };
        let outcome = execute(&plan, &mut fake).unwrap();
        assert_eq!(fake.calls.iter().map(|c| c.0.as_str()).collect::<Vec<_>>(), ["x.two"]);
        assert_eq!((outcome.commands, &outcome.replies["skip"]), (1, &Value::Null));
    }

    #[test]
    fn the_runner_hears_of_each_step_before_it_runs() {
        struct Progress(Vec<String>);
        impl Runner for Progress {
            fn run(&mut self, command: &str, _args: &str) -> Result<String, String> {
                self.0.push(format!("run {command}"));
                Ok("{}".into())
            }
            fn starting(&mut self, index: usize, total: usize, name: &str) {
                self.0.push(format!("{index}/{total} {name}"));
            }
        }
        let mut plan = Plan::default();
        plan.push("a", "x.one", json!({}));
        plan.push("b", "x.two", json!({}));
        let mut runner = Progress(vec![]);
        execute(&plan, &mut runner).unwrap();
        assert_eq!(runner.0, ["0/2 a", "run x.one", "1/2 b", "run x.two"]);
    }

    #[test]
    fn a_failed_command_names_the_step() {
        let mut plan = Plan::default();
        plan.push("foot", "solid.extrude", json!({}));
        let mut fake = Fake { calls: vec![], replies: vec![Err("no profile".into())] };
        let err = execute(&plan, &mut fake).unwrap_err();
        assert_eq!(
            err,
            PlanError::CommandFailed { step: "foot".into(), command: "solid.extrude".into(), message: "no profile (arguments: {})".into() }
        );
    }

    #[test]
    fn problems_listed_in_a_checked_reply_fail_the_step() {
        let mut plan = Plan::default();
        plan.push_checked("params", "parameters.import", json!({}), "/errors");
        let mut fake = Fake { calls: vec![], replies: vec![Ok(r#"{"errors": ["bad name"]}"#.into())] };
        let err = execute(&plan, &mut fake).unwrap_err();
        assert!(matches!(err, PlanError::CommandFailed { ref message, .. } if message.contains("bad name")));
    }

    #[test]
    fn an_empty_checked_list_passes() {
        let mut plan = Plan::default();
        plan.push_checked("params", "parameters.import", json!({}), "/errors");
        let mut fake = Fake { calls: vec![], replies: vec![Ok(r#"{"errors": [], "imported": ["a"]}"#.into())] };
        assert_eq!(execute(&plan, &mut fake).unwrap().commands, 1);
    }

    #[test]
    fn a_missing_reply_value_fails_before_running() {
        let mut plan = Plan::default();
        plan.push("a", "x.a", json!({}));
        plan.push("b", "x.b", json!({"id": reply_ref("a", "/missing")}));
        let mut fake = Fake { calls: vec![], replies: vec![Ok("{}".into())] };
        let err = execute(&plan, &mut fake).unwrap_err();
        assert!(matches!(err, PlanError::CommandFailed { ref step, .. } if step == "b"));
        assert_eq!(fake.calls.len(), 1);
    }
}
