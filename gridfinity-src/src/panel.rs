//! The Gridfinity panel (`ui@0.1`): a table of the parts the plugin made in the design, the
//! settings of the part picked in it, and buttons that act on that part. Its layout is
//! `runtime.ui` in the manifest; this module makes the data the panel shows.
//!
//! The rows come from the design's record of the parts (`storage.get`), less the parts whose
//! component is gone (`component.list`), for example after an undo or a delete by hand.

use crate::parts::{self, Part};
use crate::plan::baseplate::{BaseplateInput, PlateType, Sizing};
use crate::plan::consts::format_size;
use crate::plan::dim::format_number;
use crate::plan::input::{BinInput, BinType};
use serde::Deserialize;
use serde_json::Value;

/// The panel's id in `runtime.ui`.
pub const PANEL: &str = "parts";

/// One row of the parts table.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    /// The part's parameter prefix, which is also the row's id.
    pub id: String,
    /// The component's name.
    pub name: String,
    pub kind: String,
    pub size: String,
    pub height: String,
    pub label: String,
}

/// The names of the design's components by id, from a `component.list` reply.
fn component_names(list: &Value) -> Vec<(u64, String)> {
    list["components"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|c| Some((c["id"].as_u64()?, c["name"].as_str().unwrap_or_default().to_string())))
        .collect()
}

/// The parts still in the design, each with its component's name, sorted by name.
pub fn live_parts(storage: &Value, list: &Value) -> Vec<(Part, String)> {
    let names = component_names(list);
    let mut out: Vec<(Part, String)> = parts::parts(storage)
        .into_iter()
        .filter_map(|p| {
            let name = names.iter().find(|(id, _)| *id == p.component)?.1.clone();
            Some((p, name))
        })
        .collect();
    out.sort_by(|a, b| a.1.to_lowercase().cmp(&b.1.to_lowercase()).then(a.0.prefix.cmp(&b.0.prefix)));
    out
}

fn bin_type(t: BinType) -> &'static str {
    match t {
        BinType::Hollow => "Bin",
        BinType::Shelled => "Shelled bin",
        BinType::Solid => "Solid bin",
    }
}

fn plate_type(t: PlateType) -> &'static str {
    match t {
        PlateType::Light => "Light",
        PlateType::Skeletonized => "Skeletonized",
        PlateType::Full => "Full",
    }
}

/// The inputs a row shows. Reading only these, and skipping the rest, keeps a refresh cheap: the
/// host's design-changed listener may use only 1,000,000 fuel, and building a JSON `Value` of the
/// parts' whole records would use about four times as much as skipping them.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RowParams {
    bin_type: Option<String>,
    bin_width: Option<f64>,
    bin_length: Option<f64>,
    bin_height: Option<f64>,
    label_text: Option<String>,
    has_tab: Option<bool>,
    plate_type: Option<String>,
    sizing_mode: Option<String>,
    plate_width: Option<f64>,
    plate_length: Option<f64>,
    area_width: Option<f64>,
    area_length: Option<f64>,
}

/// A part's row.
pub fn row(part: &Part, name: &str) -> Row {
    row_of(&part.entry, &part.prefix, name, &RowParams::deserialize(&part.params).unwrap_or_default())
}

