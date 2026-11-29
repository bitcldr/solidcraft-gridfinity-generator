pub mod exec;
pub mod plan;

#[cfg(target_arch = "wasm32")]
mod component {
    wit_bindgen::generate!({ path: "wit", world: "command-plugin" });

    use crate::exec::{Runner, execute};
    use crate::plan::{Plan, PlanError, baseplate::{BaseplateInput, plan_baseplate}, bin::plan_bin, input::BinInput, params::names_from_list};
    use craft::plugin::commands;
    use craft::plugin::types::{CommandFailure, FieldFailure, PluginError};
    use exports::craft::plugin::entry::Guest;
    use serde_json::{Value, json};

    /// Runs commands on the host. A host error that is not a command failure (a refused
    /// permission, an exhausted budget, a cancel) is kept, so the plugin returns it unchanged.
    #[derive(Default)]
    struct Host {
        passthrough: Option<PluginError>,
    }

    impl Runner for Host {
        fn run(&mut self, command: &str, args: &str) -> Result<String, String> {
            commands::run(command, args).map_err(|e| match e {
                PluginError::CommandFailed(f) => f.reason,
                other => {
                    let text = format!("{other:?}");
                    self.passthrough = Some(other);
                    text
                }
            })
        }
    }

    /// The names of the design's parameters.
    fn parameter_names() -> Result<Vec<String>, PluginError> {
        let reply = commands::run("parameters.list", r#"{"filter":"user"}"#)?;
        let reply: Value = serde_json::from_str(&reply).unwrap_or(Value::Null);
        Ok(names_from_list(&reply))
    }

    /// Whether the dialog runs the entry as a preview, whose result is thrown away.
    fn is_preview() -> Result<bool, PluginError> {
        let reply: Value = serde_json::from_str(&commands::run("plugin.preview", "{}")?).unwrap_or(Value::Null);
        Ok(reply["preview"].as_bool().unwrap_or(false))
    }

    /// Runs the plan; `queries` is the number of commands run before it, for the count.
    fn run_plan(plan: &Plan, queries: usize) -> Result<usize, PluginError> {
        let mut host = Host::default();
        let outcome = execute(plan, &mut host).map_err(|e| host.passthrough.take().unwrap_or_else(|| to_error(e)))?;
        Ok(outcome.commands + queries)
    }

    struct Plugin;

    impl Guest for Plugin {
        fn execute(entry: String, params: String) -> Result<String, PluginError> {
            let params: Value = serde_json::from_str(&params).map_err(|e| to_error(PlanError::invalid("params", e.to_string())))?;
            match entry.as_str() {
                "bin" => {
                    let input = BinInput { is_preview: is_preview()?, ..BinInput::parse(&params).map_err(to_error)? };
                    let bin = plan_bin(&input, &parameter_names()?);
                    let commands = run_plan(&bin.plan, 2)?;
                    Ok(json!({"prefix": bin.prefix, "commands": commands}).to_string())
                }
                "baseplate" => {
                    let input = BaseplateInput { is_preview: is_preview()?, ..BaseplateInput::parse(&params).map_err(to_error)? };
                    let plate = plan_baseplate(&input, &parameter_names()?);
                    let commands = run_plan(&plate.plan, 2)?;
                    Ok(json!({"prefix": plate.prefix, "commands": commands}).to_string())
                }
                _ => Err(to_error(PlanError::invalid("entry", format!("no entry `{entry}`")))),
            }
        }
    }

    fn to_error(err: PlanError) -> PluginError {
        match err {
            PlanError::InvalidInput { field, reason } => PluginError::InvalidInput(FieldFailure { field, reason }),
            PlanError::CommandFailed { step, command, message } => {
                PluginError::CommandFailed(CommandFailure { command, reason: format!("{step}: {message}") })
            }
        }
    }

    export!(Plugin);
}
