//! Development aid: prints the steps an entry plans, as JSON, for tools/debug_run.py.
//! Usage: cargo run --bin plan -- bin '{"binWidth": 1}' ['["gfBin1_baseWidth"]']

use gridfinity_src::plan::bin::plan_bin;
use gridfinity_src::plan::input::BinInput;
use serde_json::{Value, json};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let entry = args.get(1).map(String::as_str).unwrap_or("bin");
    let params: Value = serde_json::from_str(args.get(2).map(String::as_str).unwrap_or("{}")).expect("params JSON");
    let existing: Vec<String> = serde_json::from_str(args.get(3).map(String::as_str).unwrap_or("[]")).expect("names JSON");
    let plan = match entry {
        "bin" => plan_bin(&BinInput::parse(&params).expect("valid bin params"), &existing).plan,
        other => panic!("no entry {other}"),
    };
    let steps: Vec<Value> = plan.steps.iter().map(|s| json!({"name": s.name, "command": s.command, "args": s.args, "empty": s.empty})).collect();
    println!("{}", Value::Array(steps));
}