fn row_of(entry: &str, prefix: &str, name: &str, p: &RowParams) -> Row {
    let mut row = Row { id: prefix.to_string(), name: name.to_string(), kind: String::new(), size: String::new(), height: String::new(), label: String::new() };
    if entry == "bin" {
        let d = BinInput::default();
        let kind = match p.bin_type.as_deref() {
            None => Some(d.bin_type),
            Some("Hollow") => Some(BinType::Hollow),
            Some("Shelled") => Some(BinType::Shelled),
            Some("Solid") => Some(BinType::Solid),
            Some(_) => None,
        };
        if let Some(kind) = kind {
            row.kind = bin_type(kind).to_string();
            row.size = format!("{} x {}", format_size(p.bin_width.unwrap_or(d.bin_width)), format_size(p.bin_length.unwrap_or(d.bin_length)));
            row.height = format!("{} u", format_number(p.bin_height.unwrap_or(d.bin_height)));
            row.label = labels(p.label_text.as_deref().unwrap_or(&d.label_text), p.has_tab.unwrap_or(d.has_tab) && kind == BinType::Hollow);
        }
    } else {
        let d = BaseplateInput::default();
        let kind = match p.plate_type.as_deref() {
            None => Some(d.plate_type),
            Some("Light") => Some(PlateType::Light),
            Some("Full") => Some(PlateType::Full),
            Some("Skeletonized") => Some(PlateType::Skeletonized),
            Some(_) => None,
        };
        let sizing = match p.sizing_mode.as_deref() {
            None => Some(d.sizing),
            Some("Grid units") => Some(Sizing::GridUnits),
            Some("Fill area") => Some(Sizing::FillArea),
            Some(_) => None,
        };
        if let (Some(kind), Some(sizing)) = (kind, sizing) {
            row.kind = format!("{} baseplate", plate_type(kind));
            row.size = match sizing {
                Sizing::GridUnits => format!("{} x {}", format_number(p.plate_width.unwrap_or(d.plate_width as f64)), format_number(p.plate_length.unwrap_or(d.plate_length as f64))),
                Sizing::FillArea => format!("{} x {} mm", format_number(p.area_width.unwrap_or(d.area_width)), format_number(p.area_length.unwrap_or(d.area_length))),
            };
        }
    }
    row
}

/// The parts table's rows straight from the raw `storage.get` and `component.list` replies,
/// without the parts' whole records: what the design-changed listener can afford. `None` when a
/// reply does not read as expected.
pub fn table_rows(storage: &str, list: &str) -> Option<Vec<Row>> {
    #[derive(Deserialize)]
    struct Stored {
        document: Option<Document>,
    }
    #[derive(Deserialize)]
    struct Document {
        #[serde(default)]
        parts: std::collections::BTreeMap<String, Option<StoredPart>>,
    }
    #[derive(Deserialize)]
    struct StoredPart {
        entry: String,
        prefix: String,
        component: u64,
        #[serde(default)]
        params: RowParams,
    }
    #[derive(Deserialize)]
    struct List {
        components: Vec<Component>,
    }
    #[derive(Deserialize)]
    struct Component {
        id: u64,
        #[serde(default)]
        name: Option<String>,
    }
    let stored: Stored = serde_json::from_str(storage).ok()?;
    let list: List = serde_json::from_str(list).ok()?;
    let parts = stored.document.map(|d| d.parts).unwrap_or_default();
    let mut rows: Vec<Row> = parts
        .values()
        .flatten()
        .filter_map(|p| {
            let name = list.components.iter().find(|c| c.id == p.component)?.name.clone().unwrap_or_default();
            Some(row_of(&p.entry, &p.prefix, &name, &p.params))
        })
        .collect();
    rows.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then(a.id.cmp(&b.id)));
    Some(rows)
}

/// A bin's label texts, one per compartment, as one line.
fn labels(text: &str, shown: bool) -> String {
    if !shown {
        return String::new();
    }
    text.split(';').map(str::trim).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ")
}

/// The fields of the settings form below the table: key and label. The manifest's form lists
/// the same keys.
pub const DETAILS: [(&str, &str); 9] = [
    ("part", "Part"),
    ("size", "Size"),
    ("height", "Height"),
    ("compartments", "Compartments"),
    ("lip", "Lip"),
    ("holes", "Holes"),
    ("label", "Label"),
    ("layout", "Layout"),
    ("prefix", "Parameters"),
];

fn yes_no(on: bool) -> String {
    if on { "Yes".into() } else { "No".into() }
}

