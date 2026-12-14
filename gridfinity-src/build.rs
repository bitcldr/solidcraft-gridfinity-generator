//! Writes `$OUT_DIR/declarations.rs`: the manifest's `runtime.ui` as the Rust expression that
//! `ui-provider.describe` returns. The host asks for the declarations before every run, and a
//! listener may use only 1,000,000 fuel. Parsing the manifest, or even `runtime.ui` alone, at run
//! time would use about half of that.

use serde_json::Value;
use std::fmt::Write;

fn text(v: &Value) -> String {
    format!("{:?}.to_string()", v.as_str().unwrap_or_default())
}

fn optional(v: &Value) -> String {
    v.as_str().map_or("None".to_string(), |s| format!("Some({s:?}.to_string())"))
}

fn number(v: &Value) -> u64 {
    v.as_u64().unwrap_or(0)
}

fn list(items: &Value, each: impl Fn(&Value) -> String) -> String {
    let items: Vec<String> = items.as_array().into_iter().flatten().map(each).collect();
    format!("vec![{}]", items.join(", "))
}

fn widget(w: &Value) -> String {
    let (kind, spec) = w.as_object().and_then(|o| o.iter().next()).expect("a widget");
    match kind.as_str() {
        "tabs" => format!("Widget::Tabs({})", list(spec, |t| format!("Tab {{ label: {}, child: {} }}", text(&t["label"]), number(&t["child"])))),
        "split" => format!(
            "Widget::Split(SplitSpec {{ vertical: {}, first: {}, second: {} }})",
            spec["vertical"].as_bool().unwrap_or(false),
            number(&spec["first"]),
            number(&spec["second"])
        ),
        "group" => format!("Widget::Group({})", list(spec, |n| number(n).to_string())),
        "toolbar" => format!(
            "Widget::Toolbar({})",
            list(spec, |b| format!("ButtonSpec {{ label: {}, icon: {}, entry: {} }}", text(&b["label"]), optional(&b["icon"]), text(&b["entry"])))
        ),
        "table" => format!(
            "Widget::Table(TableSpec {{ bind: {}, row_id: {}, columns: {}, select: SelectionMode::{}, on_select: {}, on_edit: {} }})",
            text(&spec["bind"]),
            text(&spec["row_id"]),
            list(&spec["columns"], |c| format!("Column {{ key: {}, label: {}, unit: {} }}", text(&c["key"]), text(&c["label"]), optional(&c["unit"]))),
            match spec["select"].as_str() {
                Some("multi") => "Multi",
                Some("none") => "None",
                _ => "Single",
            },
            optional(&spec["on_select"]),
            optional(&spec["on_edit"])
        ),
        "form" => format!(
            "Widget::Form(FormSpec {{ bind: {}, fields: {} }})",
            text(&spec["bind"]),
            list(&spec["fields"], |f| format!(
                "Field {{ key: {}, label: {}, kind: FieldKind::{}, choices: {}, on_change: {} }}",
                text(&f["key"]),
                text(&f["label"]),
                match f["kind"].as_str() {
                    Some("number") => "Number",
                    Some("length") => "Length",
                    Some("angle") => "Angle",
                    Some("toggle") => "Toggle",
                    Some("choice") => "Choice",
                    Some("selection") => "Selection",
                    _ => "Text",
                },
                list(&f["choices"], text),
                optional(&f["on_change"])
            ))
        ),
        _ => format!("Widget::Text({})", text(spec)),
    }
}

fn panel(p: &Value) -> String {
    let zones = list(&p["zones"], |z| {
        match z.as_str() {
            Some("left") => "DockZone::Left",
            Some("right") => "DockZone::Right",
            _ => "DockZone::Bottom",
        }
        .to_string()
    });
    let nodes = list(&p["layout"]["nodes"], |n| format!("Node {{ widget: {} }}", widget(&n["widget"])));
    format!(
        "PanelSpec {{ id: {}, title: {}, zones: {zones}, layout: Layout {{ root: {}, nodes: {nodes} }} }}",
        text(&p["id"]),
        text(&p["title"]),
        number(&p["layout"]["root"])
    )
}

fn main() {
    let path = "../gridfinity-generator/plugin.json";
    println!("cargo:rerun-if-changed={path}");
    let manifest: Value = serde_json::from_str(&std::fs::read_to_string(path).expect("the manifest")).expect("the manifest is JSON");
    let ui = &manifest["runtime"]["ui"];
    let mut out = String::new();
    write!(out, "Declarations {{ ui_version: {}, panels: {}, workspaces: vec![] }}", number(&ui["ui_version"]), list(&ui["panels"], panel)).unwrap();
    let file = std::path::Path::new(&std::env::var("OUT_DIR").expect("OUT_DIR")).join("declarations.rs");
    std::fs::write(file, out).expect("declarations.rs written");
}
