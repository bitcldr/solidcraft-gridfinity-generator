"""Runs scenario tests: several plugin runs and commands in one SolidCraft session.

A plugin test case runs one entry once. A scenario can run entries more than once, change
parameters between runs, and keep user settings from one run to the next. Each scenario is a
JSON file in tools/testing/scenarios/:

    {
      "description": "...",
      "steps": [
        {"plugin": "bin", "params": {...}},          # plugin.run of this package's entry
        {"command": "parameters.change", "params": {...}},
        {"command": "inspect.measure", "params": {}}
      ],
      "expect": [
        {"step": 0, "pointer": "/result/prefix", "equals": "gf_bin_1"},
        {"step": 2, "pointer": "/bodies/0/volume_mm3", "approx": 23477.6, "tolerance": 1e-5},
        {"step": 0, "pointer": "/result/folder", "type": "number"},
        {"step": 2, "pointer": "/bodies/1", "missing": true}
      ]
    }

A scenario whose last step must fail names it: "fails": {"step": 3, "contains": "text of the
error"}. The expectations then check the steps before it.

A plugin step with "fuel": N runs a copy of the package whose manifest asks for only N fuel, for
example the 1,000,000 that the host gives a design-changed listener.

Every finished plugin run reports what it used, beside its limits (`/usage/fuel_consumed`,
`/usage/host_calls`, `/usage/memory_peak_bytes`, `/usage/running_ms`), and expectations can
point at it. A bin or baseplate run also returns `calls`, the host calls budget.rs counted before
it started. Each scenario fails when a run made more host calls than that count.

Usage: python3 tools/testing/scenario.py [--usage] [scenario.json ...]   (default: every scenario)
--usage prints the fuel, host calls, memory and time of each plugin step.
Each scenario runs with its own temporary SOLIDCRAFT_SETTINGS_DIR.
"""

import json
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parents[2]
PACKAGE = ROOT / "gridfinity-generator"
CLI = os.environ.get("SOLIDCRAFT_CLI", "solidcraft-cli")


def approval(package=PACKAGE):
    out = subprocess.run([CLI, "exec", "plugin.inspect", json.dumps({"path": str(package)})], check=True, capture_output=True, text=True).stdout
    return json.loads(out)["approval"]


def limited(fuel, tmp):
    """A copy of the package that asks for `fuel`, in a folder named after the plugin's id."""
    package = pathlib.Path(tmp) / f"fuel-{fuel}" / PACKAGE.name
    if not package.exists():
        shutil.copytree(PACKAGE, package, ignore=shutil.ignore_patterns("tests"))
        manifest = json.loads((package / "plugin.json").read_text())
        manifest["runtime"]["limits"]["fuel"] = fuel
        (package / "plugin.json").write_text(json.dumps(manifest))
    return package


def script_for(scenario, approval_hash, tmp=None):
    """The CLI script of a scenario's steps. `tmp` holds the package copies that steps with `fuel` run."""
    steps = []
    for step in scenario["steps"]:
        if "plugin" in step:
            package, step_approval = PACKAGE, approval_hash
            if "fuel" in step:
                if tmp is None:
                    raise ValueError("a step with `fuel` needs a folder for the package copy")
                package = limited(step["fuel"], tmp)
                step_approval = approval(package)
            steps.append({"command": "plugin.run", "params": {"path": str(package), "approval": step_approval, "entry": step["plugin"], "params": step.get("params", {})}})
        else:
            steps.append({"command": step["command"], "params": step.get("params", {})})
    return steps


def pointer(value, path):
    for part in [p for p in path.split("/") if p != ""]:
        part = part.replace("~1", "/").replace("~0", "~")
        value = value[int(part)] if isinstance(value, list) else value[part]
    return value


