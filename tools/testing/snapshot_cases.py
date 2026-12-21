"""Writes SolidCraft plugin test cases from the Fusion add-in's snapshot tests.

Each Fusion case is tests/e2e/cases/<case>.json (the settings that differ from the defaults, and
the user parameters changed after the build) and tests/e2e/snapshots/<case>/fingerprint.json
(volume, area and bounding box of each body). This script writes gridfinity-generator/tests/<case>.json:

- params: the settings, with the parameters folded in (gfBin1_baseWidth: 40 becomes baseWidth: 40;
  the Fusion test run found the same body both ways)
- expect.model: per body, in body order, the volume, the area and the bounding box, and the body
  name where it is unique
- expect.tolerance: 1e-5, or the value in TOLERANCE with its reason

Usage: python3 tools/testing/snapshot_cases.py [--fusion DIR] CASE...   (or --all for every in-scope case)
"""

import argparse
import json
import re
import math
import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
DEFAULT_FUSION = ROOT.parent / "FusionGridfinityGenerator"
DEFAULT_TOLERANCE = 1e-5

# Fusion cases the plugin covers. Every Fusion case is in exactly one of the two lists.
IN_SCOPE = {
    "bin_2x1x3_centered_joint_origins",
    "bin_3x3x4_l_shape_wall_3",
    "bin_3x3x4_l_shape_wall_1_9",
    "bin_3x3x4_l_shape_params_base_50",
    "bin_3x3x4_l_shape_lip_notches",
    "bin_3x3x4_l_shape_lip_full",
    "bin_3x3x4_l_shape",
    "bin_3x2x3_t_shape_shelled",
    "bin_2x2x3_l_shape_half_grid",
    "bin_2_5x2_5x3_l_shape_half_size",
    "bin_1_5x2x6_shape_half_grid_shelled_lip_full",
    "bin_1x4x10_creases",
    "bin_1x4x10_creases_tuned",
    "baseplate_fill_area_pieces",
    "baseplate_2x2_light",
    "baseplate_2x2_light_params_base_40x50",
    "baseplate_2x2_skeletonized_padding",
    "baseplate_2x2_skeletonized_padding_connection_holes",
    "baseplate_3x2_full",
    "bin_1_5x2_5x3_half_grid",
    "bin_1_5x2_5x3_half_grid_params_base_40",
    "bin_1_5x2_5x3_half_size",
    "bin_1x1x1_lowest",
    "bin_1x1x1_scoop",
    "bin_1x1x2_solid_no_lip",
    "bin_1x1x3_40mm_6mm_units",
    "bin_1x1x3_params_base_40x50",
    "bin_1x1x3_params_height_unit_10",
    "bin_1x1x3_plain",
    "bin_1x1x3_units_40x50_5mm",
    "bin_1x4x2_plain",
    "bin_2x1x1_lip_full_lowest",
    "bin_2x1x3_body_only",
    "bin_2x1x3_clearance_0_1",
    "bin_2x1x3_clearance_0_5",
    "bin_2x1x3_deep_magnets_screws_no_grooves",
    "bin_2x1x3_holes_large",
    "bin_2x1x3_holes_small",
    "bin_2x1x3_label_icon_text_embossed",
    "bin_2x1x3_label_text_engraved",
    "bin_2x1x3_lip_full",
    "bin_2x1x3_lip_full_untrimmed_shelled_notches",
    "bin_2x1x3_lip_untrimmed",
    "bin_2x1x3_magnets",
    "bin_2x1x3_magnets_pull_tabs",
    "bin_2x1x3_magnets_pull_tabs_screws_grooves",
    "bin_2x1x3_magnets_screws_grooves",
    "bin_2x1x3_screws",
    "bin_2x1x3_shelled_notches",
    "bin_2x1x3_wall_0_4",
    "bin_2x1x3_wall_1_9",
    "bin_2x1x3_wall_2_15",
    "bin_2x1x3_wall_3",
    "bin_2x1x3_wall_3_scoop_compartments",
    "bin_2x1x4_hollow_tab_open_sides",
    "bin_2x1x4_tab_top_offset_2",
    "bin_2x2x4_lip_full_scoop_tab",
    "bin_2x2x4_scoop_radius_10",
    "bin_2x3x5_features",
    "bin_2x3x5_features_params_all",
    "bin_3x1x3_tab_shallow_flat",
    "bin_3x2x4_compartments_tab_top_offset_1",
    "bin_3x2x4_merged_compartments",
    "bin_3x2x6_tab_steep_tilted",
    "bin_4x3x3_compartments_4x3",
}

