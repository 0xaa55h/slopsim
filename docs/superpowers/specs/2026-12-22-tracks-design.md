# Tracks design

Status: approved 2026-12-22

## Intent

Free-form, curved railway track the player lays on the flat ground, stored as a
real network so signals, routes, blocks and trains can be built on it later.

## Approaches

1. **Own network of joints and segments (picked).** Each segment is an exact
   straight or circular arc; meshes are generated from it. More code up front.
2. **Godot `Path3D`.** Less code, but only approximates circles and knows
   nothing about connections.
3. **Ready-made pieces.** Simple, but fixed radii and angles.

## Design

- **Laying:** T starts track mode. Click start, click end, keep chaining;
  right-click stops. A free first piece is straight, later ones curve from the
  last. A live preview shows length and radius, red when invalid.
- **Curves:** minimum radius 190 m.
- **Joining:** starting or ending in the middle of a track creates a switch.
  Ending on an open track end connects smoothly.
- **Equipment, per segment, freely mixed:** catenary (none, 3 kV DC, 25 kV AC),
  ETCS balises, concrete or wooden sleepers, ballast or slab.
  Chosen in a panel before laying, or painted onto existing track.
- **Editing:** delete segments, Ctrl+Z undo, Shift snaps to tiles.
- **Network:** knows connections, which ways a switch can be travelled, and
  positions as segment + metres along.
- **Models:** simple generated shapes.

## Non-goals

Crossings without a switch (refused), bridges, trains, saving, signals (next step).

## Builder's calls

- A joint has two sides. Trains pass from one side to the other. At most one
  switch per joint: three segments, two on a side.
- Other tracks must be 3.5 m away, except near a joint the new track shares.
- A new track is refused if it leaves the map.
- Network state is immutable, so undo keeps old states.

## Catenary supports (2026-12-22)

- Where no electrified track goes on, the wire starts and ends at a pole at the track's end.
- Tracks with no room for a pole beside them hang from a beam between poles outside the group.

Changed 2026-12-23 after photographs from the player:

- Masts are steel lattice with slanting arms. Where a wire ends, the mast has wheels and concrete
  weights that keep it taut.
- Three or more electrified tracks at most 8 m apart share one row of lattice gantries. Beams over 32 m get masts
  in between. `OverheadPlanner` plans all tracks at once; only what changed is rebuilt.
- Signals can hang from masts and gantries. A mast always stands where such a signal is, on
  its right-hand side; if there is no room or both directions have one, it is a gantry.
- Changed 2026-12-24: masts are spaced along whole lines, over joints and straight on at switches, however short the
  pieces of track are. They stand up to about 60 m apart, closer in curves. The longest lines go first and the others
  only fill the gaps their gantries leave.

## Performance rules (2026-12-22)

- The game runs in low processor mode: a frame is drawn only when something changed. Code in
  `_Process` must not write to nodes or materials unless the value really differs.
- An edit rebuilds only the changed track, and catenary near it.
- `tests/Benchmark.tscn` measures a large station. Run it alone.

## Closer look at track (2026-12-24)

- `TrackModel` builds a segment: rails with foot, web and a polished head, concrete sleepers with clips or wooden ones with
  steel plates. Textures (512 pixels, seamless) come from `tools/draw_track_textures.py`; only ballast has a normal map.
- Ballast runs out in a 0.7 m slope at both ends of every segment. Where track goes on, the slope is hidden under the next
  bed, so a segment need not know whether it is the last. Slabs and rails are closed upright.

## Neutral sections (2026-12-24)

- 3 kV and 25 kV cannot be joined. The game refuses and asks for a neutral section, it does not insert one by itself.
- "Neutrální" in the refit tool puts about 100 m into a track; the least is 60 m (our own estimate, not from D1). No switch,
  platform or main signal may be inside, and none of the signals within 60 m before it, so that trains can gain speed.
- Changing the voltage changes everything up to the next neutral sections, past signals. `Electrification` plans both.
- Insulators in the wire show where a section ends.
- `ElectricSigns` puts up the blue signs of D1 article 396 by itself, for both directions. They hang between the two
  wires above the middle of the track, 0.56 m from corner to corner (smaller and off the masts as the player asked):
  prepare to lower (400, 600 or 800 m ahead by line speed, left out where the track before is shorter), lower, raise with the
  system that starts, and no wire (straight, left, right or all) before switches and where a wire ends. A wire missing only
  on a branch gets no announcement ahead.
