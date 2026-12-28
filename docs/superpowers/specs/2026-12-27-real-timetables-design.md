# Timetables of real places

Real trains come from beyond the map, leave it again, and change their locomotives on the way. Timetables of a real day are written as a text and read into a scenario.

## Beyond the map

- A line that ends at the edge of the map ends in a tunnel. The station beyond it is hidden: it has a name and can be a call, but no platform.
- A train whose first call is there comes out of the tunnel at its time, made of the vehicles of its timetable. One whose last call is there leaves the map.

## The text

    stock R 664 = 754_cd bpee_cd bpee_cd bpee_cd bpee_cd
    train R 664
    Třebíč
    Jihlava 7:33 7:40 2
    engine 362_cd
    Jihlava město 7:43 7:45
    Horní Cerekev

- `stock` gives the vehicles of a category or of one train. A call has its arrival, its departure and the number of a platform, and stations beyond the map need no times.
- `every 60` repeats a train, `then Os 4802` tells what it goes on as. Without that, the next train with the same vehicles that begins where it ends is taken.
- Trains that nobody brings stand in their station from the beginning.

`crates/sim/examples/try_timetable.rs` plays a timetable and tells which trains are late.

## Another locomotive

- `engine` below a call: the locomotive that has come leaves the coaches, and one that waits in the station takes them on at the end where they leave.
- The coaches stay the train, with its number, its timetable and its delay. The other locomotive waits on a siding for a later train, away from platforms and from tracks that others run through.
- Of the ways to the coaches, those that turn round up to twice are looked at, but none through the coaches, or in the way of trains that come or leave within three minutes.
- A locomotive that has stood for 30 seconds looks for another way. If there is none, it gives its tracks back, so that two of them never wait for each other.

## Long stays

A train that leaves only much later makes room when another one finds no free platform. It waits on a siding and comes back 15 minutes before it leaves.

Trains heed what others do within the next hour. Less is not enough: with half an hour, trains on a single line got stuck in `nobody_gets_stuck`.

## Jihlava

`tests/data/jihlava_mesto_timetable.txt` has the 137 passenger trains of a Wednesday. Made up are the vehicles, as far as the game has them, the two goods trains, and four empty trains (Sv) that bring and take express trains for which the sidings have no wire. Since 2026-12-28 the trains R 14xx consist of coaches of RegioJet, one Avmz and five Bpmz, seven of the eleven sets behind class 362 and four behind class 388.