# Fusion cases v1 leaves out, with the reason.
OUT_OF_SCOPE = {
    "bin_2x1_base_only": "hand-written: the Fusion fingerprint lists one foot twice",
}

# Cases that need another tolerance, with the reason.
SHELL_REASON = (
    "SolidCraft cannot shell a bin with feet, so the plugin builds the shell from pieces; "
    "it differs from Fusion's shell around the wall junction pockets and the grooves between feet, "
    "and is always the sharp shell"
)
TOLERANCE = {
    "bin_2x1x3_wall_3_scoop_compartments": (5e-5, (
        "Fusion copies the first compartment's cut with its optimized pattern, which assumes every copy meets "
        "the same geometry; the one-compartment scoop cases match to 1e-5, this one is 1.7e-5 off in volume"
    )),
    "bin_2x1x3_shelled_notches": (5e-3, SHELL_REASON),
    "bin_3x2x3_t_shape_shelled": (1e-2, SHELL_REASON + "; at a shape's inner corners its grown pockets differ more"),
    "bin_1_5x2x6_shape_half_grid_shelled_lip_full": (1e-2, SHELL_REASON + "; at a shape's inner corners its grown pockets differ more"),
    "bin_2x1x3_lip_full_untrimmed_shelled_notches": (5e-3, SHELL_REASON),
    "baseplate_fill_area_pieces": (1e-2, (
        "the plugin leaves the corners of the pieces square where they meet, so the joined plate has no hole "
        "at the seams; Fusion rounds every corner of every piece"
    )),
}

# Bodies a test lists in another order than Fusion: `plugin test` compares the list in order, and
# SolidCraft lists the pieces of a cut in the order the cut made them.
BODY_ORDER = {
    "baseplate_fill_area_pieces": [
        "Gridfinity baseplate 2x4 (1-1)",
        "Gridfinity baseplate 2x3 (2-1)",
        "Gridfinity baseplate 2x4 (1-2)",
        "Gridfinity baseplate 2x3 (2-2)",
    ],
}

# The user parameters a case may change after the build, by the setting each stands for.
PARAMETER_FIELDS = {
    "baseWidth": "baseWidth",
    "baseLength": "baseLength",
    "heightUnit": "heightUnit",
    "heightU": "binHeight",
    "label": "labelText",
    "paddingLeft": "paddingLeft",
    "paddingTop": "paddingTop",
    "paddingRight": "paddingRight",
    "paddingBottom": "paddingBottom",
}


class CaseError(Exception):
    pass


# Fusion settings whose default differs from the plugin's, by generator: Fusion sizes a baseplate
# to fill an area by default, the plugin in grid units.
FUSION_DEFAULTS = {"baseplate": {"sizingMode": "Fill area"}}

# Fusion's labels are bold Arial. The plugin's default is SolidCraft's built-in font, not bold,
# because SolidCraft 0.62 cannot read an installed font in a plugin run (0.55 and 0.68 can). A case with text keeps
# Fusion's font, so it still compares with Fusion's snapshot.
FUSION_LABEL_FONT = {"labelFont": "Arial", "isLabelBold": True}


def draws_text(params):
    """Whether a bin's tab carries text: a label text, or a compartment's own label."""
    if not params.get("hasTab"):
        return False
    if params.get("labelText", "").strip():
        return True
    return any(len(item.split(":")) > 1 and item.split(":")[1].strip() for item in params.get("compartmentPockets", "").split(";"))


def shape_text(cells, settings):
    """Fusion's shape cells as the text the plugin takes: a row of # and . per row of feet, from the
    back row to the front one, separated by /. A half foot at the end of a row counts as one."""
    feet_per_unit = 2 if settings.get("isHalfGrid") else 1
    columns = math.ceil(settings.get("binWidth", 2) * feet_per_unit - 1e-6)
    rows = math.ceil(settings.get("binLength", 3) * feet_per_unit - 1e-6)
    filled = {(int(x), int(y)) for (x, y) in cells}
    return "/".join("".join("#" if (x, y) in filled else "." for x in range(columns)) for y in reversed(range(rows)))


