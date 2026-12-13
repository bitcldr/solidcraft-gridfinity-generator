import json
import pathlib
import sys
import tempfile
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import snapshot_cases as sc  # noqa: E402


def fusion_tree(root, name, case, fingerprint):
    (root / "tests" / "e2e" / "cases").mkdir(parents=True, exist_ok=True)
    (root / "tests" / "e2e" / "snapshots" / name).mkdir(parents=True, exist_ok=True)
    (root / "tests" / "e2e" / "cases" / f"{name}.json").write_text(json.dumps(case))
    (root / "tests" / "e2e" / "snapshots" / name / "fingerprint.json").write_text(json.dumps(fingerprint))


BODY = {"name": "Gridfinity bin 1x1x3", "volume": 100.5, "area": 50.25, "bboxMin": [0, 0, -5], "bboxMax": [41.5, 41.5, 16]}


class FoldParameters(unittest.TestCase):
    def test_parameters_replace_their_settings(self):
        params = sc.fold_parameters({"binWidth": 1}, {"gfBin1_baseWidth": 40.0, "gfBin1_heightU": 4})
        self.assertEqual(params, {"binWidth": 1, "baseWidth": 40.0, "binHeight": 4})

    def test_unknown_parameter_fails(self):
        with self.assertRaises(sc.CaseError):
            sc.fold_parameters({}, {"gfBin1_wall": 1})


class PluginSettings(unittest.TestCase):
    def test_a_shown_layout_becomes_text(self):
        pockets = [{"x": 0, "y": 0, "width": 2, "length": 1, "depth": None}, {"x": 2, "y": 0, "width": 1, "length": 2, "depth": 10.0}]
        params = sc.plugin_settings({"binWidth": 3, "showCompartmentsLayout": True, "compartmentPockets": pockets})
        self.assertEqual(params, {"binWidth": 3, "compartmentPockets": "0,0,2,1; 2,0,1,2,10"})

    def test_a_pocket_label_and_icon_follow_a_colon_each(self):
        pockets = [{"x": 0, "y": 0, "width": 1, "length": 1, "label": "Screws", "icon": "Hex nut"}, {"x": 1, "y": 0, "width": 1, "length": 1, "label": "", "icon": "None"}, {"x": 2, "y": 0, "width": 1, "length": 1, "label": "Nuts", "icon": "Default"}]
        params = sc.plugin_settings({"showCompartmentsLayout": True, "compartmentPockets": pockets})
        self.assertEqual(params["compartmentPockets"], "0,0,1,1: Screws: Hex nut; 1,0,1,1: : None; 2,0,1,1: Nuts")

    def test_a_hidden_layout_is_dropped(self):
        params = sc.plugin_settings({"showCompartmentsLayout": False, "compartmentPockets": [{"x": 0, "y": 0, "width": 2, "length": 1}]})
        self.assertEqual(params, {})


    def test_shape_cells_become_rows_of_text_from_the_back(self):
        params = sc.plugin_settings({"binWidth": 3, "hasCustomShape": True, "shapeCells": [[0, 0], [1, 0], [2, 0], [0, 1], [0, 2]]})
        self.assertEqual(params["shapeCells"], "#../#../###")
        # A half foot at the end of a row is one column.
        params = sc.plugin_settings({"binWidth": 2.5, "binLength": 1, "shapeCells": [[0, 0], [2, 0]]})
        self.assertEqual(params["shapeCells"], "#.#")

    def test_a_baseplate_takes_the_fusion_sizing_default(self):
        self.assertEqual(sc.plugin_settings({"plateLength": 2}, "baseplate"), {"sizingMode": "Fill area", "plateLength": 2})
        self.assertEqual(sc.plugin_settings({"sizingMode": "Grid units"}, "baseplate"), {"sizingMode": "Grid units"})


class ExpectedBodies(unittest.TestCase):
    def test_unique_names_are_kept(self):
        [body] = sc.expected_bodies({"bodies": [BODY]})
        self.assertEqual(body, {"name": "Gridfinity bin 1x1x3", "volume_mm3": 100.5, "area_mm2": 50.25, "bbox": {"min": [0, 0, -5], "max": [41.5, 41.5, 16]}})

    def test_repeated_names_are_left_out(self):
        bodies = sc.expected_bodies({"bodies": [dict(BODY, name="Foot"), dict(BODY, name="Foot")]})
        self.assertNotIn("name", bodies[0])


