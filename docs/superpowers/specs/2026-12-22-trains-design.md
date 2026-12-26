# Trains, trips, signal settings and a compact interface

Requested 2026-12-22: change the settings of standing signals, a more compact interface that
reminds of Cities: Skylines, and trains that are put together in a planner, sent to a signal
and drive there by themselves.

## Approaches

1. **Drive for real (picked).** A trip sets routes through the existing interlocking and the
   train drives by what the signals allow.
2. **Plan only.** Quicker, but nothing would move and nothing would release the routes.

## Design

- **Train:** vehicles in a row, buffer to buffer. The planner (L) adds vehicles from the
  catalogue in `VehicleType`; a click on track puts the train there. Wagons are supported, but
  the catalogue has class 362 and the coach Bpee237: another vehicle is one entry and its model.
- **Trip:** select a train, J or "Naplánovat cestu", click a signal or a track end. A standing
  train changes direction if it can only get there the other way.
- **Routes** are set one after another as the train comes near, not all at once, so that other
  trains can use the rest. If a track is taken, a reasonable way around it is tried.
- **To the first signal** the track is locked by a route that starts at the train itself.
- **Driving:** power and weight decide how fast it speeds up. It keeps to signals, speed boards,
  switches, curves and the top speed of its vehicles, for the whole length of the train, and
  stops 5 m before a signal at stop, a track end or another train.
- **Signal settings:** click a signal with no tool chosen. Type, speed, direction, removal.
- **Interface:** a thin bar of icons, related tools in groups, options in a strip above. What is
  selected is described in a window at the top right.

## Added later the same day

- **200 km/h:** speed boards go up to 200. Above 160 km/h the track needs ETCS. Switches for
  160 km/h and more have no signalled speed, as lights end at 120, but trains keep their limit.
- **Statistics** in the train's window: allowed speed, next signal, destination, time to go,
  distance, average speed, power and pull, and what the track is fitted with.
- **Film view** (K or the button in the window): a camera with perspective, sky and shadows.
  Driver, behind, beside, trackside and drone, or cuts between them all. Keys 1 to 6 choose,
  Escape or K leaves. Building is off meanwhile.

## Added 2026-12-23

- **Stopping anywhere:** a trip ends at a `Destination`: a joint with a signal or a track end, a
  platform, or any place on the track. The mouse snaps to the first three. The blue strip shows
  where the train will stand. A place keeps its position when track is divided.
- **Routes** may end on open track then (`Route::is_open`); the last signal shows that the next is at stop.
- **Refused:** where the front would be in the way at a switch, and where the train cannot brake in time.

## Non-goals

Timetables, reversing on the way, saving.

## Builder's calls

- Turning a signal is refused where another already stands for that direction.
- Trips to a shunting signal are shunting, see `2026-12-25-shunting-design.md`.
- A train that sets off takes over a route the player has set from a shunting signal ahead, if it leads its way.

## Coupling and the driver's view

Requested 2026-12-23.

- Every vehicle is a `Car` with a number it keeps in whichever train it is, and knows if it is turned.
- **Uncoupling:** a click between two vehicles in the window of a standing train without a trip. Nothing
  moves. The part with a locomotive stays the train it was. Vehicles without one are "Vozy" and stay put.
- **Coupling:** U, or a click on standing vehicles while planning a trip. The train drives to their nearer
  end, at most 40 km/h for the last 200 m and 8 km/h for the last 12, and takes them over. A train may be of any
  length (there was a limit of 16 vehicles until 2026-12-25).
- The last leg is a shunting route, as only those may end on occupied track. A block signal at stop
  may be passed if only the vehicles to fetch are beyond it.
- If they are moved or removed meanwhile, the train stops.
- A train that is shut in on its own track by another standing one sets off the other way if it can.
- Undo does not divide or join trains, nor take away vehicles placed before that.
- **Driver's view:** from inside the cab, 0.65 m behind the glass, so that the window's edge shows
  around the view. The cab (`vehicles/cabs.rs`) has walls and windows but no desk or dials, as requested, and is
  there only while the camera is. A coach that is pushed has no cab: there the camera is before its end.

## Power from the wire

Requested 2026-12-24.

- An electric locomotive works only where the wire above its own middle has a voltage from `VehicleType::supplies`. Classes 362
  and 384 take 3 kV and 25 kV, class 163 only 3 kV. Diesel ones work everywhere. The rest of the train may stand anywhere, so
  coaches can be pushed onto track without a wire.
- `power_supply.rs` decides. A trip is planned only where at least one locomotive has power all the way; a longer way under the
  right wire is taken if the shortest one lacks it. Otherwise the hint says which voltage is needed.
- If the wire on the way is changed or removed, the train takes another way or brakes and says why.
- Any vehicle may be placed without a wire and towed by one that works. The planner's hint warns.
- Pantographs go up only to a wire the locomotive can use.
- A red triangle with a lightning bolt hangs over every locomotive of a train in which none has power. It keeps its size on
  the screen and is hidden in the film view.

## Neutral sections and going on sight (2026-12-24)

- An electric train coasts through a neutral section with its pantograph down. `Fleet::judge` refuses a trip that would stop
  in one, unless another locomotive of the train has power there.
- `hold_before` in `driver.rs` lets a train in only if there is room for all of it beyond and it is fast enough to get through. Otherwise it
  waits 60 m before the section, where it can gain speed again. A cancelled trip ends beyond the section, not in it.
- If the track behind a signal is taken, the train waits and its window offers "Vjezd na přivolávací návěst". Only the player can
  allow that. The train then goes at most 40 km/h up to the next main signal and stops 5 m before standing vehicles, where the
  trip ends. Coupling works from there.
