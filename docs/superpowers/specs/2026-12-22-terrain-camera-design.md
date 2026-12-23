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

## Shaking ground in the film view

Fixed 2026-12-23. The ground was two triangles 4 km long and straight ballast was two as long as the track.
Texture coordinates are not exact enough on those, so the texture jumped by up to 6 cm between frames.
The ground is now made of 64 m pieces and straight track of pieces up to 20 m.
