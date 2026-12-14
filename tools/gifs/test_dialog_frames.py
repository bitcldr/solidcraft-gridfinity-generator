import json
import pathlib
import sys
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import dialog_frames as df  # noqa: E402

PLUGIN = json.loads((pathlib.Path(__file__).resolve().parents[2] / "gridfinity-generator" / "plugin.json").read_text())


class Spec(unittest.TestCase):
    def test_the_dialog_has_the_entry_title_and_its_fields_in_order(self):
        spec = df.dialog_spec(PLUGIN, "bin", {"binWidth": 2}, 392, 500)
        self.assertEqual(spec["title"], "Gridfinity Bin")
        self.assertTrue(spec["about"].startswith(f"Gridfinity Generator {PLUGIN['version']} · "))
        self.assertTrue(spec["icon"].endswith("gridfinity-generator/icons/bin.svg"))
        by_key = {f["key"]: f for f in spec["fields"]}
        self.assertEqual(spec["fields"][0]["key"], "binWidth")
        # A $ref field keeps the section set beside the reference.
        self.assertEqual((by_key["baseWidth"]["section"], by_key["baseWidth"]["unit"]), ("Grid", "mm"))
        self.assertEqual(by_key["xyClearance"]["section"], "Grid")

    def test_each_field_has_the_kind_the_dialog_draws(self):
        kinds = {f["key"]: f["kind"] for f in df.dialog_spec(PLUGIN, "bin", {}, 392, 500)["fields"]}
        self.assertEqual(kinds["hasScoop"], "bool")
        self.assertEqual(kinds["binType"], "choice")
        self.assertEqual(kinds["labelFont"], "font")
        self.assertEqual(kinds["compartmentsX"], "integer")
        self.assertEqual(kinds["binHeight"], "number")
        self.assertEqual(kinds["labelText"], "text")
        floor = next(f for f in df.dialog_spec(PLUGIN, "baseplate", {}, 392, 500)["fields"] if f["key"] == "floor")
        self.assertEqual(floor["kind"], "selection")

    def test_typed_text_becomes_the_field_value(self):
        self.assertEqual(df.typed_value("integer", "3"), 3)
        self.assertEqual(df.typed_value("number", "4"), 4)
        self.assertEqual(df.typed_value("number", "2.5"), 2.5)
        self.assertEqual(df.typed_value("text", "M3; M4"), "M3; M4")


if __name__ == "__main__":
    unittest.main()
