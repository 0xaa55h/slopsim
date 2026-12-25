# Reference data

What the first version of the game, written in C#, computed, drew and how fast it was, on 2026-12-24. The game is compared with this.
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
- `pictures/`: what the demo scenes save, 1152x648, WebP at quality 90.

Points are [x, z] in metres, travels [segment, forward]. Compare numbers with a small tolerance.

## Where it comes from

Commit 601c83f is the last one with the C# version, its tests and `tests/GoldenExport.cs`, which wrote the data files. They are not
to be made again from the present game: a test that fails after a change on purpose needs a look at every difference. The drive can be
recorded anew after such a look, and `jihlava_running.json` with it:

    cargo test -p sim --test golden record -- --ignored

`cargo test` compares the data. Pictures are compared by eye, with those that these save:

    cargo run --example pictures -- /some/folder
    cargo run --example play -- /some/folder trip      # and ui, station, land, yard, electric, power, cabs, jihlava

Pictures do not come out quite the same, as trains and flashing lights move with the clock. In `yard_headshunt`, `station_arrived`
and `jihlava_arrived` the C# version showed trains that had just arrived in the wrong place or not at all.

## Speed of the C# version

The example `benchmark` measures the same scenes.

4x MSAA, window 1920x1020, AMD Radeon Graphics (RADV RENOIR), on a desktop otherwise idle.
The computer itself was 25 to 40 % slower at times, see its pace, so small differences mean nothing.

### JihlavaBenchmark, first run

    loaded in 4383 ms
    40 gantries, 205 masts
    pace of the computer: 124 ms for the same work
    case                            fps  worst ms   gpu ms   cpu ms   draws  k tris
    60 m high                        92      12.2     10.0      2.2     861    1580
    190 m high                       72      16.3     12.9      3.2    1407    2880
    320 m high                       71      15.7     13.1      3.6    1695    3385
    600 m high                      127      10.0      7.1      2.1    1042    1569
    1000 m high                     116       9.9      7.9      2.7    1356    1898
    planning for 362_cd              56      92.3     12.8      5.1    1449    2881
      one plan: 1.2 ms, at most 1.8 ms
    planning for 754_cd              66      18.3     14.1      3.1    1446    2881
      one plan: 0.5 ms, at most 1.1 ms
    one change of signals: 1.6 ms
    one step of the trains: 0.1 ms
    one step of the trains: 0.1 ms
    one step of the trains: 0.1 ms
    one step of the trains: 0.1 ms
    a train arriving                 64      22.8     14.6      3.3    1443    2880
    pace of the computer: 175 ms for the same work

### JihlavaBenchmark, second run

    loaded in 4989 ms
    40 gantries, 205 masts
    pace of the computer: 158 ms for the same work
    case                            fps  worst ms   gpu ms   cpu ms   draws  k tris
    60 m high                        89      12.3     10.3      2.2     861    1580
    190 m high                       68      16.1     13.7      3.3    1407    2880
    320 m high                       59      30.4     12.7      6.5    1695    3385
    600 m high                      117      11.7      7.7      2.1    1042    1569
    1000 m high                     108      10.8      8.5      2.6    1356    1898
    planning for 362_cd              41      45.1     12.3      7.8    1449    2881
      one plan: 3.3 ms, at most 5.8 ms
    planning for 754_cd              63      18.7     14.4      3.5    1446    2881
      one plan: 0.6 ms, at most 1.1 ms
    one change of signals: 2.1 ms
    one step of the trains: 0.2 ms
    one step of the trains: 0.1 ms
    one step of the trains: 0.1 ms
    one step of the trains: 0.1 ms
    a train arriving                 60      21.0     15.2      3.5    1443    2880
    pace of the computer: 163 ms for the same work

### FilmBenchmark

    window (1920, 1020), AMD Radeon Graphics (RADV RENOIR), trip: set
    shot                       fps   p10   p50  p99 ms   worst  gpu ms  draw ms  code ms  draws  k faces kB/frame  GCs  km/h  cut ms
    from above                 120   7.9   8.4     9.2     9.8     7.5      0.8      8.3    241      602      5.8    0    91     8.6
    Cab                        121   7.7   8.3     9.1    13.3     7.5      2.1     75.5    966      623      7.7    1    94   100.0
    Chase                      102   9.3   9.8    10.6    10.9     9.0      2.0     17.7   1039      831      7.8    0    97    24.1
    Side                       111   8.5   9.0    11.6    12.2     8.2      0.9     14.2    299      513      7.2    0   100    20.2
    Trackside                   92  10.2  10.8    11.9    11.9    10.0      1.0     17.6    384      639      7.5    0   103    23.9
    Drone                       95   9.9  10.5    11.6    11.7     9.7      0.9     14.8    290      535      7.8    0   106    17.1
    Chase, not saving           72  13.4  14.0    14.7    15.0     6.0      2.3     21.8    993      774      8.4    0   109    23.6
    Cab, not saving             72  13.6  14.0    14.4    14.6     5.8      2.6     15.7    875      621     11.3    1   111    17.0
    Chase, saving               72  13.4  13.9    14.8    16.8     6.2      2.4     18.0    980      899      8.2    1   114    20.3
    Cab, saving                 68  13.6  14.3    19.0    19.1     6.8      3.7     21.5    814      838     12.4    1   116    24.8

### Benchmark

    window (1920, 1020), AMD Radeon Graphics (RADV RENOIR)
    case                            fps   gpu ms   cpu ms   draws  kB/frame
    empty map                       286     2.89     7.62      89       0.2
    -- 124 segments, all with catenary
    station                         126     7.10   232.10     134       0.2
    station, zoomed out             196     4.43    14.46     481       0.2
    station, zoomed in              130     6.78    28.68      57       0.2
    station, no MSAA                164     5.34    11.50     139       0.2
    station, 2x MSAA                142     6.21    13.30     139       0.2
    station, no ground              160     5.50     7.56     138       0.2
    laying, still mouse             122     7.34    20.74     203       0.2
    removing, still mouse           118     7.63    18.44     156       0.2
    still mouse over a tool: 0 redraws per second
    nothing happening: 0 redraws per second
    windows open (True): 0 redraws per second
    one edit: 8.3 ms
    one stroke of trees, 50 m wide: 6.9 ms, 840 trees
