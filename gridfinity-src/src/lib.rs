pub mod exec;
pub mod parts;
pub mod plan;
pub mod settings;

#[cfg(target_arch = "wasm32")]
mod component {
    wit_bindgen::generate!({ path: "wit", world: "command-dialog-plugin" });

    use crate::exec::{Runner, execute};
    use crate::plan::{Plan, PlanError, baseplate::{BaseplateInput, plan_baseplate}, bin::plan_bin, input::BinInput, params::names_from_list, placement::{Kind, extents, owned_names}};
    use crate::parts::{self, Part, REPLACE};
    use craft::plugin::{commands, forms, user_storage};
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

    /// The XY extents of the design's bodies of `kind`, and the number of commands that took.
    fn occupied(kind: Kind) -> Result<(Vec<[f64; 4]>, usize), PluginError> {
        let reply: Value = serde_json::from_str(&commands::run("inspect.measure", r#"{"names_only":true}"#)?).unwrap_or(Value::Null);
        let names = owned_names(&reply, kind);
        if names.is_empty() {
            return Ok((vec![], 1));
        }
        let reply: Value = serde_json::from_str(&commands::run("inspect.measure", &json!({"bodies": names}).to_string())?).unwrap_or(Value::Null);
        Ok((extents(&reply), 2))
    }

    /// Whether the dialog runs the entry as a preview, whose result is thrown away.
    fn is_preview() -> Result<bool, PluginError> {
        let reply: Value = serde_json::from_str(&commands::run("plugin.preview", "{}")?).unwrap_or(Value::Null);
        Ok(reply["preview"].as_bool().unwrap_or(false))
    }

    /// What a plan made: the number of commands the run took, its component and history folder.
    struct Made {
        commands: usize,
        component: Option<u64>,
        folder: Option<u64>,
    }

    /// Runs the plan; `queries` is the number of commands run before it, for the count.
    fn run_plan(plan: &Plan, queries: usize) -> Result<Made, PluginError> {
        let mut host = Host::default();
        let outcome = execute(plan, &mut host).map_err(|e| host.passthrough.take().unwrap_or_else(|| to_error(e)))?;
        let id = |step: &str, key: &str| outcome.replies.get(step).and_then(|r| r[key].as_u64());
        Ok(Made { commands: outcome.commands + queries, component: id("component", "component"), folder: id("folder", "group") })
    }

    /// Runs a command whose reply the plugin reads.
    fn query(command: &str, args: Value) -> Result<Value, PluginError> {
        Ok(serde_json::from_str(&commands::run(command, &args.to_string())?).unwrap_or(Value::Null))
    }

    /// The part a run builds again (`replace`), from the design's record of the plugin's parts.
    fn replaced_part(entry: &str, params: &Value) -> Result<Option<Part>, PluginError> {
        let Some(prefix) = params.get(REPLACE).and_then(Value::as_str).filter(|p| !p.is_empty()) else { return Ok(None) };
        let storage = query("storage.get", json!({}))?;
        match parts::find(&storage, prefix) {
            Some(part) if part.entry == entry => Ok(Some(part)),
            _ => Err(to_error(PlanError::invalid(REPLACE, format!("this design has no {entry} `{prefix}` made by this plugin to build again")))),
        }
    }

    /// Removes a part before it is built again: its history folder, its component with its
    /// features and bodies, then its parameters, which nothing uses any more. A parameter that
    /// another one uses goes in a later pass. Returns the number of commands that took.
    fn remove(part: &Part) -> Result<usize, PluginError> {
        let mut count = 0;
        if let Some(folder) = part.folder {
            count += 1;
            // A folder the user took apart already is no reason to stop.
            if let Err(e) = commands::run("timeline.ungroup", &json!({"group": folder}).to_string()) {
                if !matches!(&e, PluginError::CommandFailed(f) if f.reason.contains("no timeline folder")) {
                    return Err(e);
                }
            }
        }
        commands::run("component.delete", &json!({"component": part.component}).to_string())?;
        let mut left = parts::own_parameters(&parameter_names()?, &part.prefix);
        count += 2;
        while !left.is_empty() {
            let before = left.len();
            let mut refused = vec![];
            for name in left {
                count += 1;
                if commands::run("parameters.delete", &json!({"name": name}).to_string()).is_err() {
                    refused.push(name);
                }
            }
            if refused.len() == before {
                let reason = format!("{} still uses {}", part.prefix, refused.join(", "));
                return Err(PluginError::CommandFailed(CommandFailure { command: "parameters.delete".into(), reason }));
            }
            left = refused;
        }
        Ok(count)
    }

    /// Records a kept run's part in the design, so it can be edited later.
    fn record(entry: &str, params: &Value, prefix: &str, made: &Made, spot: Option<(i64, i64)>, replaced: Option<&Part>) -> Result<(), PluginError> {
        let Some(component) = made.component else { return Ok(()) };
        let part = Part { entry: entry.into(), prefix: prefix.into(), component, folder: made.folder, params: crate::settings::to_save(entry, params), spot };
        commands::run("storage.patch", &json!({"patch": parts::record(&part, replaced.map(|p| p.prefix.as_str()))}).to_string())?;
        Ok(())
    }

    /// The `edit` entry: opens the form of the part that holds the picked body, filled with the
    /// values it was made with.
    fn edit(params: &Value) -> Result<String, PluginError> {
        let body = parts::picked_body(params).ok_or_else(|| to_error(PlanError::invalid("part", "pick a body of a bin or baseplate")))?;
        let storage = query("storage.get", json!({}))?;
        let list = query("component.list", json!({"compact": true, "bodies": true}))?;
        let part = parts::part_of(&storage, &list, &body)
            .ok_or_else(|| to_error(PlanError::invalid("part", format!("`{body}` is not a bin or baseplate this plugin made in this design"))))?;
        // A script gets the host's `interactive_required` refusal here: it calls the entry with
        // the part's stored values (`storage.get`) and `replace` instead.
        let values = parts::form_params(&part);
        forms::open(&part.entry, &values.to_string())?;
        Ok(json!({"entry": part.entry, "params": values}).to_string())
    }

    struct Plugin;

    /// Saves a kept run's inputs, the dialog's next defaults. A preview saves nothing.
    fn remember(entry: &str, params: &Value) -> Result<(), PluginError> {
        user_storage::set(entry, &crate::settings::to_save(entry, params).to_string())
    }

    impl exports::craft::plugin::dialog_provider::Guest for Plugin {
        fn update_fields(entry: String, _values: String) -> Result<String, PluginError> {
            let saved = user_storage::get(&entry)?.and_then(|s| serde_json::from_str::<Value>(&s).ok());
            Ok(crate::settings::hook_reply(&entry, saved.as_ref()).to_string())
        }
    }

    impl Guest for Plugin {
        fn execute(entry: String, params: String) -> Result<String, PluginError> {
            let params: Value = serde_json::from_str(&params).map_err(|e| to_error(PlanError::invalid("params", e.to_string())))?;
            if entry == "edit" {
                return edit(&params);
            }
            let reply = run_entry(&entry, &params)?;
            // An edit of a part is not a choice for the next new one.
            if !is_preview()? && params.get(REPLACE).and_then(Value::as_str).is_none_or(str::is_empty) {
                remember(&entry, &params)?;
            }
            Ok(reply)
        }
    }

    fn run_entry(entry: &str, params: &Value) -> Result<String, PluginError> {
        let params = params.clone();
        {
            match entry {
                "bin" => {
                    let preview = is_preview()?;
                    let parsed = if preview { BinInput::parse_for_preview(&params) } else { BinInput::parse(&params) };
                    let parsed = parsed.map_err(to_error)?;
                    let replaced = replaced_part(entry, &params)?;
                    let removed = replaced.as_ref().map(remove).transpose()?.unwrap_or(0);
                    let (occupied, queries) = occupied(Kind::Bin)?;
                    let input = BinInput { is_preview: preview, occupied, spot: replaced.as_ref().and_then(|p| p.spot), ..parsed };
                    let bin = plan_bin(&input, &parameter_names()?);
                    let made = run_plan(&bin.plan, 2 + queries + removed)?;
                    if !preview {
                        record(entry, &params, &bin.prefix, &made, bin.spot, replaced.as_ref())?;
                    }
                    Ok(json!({"prefix": bin.prefix, "commands": made.commands, "folder": made.folder, "component": made.component}).to_string())
                }
                "baseplate" => {
                    let preview = is_preview()?;
                    let parsed = BaseplateInput::parse(&params).map_err(to_error)?;
                    let replaced = replaced_part(entry, &params)?;
                    let removed = replaced.as_ref().map(remove).transpose()?.unwrap_or(0);
                    let (occupied, queries) = occupied(Kind::Baseplate)?;
                    let input = BaseplateInput { is_preview: preview, occupied, spot: replaced.as_ref().and_then(|p| p.spot), ..parsed };
                    let plate = plan_baseplate(&input, &parameter_names()?);
                    let made = run_plan(&plate.plan, 2 + queries + removed)?;
                    if !preview {
                        record(entry, &params, &plate.prefix, &made, plate.spot, replaced.as_ref())?;
                    }
                    Ok(json!({"prefix": plate.prefix, "commands": made.commands, "folder": made.folder, "component": made.component}).to_string())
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