def plugin_settings(settings, generator="bin"):
    """Fusion settings as the plugin takes them: a custom compartment layout is text, used only
    when Fusion shows it, and a setting left at a Fusion default the plugin does not share is
    written out, Fusion's label font among them when the bin draws text."""
    params = dict(FUSION_DEFAULTS.get(generator, {}), **settings)
    cells = params.pop("shapeCells", None)
    if cells is not None:
        params["shapeCells"] = shape_text(cells, params)
    pockets = params.pop("compartmentPockets", None)
    show = params.pop("showCompartmentsLayout", False)
    if pockets and show:
        items = []
        for p in pockets:
            item = f"{p['x']},{p['y']},{p['width']},{p['length']}"
            if p.get("depth") is not None:
                item += f",{p['depth']:g}"
            icon = p.get("icon") or "Default"
            if p.get("label") or icon != "Default":
                item += f": {p.get('label', '')}"
            if icon != "Default":
                item += f": {icon}"
            items.append(item)
        params["compartmentPockets"] = "; ".join(items)
    if generator == "bin" and draws_text(params):
        params = dict(FUSION_LABEL_FONT, **params)
    return params


def plugin_parameter(name):
    """The plugin's name of a Fusion user parameter: gfBin1_baseWidth is gf_bin_1_base_width."""
    match = re.fullmatch(r"gf(Bin|Plate)(\d+)_(\w+)", name)
    if not match:
        raise CaseError(f"unknown parameter {name}")
    kind, number, rest = match.groups()
    rest = re.sub(r"(?<=[a-z0-9])([A-Z])", r"_\1", rest).lower()
    rest = re.sub(r"(?<=[a-z])(\d+)$", r"_\1", rest)
    return f"gf_{kind.lower()}_{number}_{rest}"


def fold_parameters(settings, parameters):
    """The settings with each changed user parameter put in the setting it stands for."""
    params = dict(settings)
    for name, value in parameters.items():
        field = PARAMETER_FIELDS.get(name.split("_", 1)[1] if "_" in name else name)
        if field is None:
            raise CaseError(f"unknown parameter {name}")
        params[field] = value
    return params


OUTLINE_REASON = (
    "Fusion cuts outline labels as walls 1 µm thin; the plugin splits the tab face along the label instead, "
    "the same regions without the walls, so the area is left out and the volume still checked"
)


def has_outline_label(params):
    """A bin whose tab carries an outlined label: Fusion's walls add area the plugin does not."""
    has_label = params.get("labelText", "").strip() or params.get("labelIcon", "None") != "None"
    return bool(params.get("hasTab") and has_label and params.get("labelStyle", "Outline") == "Outline")


def expected_bodies(fingerprint, with_area=True):
    bodies = fingerprint["bodies"]
    names = [b["name"] for b in bodies]
    out = []
    for b in bodies:
        body = {"volume_mm3": b["volume"], "bbox": {"min": b["bboxMin"], "max": b["bboxMax"]}}
        if with_area:
            body["area_mm2"] = b["area"]
        if names.count(b["name"]) == 1:
            body = {"name": b["name"], **body}
        out.append(body)
    return out


def make_case(name, fusion):
    if name in OUT_OF_SCOPE:
        raise CaseError(f"{name} is out of scope: {OUT_OF_SCOPE[name]}")
    if name not in IN_SCOPE:
        raise CaseError(f"{name} is in neither list; add it to IN_SCOPE or OUT_OF_SCOPE")
    source = json.loads((fusion / "tests" / "e2e" / "cases" / f"{name}.json").read_text())
    fingerprint = json.loads((fusion / "tests" / "e2e" / "snapshots" / name / "fingerprint.json").read_text())
    params = fold_parameters(plugin_settings(source["settings"], source["generator"]), source.get("parameters", {}))
    outline = has_outline_label(params)
    bodies = expected_bodies(fingerprint, with_area=not outline)
    if name in BODY_ORDER:
        bodies.sort(key=lambda b: BODY_ORDER[name].index(b["name"]))
    tolerance, reason = TOLERANCE.get(name, (DEFAULT_TOLERANCE, None))
    description = f"{source.get('description', name)}. From FusionGridfinityGenerator tests/e2e/snapshots/{name}."
    if reason:
        description += f" Tolerance {tolerance}: {reason}."
    if outline:
        description += f" No area: {OUTLINE_REASON}."
    return {
        "description": description,
        "entry": source["generator"],
        "params": params,
        "expect": {"model": {"body_count": len(bodies), "bodies": bodies}, "tolerance": tolerance},
    }


