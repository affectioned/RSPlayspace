"""RSPlayspace's mark: you, standing in your playspace, turning it. Solid,
filled shapes in the style of SteamVR's own dashboard icons (our own
drawing). Writes every logo file from one set of measurements:

    python tools/make-icon.py

- docs/brand/rsplayspace-logo.svg      tile, 1024
- docs/brand/rsplayspace-logo-1024.png
- crates/rsp-app/assets/icon.png       tile, 256 (SteamVR tab + app list)
- crates/rsp-app/icons/brand.svg       white mark, tinted at runtime
Then run make-headset-icon.py for the Steam Frame build's icon.
"""
import math
import os
from PIL import Image, ImageDraw

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PINK = "#E88FA2"
BG = "#0B0B0D"
EDGE = "#2A2A2F"

# Geometry in 0..1 of the tile.
RING = (0.17, 0.60, 0.83, 0.86)          # floor ring's bounding box
BACK = (195, 345, 4, 0.45, 0.038)        # dashed back half: from, to, dashes, gap, width
FRONT = (15, 165, 0.045)                 # solid front half: from, to, width
HEAD_R, BODY_W, BODY_H, NECK = 0.075, 0.20, 0.24, 0.025
GAP = 0.028                              # dark gap around the person
ARROW = 0.085                            # arrow head size


def ring_center():
    x0, y0, x1, y1 = RING
    return (x0 + x1) / 2, (y0 + y1) / 2, (x1 - x0) / 2, (y1 - y0) / 2


def person_boxes(grow=0.0):
    cx, cy, _, _ = ring_center()
    top = cy + 0.01 - (2 * HEAD_R + NECK + BODY_H) - grow
    r = HEAD_R + grow
    head = (cx - r, top, cx + r, top + 2 * r)
    y0 = top + 2 * r + NECK - 2 * grow
    body = (cx - BODY_W / 2 - grow, y0, cx + BODY_W / 2 + grow, y0 + BODY_H + grow)
    return head, body, 0.07 + grow


def arrow_points():
    cx, cy, rx, ry = ring_center()
    a = math.radians(FRONT[0])
    tip = (cx + rx * math.cos(a) + 0.015, cy + ry * math.sin(a) - 0.045)
    ang = math.radians(-75)
    p1 = (tip[0] + ARROW * math.cos(ang + 2.6), tip[1] + ARROW * math.sin(ang + 2.6))
    p2 = (tip[0] + ARROW * math.cos(ang - 2.6), tip[1] + ARROW * math.sin(ang - 2.6))
    return [tip, p1, p2]


def back_dashes():
    a0, a1, segs, gap, _ = BACK
    step = (a1 - a0) / segs
    return [(a0 + k * step + step * gap / 2, a0 + k * step + step * (1 - gap / 2)) for k in range(segs)]


