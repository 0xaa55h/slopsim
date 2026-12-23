# Stations

Requested 2026-12-23 with two photographs: modern platforms (Brno main station) with and without a
roof, old gravel ones, buffer stops at dead ends, and crosswalks over the tracks.

## Platforms

- Two clicks beside a track, or dragging along it. The platform follows joints, curves and
  branches of up to 400 m. It lies on the side of the first click.
- **Modern:** paved, 550 mm above the rails, yellow line, tactile strips. The roof is the V shape of Brno.
  **Old:** gravel behind concrete blocks, 250 mm above the rails.
- **Width:** by default it fills the room up to the next track, or is 4 m (old: 3 m) where there is none.
  A modern one needs 2.4 m, so tracks 6 m apart. An old one needs 1.2 m and fits between tracks 5 m apart.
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

A trip can end at a platform (`Destination.AtPlatform`): point at it or at the track beside it. The
whole train stops at the end nearest to the mouse or in the middle. A train longer than the
platform stops with its front at the platform's end, and never beyond a signal that stands there.

## Not yet

Passengers, timetables, station names, station buildings, underpasses.