/// A part's settings for the form, by the keys of `DETAILS`; empty where they do not apply.
pub fn details(part: &Part, row: &Row) -> Vec<(&'static str, String)> {
    let mut out = vec![("part", row.kind.clone()), ("size", row.size.clone()), ("height", row.height.clone())];
    let (mut compartments, mut lip, mut holes, mut layout) = (String::new(), String::new(), String::new(), String::new());
    if part.entry == "bin" {
        if let Ok(bin) = BinInput::parse(&part.params) {
            if bin.bin_type == BinType::Hollow {
                compartments = format!("{} x {}", bin.compartments_x, bin.compartments_y);
            }
            if bin.bin_type == BinType::Solid && bin.fill_height > 0.0 {
                compartments = format!("Filled to {} mm", format_number(bin.fill_height));
            }
            if let (Some(_), Ok(pockets)) = (bin.holder_pocket(), crate::plan::holder::layout(&bin)) {
                let what = part.params["holder"].as_str().unwrap_or_default();
                compartments = [compartments, format!("{what}, {} pockets", pockets.kept.len())].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("; ");
            }
            lip = if bin.has_lip { format!("{:?}", bin.lip_type) } else { "None".into() };
            holes = match (bin.holes.magnets, bin.holes.screws) {
                (true, true) => "Magnets and screws",
                (true, false) => "Magnets",
                (false, true) => "Screws",
                (false, false) => "None",
            }
            .into();
            layout = part.params["compartmentPockets"].as_str().unwrap_or_default().to_string();
            if bin.has_custom_shape {
                layout = [part.params["shapeCells"].as_str().unwrap_or_default(), &layout].iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join("; ");
            }
        }
    } else if let Ok(plate) = BaseplateInput::parse(&part.params) {
        let solid = plate.plate_type != PlateType::Light;
        holes = match (solid && plate.has_magnet_sockets, solid && plate.has_screw_holes) {
            (true, true) => "Magnets and screws",
            (true, false) => "Magnets",
            (false, true) => "Screws",
            (false, false) => "None",
        }
        .into();
        if plate.sizing == Sizing::FillArea {
            layout = format!("Pieces for a {} x {} mm bed{}", format_number(plate.bed_size().0), format_number(plate.bed_size().1), if plate.has_dovetails { ", dovetails" } else { "" });
        } else if plate.has_custom_shape {
            layout = part.params["shapeCells"].as_str().unwrap_or_default().to_string();
        }
        let _ = yes_no;
    }
    out.extend([("compartments", compartments), ("lip", lip), ("holes", holes), ("label", row.label.clone()), ("layout", layout), ("prefix", format!("{}_…", part.prefix))]);
    out
}

/// A cell of the panel's data: its slash path and its text.
pub type Datum = (String, String);

/// The table's data: every row's cells, under `/parts/<prefix>/<key>`. A row keeps its part's
/// prefix as its key, so the design-changed listener, which cannot clear the panel, writes each
/// part over its own row. The host shows the rows in the order of their keys.
pub fn table_data(rows: &[Row]) -> Vec<Datum> {
    let mut out = vec![];
    for r in rows {
        for (key, value) in [("id", &r.id), ("name", &r.name), ("kind", &r.kind), ("size", &r.size), ("height", &r.height), ("label", &r.label)] {
            out.push((format!("/parts/{}/{key}", r.id), value.clone()));
        }
    }
    out
}

/// The settings form's data for a part, or empty fields for none.
pub fn details_data(details: Option<&[(&'static str, String)]>) -> Vec<Datum> {
    DETAILS
        .iter()
        .map(|(key, _)| {
            let value = details.and_then(|d| d.iter().find(|(k, _)| k == key)).map(|(_, v)| v.clone()).unwrap_or_default();
            (format!("/details/{key}"), value)
        })
        .collect()
}

/// The part picked in the table, by the row id a panel event carries.
pub fn picked<'a>(live: &'a [(Part, String)], row: Option<&str>) -> Option<&'a (Part, String)> {
    let id = row?.split(',').next()?.trim();
    live.iter().find(|(p, _)| p.prefix == id)
}

/// The cell of a grid units baseplate under a world point: its column and row from the front left,
/// or `None` off the cells. `spot` is the part's free spot offset in cells.
pub fn cell_at(plate: &BaseplateInput, spot: Option<(i64, i64)>, point: [f64; 2]) -> Option<(i64, i64)> {
    let (sx, sy) = spot.unwrap_or((0, 0));
    let x = (point[0] - sx as f64 * plate.base_width + plate.xy_clearance) / plate.base_width;
    let y = (point[1] - sy as f64 * plate.base_length + plate.xy_clearance) / plate.base_length;
    let (i, j) = (x.floor() as i64, y.floor() as i64);
    (i >= 0 && j >= 0 && i < plate.plate_width as i64 && j < plate.plate_length as i64).then_some((i, j))
}