class OutlineLabels(unittest.TestCase):
    def test_a_bin_with_text_keeps_fusions_label_font(self):
        self.assertEqual(sc.plugin_settings({"hasTab": True, "labelText": "M3"})["labelFont"], "Arial")
        self.assertIs(sc.plugin_settings({"hasTab": True, "labelText": "M3"})["isLabelBold"], True)
        pockets = [{"x": 0, "y": 0, "width": 1, "length": 1, "label": "Nuts"}]
        self.assertIn("labelFont", sc.plugin_settings({"hasTab": True, "compartmentPockets": pockets, "showCompartmentsLayout": True}))
        self.assertNotIn("labelFont", sc.plugin_settings({"hasTab": True, "labelText": " "}))
        self.assertNotIn("labelFont", sc.plugin_settings({"hasTab": False, "labelText": "M3"}))
        self.assertNotIn("labelFont", sc.plugin_settings({"hasTab": True, "labelIcon": "Hex nut"}))

    def test_outlined_labels_leave_out_the_area(self):
        self.assertTrue(sc.has_outline_label({"hasTab": True, "labelText": "M3"}))
        self.assertTrue(sc.has_outline_label({"hasTab": True, "labelIcon": "Hex nut"}))
        self.assertFalse(sc.has_outline_label({"hasTab": True, "labelText": "M3", "labelStyle": "Engraved"}))
        self.assertFalse(sc.has_outline_label({"hasTab": True}))
        self.assertNotIn("area_mm2", sc.expected_bodies({"bodies": [BODY]}, with_area=False)[0])


class MakeCase(unittest.TestCase):
    def test_writes_params_and_expectations(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            fusion_tree(root, "bin_1x1x3_plain", {"description": "Plain", "generator": "bin", "settings": {"binWidth": 1}}, {"bodies": [BODY]})
            case = sc.make_case("bin_1x1x3_plain", root)
        self.assertEqual(case["entry"], "bin")
        self.assertEqual(case["params"], {"binWidth": 1})
        self.assertEqual(case["expect"]["tolerance"], 1e-5)
        self.assertEqual(case["expect"]["model"]["body_count"], 1)

    def test_out_of_scope_case_fails(self):
        with self.assertRaises(sc.CaseError):
            sc.make_case("bin_2x1_base_only", pathlib.Path("/nonexistent"))

    def test_unlisted_case_fails(self):
        with self.assertRaises(sc.CaseError):
            sc.make_case("bin_new_case", pathlib.Path("/nonexistent"))


class MakeScenario(unittest.TestCase):
    def test_builds_then_changes_parameters_then_measures(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            case = {"description": "P", "generator": "bin", "settings": {"binWidth": 1}, "parameters": {"gfBin1_baseWidth": 40.0, "gfBin1_heightU": 4}}
            fusion_tree(root, "bin_1x1x3_plain", case, {"bodies": [BODY]})
            scenario = sc.make_scenario("bin_1x1x3_plain", root)
        steps = scenario["steps"]
        self.assertEqual(steps[0], {"plugin": "bin", "params": {"binWidth": 1}})
        self.assertEqual(steps[1]["params"], {"name": "gf_bin_1_base_width", "expression": "40 mm"})
        self.assertEqual(steps[2]["params"], {"name": "gf_bin_1_height_u", "expression": "4"})
        self.assertEqual(sc.plugin_parameter("gfPlate2_paddingLeft"), "gf_plate_2_padding_left")
        self.assertEqual(steps[3]["command"], "inspect.measure")
        self.assertIn({"step": 3, "pointer": "/bodies/0/volume_mm3", "approx": 100.5, "tolerance": 1e-5}, scenario["expect"])


class Lists(unittest.TestCase):
    def test_lists_do_not_overlap(self):
        self.assertFalse(sc.IN_SCOPE & set(sc.OUT_OF_SCOPE))

    def test_every_fusion_case_is_listed(self):
        if not (sc.DEFAULT_FUSION / "tests" / "e2e" / "cases").is_dir():
            self.skipTest("Fusion add-in not checked out next to this repository")
        sc.check_lists(sc.DEFAULT_FUSION)


if __name__ == "__main__":
    unittest.main()
