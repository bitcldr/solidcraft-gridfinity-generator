"""Records a person filling in a plugin dialog, as frames for the manual's GIFs.

A script cannot open SolidCraft's dialog, so dialog/dialog.html, beside this script, draws a copy of it from the
entry's input schema: the same sections, titles, fields, values as the dialog shows them, and the
fields an enabled-when rule turns off greyed out. A headless Chrome, driven by Playwright, shows
it; a drawn pointer goes through the recipe's actions and each frame is a screenshot.

Actions, in order:

    {"click": "hasScoop"}                                  # a checkbox
    {"type": {"field": "binWidth", "text": "3"}}           # select the field's text, type, Enter
    {"select": {"field": "binType", "item": "Shelled"}}    # open a dropdown, pick by value or title
    {"pick": {"field": "floor", "value": [{...}], "text": "1 face"}}  # click a selection field, then
                                                           # the pick in the model: its value as the
                                                           # plugin gets it, and the field's text
    {"wait": 0.8}                                          # seconds
    {"steps": [...]}                                       # commands run after the plugin from now
                                                           # on, such as a move to part the pieces
    {"run": true}                                          # click Run: the build plays after it

Each action that changes a value starts a new state: the values the plugin then builds with, and
the steps after it. The model beside the dialog shows the latest state, as the dialog's live
preview does.

Needs Playwright (`uv run --with playwright==1.65.2`) and Google Chrome.
"""

import json
import pathlib

ROOT = pathlib.Path(__file__).resolve().parents[2]
PAGE = pathlib.Path(__file__).resolve().parent / "dialog" / "dialog.html"
PLAYWRIGHT = "playwright==1.65.2"

STEP_ROOM = 40  # pixels kept above and below a field scrolled into view


def field_kind(schema):
    if schema.get("type") == "boolean":
        return "bool"
    if "oneOf" in schema:
        return "choice"
    if schema.get("x-solidcraft-font"):
        return "font"
    if schema.get("type") == "array":
        return "selection"
    if schema.get("type") in ("integer", "number"):
        return schema["type"]
    return "text"


def dialog_spec(plugin, entry_name, values, width, height):
    """What dialog.js draws: the entry's title and fields in the dialog's order, and the values."""
    defs = plugin.get("$defs", {})
    entry = next(e for e in plugin["runtime"]["entries"] if e["name"] == entry_name)
    schema = entry["input_schema"]
    slots = entry.get("slots", [])
    title = next((s["name"] for s in slots if s.get("kind") == "menu"), None) or next((s["label"] for s in slots if s.get("label")), entry_name)
    fields, section = [], None
    for key, field in schema.get("properties", {}).items():
        if "$ref" in field:
            field = {**defs[field["$ref"].rsplit("/", 1)[-1]], **{k: v for k, v in field.items() if k != "$ref"}}
        section = field.get("x-solidcraft-section", section)
        fields.append({
            "key": key,
            "title": field.get("title", key),
            "section": section,
            "kind": field_kind(field),
            "unit": field.get("unit"),
            "step": field.get("multipleOf"),
            "options": [{"const": o["const"], "title": o.get("title", str(o["const"]))} for o in field.get("oneOf", [])],
            "when": field.get("x-solidcraft-enabled-when"),
        })
    icon = schema.get("x-solidcraft-icon")
    return {
        "title": title,
        "icon": (ROOT / "gridfinity-generator" / icon).as_uri() if icon else None,
        "about": f"{plugin['name']} {plugin['version']} · {plugin.get('description', '')}".strip(" ·"),
        "fields": fields,
        "values": values,
        "width": width,
        "height": height,
        "preview": True,
    }


def ease(t):
    return t * t * (3 - 2 * t)


def typed_value(kind, text):
    if kind == "integer":
        return int(text)
    if kind == "number":
        number = float(text)
        return int(number) if number.is_integer() else number
    return text


