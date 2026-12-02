//! The panel's entries on the host: they read the design, fill the panel's data and act on the
//! part picked in its table. See `crate::panel` for what the panel shows.

use super::craft::plugin::types::{Datum, PluginError, Value as Cell};
use super::craft::plugin::ui::{
    ButtonSpec, Column, Declarations, DockZone, Field, FieldKind, FormSpec, Layout, Node, PanelSpec, SelectionMode, SplitSpec, Tab, TableSpec, Widget,
};
use super::craft::plugin::{commands, forms, ui};
use super::{query, remove, run_entry};
use crate::panel::{self, PANEL};
use crate::parts::{self, Part, REPLACE};
use serde_json::{Value, json};

/// Runs a panel entry; `None` for any other entry.
pub fn execute(entry: &str, event: &Value) -> Result<Option<String>, PluginError> {
    let said = match entry {
        "panel" => {
            ui::show_panel(PANEL, true)?;
            refresh(false)?
        }
        // The design-changed listener calls it with `{"design": ...}`, the Refresh button with
        // the panel event.
        "panel-refresh" => refresh(event.get("design").is_some())?,
        "panel-select" => select(event)?,
        "panel-show" => act(event, show)?,
        "panel-edit" => act(event, edit)?,
        "panel-delete" => act(event, delete)?,
        "cells-remove" | "cells-restore" => cells(entry, event)?,
        _ => return Ok(None),
    };
    Ok(Some(json!({"message": said}).to_string()))
}

fn text(path: String, value: String) -> Datum {
    Datum { path, value: Cell::Text(value) }
}

fn send(data: Vec<(String, String)>) -> Result<(), PluginError> {
    ui::set_data(PANEL, &data.into_iter().map(|(p, v)| text(p, v)).collect::<Vec<_>>())
}

/// The parts in the design with their component names.
fn live() -> Result<Vec<(Part, String)>, PluginError> {
    let storage = query("storage.get", json!({}))?;
    let list = query("component.list", json!({"compact": true}))?;
    Ok(panel::live_parts(&storage, &list))
}

/// The most bytes of design data the design-changed listener reads. The listener may use only
/// 1,000,000 fuel. A refresh uses about 180,000, and 80,000 more for each KB of the replies
/// (a bin is about 1.5 KB). 8 KB, about five parts, then uses about 825,000. A larger design
/// waits for the Refresh button, which has the plugin's whole budget.
const LISTENER_BYTES: usize = 8_000;

const STALE: &str = "The design changed. Click Refresh to list its parts again";

