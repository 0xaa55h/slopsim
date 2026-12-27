# Reference data

What the first version of the game, written in C#, computed on 2026-12-24. The game is compared with this.
Only `jihlava_running.json` and `jihlava_drive.json` are of the Rust version, since trains brake by what they are made of and stop
10 m before main signals, and since vehicles too close to a switch are in the way of its other leg. Before they were replaced, that version was run with the numbers of the C# one: trains were at most 0.75 m
and 0.28 m/s off, stopped at the same places, and all signals showed the same in every row.

## Files

- `jihlava_start.json`: the station of Jihlava as a saved game, before any time has passed.
- `jihlava_running.json`: the same game after 60 s with trains under way. It goes on exactly as `jihlava_drive.json` does from row 60.
- `jihlava_drive.json`: five trains sent at once. One row for each second, of ten steps of 0.1 s. `signals` lists only those that changed.
- `jihlava_paths.json`: the shortest ways from every numbered track to the ends of the lines.
- `jihlava_plans.json`: what each locomotive is told about a trip to each named signal, at the start.
- `jihlava_overhead.json`: masts and wires of every electrified segment.
- `vegetation.json`: trees and grass by themselves. `free` is how many the station leaves standing.

Points are [x, z] in metres, travels [segment, forward]. Compare numbers with a small tolerance.

## Where it comes from

Commit 601c83f is the last one with the C# version, its tests and `tests/GoldenExport.cs`, which wrote the data files. They are not
to be made again from the present game: a test that fails after a change on purpose needs a look at every difference. The drive can be
recorded anew after such a look, and `jihlava_running.json` with it:

    cargo test -p sim --test golden record -- --ignored

`cargo test` compares the data. Commit 60516e5 is the last one with the pictures and the speed of the C# version.
