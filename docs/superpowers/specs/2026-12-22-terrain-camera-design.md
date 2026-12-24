# Terrain and camera design

Status: approved 2026-12-22

## Intent

slopsim is a train station building game. This is its base: flat,
tile-textured ground in the spirit of OpenTTD, and a 2.5D-style camera moved
with WASD.

Tracks will later support circular curves. Tiles are therefore only ground data
and an optional snapping aid; world positions stay continuous.

## Approaches

1. **Flat plane + shader (picked).** A data texture holds each tile's ground
   type. One draw call, cheap tile changes. Hills would need a new mesh, but the
   tile data would survive.
2. **GridMap.** Built in and paintable, but heavier and biased towards cells.
3. **Chunked generated mesh.** Best for hills; unneeded code while flat.

## Design

- **Scale:** 1 unit = 1 m, tile = 4 m, map = 1024x1024 tiles (4 km), centred on origin.
- **Ground:** all grass since the players asked for it; dirt and rock can still be set tile by tile. Pixel-style placeholder
  textures. Individual tile edges are not visible: patches blend into organic
  borders and shading varies smoothly. Grid lines are off by default, G toggles.
- **Tile API:** get/set tile type, world to tile, tile to world, optional snap.
  Nothing forces snapping.
- **Camera:** orthographic, tilted 30 degrees down. Smooth WASD panning relative
  to the view, faster when zoomed out. Scroll zooms, Q/E rotates 90 degrees.
  The focus point stops at the map edge.
- **Code:** C#, one main scene with `Terrain` and `CameraRig`.

## Non-goals

Tracks, building, hills, saving.

## Verification

Build, run, take a screenshot, and test tile conversion and camera limits.

## Left to the builder

Texture look, noise settings, speeds, zoom range and test setup.

## Vegetation

Added 2026-12-24. Hills stay out for now.

- Spruces, oaks, birches and bushes grow by themselves, in woods and scattered, from the map's seed (`Vegetation`).
- None grow within reach of track, platforms, buildings, crosswalks and tunnels; tall ones keep further
  away. They come back when the thing is removed. Those that grew by themselves are not saved.
- **Planting** (Y): one at a time, or all within 10, 25 or 50 m; dragging works as a brush. Spruce, oak, birch, bush or
  a mixture; R takes another look. Planted ones may stand nearer to things, as near as their leaves allow.
- **Felling** is part of Remove (X), with the same circles. Dragging fells only trees, never track.
- A stroke undoes in one step. A game keeps the planted ones, and the cells of the wild ones that were felled.
- Grass is part of the ground and cannot be planted.
- Grass tufts are drawn only near the camera. Seen from high above, trees have fewer faces.

## What films leave out

Added 2026-12-24, when films stuttered: cab and chase took 17 to 20 ms of the graphics card for a picture, now 6 to 8.
`tests/FilmBenchmark.tscn` measures every shot; `-- parts` tells what each part of the picture costs.

- `Detail` leaves out sleepers and balises from 280 m on and shows plain bars for lattice masts from 260 m on. Beside the
  track, where the lens is long, all of it reaches three times as far.
- Trees are simple beyond 60 m, have no shadow beyond 180 m, and bushes end at 500 m, measured from their 256 m square.
- Track, wires and grass cast no shadow. The sun has two shadow maps instead of four.
- Long segments are divided into rows of up to 150 m.

## Detail in the view from above

Added 2026-12-24, when Jihlava ran at 13 fps zoomed out: 7800 draw calls, five and more for every short piece of track.
`tests/JihlavaBenchmark.tscn` measures it, and planning a trip; now it is over 100 fps.

- `SquareModels` draws all track, and all catenary, of a 120 m square as one model.
- Zoomed out to a view 312 m high, lattice masts become plain bars; from 336 m on sleepers become a pale strip, and
  lettering on vehicles is left out.

## Shaking ground in the film view

Fixed 2026-12-23. The ground was two triangles 4 km long and straight ballast was two as long as the track.
Texture coordinates are not exact enough on those, so the texture jumped by up to 6 cm between frames.
The ground is now made of 64 m pieces and straight track of pieces up to 20 m.
