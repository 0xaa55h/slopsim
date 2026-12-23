# Terrain and Camera Implementation Plan

> **For agentic workers:** implemented natively in one session (superpowers:executing-plans).

**Goal:** Flat tile-textured ground and a WASD 2.5D camera.

**Architecture:** `TileGrid` holds tile data and coordinate maths. `Terrain`
mirrors it into an R8 data texture read by a ground shader on one plane.
`CameraRig` sits on the focus point and carries an orthographic camera.

**Tech Stack:** Godot 4.8 mono, C#, no extra packages.

**Spec:** docs/superpowers/specs/2026-12-22-terrain-camera-design.md

## Global Constraints

- 1 unit = 1 m, tile = 4 m, map = 256x256 tiles centred on origin
- Orthographic camera, 30 degree down tilt
- Continuous world positions; snapping is optional
- Project is not a git repo, so there are no commit steps

## Review Focus

- Negative world coordinates must floor, not truncate (Task 1)
- Points on or past the map edge are outside, never wrapped (Task 1)
- Panning into an edge stops there and does not accumulate (Task 3)
- Zoom limits hold after many scroll steps (Task 3)
- W moves up the screen after rotating the view (Task 3)

### Task 1: Tile data
Files: `slopsim.csproj`, `slopsim.sln`, `src/TileGrid.cs`, `tests/TestRunner.cs`, `tests/TestRunner.tscn`
Produces: `GroundType { Grass, Dirt, Rock }`; `TileGrid.WorldToTile(Vector3) -> Vector2I`,
`TileToWorld(Vector2I) -> Vector3` (tile centre), `SnapToTile(Vector3) -> Vector3`,
`IsInside(Vector2I) -> bool`, `GetTile(Vector2I)`, `SetTile(Vector2I, GroundType)`
- [ ] Tests: origin is tile (128,128); (-0.1,0,-0.1) is (127,127); round trips; x=512 is outside
- [ ] Implement; tests pass

### Task 2: Ground rendering
Files: `src/Terrain.cs`, `shaders/ground.gdshader`, `textures/{grass,dirt,rock}.png`, `scenes/Main.tscn`
Produces: `Terrain.Grid`, `Terrain.SetTile(Vector2I, GroundType)`, `Terrain.GridVisible`
- [ ] Tests: same seed gives same map; all three ground types appear; G toggles grid
- [ ] Implement; tests pass

### Task 3: Camera
Files: `src/CameraRig.cs`, `scenes/Main.tscn`, `project.godot` (main scene)
Produces: `Pan(Vector2, float)`, `ZoomBy(int)`, `RotateQuarter(int)`, `TargetFocus`, `TargetSize`
- [ ] Tests: Review Focus camera lines, plus real W key input moves the focus
- [ ] Implement; tests pass

### Task 4: Verify
- [ ] `dotnet build` has no errors or warnings
- [ ] Test scene exits 0
- [ ] Rendered frames show tiles, patches and grid
