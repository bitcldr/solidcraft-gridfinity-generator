//! Development aid for tools/testing/debug_run.py.
//!
//! `plan ENTRY PARAMS [NAMES]` prints the steps an entry plans, as JSON.
//! `plan compute ENTRY PARAMS NAMES INDEX ARGS` runs step INDEX's compute on ARGS (its arguments
//! with earlier replies filled in) and prints what it sends.

use gridfinity_src::plan::Plan;
use gridfinity_src::plan::baseplate::{BaseplateInput, plan_baseplate};
use gridfinity_src::plan::bin::plan_bin;
use gridfinity_src::plan::input::BinInput;
use serde_json::{Value, json};

fn plan_for(entry: &str, params: &str, names: &str) -> Plan {
    let params: Value = serde_json::from_str(params).expect("params JSON");
    let existing: Vec<String> = serde_json::from_str(names).expect("names JSON");
    match entry {
        "bin" => plan_bin(&BinInput::parse(&params).expect("valid bin params"), &existing).plan,
        "baseplate" => plan_baseplate(&BaseplateInput::parse(&params).expect("valid baseplate params"), &existing).plan,
        other => panic!("no entry {other}"),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("compute") {
        let plan = plan_for(&args[2], &args[3], &args[4]);
        let index: usize = args[5].parse().expect("step index");
        let step_args: Value = serde_json::from_str(&args[6]).expect("args JSON");
        let compute = plan.steps[index].compute.expect("the step computes its arguments");
        match compute(&step_args) {
            Ok(v) => println!("{v}"),
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        return;
    }
    let entry = args.get(1).map(String::as_str).unwrap_or("bin");
    let plan = plan_for(entry, args.get(2).map(String::as_str).unwrap_or("{}"), args.get(3).map(String::as_str).unwrap_or("[]"));
    let steps: Vec<Value> = plan.steps.iter().map(|s| json!({"name": s.name, "command": s.command, "args": s.args, "empty": s.empty, "compute": s.compute.is_some()})).collect();
    println!("{}", Value::Array(steps));
}
