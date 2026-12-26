# Timetables, shunting over several points, and who goes first

Requested 2026-12-26. Approved the same day.

- Trains run by a timetable. For now it is mostly there to be looked at; a career mode will build on it one day.
- Trains give way to more important ones by a list the player can change. Shunting is the least important on it.
- Shift and click several times: a locomotive shunts to behind a switch, turns round and goes back onto another track.

## Today

- A train has one trip to one destination, and then stands. The game has no time of day, only how fast time passes.
- Shift while choosing a destination turns a train into shunting, and shunting into a train.
- Trains get their routes in the order of their numbers, shunting or not. `meeting.rs` does not look at shunting at all,
  and takes a train without a trip for one that stands there for good.
- No frames are drawn and no time passes while no train has a trip.

## Approaches

1. **A timetable is a thing of its own, and a train is put on it (chosen).** It has a category and a number, such as Os 4712,
   and the player can put another train on it. That is what a career needs.
2. **A timetable belongs to a train.** Less to build, but it is lost with the train, and would have to be taken apart later.
3. **Lines with an interval, without times.** Easy to play, but there is no delay, and nothing to show on a departure board.

## Part A: shunting over several points

- What Shift does to a trip stays as it is: shunting instead of a train, and at a shunting signal a train instead of
  shunting. The hint names the kind, as today.
- New is that the tool stays chosen after a click with Shift. The first such click sends the train at once, as today. Each
  further one adds a point to go to after that, of the kind that Shift gives it there.
- A click without Shift sends the train as today and forgets the points.
- At each point the train stops and changes its direction if the way on asks for it.
- By SŽ D1, article 237 (9), shunting may only turn round once all of it has cleared the switch. So if the train would
  still stand on the switch it needs for the next point, the point before is moved on until it is clear, and the hint says
  by how much. If there is no room for that, the next point is refused. A single click stops where it does today.
- The way to each next point starts where the train will stand at the one before. All of it is shown with numbers.
- The last point may be vehicles to couple to. `Zrušit cestu` forgets all points. A point that can no longer be reached
  when its turn comes ends the shunting, and the train's window says why.

In the code: `Train` gets a list of `Order { destination, kind }`. `Fleet::end` starts the next one. For the preview, a copy
of the train is laid out at the end of the way before and `plan_trip_as` is asked for that.

## Part B: who goes first

- One list of categories, from the most important to the least: **IC, EC, SC, RJ, rj, NJ, EN, R, Sp, Os, Nákladní, Samotná
  lokomotiva, Posun**. The player can move them up and down, add others, rename and remove them.
- The last four, from Os on, can be moved and renamed but not removed, as trains without a category of their own get one of
  them: a trip that is shunting is Posun, engines alone are Samotná lokomotiva, with freight wagons it is Nákladní, all
  others are Os. The train's window can give a train any other one. A timetable gives it to the train that runs by it.
- Shunting counts as Posun for as long as the train shunts, whatever its category.
- The list belongs to the game and is saved with it. It is not one of the settings, as it changes how the game goes.
- **The rule:** a train gets no route if one of a higher category would want any of that track before it is clear again.
  Those count whose way leads over it and who could be there by then, by their distance and speed, with a minute to
  spare, or three if this train is to stay there. It waits where it stands, and the window says "Přednost má R 2".
- If another train has the track already, it looks for a way around as before, instead of waiting for the higher one.
- Among equals the faster train goes first, then the one with more delay, as in SŽ D1, article 285 (6).
  Delay is only known once there are timetables, so that part comes with them.
- It does not wait for a train that itself waits for something else, or one of the two would wait for ever. It does not
  wait either if it stands in that train's way.
- On a single track `meeting.rs` still decides whether a train may go at all. The category only chooses between trains
  that both may.
- A route that is set is not taken back. Routes set by the player are left alone.
- In each step trains ask for their routes in the order of the list.

