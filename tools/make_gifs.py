"""Makes the manual's animated GIFs from the recipes in manual/recipes/.

Each recipe is a JSON file. Its GIF goes to the same path in manual/assets/, with .gif for
.json: manual/recipes/bin/lids.json makes manual/assets/bin/lids.gif. A recipe runs the
plugin with solidcraft-cli, renders frames with `solidcraft-cli snapshot` and joins them with
ffmpeg. Steps have the format of the scenarios (see tools/scenario.py): {"plugin": entry,
"params": {...}} or {"command": id, "params": {...}}.

    {
      "description": "...",
      "kind": "build",          # build: the timeline feature by feature, then the finished part
                                # turntable: the finished part, turning once
                                # variants: one frame for each variant, each with a caption
      "steps": [...],           # build and turntable
      "variants": [{"caption": "...", "steps": [...], "bodies": {...}}, ...],  # bodies: as below,
                                # for this variant in place of the recipe's
      "size": [640, 400],       # pixels, default 640 by 400
      "fps": 12,                # build and turntable frames per second, default 12
      "frames": 48,             # turntable frames, default 48
      "hold": 1.5,              # seconds on each variant and on a build's last frame, default 1.5
      "zoom": 1.0,              # below 1 shows more around the part, default 1
      "yaw": 0.0, "pitch": 0.0, # radians added to the iso view, default 0
      "grid": true,             # the ground grid; a turntable is far smaller without it
      "bodies": {"Bin label": "color=#e4572e"}, # how a body is drawn where the design has it, as
                                                # snapshot --body takes it (turntable and variants)
      "panel": true,            # the settings panel right of the model, default true
      "panel_width": 340        # its width in pixels, default 340
    }

The settings panel lists the fields each plugin step sets, under the dialog's sections, with the
values as the dialog shows them (see tools/settings_panel.py). In variants, it marks the fields
that changed since the variant before.

A plugin step gets the schema default of every field it leaves out. Without that, SolidCraft
fills them with the values of the run before (the remembered dialog values), and a recipe's
second bin would take the first bin's options.

All frames of a GIF share one camera: the iso view of the finished part (for variants, of the
largest one), so the part stands still while it grows or changes.

Usage: python3 tools/make_gifs.py [--jobs N] [recipe.json ...]   (default: every recipe)
Needs solidcraft-cli, ffmpeg and ImageMagick (`magick`) and fontconfig (`fc-match`) for the
captions. Each recipe runs
with its own temporary SOLIDCRAFT_SETTINGS_DIR, so remembered dialog values do not leak in.
"""

import argparse
import concurrent.futures
import hashlib
import json
import math
import os
import pathlib
import subprocess
import sys
import tempfile

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import settings_panel  # noqa: E402
from scenario import CLI, approval, script_for  # noqa: E402

ROOT = pathlib.Path(__file__).resolve().parent.parent
PLUGIN = ROOT / "gridfinity" / "plugin.json"
RECIPES = ROOT / "manual" / "recipes"
ASSETS = ROOT / "manual" / "assets"
CAPTION_FONT = "Arial:bold"
PANEL_FONT = "Arial"


def font_file(name):
    """The font's file, as fontconfig finds it: ImageMagick does not always know fonts by name."""
    out = subprocess.run(["fc-match", "-f", "%{file}", name], capture_output=True, text=True)
    return out.stdout.strip() or name


def schema_defaults():
    """Each entry's field defaults: {entry: {field: default}}."""
    plugin = json.loads(PLUGIN.read_text())
    defs = plugin.get("$defs", {})
    out = {}
    for entry in plugin["runtime"]["entries"]:
        fields = {}
        for key, schema in entry["input_schema"].get("properties", {}).items():
            if "$ref" in schema:
                schema = defs[schema["$ref"].rsplit("/", 1)[-1]]
            if "default" in schema:
                fields[key] = schema["default"]
        out[entry["name"]] = fields
    return out


DEFAULTS = schema_defaults()
FIELDS = settings_panel.schema_fields(json.loads(PLUGIN.read_text()))


def with_defaults(steps):
    return [dict(step, params={**DEFAULTS[step["plugin"]], **step.get("params", {})}) if "plugin" in step else step for step in steps]


