"""Compose docs/store/dashboard-*.png into one shareable overview image.

Run from the repo root after regenerating the store shots:
    python tools/make-overview.py            # -> docs/store/overview.png
Needs Pillow (pip install pillow). Uses the UI's own Inter font.
"""
import sys
from PIL import Image, ImageDraw, ImageFont

OUT = sys.argv[1] if len(sys.argv) > 1 else 'docs/store/overview.png'
SHOTS = [
    ('dashboard-move', 'Grab the world', 'pull the world around you · nudge the offset · recenter behaviour'),
    ('dashboard-turn', 'Turn', 'snap and smooth turn · turn by hand · cable counter'),
    ('dashboard-floor', 'Fix floor', 'lay a controller down · undo puts your room setup back'),
    ('dashboard-autoturn', 'Auto-turn', 'walk up to a wall and the world turns · untwists the cable'),
    ('dashboard-profiles', 'Profiles', 'saved offsets · brought over from OpenVR Advanced Settings'),
]
TW, TH = 1152, 648
PAD, GAP, CAP, HEAD = 64, 40, 96, 210
BG, FG, MUTED = (0, 0, 0), (242, 242, 244), (156, 156, 166)
ROSE, EDGE = (232, 143, 162), (37, 37, 41)


def font(weight, size):
    return ImageFont.truetype(f'crates/rsp-app/fonts/Inter-{weight}.ttf', size)


rows = (len(SHOTS) + 1) // 2
w = PAD * 2 + TW * 2 + GAP
h = HEAD + rows * (TH + CAP) + (rows - 1) * GAP + PAD
img = Image.new('RGB', (w, h), BG)
d = ImageDraw.Draw(img)
d.text((PAD, 56), 'RSPlayspace', font=font('Medium', 76), fill=FG)
d.rounded_rectangle((PAD + 2, 150, PAD + 66, 156), 3, fill=ROSE)
d.text((w - PAD, 92), 'Move, turn and level your SteamVR playspace · written in Rust', font=font('Regular', 34), fill=MUTED, anchor='ra')
for i, (name, title, desc) in enumerate(SHOTS):
    # An odd last tile is centred.
    last_alone = i == len(SHOTS) - 1 and len(SHOTS) % 2 == 1
    x = PAD + (TW + GAP) // 2 if last_alone else PAD + (i % 2) * (TW + GAP)
    y = HEAD + (i // 2) * (TH + CAP + GAP)
    tile = Image.open(f'docs/store/{name}.png').convert('RGB').resize((TW, TH), Image.LANCZOS)
    mask = Image.new('L', (TW, TH), 0)
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, TW - 1, TH - 1), 22, fill=255)
    img.paste(tile, (x, y), mask)
    d.rounded_rectangle((x, y, x + TW - 1, y + TH - 1), 22, outline=EDGE, width=2)
    d.text((x + 4, y + TH + 22), title, font=font('Medium', 36), fill=FG)
    d.text((x + 4, y + TH + 66), desc, font=font('Regular', 24), fill=MUTED)
img.save(OUT, optimize=True)
print(OUT, img.size)
