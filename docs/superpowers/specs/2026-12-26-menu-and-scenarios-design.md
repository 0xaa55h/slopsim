# The main menu, new games and scenarios

Requested 2026-12-26: a main menu like those of Factorio and OpenTTD, with a new game, saved games, ready-made scenarios
and settings; a new game whose tunnels are joined by a line of two tracks; Jihlava with both of its stations, and Brno.

## The menu

- The game begins with it, over the scenario Jihlava. With a file as argument the game plays that at once.
- Esc puts away the tool or the selection first, then closes windows, then opens the menu. The game stands still behind it.
- What was not saved is lost with a new game. The menu says so before.

## Settings

Requested 2026-12-26: volume, quality of the picture, full screen, strength of the jolt, and keys.

- They hold for every game and are kept in `slopsim/settings.json`, beside the folder of saved games. What is missing in
  the file is as usual; a file that cannot be read counts as none.
- Everything is followed at once. The first time that edges are changed the ground is gone for 0.7 s, until the shaders
  are made.
- Quality is two things: smooth edges, and the shadows, which only films have.
- `keys.rs` knows which letter does what. All 26 are in use, so a key that is given to something else is swapped. Digits,
  the space bar, Esc and what is pressed with Ctrl stay as they are.
- Tools go by the letter. The camera and the grid go by the place of the key, as it is not the same on every keyboard.

## A new game

- The player chooses the ground, 4, 6 or 8 km wide, and the catenary of the line: 25 kV, 3 kV or none.
- `Map` is the only thing that knows how large the ground is. Saved games tell it; older ones are 4 km wide.
- The line cannot be undone, but removed like any other track.

## Scenarios

| Scenario | Map | Track | Trains |
|---|---|---|---|
| Jihlava | 4 km | the main station | 14, one arrives |
| Jihlava – obě nádraží | 4 km | the main station, Jihlava město, Staré Hory | 17, three under way |
| Brno | 6 km | Židenice to Horní Heršpice, 115 km of it | 14, five under way |

- `crates/game/tests/scenarios.rs` plays each of them until every train is where it was sent.
- In both new ones trains come towards each other, see below.
- Brno's main and lower station and the yards of Heršpice are one station in the game, as no entry signals part them.
- One platform of Horní Heršpice does not fit beside its track and is left out.

## Trains that come towards each other

Requested 2026-12-26: a train waits before a single track. Two that went towards each other got stuck, as each stood
where the other one wanted to go.

- Before a train gets a route to its next signal, the rest of all trips is played through (`trains/meeting.rs`). It waits
  where it is if another one could not arrive any more because of it, or if it could only get in the way itself.
- It looks for another track first. The window then says "Čeká u S1: naproti jede Vlak 2".
- Two that are to change places with no station between them both stay in their stations, until the player sends one
  elsewhere.
- Shunting, routes set by the player and trains called on are left alone.
- Of 854 random cases with two to five trains in two or three stations, 660 can be solved, as a search through all
  orders tells. Trains solve 649 of them. The rest needs a train to wait that nobody comes towards.
- A train without a trip counts as standing there for good. Who is sent to its track waits at the entry signal, as before.

## Speed

Each change of the track had all of it looked through for every mast, name and platform. `TrackNetwork::segments_near`
finds track by its place instead. That cut a change in Brno from 475 ms to 116 ms. Now it takes 41 ms:

- `OverheadPlans` remembers what it found out about each place for a mast, and forgets only places near a change. The
  order of planning is the same, and so is the result; `golden.rs` compares it.
- The network keeps a table of the ways on from every segment, which names, routes and trains ask for all the time.
- Signals get their names one frame later than their models.
