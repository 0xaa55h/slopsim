# Draws the textures of tracks into textures/. Run from the project folder: python3 tools/draw_track_textures.py
# All of them repeat without a seam. Needs numpy and Pillow.
import numpy as np
from PIL import Image

PARAMS = ('[remap]\n\nimporter="texture"\ntype="CompressedTexture2D"\n\n[deps]\n\nsource_file="res://textures/{name}.png"\n\n'
          '[params]\n\ncompress/normal_map={normal}\nmipmaps/generate=true\n')

def save(name, colour, normal=False):
    Image.fromarray((np.clip(colour, 0, 1) * 255 + 0.5).astype(np.uint8)).save(f'textures/{name}.png', optimize=True)
    try:
        open(f'textures/{name}.png.import', 'x').write(PARAMS.format(name=name, normal=int(normal)))
    except FileExistsError:
        pass

def noise(random, height, width, rows, columns):
    """Smooth noise from 0 to 1 with so many waves each way."""
    grid = random.random((rows, columns))
    y, x = np.arange(height) * rows / height, np.arange(width) * columns / width
    iy, ix = y.astype(int), x.astype(int)
    fy, fx = y - iy, x - ix
    fy, fx = (fy * fy * (3 - 2 * fy))[:, None], (fx * fx * (3 - 2 * fx))[None]
    at = lambda dy, dx: grid[np.ix_((iy + dy) % rows, (ix + dx) % columns)]
    return (at(0, 0) * (1 - fx) + at(0, 1) * fx) * (1 - fy) + (at(1, 0) * (1 - fx) + at(1, 1) * fx) * fy

def layers(random, height, width, rows, columns, count=4):
    total = sum(noise(random, height, width, rows << i, columns << i) / (1 << i) for i in range(count))
    return total / sum(1 / (1 << i) for i in range(count))

def tint(low, high, amount):
    return np.array(low) + (np.array(high) - np.array(low)) * amount[..., None]

def ballast(size=512, cells=48):
    """Crushed stones: a Voronoi pattern whose cells are tilted, flat faces. Covers 2.2 m, so stones are about 5 cm."""
    random = np.random.default_rng(7)
    jitter = random.random((cells, cells, 2)) * 0.9 + 0.05
    reach = random.random((cells, cells)) * 0.45
    y, x = np.mgrid[0:size, 0:size] * cells / size
    # Bent a little, so that edges are not perfectly straight.
    x = x + (layers(random, size, size, 64, 64, 2) - 0.5) * 0.5
    y = y + (layers(random, size, size, 64, 64, 2) - 0.5) * 0.5
    best, second = np.full((size, size), 9.0), np.full((size, size), 9.0)
    stone, offset = np.zeros((size, size), int), np.zeros((size, size, 2))
    for dy in range(-2, 3):
        for dx in range(-2, 3):
            cy, cx = np.floor(y).astype(int) + dy, np.floor(x).astype(int) + dx
            wy, wx = cy % cells, cx % cells
            ty, tx = cy + jitter[wy, wx, 0] - y, cx + jitter[wy, wx, 1] - x
            away = np.hypot(ty, tx) - reach[wy, wx]
            nearer = away < best
            second = np.where(nearer, best, np.minimum(second, away))
            best = np.where(nearer, away, best)
            stone = np.where(nearer, wy * cells + wx, stone)
            offset = np.where(nearer[..., None], np.dstack([ty, tx]), offset)
    count = cells * cells
    tilt = random.normal(0, 0.42, (count, 2))[stone]
    edge = np.clip((second - best) / 0.30, 0, 1)
    height = random.random(count)[stone] * 0.35 - (offset * tilt).sum(-1) + np.sqrt(edge) * 0.55
    height += layers(random, size, size, 96, 96, 2) * 0.12

    # Grey granite, some stones browner with rust and brake dust, a few light ones.
    kind = random.random(count)[stone]
    shade = random.normal(0, 0.055, count)[stone]
    colour = tint((0.40, 0.385, 0.37), (0.43, 0.36, 0.30), np.clip(random.random(count) * 1.5 - 0.35, 0, 1)[stone])
    colour = np.where((kind > 0.93)[..., None], np.array((0.56, 0.54, 0.51)), colour)
    colour = colour + shade[..., None] + (layers(random, size, size, 128, 128, 2)[..., None] - 0.5) * 0.12
    colour *= (0.34 + 0.66 * np.clip(edge * 1.5, 0, 1))[..., None] * (0.82 + 0.36 * np.clip(height / 1.1, 0, 1))[..., None]
    save('ballast', colour)

    slope = 1.5
    dx = (np.roll(height, -1, 1) - np.roll(height, 1, 1)) * slope
    dy = (np.roll(height, -1, 0) - np.roll(height, 1, 0)) * slope
    normal = np.dstack([-dx, dy, np.ones_like(dx)])
    save('ballast_normal', normal / np.linalg.norm(normal, axis=-1, keepdims=True) * 0.5 + 0.5, normal=True)

