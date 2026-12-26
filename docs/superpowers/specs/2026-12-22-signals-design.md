# Signals and routes design

Status: approved 2026-12-22

## Intent

Czech signals placed along the track. In stations the player acts as dispatcher
and sets routes; on open line block signals work on their own. Trains will later
be scheduled to reach specific points on the network, so routes and path finding
must be usable from code.

Source: SŽ D1 with changes 1 and 2, in force from 13 December 2026
(https://provoz.spravazeleznic.cz/portal/Show.aspx?oid=2365411).

## Approaches

1. **Signal on a track joint (picked).** Placing one splits the track, so blocks
   and routes are always whole segments.
2. **Signal at a distance along a segment.** Fewer splits, but track edits must
   move signals and segments could be half occupied.

## Design

- **Placing:** N starts signal mode. A signal stands on the right for its
  direction; the side of the track the mouse is on picks it, R flips it.
- **Types:** entry, exit, route, block, distant, repeating distant, shunting,
  ETCS stop marker (route-set or automatic), ETCS location marker.
- **Lights:** lower yellow and stripes show speed through the switches, the upper
  light what to expect at the next main signal. Speeds 40, 60, 80, 100, 120 km/h,
  taken from the radius of the curved switch legs. Flashing 54 and 108 per minute.
- **Routes:** C starts route mode. Click a start signal, then an end signal or
  track end. Finds a path, sets and locks switches, refuses conflicts, clears the
  signal. Clicking a start signal again cancels. Track is released behind a train.
- **Block signals:** automatic. The first departure sets the direction of a line
  and holds opposing departures until it is empty.
- **Occupancy:** O marks track as occupied, standing in for trains.
- **Path finder:** shortest way between two places on the network, for schedules.
- **Map:** enlarged from 1 km to 4 km.

## Changes after first use (2026-12-22)

- **Sections:** only signals that can stop a movement divide track. Laying clicks,
  speed boards and distants do not. Refit and remove also stop at switches, so a
  branch can be handled alone.
- **Section speed:** entry, exit and route signals carry a speed for the section
  behind them. Lights show the lower of that and what the switches allow.
- **Line speed:** rychlostník and předvěstník (D1 articles 176 and 177) replace the
  speed limit that used to be part of track equipment.
- **Occupying by hand** never changes routes. Only a train passing releases them.
- Lights can be seen from the front only.
- The game is in Czech, with aspect names as in D1.

## Non-goals

Trains, timetables, call-on signal, 30 and 50 km/h indicators.

## Known differences from D1

D1 places signals for the leftmost line of a multi-track line on the left. The
game puts all signals on the right, as asked.

Still open after the comparison of 2026-12-23:

- No call-on signal (Přivolávací návěst) and no way into an occupied track for trains.
- Train routes may lead to a dead end, and trains stop 5 m before a signal instead of 10 m.
- Lights show 40, 60, 80, 100 and 120 km/h only; there are no plates for 30, 50, 70, 90 or 110.
- Name plates carry no names.
- Undo and removing track are not held back by a train that is coming.

## Builder's calls

- One signal per joint and direction, none on a switch. No switch can be added at
  a joint with a signal.
- Speed from radius: v = 2.91 * sqrt(R), rounded down to a signalled speed.
- Routes and occupancy follow track that is split. A new main signal within a route,
  or removed track, cancels it.
- A route ending at a shunting signal, or starting from one, is a shunting route
  and may end on occupied track.
- A shunting signal is white only for shunting, until the whole of it has passed. Trains are not told anything by it, so it
  stays blue for them, also if they set off without a main signal (SŽ D1, article 220).
- Models follow photographs the player sent: rounded heads with hoods over the lenses, a grey
  round mast with rungs and a bent pipe, and the coloured bands on a board of their own. Hoods
  hide the lenses from above, so each light's glow hangs before its hood and fades out near the camera.

## Size

Changed 2026-12-23: signals are drawn at 0.8 of their first size, so a main signal is about 6 m high.
Below a platform's roof (`room_at`) main signals are dwarf signals, and are made smaller still if they would not fit.
Shunting signals always are, unless they hang. Dwarf signals have their head right on a foot on the ground, no mast and no bands,
only plates on the front and the back (articles 85 and 214). Hung signals have the same 0.8.

## Closer to D1 (2026-12-23)

- **Speed over switches** (articles 52, 113, 125): a signal's speed holds from the signal to beyond the
  last switch before the next main signal, for the whole train. After that the higher speed announced
  by the upper light holds; it may rise once the driver sees the next signal clear, from 250 m. If the
  next signal is at stop, the signal's own speed stays. Beyond a station only the line's speed holds.
  A section without switches keeps the signal's speed throughout.
- **Repeated aspects** (articles 79 and 115, picture A.10): signals must be 400, 700 or 1000 m apart for
  line speeds up to 60, up to 100 and above. The last speed board gives the line speed, none means above.
  If the next signal is nearer and tells to go slower than this one, white is added, and the
  signal before announces the restriction too.
- **Block signals** must not have a switch in their section (articles 107 and 108). Placing one there or
  changing a signal into one is refused. If a switch is laid later, the signal's window warns.
- **Distants** nearer than the braking distance get a warning that a repeater belongs there.
- **Route protection** (article 82): a route cannot be cancelled by hand, nor its signal changed, turned or
  removed, once a moving train could not brake before it. Marking track as occupied still works at once.
- **Looks:** shunting signals have white above blue. The ETCS stop marker has its plate right above the
  board, a white light for shunting and steady blue at stop. Coloured bands face the front only, also beside
  hung heads; the back of an entry signal's is yellow unless a main signal for the other direction shares its place.

## Call-on signal (2026-12-24)

- Přivolávací návěst (D1 article 138): red stays lit and white flashes; an ETCS stop marker shows only flashing white. It is used
  instead of "40 a podle rozhledu", which may not be newly installed since 14 December 2025.
- `Route::is_call_on` marks such a route. Vehicles may stand only beyond its last switch, and a route set already is never crossed.
- By hand: hold Shift while choosing the route's end. The hint says so where it would help.
- `may_pass` stays false for the signal, so the one before it still announces a stop.
