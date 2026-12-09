# /// script
# dependencies = ["pillow"]
# ///
"""Render frame 1 of the crab.rs pixel crab as a 1024x1024 macOS-style icon.

Usage: uv run scripts/render_crab_icon.py src/gui/crab.rs assets/icon.png
"""
import re, sys
from PIL import Image, ImageDraw

source = open(sys.argv[1]).read()
frame = source.split("0%, 49% {")[1].split("}")[0]
pixels = re.findall(r"(\d+)(?:px)? (\d+)(?:px)? (#[0-9A-Fa-f]+)", frame)

size = 1024
icon = Image.new("RGBA", (size, size), (0, 0, 0, 0))
draw = ImageDraw.Draw(icon)
# Apple's icon grid: 824px rounded square inside the 1024 canvas.
inset = 100
draw.rounded_rectangle((inset, inset, size - inset, size - inset), radius=185, fill="#FAF8F3")

cell = 52  # 12 x 52 = 624 wide, 10 x 52 = 520 tall
left = (size - 12 * cell) // 2
top = (size - 10 * cell) // 2
for x, y, color in pixels:
    x0, y0 = left + int(x) * cell, top + int(y) * cell
    draw.rectangle((x0, y0, x0 + cell - 1, y0 + cell - 1), fill=color)

icon.save(sys.argv[2], optimize=True)
print(len(pixels), "pixels")