class Recorder:
    """Plays actions on the dialog page and keeps a frame for each moment, with how long it shows
    and the state it belongs to."""

    def __init__(self, page, spec, out_dir, fps):
        self.page = page
        self.spec = spec
        self.fields = {f["key"]: f for f in spec["fields"]}
        self.out = out_dir
        self.step = 1 / fps
        self.frames = []  # (png, seconds, state)
        self.extras = []
        self.states = [(dict(spec["values"]), [])]
        self.run_at = None
        self.pointer = (spec["width"] * 0.75, spec["height"] * 0.55)
        self.scroll = 0
        page.evaluate("spec => dlg.render(spec)", spec)
        self.cursor()

    def js(self, code, *args):
        return self.page.evaluate(code, *args) if args else self.page.evaluate(code)

    def cursor(self, down=False):
        self.js("([x, y, d]) => dlg.cursor(x, y, d)", [self.pointer[0], self.pointer[1], down])

    def shot(self, seconds):
        """A frame of the dialog as it is now, shown for these seconds."""
        if self.frames and seconds and self.frames[-1][3] == self.revision and self.frames[-1][2] == len(self.states) - 1:
            png, held, state, rev = self.frames[-1]
            self.frames[-1] = (png, held + seconds, state, rev)
            return
        png = self.out / f"dialog-{len(self.frames):05}.png"
        self.page.locator("#dialog").screenshot(path=str(png))
        self.frames.append((png, seconds, len(self.states) - 1, self.revision))

    revision = 0

    def changed(self):
        """Marks that the page changed, so the next frame is a new picture."""
        self.revision += 1

    def hold(self, seconds):
        self.shot(seconds)

    def move(self, x, y, seconds=0.45):
        (x0, y0) = self.pointer
        count = max(1, round(seconds / self.step))
        for i in range(1, count + 1):
            t = ease(i / count)
            self.pointer = (x0 + (x - x0) * t, y0 + (y - y0) * t)
            self.cursor()
            self.changed()
            self.shot(self.step)

    def scroll_to(self, key, seconds=0.4):
        target = self.js("([k, r]) => dlg.scrollFor(k, r)", [key, STEP_ROOM])
        if abs(target - self.scroll) < 1:
            return
        start, count = self.scroll, max(1, round(seconds / self.step))
        for i in range(1, count + 1):
            self.scroll = start + (target - start) * ease(i / count)
            self.js("y => dlg.scroll(y)", self.scroll)
            self.changed()
            self.shot(self.step)

    def point_at(self, box, at=(0.5, 0.5)):
        return box["x"] + box["w"] * at[0], box["y"] + box["h"] * at[1]

    def press(self):
        self.cursor(down=True)
        self.changed()
        self.shot(0.12)
        self.cursor()
        self.changed()

    def new_state(self):
        self.states.append((self.js("() => dlg.values()"), self.extras))
        self.changed()

    def run(self):
        self.move(*self.point_at(self.js("() => dlg.box('#run')")))
        self.js("() => dlg.runDown(true)")
        self.press()
        self.js("() => dlg.runDown(false)")
        self.changed()
        self.shot(0.2)
        self.run_at = len(self.frames)

    def field(self, key):
        if key not in self.fields:
            raise KeyError(f"the dialog has no field {key}")
        return self.fields[key]

    def click(self, key):
        self.field(key)
        self.scroll_to(key)
        self.move(*self.point_at(self.js("k => dlg.box(k)", key)))
        self.press()
        values = self.js("() => dlg.values()")
        self.js("([k, v]) => dlg.set(k, v)", [key, not values.get(key)])
        self.new_state()

    def type(self, key, text):
        field = self.field(key)
        self.scroll_to(key)
        self.move(*self.point_at(self.js("k => dlg.box(k)", key), (0.6, 0.5)))
        self.press()
        shown = self.page.locator(f'.row[data-key="{key}"] .box').inner_text().strip()
        self.js("([k, t]) => dlg.edit(k, t, true)", [key, shown])
        self.changed()
        self.shot(0.35)
        for i in range(1, len(text) + 1):
            self.js("([k, t]) => dlg.edit(k, t, false)", [key, text[:i]])
            self.changed()
            self.shot(0.11)
        self.shot(0.3)
        self.js("v => dlg.commit(v)", typed_value(field["kind"], text))
        self.new_state()

    def select(self, key, item):
        field = self.field(key)
        option = next((o for o in field["options"] if item in (o["const"], o["title"])), None)
        if option is None:
            raise KeyError(f"{key} has no item {item}")
        self.scroll_to(key)
        self.move(*self.point_at(self.js("k => dlg.box(k)", key), (0.8, 0.5)))
        self.press()
        self.js("k => dlg.openMenu(k)", key)
        self.changed()
        self.shot(0.35)
        self.move(*self.point_at(self.js("i => dlg.itemBox(i)", option["const"]), (0.3, 0.5)), 0.4)
        self.js("i => dlg.hover(i)", option["const"])
        self.changed()
        self.shot(0.2)
        self.press()
        self.js("() => dlg.closeMenu()")
        self.js("([k, v]) => dlg.set(k, v)", [key, option["const"]])
        self.new_state()

    def pick(self, key, value, text):
        field = self.field(key)
        if field["kind"] != "selection":
            raise KeyError(f"{key} is not a selection field")
        self.scroll_to(key)
        self.move(*self.point_at(self.js("k => dlg.box(k)", key), (0.5, 0.5)))
        self.press()
        self.shot(0.3)
        self.js("([k, v, t]) => dlg.pick(k, v, t)", [key, value, text])
        self.new_state()

    def play(self, actions, hold):
        self.hold(hold)
        for action in actions:
            if "click" in action:
                self.click(action["click"])
            elif "type" in action:
                self.type(action["type"]["field"], str(action["type"]["text"]))
            elif "select" in action:
                self.select(action["select"]["field"], action["select"]["item"])
            elif "pick" in action:
                self.pick(action["pick"]["field"], action["pick"]["value"], action["pick"].get("text", "1 face"))
            elif "wait" in action:
                self.hold(action["wait"])
                continue
            elif "steps" in action:
                self.extras = action["steps"]
                self.new_state()
            elif "run" in action:
                self.run()
                break
            else:
                raise KeyError(f"unknown action {json.dumps(action)}")
            self.hold(hold)
        return [(png, seconds, state) for png, seconds, state, _ in self.frames], self.states, self.run_at


def record(plugin, entry, values, actions, out_dir, width, height, fps=15, hold=1.2, preview=True, table=False, scale=1):
    """Plays the actions on the entry's dialog: ([(png, seconds, state)], [(values, steps after) of
    each state], the frame count when Run was clicked, or None)."""
    try:
        from playwright.sync_api import sync_playwright
    except ImportError as error:
        raise RuntimeError(f"dialog GIFs need Playwright: run with `uv run --no-project --with {PLAYWRIGHT} python ...`") from error
    spec = dialog_spec(plugin, entry, values, width, height)
    spec["preview"] = preview
    # The Parameters table: no icon, no Preview, and Close in place of Cancel and Run.
    spec["table"] = table
    with sync_playwright() as p:
        browser = p.chromium.launch(channel="chrome")
        try:
            page = browser.new_page(viewport={"width": width, "height": height}, device_scale_factor=scale)
            page.goto(PAGE.as_uri())
            return Recorder(page, spec, out_dir, fps).play(actions, hold)
        finally:
            browser.close()