/// A baseplate part's params with the cell under `point` left out, for the run that builds it
/// again. Refuses a part that is not a grid units baseplate, a point off its cells, and a shape
/// that would fall apart or keep no cell.
pub fn without_cell(part: &Part, point: [f64; 2]) -> Result<Value, String> {
    if part.entry != "baseplate" {
        return Err("only a baseplate can leave cells out: pick a socket of a baseplate".into());
    }
    let plate = BaseplateInput::parse(&part.params).map_err(|e| format!("{e:?}"))?;
    if plate.sizing != Sizing::GridUnits {
        return Err("only a plate made in grid units can leave cells out".into());
    }
    let cell = cell_at(&plate, part.spot, point).ok_or("pick a socket of the plate, not its padding")?;
    let (columns, rows) = (plate.plate_width as i64, plate.plate_length as i64);
    let cells = if plate.has_custom_shape { crate::plan::shape::normalize(&plate.shape_cells, columns, rows) } else { crate::plan::shape::rectangle(columns, rows) };
    if !cells.contains(&cell) {
        return Err("that cell is out already".into());
    }
    let left: Vec<_> = cells.into_iter().filter(|c| *c != cell).collect();
    if let Some(error) = crate::plan::shape::shape_error(&left) {
        return Err(format!("the plate cannot leave that cell out: {error}"));
    }
    if plate.has_padding {
        return Err("a plate with padding cannot leave cells out: turn padding off with Edit Part first".into());
    }
    let mut params = part.params.clone();
    params["hasCustomShape"] = Value::Bool(true);
    params["shapeCells"] = Value::String(crate::plan::shape::format(&left, columns, rows));
    Ok(params)
}