# ---- PNG (Pillow, supersampled) ----
def png(size, tile=True, color=PINK, bg=BG):
    S = 8
    n = size * S
    X = lambda v: v * n
    im = Image.new("RGBA", (n, n), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    if tile:
        d.rounded_rectangle((X(8 / 1024), X(8 / 1024), X(1016 / 1024), X(1016 / 1024)), radius=X(232 / 1024), fill=bg, outline=EDGE, width=max(1, int(X(3 / 1024))))
    box = [X(v) for v in RING]
    for a, b in back_dashes():
        d.arc(box, a, b, fill=color, width=int(X(BACK[4])))
    head, body, rad = person_boxes(GAP)
    knock = bg if tile else (0, 0, 0, 0)
    d.ellipse([X(v) for v in head], fill=knock)
    d.rounded_rectangle([X(v) for v in body], radius=X(rad), fill=knock)
    head, body, rad = person_boxes()
    d.ellipse([X(v) for v in head], fill=color)
    d.rounded_rectangle([X(v) for v in body], radius=X(rad), fill=color)
    d.arc(box, FRONT[0], FRONT[1], fill=color, width=int(X(FRONT[2])))
    d.polygon([(X(x), X(y)) for x, y in arrow_points()], fill=color)
    return im.resize((size, size), Image.LANCZOS)


# ---- SVG ----
def svg(scale, tile=True, color=PINK):
    s = lambda v: f"{v * scale:.1f}"
    cx, cy, rx, ry = ring_center()

    def arc(a0, a1, w, extra=""):
        p0 = (cx + rx * math.cos(math.radians(a0)), cy + ry * math.sin(math.radians(a0)))
        p1 = (cx + rx * math.cos(math.radians(a1)), cy + ry * math.sin(math.radians(a1)))
        big = 1 if (a1 - a0) > 180 else 0
        return (f'<path d="M{s(p0[0])} {s(p0[1])} A{s(rx)} {s(ry)} 0 {big} 1 {s(p1[0])} {s(p1[1])}" '
                f'fill="none" stroke="{color}" stroke-width="{s(w)}"{extra}/>')

    def person(grow, fill, extra=""):
        head, body, rad = person_boxes(grow)
        hc = ((head[0] + head[2]) / 2, (head[1] + head[3]) / 2)
        return (f'<circle cx="{s(hc[0])}" cy="{s(hc[1])}" r="{s((head[2] - head[0]) / 2)}" fill="{fill}"{extra}/>'
                f'<rect x="{s(body[0])}" y="{s(body[1])}" width="{s(body[2] - body[0])}" height="{s(body[3] - body[1])}" rx="{s(rad)}" fill="{fill}"{extra}/>')

    # The tile keeps its margins; the bare mark is cropped to its shapes
    # so it fills the space it's drawn in (the app's header).
    view = f"0 0 {s(1)} {s(1)}" if tile else f"{s(0.11)} {s(0.15)} {s(0.80)} {s(0.80)}"
    parts = [f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{view}">']
    if tile:
        parts.append(f'<rect x="{s(8/1024)}" y="{s(8/1024)}" width="{s(1008/1024)}" height="{s(1008/1024)}" rx="{s(232/1024)}" fill="{BG}"/>')
        parts.append(f'<rect x="{s(9.5/1024)}" y="{s(9.5/1024)}" width="{s(1005/1024)}" height="{s(1005/1024)}" rx="{s(230.5/1024)}" fill="none" stroke="{EDGE}" stroke-width="{s(3/1024)}"/>')
        back = "".join(arc(a, b, BACK[4]) for a, b in back_dashes())
        parts.append(back + person(GAP, BG) + person(0.0, color))
    else:
        # No background to paint the gap with: mask the back dashes instead.
        parts.append('<mask id="gap"><rect width="100%" height="100%" fill="#fff"/>' + person(GAP, "#000") + "</mask>")
        parts.append('<g mask="url(#gap)">' + "".join(arc(a, b, BACK[4]) for a, b in back_dashes()) + "</g>")
        parts.append(person(0.0, color))
    parts.append(arc(FRONT[0], FRONT[1], FRONT[2]))
    pts = " ".join(f"{s(x)},{s(y)}" for x, y in arrow_points())
    parts.append(f'<polygon points="{pts}" fill="{color}"/>')
    parts.append("</svg>")
    return "\n  ".join(parts[:-1]) + "\n" + parts[-1] + "\n"


def main():
    p = lambda *a: os.path.join(ROOT, *a)
    with open(p("docs", "brand", "rsplayspace-logo.svg"), "w", encoding="utf-8", newline="\n") as f:
        f.write(svg(1024))
    with open(p("crates", "rsp-app", "icons", "brand.svg"), "w", encoding="utf-8", newline="\n") as f:
        f.write("<!-- RSPlayspace mark: you, standing in your playspace and turning it. White; tinted at runtime. Made by tools/make-icon.py. -->\n" + svg(48, tile=False, color="#FFFFFF"))
    png(1024).save(p("docs", "brand", "rsplayspace-logo-1024.png"), optimize=True)
    png(256).save(p("crates", "rsp-app", "assets", "icon.png"), optimize=True)
    print("wrote the logo files")


if __name__ == "__main__":
    main()
