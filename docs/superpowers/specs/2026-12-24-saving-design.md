# Saved games and time

Requested 2026-12-24.

## Time

- Space pauses; 1, 2 and 3 set 1, 3 and 10 times the real speed, as do the buttons in the bar.
- Building works while paused. Sounds stop with a pause.
- In the film view the numbers still choose the shot, and Space pauses.

## Saving

- The disk button opens the window of saved games: write a name and save, load, or delete (asks once more).
  Ctrl+S saves over the game last saved or loaded.
- A game holds the map seed, view, track, signals, stations, planted and felled trees, set routes, and trains with their speed, trip and
  statistics. A moving train goes on as if nothing had happened. Undo starts afresh after loading.
- One JSON file with a version number per game in the folder `slopsim/saves` where the system keeps
  such data, on Linux `~/.local/share`. A file is written beside the old one and then
  takes its place, so a failure cannot spoil a good one.
- A file is checked whole before anything of the current game is touched. Broken files, and ones from a later
  version, are refused with a message.
- Code: `crates/sim/src/saves`; the network, interlocking and fleet each write and read their own part.

## Not yet

Saving by itself at intervals, and a question before a game that was not saved is replaced.