def check(expect, results):
    """Problems as text, empty when every expectation holds."""
    problems = []
    for e in expect:
        where = f"step {e['step']} {e['pointer']}"
        try:
            actual = pointer(results[e["step"]], e["pointer"])
        except (KeyError, IndexError, TypeError, ValueError):
            if not e.get("missing"):
                problems.append(f"{where}: missing")
            continue
        if e.get("missing"):
            problems.append(f"{where}: expected nothing, got {actual!r}")
        if "equals" in e and actual != e["equals"]:
            problems.append(f"{where}: expected {e['equals']!r}, got {actual!r}")
        if "approx" in e:
            want, tol = e["approx"], e.get("tolerance", 1e-6)
            limit = tol * abs(want) if abs(want) >= 1 else tol
            if not isinstance(actual, (int, float)) or abs(actual - want) > limit:
                problems.append(f"{where}: expected {want} within {tol}, got {actual!r}")
        types = {"number": (int, float), "string": str, "list": list, "object": dict}
        if "type" in e and (isinstance(actual, bool) or not isinstance(actual, types[e["type"]])):
            problems.append(f"{where}: expected a {e['type']}, got {actual!r}")
        if "not_equals" in e and actual == e["not_equals"]:
            problems.append(f"{where}: expected anything but {actual!r}")
    return problems


def over_budget(results):
    """Problems for plugin runs that made more host calls than budget.rs counted before them."""
    problems = []
    for index, reply in enumerate(results):
        if not isinstance(reply, dict) or not isinstance(reply.get("result"), dict):
            continue
        counted, made = reply["result"].get("calls"), reply.get("usage", {}).get("host_calls")
        if isinstance(counted, int) and isinstance(made, int) and made > counted:
            problems.append(f"step {index}: budget.rs counted {counted} host calls, the run made {made}")
    return problems


def usage_lines(scenario, results):
    """One line per plugin step: the fuel, host calls, memory and time it used."""
    lines = []
    for index, (step, reply) in enumerate(zip(scenario["steps"], results)):
        usage = reply.get("usage") if isinstance(reply, dict) else None
        if "plugin" not in step or not usage:
            continue
        counted = reply.get("result", {}).get("calls") if isinstance(reply.get("result"), dict) else None
        calls = f"{usage['host_calls']}/{usage['host_calls_limit']}" + (f" (counted {counted})" if counted is not None else "")
        lines.append(
            f"step {index} {step['plugin']}: fuel {usage['fuel_consumed']:,}/{usage['fuel_limit']:,}, calls {calls}, "
            f"memory {usage['memory_peak_bytes'] // 1024:,}/{usage['memory_limit_bytes'] // 1024:,} KiB, "
            f"time {usage['running_ms']}/{usage['deadline_ms']} ms"
        )
    return lines


def run(path, approval_hash, show_usage=False):
    scenario = json.loads(path.read_text())
    with tempfile.TemporaryDirectory() as tmp:
        script = pathlib.Path(tmp) / "script.json"
        script.write_text(json.dumps(script_for(scenario, approval_hash, tmp)))
        env = dict(os.environ, SOLIDCRAFT_SETTINGS_DIR=str(pathlib.Path(tmp) / "settings"))
        proc = subprocess.run([CLI, "run", str(script), "--results", "--quiet"], capture_output=True, text=True, env=env)
        try:
            results = json.loads(proc.stdout)
        except json.JSONDecodeError:
            return [f"run failed: {proc.stderr.strip() or proc.stdout.strip()}"], []
    fails = scenario.get("fails")
    error = results.get("error") if isinstance(results, dict) else None
    replies = results.get("results", []) if isinstance(results, dict) else results
    usage = usage_lines(scenario, replies) if show_usage else []
    if error:
        # 1-based in the CLI's reply, like the scenario's steps are 0-based.
        if not fails or error.get("step") != fails["step"] + 1 or fails["contains"] not in error.get("error", ""):
            return [f"step failed: {json.dumps(error)}"], usage
    elif fails:
        return [f"step {fails['step']}: expected it to fail with {fails['contains']!r}, it ran"], usage
    return check(scenario.get("expect", []), replies) + over_budget(replies), usage


def main(args):
    show_usage = "--usage" in args
    args = [a for a in args if a != "--usage"]
    paths = [pathlib.Path(a) for a in args] or sorted((ROOT / "tools" / "testing" / "scenarios").glob("*.json"))
    approval_hash = approval()
    failed = 0
    for path in paths:
        problems, usage = run(path, approval_hash, show_usage)
        print(f"{'pass' if not problems else 'FAIL'}  {path.stem}")
        for line in usage:
            print(f"      {line}")
        for p in problems:
            print(f"      {p}")
        failed += bool(problems)
    print(f"scenarios: {len(paths) - failed} passed, {failed} failed")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
