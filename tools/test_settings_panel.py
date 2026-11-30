import json
import pathlib
import sys
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import settings_panel as sp  # noqa: E402

PLUGIN = pathlib.Path(__file__).resolve().parent.parent / "gridfinity" / "plugin.json"
FIELDS = sp.schema_fields(json.loads(PLUGIN.read_text()))


class Fields(unittest.TestCase):
    def test_entries_have_their_ribbon_or_menu_title_and_sections(self):
        self.assertEqual(FIELDS["bin"][0], "Bin")
        self.assertEqual(FIELDS["large-baseplate"][0], "Gridfinity large baseplate")
        by_key = {f["key"]: f for f in FIELDS["baseplate"][1]}
        # A $ref field takes its title from $defs, and a field without a section of its own is in
        # the one before it.
        self.assertEqual((by_key["plateType"]["title"], by_key["plateType"]["section"]), ("Type", "Type"))
        self.assertEqual(by_key["hasScrewHoles"]["section"], "Type")


class Shown(unittest.TestCase):
    def test_values_read_as_the_dialog_shows_them(self):
        lid = next(f["schema"] for f in FIELDS["bin"][1] if f["key"] == "lidType")
        self.assertEqual(sp.shown(True, {}), "On")
        self.assertEqual(sp.shown(False, {}), "Off")
        self.assertEqual(sp.shown("Stackable", lid), "Stackable")
        self.assertEqual(sp.shown(300.0, {}), "300")
        self.assertEqual(sp.shown(0.25, {}), "0.25")
        self.assertEqual(sp.shown("", {}), "(empty)")


class Blocks(unittest.TestCase):
    def test_only_set_fields_are_listed_in_dialog_order(self):
        steps = [{"plugin": "bin", "params": {"hasScoop": True, "binWidth": 3}}, {"command": "inspect.measure", "params": {}}]
        (title, rows), = sp.blocks(FIELDS, steps)
        self.assertEqual(title, "Bin")
        self.assertEqual([r[1:] for r in rows], [("Width", "3", False), ("Scoop", "On", False)])

    def test_a_field_new_or_different_since_the_frame_before_is_changed(self):
        before = [{"plugin": "bin", "params": {"binWidth": 3, "hasScoop": False}}]
        now = [{"plugin": "bin", "params": {"binWidth": 3, "hasScoop": True, "hasTab": True}}]
        (_, rows), = sp.blocks(FIELDS, now, before)
        self.assertEqual({r[1]: r[3] for r in rows}, {"Width": False, "Scoop": True, "Label tab": True})


class Draw(unittest.TestCase):
    def test_long_text_wraps_and_the_height_used_is_reported(self):
        self.assertEqual(sp.wrap("M3; M4; M5; Nuts; Washers; Springs", 100, 16), ["M3; M4; M5;", "Nuts;", "Washers;", "Springs"])
        self.assertEqual(sp.wrap("abcdefghijklmn", 40, 16), ["abcd", "efgh", "ijkl", "mn"])
        steps = [{"plugin": "bin", "params": {"binWidth": 3, "labelText": "it's"}}]
        mvg, used = sp.draw(sp.blocks(FIELDS, steps), 340, 500, "/r.ttf", "/b.ttf")
        self.assertIn("text 18,", mvg)
        self.assertIn("'it\\'s'", mvg)
        self.assertLess(used, 500)


if __name__ == "__main__":
    unittest.main()
