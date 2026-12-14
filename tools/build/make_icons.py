"""Draws the entry icons in gridfinity-generator/icons/ in SolidCraft's isometric icon style.

The icons follow the app's icon rules: a 64 by 64 view box, absolute paths, palette colours only,
round strokes. Run it again after a change: python3 tools/build/make_icons.py
"""
import math
import pathlib

OUT = pathlib.Path(__file__).resolve().parents[2] / "gridfinity-generator" / "icons"
INK = "#34465b"
PALE, MID, DARK = "#b9ddf8", "#328bd3", "#236ead"
STROKE = 'fill="none" stroke="#34465b" stroke-width="{w}" stroke-linejoin="round" stroke-linecap="round"'
C30, S30 = math.cos(math.radians(30)), 0.5


def iso(scale, ox, oy):
    """Projects (x, y, z) model units onto the icon: x runs down right, y down left, z up."""
    def p(x, y, z):
        return (ox + (x - y) * C30 * scale, oy + (x + y) * S30 * scale - z * scale)
    return p


def path(points, fill=None, stroke=None, close=True):
    d = "M" + "L".join(f"{x:.2f} {y:.2f}" for x, y in points) + ("Z" if close else "")
    if stroke:
        return f'  <path d="{d}" {STROKE.format(w=stroke)}/>'
    return f'  <path d="{d}" fill="{fill}"/>'


def box_faces(p, x0, y0, x1, y1, z0, z1, top=PALE, left=MID, right=DARK):
    """The three visible faces of a box: top, the face towards the viewer's left (y = y1) and right (x = x1)."""
    return [
        path([p(x0, y1, z0), p(x1, y1, z0), p(x1, y1, z1), p(x0, y1, z1)], left),
        path([p(x1, y0, z0), p(x1, y1, z0), p(x1, y1, z1), p(x1, y0, z1)], right),
        path([p(x0, y0, z1), p(x1, y0, z1), p(x1, y1, z1), p(x0, y1, z1)], top),
    ]


def silhouette(p, x0, y0, x1, y1, z0, z1):
    return [p(x0, y0, z1), p(x1, y0, z1), p(x1, y0, z0), p(x1, y1, z0), p(x0, y1, z0), p(x0, y1, z1)]


def svg(title, body):
    return '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">\n' + f"  <title>{title}</title>\n" + "\n".join(body) + "\n</svg>\n"


def bin_icon(title="Gridfinity bin"):
    # A 2 by 1 bin on two feet, open at the top.
    wx, wy, h, wall, floor = 1.6, 0.85, 0.62, 0.11, 0.2
    foot_in, foot_h = 0.09, 0.14
    scale = 24
    p = iso(scale, 32 + (wy - wx) * C30 * scale / 2, 4 + h * scale)
    out = []
    feet = [(foot_in, 0.8 - foot_in), (0.8 + foot_in, wx - foot_in)]
    for x0, x1 in feet:
        out += box_faces(p, x0, foot_in, x1, wy - foot_in, -foot_h, 0)
        out.append(path(silhouette(p, x0, foot_in, x1, wy - foot_in, -foot_h, 0), stroke=2.2))
    # The cavity first: the floor and the inside of the far walls. The front walls and the rim
    # are painted over it after, so only what shows through the open top is left.
    ax, bx, ay, by = wall, wx - wall, wall, wy - wall
    out.append(path([p(ax, ay, floor), p(bx, ay, floor), p(bx, by, floor), p(ax, by, floor)], PALE))
    out.append(path([p(ax, ay, floor), p(bx, ay, floor), p(bx, ay, h), p(ax, ay, h)], MID))
    out.append(path([p(ax, ay, floor), p(ax, by, floor), p(ax, by, h), p(ax, ay, h)], DARK))
    out.append(path([p(0, wy, 0), p(wx, wy, 0), p(wx, wy, h), p(0, wy, h)], MID))
    out.append(path([p(wx, 0, 0), p(wx, wy, 0), p(wx, wy, h), p(wx, 0, h)], DARK))
    outer = [p(0, 0, h), p(wx, 0, h), p(wx, wy, h), p(0, wy, h)]
    opening = [p(ax, ay, h), p(bx, ay, h), p(bx, by, h), p(ax, by, h)]
    for i in range(4):
        out.append(path([outer[i], outer[(i + 1) % 4], opening[(i + 1) % 4], opening[i]], PALE))
    out.append(path(silhouette(p, 0, 0, wx, wy, 0, h), stroke=2.55))
    out.append(path([p(0, wy, h), p(wx, wy, h), p(wx, 0, h)], stroke=2.55, close=False))
    out.append(path([p(wx, wy, h), p(wx, wy, 0)], stroke=2.55, close=False))
    out.append(path(opening, stroke=2.2))
    return svg(title, out)


