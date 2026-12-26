# Stations from OpenStreetMap

Requested 2026-12-24: a script for Overpass Turbo, and a demo scene with the main station of Jihlava.

- `tools/osm/*.overpassql` run in Overpass Turbo as they are.
- `tools/osm/import_station.py <place> raw.json out.json` turns the answer into arcs, joints and signals.
- The example `build_scenarios` makes the games in `assets/scenarios` of `tests/data/*.json`, with trains in them.
  See [the menu and the scenarios](2026-12-26-menu-and-scenarios-design.md).
  The data is under ODbL; its source is named in the file.

## How track is made of it

- Only what is joined to the station counts. The workshop's tracks behind the traverser are not.
- Broken lines are smoothed like rails that resist bending, then covered with as few arcs as stay within 5 cm.
- A switch is mapped where its lines meet, but its curve has to begin before that, so it is moved there (R 200 m).
- The game has no slips or crossings. Four tracks at one place become two switches back to back.
- Curves may be tighter than the 190 m a player may lay. Trains go slower there.
- Signals keep their place, kind and direction. Their speeds follow from the switches, as elsewhere in the game.

## Left out

- Heights: tracks that cross on a bridge have no joint, and trains pass through each other there. There are five such
  places in Brno and none in Jihlava.
- The turntable, level crossings, derailers.
- The buildings around: only the trees in their place are felled. They were plain bodies in a demo of the C# version, never a
  part of the game. The data still has their outlines.

## Changed in the game

- Masts are spaced along whole lines. Track in short pieces got one for every piece before.
- `TrackNetwork` reads from plain copies of its tables. Looking for the end of a trip went through all segments for
  every joint, 333 ms for each move of the mouse.
