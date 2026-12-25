"""Draws assets/icons/cd_logo_striped.png: the logo of České dráhy across the stripes of the Vectron livery,
blue where it crosses white and white where it crosses blue. The outlines are traced from a photograph
of 384 022 (File:20251107 ČD 384 022 StMuUH side view.jpg, Wikimedia Commons), in metres along the side
and above the rail top. Run from the project folder: python tools/draw_vectron_logo.py"""

import numpy as np
from PIL import Image, ImageDraw

BLUE, WHITE = (0x2A, 0x3F, 0x7D), (0xE4, 0xE6, 0xE9)
LEFT, RIGHT, BOTTOM, TOP = 2.58, 5.14, 1.43, 3.07
PIXELS, FINER = 400, 4
# The white lines between the blue stripes.
FIRST_LINE, PITCH, LINE = 2.955, 0.1415, 0.047

# Points of the enlarged photograph; a list inside is a smooth curve through its points.
CARON = [(278, 412), [(561, 412), (545, 450), (522, 470), (490, 478)], (266, 478)]
OUTER = [
    (533, 512), [(330, 512), (270, 528), (215, 575), (170, 650), (149, 730), (145, 800), (153, 855), (177, 903), (208, 934), (248, 950)],
    [(830, 950), (882, 927), (925, 870), (960, 790), (984, 690), (990, 590), (975, 510), (940, 455), (890, 424), (830, 412)],
    (592, 412), (515, 772), (582, 772), (643, 478),
    [(840, 478), (893, 497), (920, 540), (925, 610), (907, 700), (873, 790), (835, 850), (793, 886), (740, 897)],
    [(300, 897), (250, 876), (217, 830), (208, 775), (218, 700), (250, 632), (300, 591), (360, 577)], (518, 577),
]
INNER = [
    (662, 502), [(828, 502), (870, 515), (893, 550), (897, 605), (883, 680), (857, 755), (822, 827), (790, 860), (750, 870)],
    [(300, 870), (257, 850), (236, 800), (238, 740), (257, 680), (290, 632), (328, 608), (370, 600)], (513, 600), (500, 664),
    [(380, 664), (342, 672), (318, 700), (303, 740), (297, 778), (302, 800), (322, 808)],
    [(745, 808), (785, 796), (808, 765), (825, 700), (836, 640), (838, 600), (832, 575), (812, 565)], (712, 565), (670, 772), (606, 772),
]


def smooth(points, pieces=12):
    """Catmull-Rom through the points."""
    p = [np.array(q, float) for q in [points[0], *points, points[-1]]]
    out = []
    for i in range(1, len(p) - 2):
        for t in np.linspace(0, 1, pieces, endpoint=False):
            a, b, c, d = p[i - 1], p[i], p[i + 1], p[i + 2]
            out.append(0.5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t**2 + (3 * b - a - 3 * c + d) * t**3))
    return [*out, p[-1]]


def outline(shape):
    scale = PIXELS * FINER
    for part in shape:
        for x, y in smooth(part) if isinstance(part, list) else [part]:
            along, height = 3.0 + (x - 280) / 333.9, 3.0 - (y - 431) / 333.9
            yield (along - LEFT) * scale, (TOP - height) * scale


size = round((RIGHT - LEFT) * PIXELS), round((TOP - BOTTOM) * PIXELS)
mask = Image.new("L", (size[0] * FINER, size[1] * FINER))
draw = ImageDraw.Draw(mask)
for shape in (CARON, OUTER, INNER):
    draw.polygon(list(outline(shape)), fill=255)

height = TOP - (np.arange(size[1] * FINER) + 0.5) / (PIXELS * FINER)
below = (FIRST_LINE - height) % PITCH
is_line = (height < FIRST_LINE) & (below < LINE)
rows = np.where(is_line[:, None], BLUE, WHITE).astype(np.uint8)
picture = Image.fromarray(np.repeat(rows[:, None, :], size[0] * FINER, axis=1), "RGB").resize(size, Image.LANCZOS)
picture.putalpha(mask.resize(size, Image.LANCZOS))
picture.save("assets/icons/cd_logo_striped.png")
print(size)
