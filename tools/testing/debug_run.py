"""Runs an entry's plan one command at a time in a headless SolidCraft session.

A failed plugin run reports only the host's error, and rolls everything back. This prints the
plan (cargo run --bin plan), then sends each step through `solidcraft-cli mcp --headless`'s
`execute` tool, filling in earlier replies as the plugin's executor does, and prints each step's
arguments and reply. It stops at the first failure, which shows what the step worked on.

Usage: python3 tools/testing/debug_run.py ENTRY 'PARAMS_JSON' [--only NAME_SUBSTRING] [--measure] [--stop N] [--timing]

--timing prints each step's time on the host, slowest first, instead of the replies.
"""
import json
import os
import pathlib
import subprocess
import sys
import time

ROOT = pathlib.Path(__file__).resolve().parents[2]
CLI = os.environ.get("SOLIDCRAFT_CLI", "solidcraft-cli")


def plan(entry, params):
    out = subprocess.run(["cargo", "run", "-q", "--bin", "plan", "--", entry, params], cwd=ROOT / "gridfinity-src", capture_output=True, text=True, check=True)
    return json.loads(out.stdout)


def pointer(value, path):
    for part in [p for p in path.split("/") if p != ""]:
        value = value[int(part)] if isinstance(value, list) else value[part]
    return value


def substitute(value, replies):
    if isinstance(value, dict):
        if "$reply" in value:
            return pointer(replies[value["$reply"]], value["pointer"])
        return {k: substitute(v, replies) for k, v in value.items()}
    if isinstance(value, list):
        out = []
        for item in value:
            if isinstance(item, dict) and "$splice" in item:
                out.extend(substitute(item["$splice"], replies))
            else:
                out.append(substitute(item, replies))
        return out
    return value


class Session:
    def __init__(self):
        self.proc = subprocess.Popen([CLI, "mcp", "--headless", "--structured"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
        self.next_id = 0
        self.call("initialize", {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "debug-run", "version": "0"}})
        self.send({"jsonrpc": "2.0", "method": "notifications/initialized"})

    def send(self, message):
        self.proc.stdin.write(json.dumps(message) + "\n")
        self.proc.stdin.flush()

    def call(self, method, params):
        self.next_id += 1
        self.send({"jsonrpc": "2.0", "id": self.next_id, "method": method, "params": params})
        while True:
            message = json.loads(self.proc.stdout.readline())
            if message.get("id") == self.next_id:
                return message

    def execute(self, command, args):
        reply = self.call("tools/call", {"name": "execute", "arguments": {"command": command, "params": args}})
        result = reply.get("result", {})
        if "error" in reply or result.get("isError"):
            text = result.get("content", [{}])[0].get("text") if result else json.dumps(reply.get("error"))
            raise RuntimeError(text)
        structured = result.get("structuredContent", {})
        return structured.get("result", structured)

    def close(self):
        self.proc.stdin.close()
        self.proc.wait(timeout=10)


def main(argv):
    entry, params = argv[0], argv[1]
    only = argv[argv.index("--only") + 1] if "--only" in argv else None
    steps = plan(entry, params)
    if "--stop" in argv:
        steps = steps[: int(argv[argv.index("--stop") + 1])]
    session = Session()
    replies = {}
    timings = []
    try:
        for i, step in enumerate(steps):
            args = substitute(step["args"], replies)
            if step.get("compute"):
                out = subprocess.run(["cargo", "run", "-q", "--bin", "plan", "--", "compute", entry, params, "[]", str(i), json.dumps(args)], cwd=ROOT / "gridfinity-src", capture_output=True, text=True)
                if out.returncode != 0:
                    print(f"{i:3} {step['name']} compute FAILED: {out.stderr}")
                    return 1
                args = json.loads(out.stdout)
            show = not only or only in step["name"]
            started = time.perf_counter()
            try:
                reply = session.execute(step["command"], args)
            except RuntimeError as e:
                print(f"{i:3} {step['name']} [{step['command']}] FAILED")
                print(f"    args:  {json.dumps(args)}")
                print(f"    error: {e}")
                return 1
            timings.append((time.perf_counter() - started, i, step["name"], step["command"]))
            replies[step["name"]] = reply
            if show and "--timing" not in argv:
                print(f"{i:3} {step['name']} [{step['command']}]")
                print(f"    args:  {json.dumps(args)[:300]}")
                print(f"    reply: {json.dumps(reply)[-int(os.environ.get("TAIL","300")):]}")
        if "--timing" in argv:
            print(f"total {sum(t[0] for t in timings):.2f} s in {len(timings)} steps")
            for t, i, name, command in sorted(timings, reverse=True)[:25]:
                print(f"{t:7.3f} s {i:3} {name} [{command}]")
        if "--measure" in argv:
            m = session.execute("inspect.measure", {})
            for b in m.get("bodies", []):
                print(f"body {b['name']}: volume {b.get('volume_mm3')}, area {b.get('area_mm2')}, bbox {b.get('bbox')}")
    finally:
        session.close()
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
