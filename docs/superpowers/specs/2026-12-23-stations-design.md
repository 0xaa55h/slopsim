# Stations

Requested 2026-12-23 with two photographs: modern platforms (Brno main station) with and without a
roof, old gravel ones, buffer stops at dead ends, and crosswalks over the tracks.

## Platforms

- Two clicks beside a track, or dragging along it. The platform follows joints, curves and
  branches. There is no greatest length (it was 400 m until 2026-12-25). It lies on the side of the first click.
- **Modern:** paved, 550 mm above the rails, yellow line, tactile strips. The roof is the V shape of Brno.
  **Old:** gravel behind concrete blocks, 250 mm above the rails.
- **Width:** by default it fills the room up to the next track, or is 4 m (old: 3 m) where there is none.
  A modern one needs 2.4 m, so tracks 6 m apart. An old one needs 1.2 m and fits between tracks 5 m apart.
- **Between two tracks** (since 2026-12-24) it always reaches both, whatever width was chosen, and gets wider or
  narrower with the room between them. There is an edge wherever a track runs beside it and a railing elsewhere.
  That is worked out from the track there is, so laying a second track along the back of a platform takes the
  railing away. New track snaps to the right distance there.
- The edge is 1.67 m from the centre of the track, more in curves.
- It keeps its own copy of the track's shape, so it stays when the track is divided or removed.
  No new track may lead through it.
- Masts of the catenary move to the other side where they can. Signals stand on top of platforms.

## Crosswalks

- Two clicks, before the tracks and behind them. Always square to the track nearest to the first click.
- Platforms on the way sink to the level of the rails there, with ramps of 1 : 8.
- Not over switches.

## Buffer stops

- Appear by themselves wherever track ends, except where it leaves the map, and go when track is
  joined on. Old ones, of timber, on wooden sleepers.
- They take the last 3 m. Trains stop 5 m before the end; none can be put closer than the buffers.

## Trains at platforms

A trip can end at a platform (`Destination::at_platform`): point at it or at the track beside it. The
whole train stops at the end nearest to the mouse or in the middle. A train longer than the
platform stops with its front at the platform's end, and never beyond a signal that stands there.

## Buildings and names

Added 2026-12-24.

- **Buildings** (I): country station, town station, modern hall and signal box. One click behind a platform puts it right
  at the platform's back, level with it, and opens the railing in front. Beside track alone it keeps clear of the
  track and faces it. R turns it. No track, mast or crosswalk may go through it.
- **Names:** whatever stands within 250 m belongs to one station, which gets a name by itself and numbers its own
  platforms. The name is on the signs of the platforms, on the buildings and in trips.
- Click a platform or a building, without a tool, to rename the station or remove that thing. A station
  vanishes with the last thing in it.

## Not yet

Passengers, timetables, underpasses.
