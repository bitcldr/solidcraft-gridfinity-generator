"""Draws the settings of a recipe's plugin runs as a panel beside the model, for the manual's GIFs.

A script cannot open a plugin dialog, so the GIFs cannot show the real one. The panel shows what
the dialog would: the entry's name, then each field the recipe sets, under the dialog's section,
with the field's title and the value as the dialog shows it (a choice's title, On or Off). A field
that changed since the frame before is marked.

The panel is ImageMagick drawing commands (MVG): they name a font file for each text, where
ImageMagick's SVG renderer finds no fonts by name.
"""

import json

FONT = "Arial"
TEXT = "#1f2933"
MUTED = "#6b7785"
LINE = "#d5dae1"
BACKGROUND = "#f6f7f9"
ACCENT = "#e4572e"
# The width of a character, as a share of the font size: Arial's average, near enough to wrap.
CHAR_WIDTH = 0.53


def schema_fields(plugin):
    """Each entry's title and fields, in the dialog's order: {entry: (title, [field])}, a field
    being {key, title, section, schema}. A field's section is the last one started at or before it."""
    defs = plugin.get("$defs", {})
    out = {}
    for entry in plugin["runtime"]["entries"]:
        slots = entry.get("slots", [])
        title = next((s["label"] for s in slots if s.get("label")), None) or next((s["name"] for s in slots if s.get("name")), entry["name"])
        fields, section = [], ""
        for key, schema in entry["input_schema"].get("properties", {}).items():
            if "$ref" in schema:
                schema = defs[schema["$ref"].rsplit("/", 1)[-1]]
            section = schema.get("x-solidcraft-section", section)
            fields.append({"key": key, "title": schema.get("title", key), "section": section, "schema": schema})
        out[entry["name"]] = (title, fields)
    return out


def shown(value, schema):
    """A value as the dialog shows it."""
    if isinstance(value, bool):
        return "On" if value else "Off"
    for choice in schema.get("oneOf", []):
        if choice.get("const") == value:
            return choice.get("title", str(value))
    if isinstance(value, float) and value.is_integer():
        return str(int(value))
    if value == "":
        return "(empty)"
    return str(value)


def blocks(fields, steps, previous=None):
    """The panel's blocks, one for each plugin step: (title, [(section, title, value, changed)]).
    Only the fields a step sets are listed. With `previous`, the steps of the frame before, a
    field whose value differs from that frame's same step, or is new, is changed."""
    out = []
    plugin_steps = [s for s in steps if "plugin" in s]
    before = [s for s in (previous or []) if "plugin" in s]
    for i, step in enumerate(plugin_steps):
        title, entry_fields = fields[step["plugin"]]
        params = step.get("params", {})
        old = before[i].get("params", {}) if previous is not None and i < len(before) and before[i]["plugin"] == step["plugin"] else None
        rows = []
        for field in entry_fields:
            key = field["key"]
            if key not in params:
                continue
            changed = old is not None and (key not in old or old[key] != params[key])
            rows.append((field["section"], field["title"], shown(params[key], field["schema"]), changed))
        out.append((title, rows))
    return out


def wrap(text, width_px, size):
    """Lines of at most width_px, broken at spaces, a long word cut."""
    limit = max(4, int(width_px / (size * CHAR_WIDTH)))
    lines, line = [], ""
    for word in text.split(" "):
        while len(word) > limit:
            if line:
                lines.append(line)
                line = ""
            lines.append(word[:limit])
            word = word[limit:]
        candidate = f"{line} {word}" if line else word
        if len(candidate) <= limit:
            line = candidate
        else:
            lines.append(line)
            line = word
    lines.append(line)
    return lines


def quote(text):
    return "'" + text.replace("\\", "\\\\").replace("'", "\\'") + "'"


def draw(panel_blocks, width, height, regular, bold):
    """The panel as ImageMagick drawing commands (MVG), `width` by `height` pixels, with the font
    files `regular` and `bold`, and the height the content takes."""
    size = round(height / 32)
    pad = round(size * 1.1)
    row = round(size * 1.45)
    value_x = round(pad + (width - 2 * pad) * 0.6)
    out = [f"viewbox 0 0 {width} {height}", f"fill '{BACKGROUND}'", f"rectangle 0,0 {width},{height}", f"stroke '{LINE}'", f"line 0,0 0,{height}", "stroke none"]

    def text(x, y, value, font, points, color):
        out.extend([f"font {quote(font)}", f"font-size {points}", f"fill '{color}'", f"text {x:.0f},{y:.0f} {quote(value)}"])

    y = pad
    for title, rows in panel_blocks:
        y += round(size * 1.3)
        text(pad, y, title, bold, round(size * 1.25), TEXT)
        section = None
        for row_section, label, value, changed in rows:
            if row_section != section:
                section = row_section
                y += round(row * 1.5)
                text(pad, y, section.upper(), bold, round(size * 0.8), MUTED)
                out.extend([f"stroke '{LINE}'", f"line {pad},{y + round(size * 0.45)} {width - pad},{y + round(size * 0.45)}", "stroke none"])
                y += round(size * 0.45)
            font = bold if changed else regular
            label_lines = wrap(label, value_x - pad - size * 0.6, size)
            value_lines = wrap(value, width - pad - value_x, size)
            lines = max(len(label_lines), len(value_lines))
            if changed:
                out.extend([f"fill '{ACCENT}'", f"rectangle {pad - round(size * 0.65)},{y + round(size * 0.35)} {pad - round(size * 0.35)},{y + lines * row + round(size * 0.3)}"])
            for n, line in enumerate(label_lines):
                text(pad, y + row * (n + 1), line, font, size, TEXT)
            for n, line in enumerate(value_lines):
                text(value_x, y + row * (n + 1), line, font, size, ACCENT if changed else TEXT)
            y += row * lines
        y += pad
    return "\n".join(out) + "\n", y


if __name__ == "__main__":
    # A quick look: python3 tools/settings_panel.py recipe.json > panel.mvg, then
    # magick -size 340x500 xc: -draw @panel.mvg panel.png
    import pathlib
    import sys

    root = pathlib.Path(__file__).resolve().parent.parent
    fields = schema_fields(json.loads((root / "gridfinity" / "plugin.json").read_text()))
    recipe = json.loads(pathlib.Path(sys.argv[1]).read_text())
    steps = recipe["variants"][-1]["steps"] if "variants" in recipe else recipe["steps"]
    print(draw(blocks(fields, steps), 340, 500, "/System/Library/Fonts/Supplemental/Arial.ttf", "/System/Library/Fonts/Supplemental/Arial Bold.ttf")[0])