Sources: SŽ D1 with changes 1 and 2, in force from 13 December 2026. Article 281 knows Ex, R, Sp, Os and Sv, article
282 Nex, Pn, Mn, Lv and Vleč; IC, EC, SC, RJ, rj, NJ and EN are not in D1. Article 285 has an order of its own, which is
more detailed; the list above is the player's wish and is only near to it. On shunting, no sentence was found that says "trains
go first". By article 234, shunting on tracks meant for trains needs the dispatcher's consent (1), who tells by when a
track has to be free again (2c) and may interrupt it (4). SŽ D7, article 10 (2), lets the dispatcher order trains by D1,
and part B of the PND7 rules may set another order. Those say that among trains of a kind the faster one goes first, and
after that the one with more delay.

## Part C: time of day

- `Fleet` knows the seconds since the midnight before the game began, as a whole number and a rest, since an `f32` would get
  too coarse. A new game and older saved ones begin at 6:00.
- The bar shows it beside the buttons for the speed of time. Pausing stops it.
- It goes on while all trains stand. Frames are then only drawn when the minute changes or a train leaves.

## Part D: timetables

- `Timetable`: category from the list of part B, number, calls, how often it is repeated (or once a day), and whether the train
  goes back the same way from the last station.
- A call: a station that has a name, a platform or any, arrival, departure, and the shortest stay. Only named stations can
  be used, as the numbers of the others change with their signals.
- **Running:** at its time the train gets a trip to the next call. It never leaves early. When it is late it stays only as
  long as it has to. After the last call it waits for its next run.
- **Delay:** how much later than planned the last arrival or departure was, or how long the next one is overdue already.
- **Any platform:** the nearest free one at which the train fits and which it can get to past the trains that stand there,
  else the nearest one. A train that has to wait before the station takes another one as soon as that is free.
- **At the end:** a train waits at its last station and goes back to the first one, if that is another, in time for its next
  run.
- **By hand:** a trip the player gives puts the timetable aside until "Pokračovat podle řádu" is pressed.
- **Meeting others:** in `meeting.rs` a train that waits for its departure counts as one that will go on to its next call,
  not as one that stands there for good. Up to three further calls are looked at, and a train sets off if there is an order
  in which all still get everywhere. With the next call alone, trains blocked each other for ever in random cases.
- Without a way at the time of departure the train says why, and tries again. The timetable stays as it is.

## Part E: windows

- **Categories:** the list of part B, with buttons to move, add, rename and remove. It opens from the list of timetables;
  until step 5 from the list of vehicles.
- **Timetables:** a list with a button in the bar, and one timetable with its calls. Stations are added by clicking them
  on the map or from a list. "Dopočítat časy" fills in times from the length of the way, its speed limits and how the
  train accelerates.
- **Train:** its timetable, the next call and the delay, such as "+4 min". The same delay is in the list of vehicles.
- **Station:** the next departures: time, train, where to, platform, delay.

## Steps

Each is tested and can be played by itself.

1. Points for shunting (A).
2. Who goes first (B), with its list in the interface and saving.
3. Time of day (C), with saving.
4. Timetables in `crates/sim`, without windows (D), with saving.
5. Windows (E).
6. Jihlava with both stations gets a timetable, so that there is something to look at.

## Tests

- **A:** round to another track over two points; a train too long for the room behind the switch; coupling at the last
  point; a point that is removed meanwhile; saving in the middle.
- **B:** shunting waits for a train and then goes; it goes if there is time enough; it gets out of the way; an Os lets an R
  pass, and the other way round once the list is changed; a removed category; neither waits for ever, with random cases as
  for the single track.
- **C:** midnight; the same time at 1× and 10×; it goes on while all stand, with few frames.
- **D:** not early; late with the shortest stay; over midnight; back the same way; put aside and taken up again; a train
  that waits for its departure does not hold up others for ever.
- **All:** older games still load, `tests/golden` stays as it is, a day of the Jihlava timetable runs without a train stuck,
  a play with the mouse for A and E, and Brno is not slower.

## Later

- **Second stage:** another platform when the timetable names one that is taken, trains from the tunnels, a timetable for Brno.
- **Third stage:** a train graph, punctuality over the day, connections, departure boards on platforms.
- **Career:** nothing of it is built now. What it can use is that timetables stand by themselves and that planned and real
  times are known.