def concrete(size=256):
    """Weathered concrete: cloudy, with streaks of rust and small holes."""
    random = np.random.default_rng(11)
    clouds, fine = layers(random, size, size, 4, 4), layers(random, size, size, 64, 64, 2)
    colour = tint((0.50, 0.49, 0.46), (0.68, 0.67, 0.64), clouds * 0.75 + fine * 0.25)
    stain = np.clip(layers(random, size, size, 3, 6) * 2.6 - 1.35, 0, 1) * 0.35
    colour = colour * (1 - stain[..., None]) + np.array((0.42, 0.33, 0.25)) * stain[..., None]
    holes = random.random((size, size)) > 0.994
    holes |= np.roll(holes, 1, 0) & (random.random((size, size)) > 0.5)
    save('concrete', colour * np.where(holes, 0.62, 1)[..., None] + random.normal(0, 0.012, (size, size, 1)))

def wood(width=512, height=128):
    """Tarred oak, its grain along the picture's width: long fibres, cracks and bleached spots."""
    random = np.random.default_rng(5)
    grain = layers(random, height, width, 32, 3, 3)
    colour = tint((0.17, 0.125, 0.095), (0.40, 0.325, 0.26), np.clip(grain * 1.7 - 0.35, 0, 1))
    bleached = np.clip(layers(random, height, width, 3, 4) * 2.2 - 0.9, 0, 1) * 0.45
    colour = colour * (1 - bleached[..., None]) + tint((0.36, 0.32, 0.28), (0.50, 0.46, 0.41), grain) * bleached[..., None]
    drift = (layers(random, height, width, 2, 5) - 0.5) * 14
    rows = np.arange(height)[:, None]
    for _ in range(16):
        at, start, length = random.random() * height, random.random() * width, (0.15 + random.random() * 0.4) * width
        along = (np.arange(width)[None] - start) % width / length
        depth = np.where(along < 1, np.sin(np.pi * np.clip(along, 0, 1)), 0)
        away = np.abs((rows + drift - at + height / 2) % height - height / 2)
        colour *= 1 - (np.clip(1.5 * depth + 0.4 - away, 0, 1) * (depth > 0) * 0.7)[..., None]
    save('sleeper_wood', colour + random.normal(0, 0.010, (height, width, 1)))

def rust(size=128):
    """The sides of a rail: brown rust, darker where grease and dust have stuck."""
    random = np.random.default_rng(3)
    spots, clouds = layers(random, size, size, 24, 24, 3), layers(random, size, size, 3, 3, 3)
    colour = tint((0.21, 0.135, 0.10), (0.46, 0.28, 0.18), np.clip(spots * 0.7 + clouds * 0.9 - 0.3, 0, 1))
    save('rust', colour + random.normal(0, 0.012, (size, size, 1)))

ballast()
concrete()
wood()
rust()
