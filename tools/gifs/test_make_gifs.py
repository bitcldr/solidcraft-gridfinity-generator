import json
import pathlib
import shutil
import subprocess
import sys
import tempfile
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import make_gifs as mg  # noqa: E402


class Defaults(unittest.TestCase):
    def test_each_entry_gets_its_schema_defaults_with_refs_resolved(self):
        self.assertEqual(mg.DEFAULTS["bin"]["binWidth"], 2)
        self.assertEqual(mg.DEFAULTS["bin"]["lidType"], "None")
        # The baseplate's fields are $refs into $defs.
        self.assertEqual(mg.DEFAULTS["baseplate"]["plateType"], "Light")
        self.assertEqual(mg.DEFAULTS["large-baseplate"], mg.DEFAULTS["baseplate"])

    def test_a_plugin_step_gets_every_default_it_leaves_out(self):
        steps = mg.with_defaults([{"plugin": "bin", "params": {"binWidth": 3}}, {"command": "inspect.measure", "params": {}}])
        self.assertEqual(steps[0]["params"]["binWidth"], 3)
        self.assertEqual(steps[0]["params"]["hasCustomShape"], False)
        self.assertEqual(steps[1], {"command": "inspect.measure", "params": {}})


def entry_fields(entry):
    """Every field of an entry, picks without a default too."""
    plugin = json.loads(mg.PLUGIN.read_text())
    schema = next(e for e in plugin["runtime"]["entries"] if e["name"] == entry)["input_schema"]
    return set(schema.get("properties", {}))


class Script(unittest.TestCase):
    def test_the_scenario_script_takes_a_recipe_without_fuel_steps(self):
        # make_gifs builds its scripts with the scenario runner's script_for, without a folder.
        script = mg.script_for({"steps": [{"plugin": "bin", "params": {"binWidth": 2}}, {"command": "inspect.measure"}]}, "hash")
        self.assertEqual(script[0]["command"], "plugin.run")
        self.assertEqual(script[0]["params"]["entry"], "bin")
        self.assertEqual(script[0]["params"]["approval"], "hash")
        self.assertEqual(script[1], {"command": "inspect.measure", "params": {}})


class Recipes(unittest.TestCase):
    def test_every_recipe_names_a_kind_and_known_fields(self):
        recipes = sorted(mg.RECIPES.rglob("*.json"))
        self.assertTrue(recipes)
        for path in recipes:
            recipe = json.loads(path.read_text())
            self.assertIn(recipe["kind"], ("build", "turntable", "variants", "dialog", "sheet"), path.name)
            if recipe["kind"] == "dialog":
                fields = {p["name"] for p in recipe["parameters"]} if "parameters" in recipe else entry_fields(recipe["entry"])
                unknown = set(recipe.get("values", {})) - fields
                for action in recipe["actions"]:
                    for kind in ("type", "select", "pick"):
                        if kind in action:
                            unknown |= {action[kind]["field"]} - fields
                    if "click" in action:
                        unknown |= {action["click"]} - fields
                self.assertFalse(unknown, f"{path.name}: unknown fields {unknown}")
                continue
            groups = [v["steps"] for v in recipe["variants"]] if recipe["kind"] == "variants" else [recipe["steps"]]
            for steps in groups:
                for step in steps:
                    if "plugin" in step:
                        unknown = set(step["params"]) - entry_fields(step["plugin"])
                        self.assertFalse(unknown, f"{path.name}: unknown fields {unknown}")


@unittest.skipUnless(shutil.which("ffmpeg") and shutil.which("magick"), "needs ffmpeg and ImageMagick")
class Gif(unittest.TestCase):
    def test_frames_join_into_a_looping_gif_with_their_durations(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp = pathlib.Path(tmp)
            frames = []
            for i, color in enumerate(["red", "blue"]):
                frame = tmp / f"f{i}.png"
                subprocess.run(["magick", "-size", "32x20", f"xc:{color}", frame], check=True)
                frames.append((frame, 0.5 * (i + 1)))
            for each in (False, True):
                out = mg.gif(frames, tmp / f"out-{each}.gif", tmp, palette_each_frame=each)
                probe = subprocess.run(
                    ["ffprobe", "-v", "error", "-show_entries", "format=duration:stream=width,height", "-of", "json", out], capture_output=True, text=True, check=True
                )
                info = json.loads(probe.stdout)
                self.assertEqual((info["streams"][0]["width"], info["streams"][0]["height"]), (32, 20))
                # The repeated last file adds one short frame.
                self.assertAlmostEqual(float(info["format"]["duration"]), 1.5, delta=0.1)


if __name__ == "__main__":
    unittest.main()
