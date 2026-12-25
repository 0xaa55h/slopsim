# Trains and shunting

Requested 2026-12-25: SŽ D1 tells trains from shunting, the game should as well. Approved the same day.

Source: SŽ D1 with changes 1 and 2, in force from 13 December 2026. Articles 6, 23, 220, 221, 232, 237, 238, 247 and 248.

## Today

- Routes know the difference: a shunting route shows white, may end on taken track and claims no direction of a line.
- Trips do not. Only the last leg to vehicles that are to be coupled is set as a shunting route. The limit of 40 km/h holds for the
  last 200 m before them, and they are approached at 8 km/h.
- **Bug:** if a shunting signal stands between the last main signal and those vehicles, the train waits for ever with "Kolej je v
  jiné postavené cestě". The leg gets two routes, and neither is taken for the way of the whole leg.

## Approaches

1. **A trip is shunting within the station of its destination (recommended).** Before that it is a train. This is article 238, a train
   that becomes a shunting movement without stopping. One click still fetches wagons from anywhere.
2. **A trip is wholly one or the other.** Less to build, but a locomotive could not be sent to wagons in another station, as shunting
   must not go out on the line. That works today.
3. **Two orders one after another.** Closest to a real railway, but it needs a list of orders for each train. It can be added later.

## What the player sees

- Trips to vehicles or to a shunting signal are shunting. All others are trains: to a main signal, track end, platform or place.
- Shift while choosing the destination turns it the other way, as it does for the call-on signal. Not for coupling, which is
  always shunting, as no train may enter taken track without a call-on signal.
- The hint names the kind: "Posun, 340 m. Klepnutím vyrazí, se Shiftem pojede jako vlak".
- The train's window says "Posunuje, 25 km/h, do cíle 120 m" and has a line "Jízda" with "Vlak" or "Posun".

## Rules

- **Where:** the shunting part begins at the first main signal inside the station, or at once if the trip does not leave the station.
  Passing an entry signal the way it faces leads into a station, passing one from behind leads out. Track behind an automatic
  signal is open line.
- **Signals:** every leg of that part is a shunting route. Main signals show white. Its legs end at shunting signals too, so
  the train waits at blue. This also mends the bug.
- **Speed** (article 237): 40 km/h, or 30 if the vehicle in front has no cab, and 5 km/h for the last 12 m before vehicles. It holds
  from the signal where the shunting part begins to the end of the trip. Lower limits of the track still count.
- **On sight** (article 23): the train may enter taken track and stops before what stands there. From 40 km/h it brakes within 90 m.
- **Border** (article 247): shunting out of a station ends at its limit sign (označník), 50 m before the entry signal. The game
  puts these signs up by itself, as it does those for electric trains. There is none where a shunting signal faces the line behind
  the last switch and at least 50 m before the entry signal: that signal is the border then. A destination beyond is refused with
  "Posun smí jen k označníku", one on open line with "Na trať se neposunuje".
- **Vehicles on open line** may still be fetched, or they would be stuck there. The train stays a train up to them.
- **Vehicles right behind an entry signal:** it calls the train on (article 138), by itself, as the player has asked for just that.
- Shunting routes set by hand are used by shunting trips. Trains replace those from shunting signals, as today.

## In the code

- `TripKind { Train, Shunting }` in `Trip` and `TripPlan`. `plan_trip` and `send` take it, `Destination` proposes it.
- `dispatcher.rs`: `use_of`, `leg_from` and `leads` ask whether a leg is in the shunting part. It is worked out from the path, so
  detours and changed track need nothing more.
- `driver.rs`: the limits above, and `WALK_SPEED` becomes 5. `SHUNTING_WITHIN` stays for trains that fetch vehicles from open line.
- `vehicle_type.rs`: which ends of a vehicle have a cab.
- `signals/limit_signs.rs`: where the limit signs stand. They are worked out from the track, so they are not saved.
- A saved trip gets `Kind`, if it is not the usual one, and `IsShunting` once it is. Without `Kind`, trips to vehicles are shunting
  and all others are trains, so older games still load.

A station without entry signals has no border, so shunting is not held back there.

In Jihlava the real shunting signals stand 51 to 73 m before all four entry signals, so it gets no signs. Of 98 trips to
wagons all over that station, 54 got stuck before this change and none does now.

## Tests

- Coupling past a shunting signal (fails today), and from another station: train on the line, white and 40 km/h inside.
- 40 and 30 km/h, and 5 km/h at the vehicles; waiting at blue; stopping before vehicles that are not the destination.
- Both refusals at the border; Shift both ways; a game saved in the middle of shunting, and one from before.
- `tests/golden` stays as it is, and passes. Wagons are also fetched all over Jihlava, and all its shunting signals shunted to.

## Left out

- Shunting beyond the border with the dispatcher's consent (article 248).
- Shunting that becomes a train without stopping (article 239): a train leaving a siding stays a train from the start.
- Limits for trains that are pushed, shunting staff, and humping.

Known difference: a train that fetches vehicles goes up to them without stopping where its train route ends, which only trains under
full supervision of ETCS may do (article 238).