class Recipe:
    def __init__(self, path, approval_hash, tmp, jobs):
        self.path = path.resolve()
        self.name = path.stem
        self.data = json.loads(path.read_text())
        self.approval = approval_hash
        self.tmp = tmp
        self.jobs = jobs
        self.env = dict(os.environ, SOLIDCRAFT_SETTINGS_DIR=str(tmp / "settings"))
        self.width, self.height = self.data.get("size", [640, 400])
        self.names = {}

    def cli(self, *args):
        proc = subprocess.run([CLI, *map(str, args)], capture_output=True, text=True, env=self.env)
        if proc.returncode != 0:
            raise RuntimeError(f"{self.name}: solidcraft-cli {' '.join(map(str, args[:1]))} failed: {proc.stderr.strip() or proc.stdout.strip()}")
        return proc.stdout

    def write(self, name, value):
        path = self.tmp / name
        path.write_text(json.dumps(value))
        return path

    def design(self, steps, name):
        """Runs the steps in a new design and saves it."""
        script = self.write(f"{name}.json", script_for({"steps": with_defaults(steps)}, self.approval))
        design = self.tmp / f"{name}.sc"
        self.cli("run", script, "--save", design, "--quiet")
        return design

    def results(self, design, steps):
        script = self.write("query.json", steps)
        return json.loads(self.cli("run", script, "--in", design, "--results", "--quiet"))

    def body_names(self, design):
        if design not in self.names:
            measure = self.results(design, [{"command": "inspect.measure", "params": {}}])[0]
            self.names[design] = {b["name"] for b in measure["bodies"]}
        return self.names[design]

    def iso_camera(self, design):
        return self.results(design, [{"command": "view.apply", "params": {"view": "iso"}}])[0]["camera"]

    def camera(self, camera):
        """The recipe's camera from an iso camera: turned, tilted and zoomed as it asks."""
        out = {k: camera[k] for k in ("target", "yaw", "pitch", "distance")}
        out["yaw"] += self.data.get("yaw", 0.0)
        out["pitch"] += self.data.get("pitch", 0.0)
        out["distance"] /= self.data.get("zoom", 1.0)
        if camera.get("fov"):
            out["fov"] = camera["fov"]
        return out

    def snapshot(self, design, out, camera, script=None, bodies=None):
        args = ["snapshot"] + ([script] if script else []) + ["--in", design, "--out", out]
        args += ["--width", self.width, "--height", self.height, "--camera", json.dumps(camera), "--no-axes"]
        if not self.data.get("grid", True):
            args.append("--no-grid")
        for body, look in (self.data.get("bodies", {}) if bodies is None else bodies).items():
            if not script and body in self.body_names(design):
                args += ["--body", f"{body}:{look}"]
        self.cli(*args)
        return out

    def render(self, shots):
        """Renders (design, out, camera, script, bodies) shots, several at a time."""
        for design in {s[0] for s in shots}:
            self.body_names(design)
        with concurrent.futures.ThreadPoolExecutor(self.jobs) as pool:
            return list(pool.map(lambda s: self.snapshot(*s), shots))

    def caption(self, frame, text):
        out = frame.with_name(frame.stem + "-caption.png")
        subprocess.run(
            ["magick", frame, "-gravity", "North", "-font", font_file(CAPTION_FONT), "-pointsize", str(round(self.height / 16)), "-fill", "#1f2933", "-annotate", f"+0+{round(self.height / 30)}", text, out],
            check=True,
        )
        return out

    # The three kinds: each returns [(frame, seconds)].

    def build(self):
        design = self.design(self.data["steps"], "design")
        camera = self.camera(self.iso_camera(design))
        features = self.results(design, [{"command": "timeline.rollback", "params": {"position": "end"}}])[0]["features"]
        shots = []
        for k in range(1, features + 1):
            script = self.write(f"roll-{k:04}.json", [{"command": "timeline.rollback", "params": {"position": k}}])
            shots.append((design, self.tmp / f"frame-{k:04}.png", camera, script))
        frames = self.render(shots)
        # A sketch's dimensions, a rename or a folder change nothing in the picture: keep the
        # frames that do.
        kept, last = [], None
        for frame in frames:
            digest = hashlib.sha256(frame.read_bytes()).digest()
            if digest != last:
                kept.append(frame)
            last = digest
        step = 1 / self.data.get("fps", 12)
        return [(f, step) for f in kept[:-1]] + [(kept[-1], self.data.get("hold", 1.5))]

    def turntable(self):
        design = self.design(self.data["steps"], "design")
        camera = self.camera(self.iso_camera(design))
        count = self.data.get("frames", 48)
        shots = [(design, self.tmp / f"frame-{i:04}.png", dict(camera, yaw=camera["yaw"] + 2 * math.pi * i / count), None) for i in range(count)]
        step = 1 / self.data.get("fps", 12)
        return [(f, step) for f in self.render(shots)]

    def variants(self):
        variants = self.data["variants"]
        designs = [self.design(v["steps"], f"variant-{i}") for i, v in enumerate(variants)]
        cameras = [self.iso_camera(d) for d in designs]
        widest = max(cameras, key=lambda c: c["distance"])
        camera = self.camera(widest)
        shots = [(d, self.tmp / f"frame-{i:04}.png", camera, None, v.get("bodies")) for i, (d, v) in enumerate(zip(designs, variants))]
        frames = [self.caption(f, v["caption"]) if v.get("caption") else f for f, v in zip(self.render(shots), variants)]
        return [(f, self.data.get("hold", 1.5)) for f in frames]

    def panel(self, steps, previous, name):
        """The settings panel of these steps as a PNG, as tall as the frames."""
        width = self.data.get("panel_width", 340)
        fonts = font_file(PANEL_FONT), font_file(f"{PANEL_FONT}:bold")
        text, used = settings_panel.draw(settings_panel.blocks(FIELDS, steps, previous), width, self.height, *fonts)
        if used > self.height:
            raise RuntimeError(f"{self.name}: the settings take {used} pixels of {self.height}: make the recipe's size taller or its panel wider")
        source = self.tmp / f"{name}.mvg"
        source.write_text(text)
        out = self.tmp / f"{name}.png"
        subprocess.run(["magick", "-size", f"{width}x{self.height}", "xc:white", "-draw", f"@{source}", out], check=True)
        return out

    def with_panels(self, frames):
        """Each frame with its settings panel to the right."""
        if self.data["kind"] == "variants":
            variants = self.data["variants"]
            panels = [self.panel(v["steps"], variants[i - 1]["steps"] if i else None, f"panel-{i}") for i, v in enumerate(variants)]
        else:
            panels = [self.panel(self.data["steps"], None, "panel")] * len(frames)
        out = []
        for i, ((frame, seconds), panel) in enumerate(zip(frames, panels)):
            joined = self.tmp / f"panelled-{i:04}.png"
            subprocess.run(["magick", frame, panel, "+append", joined], check=True)
            out.append((joined, seconds))
        return out

    def make(self):
        kind = self.data["kind"]
        frames = {"build": self.build, "turntable": self.turntable, "variants": self.variants}[kind]()
        if self.data.get("panel", True):
            frames = self.with_panels(frames)
        return gif(frames, (ASSETS / self.path.relative_to(RECIPES)).with_suffix(".gif"), self.tmp, palette_each_frame=kind == "variants")


