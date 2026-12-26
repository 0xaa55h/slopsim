# The main menu, new games and scenarios

Requested 2026-12-26: a main menu like those of Factorio and OpenTTD, with a new game, saved games, ready-made scenarios
and settings; a new game whose tunnels are joined by a line of two tracks; Jihlava with both of its stations, and Brno.

## The menu

- The game begins with it, over the scenario Jihlava. With a file as argument the game plays that at once.
- Esc puts away the tool or the selection first, then closes windows, then opens the menu. The game stands still behind it.
- Settings are an empty page until there is something to set.
- What was not saved is lost with a new game. The menu says so before.

## A new game

- The player chooses the ground, 4, 6 or 8 km wide, and the catenary of the line: 25 kV, 3 kV or none.
- `Map` is the only thing that knows how large the ground is. Saved games tell it; older ones are 4 km wide.
- The line cannot be undone, but removed like any other track.

## Scenarios

| Scenario | Map | Track | Trains |
|---|---|---|---|
| Jihlava | 4 km | the main station | 14, one arrives |
| Jihlava – obě nádraží | 4 km | the main station, Jihlava město, Staré Hory | 17, two under way |
| Brno | 6 km | Židenice to Horní Heršpice, 115 km of it | 14, four under way |

- `crates/game/tests/scenarios.rs` plays each of them until every train is where it was sent.
- Trains do not wait for each other before a single track, so none are sent towards each other.
- Brno's main and lower station and the yards of Heršpice are one station in the game, as no entry signals part them.
- One platform of Horní Heršpice does not fit beside its track and is left out.

## Speed

Each change of the track had all of it looked through for every mast, name and platform. `TrackNetwork::segments_near`
finds track by its place instead. A change in Brno took 475 ms and takes 116 ms; most of that is still the catenary, which
is planned anew as a whole.
