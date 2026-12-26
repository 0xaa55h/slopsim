# Brakes by train, the jerk of stopping, and names

Approved 2026-12-25. Two columns of lamps on dwarf main signals were proposed too, and turned down.

## Approaches

1. **Braking by kind of vehicle, averaged by mass (picked).** Few numbers, and a train of mixed vehicles comes out sensibly.
2. **Brake percentages and brake positions as in real timetables.** Closest to real, but the catalogue has no such data.
3. **One rate for freight and one for all others.** Simplest, but a locomotive with one wagon would brake like a full train.

For names: worked out from the layout, and the player may overwrite them (picked), over names typed in one by one, or numbers in
the order of building, which SŽ D1 does not know.

## Brakes

- In m/s²: railcars 0.8, coaches 0.7, locomotives 0.6, freight wagons 0.45. A train has the average by mass. These are estimates,
  not from a source.
- Brakes take a while to bite, longer with freight wagons.
- With freight wagons a train goes at most 100 km/h, so that it stops within the 1000 m that signals count on.

## Stopping

- 10 m before main signals and ETCS stop markers (SŽ D1, article 103: "10 m (odhadem)"), closer if the train's end would
  otherwise stay on a switch. 5 m before shunting signals, track ends and other vehicles, as before.

## The jerk

- Bodies are thrown back when the train comes to a stand, swing and settle. Vehicles do so one after another. While it only
  speeds up or slows down they rest (until later on 2026-12-25 they leaned then).
- The camera in the cab moves with the body. The harder it braked, the stronger, and only in the film view.

## Names

- By SŽ D1, articles 50, 87, 89, 91, 94, 101 and 215: `L`/`S`, `L1`, `Lc2`, `Se10`, `PřL`. Tracks are numbered from the main one,
  odd to the left and even to the right. The beginning of every line is its western end.
- The player can overwrite a signal's name in its window; it is saved. Old games can still be loaded.
- Jihlava gets its real names: 71 signals and 29 tracks.
- They are on the plates and in messages, such as "Čeká u Se10".

## Tests

`jihlava_drive` was recorded with the C# version. First the new code is run with the old numbers and has to match it, then the
recording is replaced by one of the Rust version.