def gif(frames, out, tmp, palette_each_frame=False):
    """Joins (frame, seconds) into a looping GIF. The palette comes from all frames, or from each
    frame for its own: a color in one frame only, such as a label body's, is lost in a shared one."""
    listing = tmp / "frames.txt"
    lines = []
    for frame, seconds in frames:
        lines += [f"file '{frame}'", f"duration {seconds:.4f}"]
    # The concat demuxer takes the last duration only when the last file comes again.
    lines.append(f"file '{frames[-1][0]}'")
    listing.write_text("\n".join(lines) + "\n")
    out.parent.mkdir(parents=True, exist_ok=True)
    if palette_each_frame:
        graph = "split[a][b];[a]palettegen=stats_mode=single[p];[b][p]paletteuse=new=1:dither=bayer:bayer_scale=4"
    else:
        graph = "split[a][b];[a]palettegen=stats_mode=full[p];[b][p]paletteuse=dither=bayer:bayer_scale=4:diff_mode=rectangle"
    subprocess.run(["ffmpeg", "-loglevel", "error", "-y", "-f", "concat", "-safe", "0", "-i", listing, "-vf", graph, "-loop", "0", out], check=True)
    return out


def main(argv):
    parser = argparse.ArgumentParser(description="Makes the manual's GIFs from manual/recipes/.")
    parser.add_argument("recipes", nargs="*", type=pathlib.Path, help="recipe files (default: every recipe)")
    parser.add_argument("--jobs", type=int, default=max(1, (os.cpu_count() or 2) // 2), help="snapshots rendered at once")
    args = parser.parse_args(argv)
    paths = args.recipes or sorted(RECIPES.rglob("*.json"))
    approval_hash = approval()
    failed = 0
    for path in paths:
        with tempfile.TemporaryDirectory() as tmp:
            try:
                out = Recipe(path, approval_hash, pathlib.Path(tmp), args.jobs).make()
                print(f"made  {out.relative_to(ROOT)} ({out.stat().st_size // 1024} KB)")
            except (RuntimeError, subprocess.CalledProcessError, KeyError) as error:
                print(f"FAIL  {path.stem}: {error}")
                failed += 1
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