/// A baseplate part's params with all its cells back, or an error when it has them all.
pub fn with_all_cells(part: &Part) -> Result<Value, String> {
    if part.entry != "baseplate" {
        return Err("pick a socket of a baseplate".into());
    }
    if part.params["hasCustomShape"] != Value::Bool(true) {
        return Err("the plate has all its cells".into());
    }
    let mut params = part.params.clone();
    params["hasCustomShape"] = Value::Bool(false);
    params["shapeCells"] = Value::String(String::new());
    Ok(params)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn storage() -> Value {
        let bin = Part { entry: "bin".into(), prefix: "gf_bin_1".into(), component: 7, folder: Some(31), params: json!({"binWidth": 2, "binHeight": 6, "hasTab": true, "labelText": "M3; M4"}), spot: None };
        let gone = Part { entry: "bin".into(), prefix: "gf_bin_2".into(), component: 8, folder: None, params: json!({}), spot: None };
        let plate = Part { entry: "baseplate".into(), prefix: "gf_plate_1".into(), component: 9, folder: None, params: json!({"sizingMode": "Fill area", "areaWidth": 400, "areaLength": 300, "plateType": "Full"}), spot: None };
        let mut doc = parts::record(&bin, None);
        for p in [gone, plate] {
            let patch = parts::record(&p, None);
            doc["parts"].as_object_mut().unwrap().extend(patch["parts"].as_object().unwrap().clone());
        }
        json!({"document": doc})
    }

    fn list() -> Value {
        json!({"components": [{"id": 0, "name": "Untitled"}, {"id": 7, "name": "Bin 1x2x6 (41.5 x 83.5 x 46.1 mm)"}, {"id": 9, "name": "Baseplate 9x7 (400 x 300 mm)"}]})
    }

    #[test]
    fn the_table_lists_the_parts_still_in_the_design() {
        let live = live_parts(&storage(), &list());
        let rows: Vec<Row> = live.iter().map(|(p, n)| row(p, n)).collect();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0], Row { id: "gf_plate_1".into(), name: "Baseplate 9x7 (400 x 300 mm)".into(), kind: "Full baseplate".into(), size: "400 x 300 mm".into(), height: String::new(), label: String::new() });
        assert_eq!((rows[1].kind.as_str(), rows[1].size.as_str(), rows[1].height.as_str(), rows[1].label.as_str()), ("Bin", "2 x 3", "6 u", "M3, M4"));
        let data = table_data(&rows);
        assert!(data.contains(&("/parts/gf_bin_1/id".into(), "gf_bin_1".into())));
        assert!(data.contains(&("/parts/gf_plate_1/kind".into(), "Full baseplate".into())));
        assert_eq!(data.len(), 12);
    }

    #[test]
    fn the_cheap_table_matches_the_parsed_parts() {
        let live = live_parts(&storage(), &list());
        let rows: Vec<Row> = live.iter().map(|(p, n)| row(p, n)).collect();
        assert_eq!(table_rows(&storage().to_string(), &list().to_string()), Some(rows));
        assert_eq!(table_rows(r#"{"document": null}"#, &list().to_string()), Some(vec![]));
        assert_eq!(table_rows("not json", &list().to_string()), None);
        // A record with defaults left out still reads, with the entry's defaults.
        let bare = json!({"document": {"parts": {"gf_bin_2": {"entry": "bin", "prefix": "gf_bin_2", "component": 7}}}});
        let bare = table_rows(&bare.to_string(), &list().to_string()).unwrap();
        assert_eq!((bare[0].kind.as_str(), bare[0].size.as_str(), bare[0].height.as_str()), ("Bin", "2 x 3", "5 u"));
    }

    #[test]
    fn a_holder_shows_what_it_holds_and_how_many() {
        let shown = |params: Value| {
            let part = Part { entry: "bin".into(), prefix: "gf_bin_1".into(), component: 1, folder: None, params, spot: None };
            details(&part, &row(&part, "Bin")).into_iter().find(|(k, _)| *k == "compartments").unwrap().1
        };
        let mut params = json!({"binWidth": 2, "binLength": 2, "binHeight": 6, "binType": "Solid", "holder": "AA batteries"});
        assert_eq!(shown(params.clone()), "AA batteries, 16 pockets");
        params["solidFillHeight"] = json!(20);
        assert_eq!(shown(params.clone()), "Filled to 20 mm; AA batteries, 16 pockets");
        params["binType"] = json!("Hollow");
        assert_eq!(shown(params), "1 x 1");
    }

    #[test]
    fn a_picked_row_shows_its_settings() {
        let live = live_parts(&storage(), &list());
        let (part, name) = picked(&live, Some("gf_bin_1")).unwrap();
        let d = details(part, &row(part, name));
        let data = details_data(Some(&d));
        assert!(data.contains(&("/details/compartments".into(), "1 x 1".into())));
        assert!(data.contains(&("/details/holes".into(), "None".into())));
        assert!(data.contains(&("/details/prefix".into(), "gf_bin_1_…".into())));
        assert_eq!(details_data(None).len(), DETAILS.len());
        assert!(picked(&live, Some("gf_bin_2")).is_none());
        assert!(picked(&live, None).is_none());
    }

    fn plate(params: Value, spot: Option<(i64, i64)>) -> Part {
        Part { entry: "baseplate".into(), prefix: "gf_plate_1".into(), component: 9, folder: None, params, spot }
    }

    #[test]
    fn a_picked_socket_leaves_its_cell_out() {
        // A 3 by 2 plate moved one cell along X: the back middle socket is cell (1, 1).
        let part = plate(json!({"plateWidth": 3, "plateLength": 2}), Some((1, 0)));
        let params = without_cell(&part, [42.0 + 63.0, 63.0]).unwrap();
        assert_eq!(params["hasCustomShape"], true);
        assert_eq!(params["shapeCells"], "#.#/###");
        // Then the back right one, from the shape it has now: an L is left.
        let again = without_cell(&plate(params.clone(), Some((1, 0))), [42.0 + 105.0, 63.0]).unwrap();
        assert_eq!(again["shapeCells"], "#../###");
        // The front left one would leave the back left cell on its own.
        assert!(without_cell(&plate(params, Some((1, 0))), [42.0 + 10.0, 10.0]).unwrap_err().contains("one piece"));
        let back = with_all_cells(&plate(again, None)).unwrap();
        assert_eq!((back["hasCustomShape"].clone(), back["shapeCells"].clone()), (json!(false), json!("")));
    }

    #[test]
    fn a_cell_that_cannot_go_is_refused() {
        let part = plate(json!({"plateWidth": 3, "plateLength": 1}), None);
        assert!(without_cell(&part, [63.0, 21.0]).unwrap_err().contains("cannot leave"));
        assert!(without_cell(&part, [200.0, 21.0]).unwrap_err().contains("padding"));
        let fill = plate(json!({"sizingMode": "Fill area"}), None);
        assert!(without_cell(&fill, [10.0, 10.0]).unwrap_err().contains("grid units"));
        let bin = Part { entry: "bin".into(), ..part.clone() };
        assert!(without_cell(&bin, [10.0, 10.0]).is_err());
        assert!(with_all_cells(&part).is_err());
    }
}
