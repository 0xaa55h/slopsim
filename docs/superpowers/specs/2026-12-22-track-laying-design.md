# Track laying rework and map tunnels

Requested 2026-12-22: laying should feel like Transport Fever 2, above all laying
parallel to other track; every map has two double-track tunnels to connect to.

## Laying

- **Parallel guides.** Beside existing track the cursor snaps to a line at the chosen
  spacing. A track between two points on that line follows the neighbour exactly:
  arcs become concentric arcs. A track coming from elsewhere bends smoothly onto it.
- **Several tracks at once**, 1 to 6, at the chosen spacing. R picks the side. The
  extra tracks join ones already ending there, so a bundle can be continued.
- **Direction snapping.** A free straight snaps parallel or square to nearby track.
- **Drag** from start to end works as well as two clicks.
- Ctrl switches snapping off. Hints follow the cursor.
- Of the track end, track and guide in reach, the nearest wins; ends are favoured.

## Tunnels

- Two portals on opposite edges, west and east or north and south, chosen with their
  place along the edge by the map seed.
- The portal is a rounded concrete tube, cut at a slant, in a smooth hill (since 2026-12-24). Lamps inside.
- Two tracks each, 5 m apart. They cannot be removed or undone, but can be refitted.
- No track through the hill. H moves the camera from tunnel to tunnel.

## Crossovers

- V, then one click between two parallel tracks (3.5 to 15 m apart) builds both switches
  and the curve between them, centred on the mouse. R picks the other diagonal.
- The chosen speed (40, 60 or 80 km/h) sets the radius, beside bends too.
- It takes over the tracks' equipment, and wiring only where both have it.
- Not possible across another switch or crossover, so there are no scissors crossovers.

## Taking masts away

Requested 2026-12-23. The remove tool (X) also takes single masts and whole gantries of the catenary.

- Masts are planned, not stored. The network stores where the player wants none (`bare_spots`), and the
  planner leaves out a mast that stands within 8 m along the track. The wire goes on over the gap.
- They are picked by where they are seen on the screen, after trains and signals and before track.
- Undo puts them back, and so does refitting the track (P). Removing the track forgets them.