def edit_icon():
    # The bin with a pencil over its lower right corner.
    body = bin_icon("Edit Gridfinity Part").split("\n")[2:-2]
    tip, end, half = (37.0, 61.0), (61.0, 37.0), 4.2
    dx, dy = end[0] - tip[0], end[1] - tip[1]
    length = math.hypot(dx, dy)
    ux, uy, nx, ny = dx / length, dy / length, -dy / length * half, dx / length * half
    at = lambda t, side: (tip[0] + ux * t + nx * side, tip[1] + uy * t + ny * side)
    cone, ferrule = 9.0, length - 7.0
    out = body + [
        path([at(cone, -1), at(ferrule, -1), at(ferrule, 1), at(cone, 1)], MID),
        path([at(ferrule, -1), at(length, -1), at(length, 1), at(ferrule, 1)], PALE),
        path([tip, at(cone, -1), at(cone, 1)], PALE),
        path([tip, at(cone, -1), at(length, -1), at(length, 1), at(cone, 1)], stroke=2.2),
        path([at(cone, -1), at(cone, 1)], stroke=1.8, close=False),
        path([at(ferrule, -1), at(ferrule, 1)], stroke=1.8, close=False),
    ]
    return svg("Edit Gridfinity Part", out)


def baseplate_icon():
    n, t, rim, depth = 2, 0.3, 0.1, 0.22
    scale = 16.5
    p = iso(scale, 32, 32 - scale * (n - t) / 2)
    out = box_faces(p, 0, 0, n, n, 0, t)
    # A socket in every cell: its far walls and its floor, below the plate top.
    sockets = []
    for i in range(n):
        for j in range(n):
            a0, a1, b0, b1 = i + rim, i + 1 - rim, j + rim, j + 1 - rim
            sockets.append(path([p(a0, b0, t - depth), p(a1, b0, t - depth), p(a1, b0, t), p(a0, b0, t)], DARK))
            sockets.append(path([p(a0, b0, t - depth), p(a0, b1, t - depth), p(a0, b1, t), p(a0, b0, t)], DARK))
            sockets.append(path([p(a0, b0, t - depth), p(a1, b0, t - depth), p(a1, b1, t - depth), p(a0, b1, t - depth)], MID))
            sockets.append(path([p(a0, b0, t), p(a1, b0, t), p(a1, b1, t), p(a0, b1, t)], stroke=1.8))
    out += sockets
    out.append(path(silhouette(p, 0, 0, n, n, 0, t), stroke=2.55))
    out.append(path([p(0, n, t), p(n, n, t), p(n, 0, t)], stroke=2.55, close=False))
    out.append(path([p(n, n, t), p(n, n, 0)], stroke=2.55, close=False))
    return svg("Gridfinity baseplate", out)


def rounded(x0, y0, x1, y1, r):
    """A rounded rectangle as an absolute path, since the icon rules allow no <rect>."""
    return (f"M{x0 + r} {y0}L{x1 - r} {y0}A{r} {r} 0 0 1 {x1} {y0 + r}L{x1} {y1 - r}A{r} {r} 0 0 1 {x1 - r} {y1}"
            f"L{x0 + r} {y1}A{r} {r} 0 0 1 {x0} {y1 - r}L{x0} {y0 + r}A{r} {r} 0 0 1 {x0 + r} {y0}Z")


def panel_icon():
    # A docked panel: a title bar and a table of three rows, each with a small bin in front.
    out = [
        f'  <path d="{rounded(6, 9, 58, 55, 4)}" fill="{PALE}"/>',
        f'  <path d="M10 9L54 9A4 4 0 0 1 58 13L58 19L6 19L6 13A4 4 0 0 1 10 9Z" fill="{MID}"/>',
    ]
    for i in range(3):
        y = 25 + i * 10
        out.append(f'  <path d="{rounded(11, y, 18, y + 6, 1)}" fill="{DARK}"/>')
        out.append(path([(23, y + 3), (52, y + 3)], stroke=2.2, close=False))
    out.append(f'  <path d="{rounded(6, 9, 58, 55, 4)}" {STROKE.format(w=2.55)}/>')
    out.append(path([(6, 19), (58, 19)], stroke=2.2, close=False))
    return svg("Gridfinity Parts", out)

if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    (OUT / "bin.svg").write_text(bin_icon())
    (OUT / "baseplate.svg").write_text(baseplate_icon())
    (OUT / "edit.svg").write_text(edit_icon())
    (OUT / "panel.svg").write_text(panel_icon())
    print("wrote", ", ".join(sorted(f.name for f in OUT.glob("*.svg"))))