def make_scenario(name, fusion):
    """A scenario for a case whose user parameters change after the build: build with the
    settings, change the parameters, and expect the Fusion fingerprint."""
    source = json.loads((fusion / "tests" / "e2e" / "cases" / f"{name}.json").read_text())
    parameters = source.get("parameters", {})
    if not parameters:
        raise CaseError(f"{name} changes no parameters")
    fingerprint = json.loads((fusion / "tests" / "e2e" / "snapshots" / name / "fingerprint.json").read_text())
    tolerance = TOLERANCE.get(name, (DEFAULT_TOLERANCE, None))[0]
    steps = [{"plugin": source["generator"], "params": plugin_settings(source["settings"], source["generator"])}]
    for parameter, value in parameters.items():
        unit = "" if parameter.endswith("_heightU") else " mm"
        steps.append({"command": "parameters.change", "params": {"name": plugin_parameter(parameter), "expression": f"{value:g}{unit}"}})
    steps.append({"command": "inspect.measure", "params": {}})
    measure = len(steps) - 1
    expect = [{"step": measure, "pointer": "/body_count", "equals": len(fingerprint["bodies"])}]
    outline = has_outline_label(fold_parameters(plugin_settings(source["settings"], source["generator"]), parameters))
    for i, body in enumerate(expected_bodies(fingerprint, with_area=not outline)):
        expect.append({"step": measure, "pointer": f"/bodies/{i}/volume_mm3", "approx": body["volume_mm3"], "tolerance": tolerance})
        if "area_mm2" in body:
            expect.append({"step": measure, "pointer": f"/bodies/{i}/area_mm2", "approx": body["area_mm2"], "tolerance": tolerance})
        for corner in ("min", "max"):
            for axis in range(3):
                expect.append({"step": measure, "pointer": f"/bodies/{i}/bbox/{corner}/{axis}", "approx": body["bbox"][corner][axis], "tolerance": tolerance})
    return {"description": f"{source.get('description', name)}: built, then its parameters changed. From FusionGridfinityGenerator tests/e2e/snapshots/{name}.", "steps": steps, "expect": expect}


def check_lists(fusion):
    """Every Fusion case is in exactly one list."""
    cases = {p.stem for p in (fusion / "tests" / "e2e" / "cases").glob("*.json")}
    both = IN_SCOPE & set(OUT_OF_SCOPE)
    missing = cases - IN_SCOPE - set(OUT_OF_SCOPE)
    unknown = (IN_SCOPE | set(OUT_OF_SCOPE)) - cases
    problems = []
    if both:
        problems.append(f"in both lists: {sorted(both)}")
    if missing:
        problems.append(f"in neither list: {sorted(missing)}")
    if unknown:
        problems.append(f"not Fusion cases: {sorted(unknown)}")
    if problems:
        raise CaseError("; ".join(problems))


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--fusion", type=pathlib.Path, default=DEFAULT_FUSION)
    parser.add_argument("--out", type=pathlib.Path, default=ROOT / "gridfinity-generator" / "tests")
    parser.add_argument("--all", action="store_true")
    parser.add_argument("--scenarios", action="store_true", help="write tools/testing/scenarios/params-<case>.json for the named cases")
    parser.add_argument("cases", nargs="*")
    args = parser.parse_args(argv)
    try:
        check_lists(args.fusion)
        if args.scenarios:
            for name in args.cases:
                scenario = make_scenario(name, args.fusion)
                (ROOT / "tools" / "testing" / "scenarios" / f"params-{name}.json").write_text(json.dumps(scenario, indent=2) + "\n")
                print(f"wrote params-{name}")
            return 0
        for name in sorted(IN_SCOPE) if args.all else args.cases:
            case = make_case(name, args.fusion)
            (args.out / f"{name}.json").write_text(json.dumps(case, indent=2) + "\n")
            print(f"wrote {name}")
    except CaseError as e:
        print(f"error: {e}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