/// Fills the table again, with empty settings below it, and a message.
///
/// As the listener it may neither clear the panel nor remember anything between calls, so it
/// writes each part over its own row and leaves the settings alone. A part that is gone, after an
/// undo or a delete by hand, keeps its row until Refresh. A design too large for the listener's
/// budget waits for the Refresh button.
fn refresh(listener: bool) -> Result<String, PluginError> {
    let storage = commands::run("storage.get", "{}")?;
    let list = commands::run("component.list", r#"{"compact":true}"#)?;
    if listener && storage.len() + list.len() > LISTENER_BYTES {
        send(vec![("/message/text".into(), STALE.into())])?;
        return Ok(STALE.into());
    }
    let rows = match panel::table_rows(&storage, &list) {
        Some(rows) => rows,
        None => {
            let parse = |s: &str| serde_json::from_str::<Value>(s).unwrap_or(Value::Null);
            panel::live_parts(&parse(&storage), &parse(&list)).iter().map(|(p, n)| panel::row(p, n)).collect()
        }
    };
    let mut data = panel::table_data(&rows);
    if !listener {
        ui::clear_data(PANEL)?;
        data.extend(panel::details_data(None));
    }
    let said = match rows.len() {
        0 => "No parts made by this plugin in this design yet".to_string(),
        1 => "1 part".to_string(),
        n => format!("{n} parts"),
    };
    data.push(("/message/text".into(), said.clone()));
    send(data)?;
    Ok(said)
}

/// Shows the settings of the row picked in the table.
fn select(event: &Value) -> Result<String, PluginError> {
    let live = live()?;
    let picked = panel::picked(&live, event["row"].as_str());
    let shown = picked.map(|(p, n)| panel::details(p, &panel::row(p, n)));
    send(panel::details_data(shown.as_deref()))?;
    Ok(picked.map(|(_, n)| n.clone()).unwrap_or_default())
}

/// Runs `action` on the part picked in the table, and shows what it says.
fn act(event: &Value, action: fn(&Part, &str) -> Result<String, PluginError>) -> Result<String, PluginError> {
    let live = live()?;
    let said = match panel::picked(&live, event["row"].as_str()) {
        None => "Pick a part in the table first".to_string(),
        Some((part, name)) => action(part, name)?,
    };
    send(vec![("/message/text".into(), said.clone())])?;
    Ok(said)
}

/// Selects the part's bodies in the model.
fn show(part: &Part, name: &str) -> Result<String, PluginError> {
    let list = query("component.list", json!({"compact": true, "bodies": true}))?;
    let bodies: Vec<Value> = list["components"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|c| c["id"].as_u64() == Some(part.component))
        .and_then(|c| c["bodies"].as_array())
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(|b| json!({"type": "body", "name": b}))
        .collect();
    query("select.set", json!({"items": bodies}))?;
    Ok(format!("Selected {name}"))
}

/// Opens the part's dialog, filled with its values, as Edit Part does.
fn edit(part: &Part, name: &str) -> Result<String, PluginError> {
    let values = parts::form_params_now(part, &query("parameters.list", json!({"filter": "user"}))?);
    match forms::open(&part.entry, &values.to_string()) {
        Ok(()) => Ok(format!("Editing {name}: change the values and click Run")),
        Err(_) => Ok("SolidCraft cannot open a dialog from here: use Edit Part in the ribbon".into()),
    }
}

/// Removes the part: its folder, component and parameters, and its record.
fn delete(part: &Part, name: &str) -> Result<String, PluginError> {
    remove(part)?;
    query("storage.patch", json!({"patch": {"parts": {part.prefix.clone(): null}}}))?;
    refresh(false)?;
    Ok(format!("Deleted {name}. Undo puts it back"))
}

/// Leaves the picked cell out of a baseplate, or puts all its cells back, and builds it again.
fn cells(entry: &str, event: &Value) -> Result<String, PluginError> {
    let said = match cells_change(entry, event) {
        Ok(s) | Err(s) => s,
    };
    refresh(false)?;
    send(vec![("/cells/status".into(), said.clone()), ("/cells/remove".into(), String::new()), ("/cells/restore".into(), String::new())])?;
    Ok(said)
}

fn cells_change(entry: &str, event: &Value) -> Result<String, String> {
    let pick: Value = event["value"]["geometry-ref"]
        .as_str()
        .and_then(|s| serde_json::from_str(s).ok())
        .ok_or("Nothing picked: click the field, then a socket of a baseplate")?;
    let body = pick["body"].as_str().or(pick["name"].as_str()).ok_or("Pick a face of a baseplate")?;
    let fail = |e: PluginError| format!("{e:?}");
    let storage = query("storage.get", json!({})).map_err(fail)?;
    let list = query("component.list", json!({"compact": true, "bodies": true})).map_err(fail)?;
    let part = parts::part_of(&storage, &list, body).ok_or(format!("`{body}` is not a part this plugin made"))?;
    let params = if entry == "cells-restore" {
        panel::with_all_cells(&part)?
    } else {
        let point = point_of(&pick, body).map_err(fail)?.ok_or("Pick a socket of the plate")?;
        panel::without_cell(&part, point)?
    };
    let mut params = params;
    params[REPLACE] = json!(part.prefix);
    run_entry(&part.entry, &params).map_err(fail)?;
    Ok(if entry == "cells-restore" { "All cells are back".to_string() } else { "Left the cell out. Undo puts it back".to_string() })
}

/// Where a pick is, in world mm: the point clicked, else the middle of the face.
fn point_of(pick: &Value, body: &str) -> Result<Option<[f64; 2]>, PluginError> {
    if let Some([x, y, ..]) = pick["point"].as_array().map(|p| p.iter().filter_map(Value::as_f64).collect::<Vec<_>>()).as_deref() {
        return Ok(Some([*x, *y]));
    }
    let Some(index) = pick["index"].as_u64() else { return Ok(None) };
    let faces = query("model.faces", json!({"body": body}))?;
    let face = faces["faces"].as_array().into_iter().flatten().find(|f| f["index"].as_u64() == Some(index));
    Ok(face.and_then(|f| Some([f["point"][0].as_f64()?, f["point"][1].as_f64()?])))
}

/// The panel declarations from the manifest's `runtime.ui`, which the host compares with these.
/// `build.rs` writes them as Rust, so a run parses no JSON for them.
pub fn declarations() -> Declarations {
    include!(concat!(env!("OUT_DIR"), "/declarations.rs"))
}
