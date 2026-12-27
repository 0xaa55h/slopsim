# Train graph

Requested and approved 2026-12-27. It was the first item of the third stage in `2026-12-26-timetables-design.md`.

- A large window shows a line with its stations from top to bottom, as far apart as on the track, and time from left to right.
- Thin lines are what is planned, thick ones what trains have really done. A dashed line is the present.
- `Grafikon` in the list of timetables opens it. A click on a train opens its timetable.

## Approaches

1. **Plan and reality in one window (chosen).** Delays can be seen at once. The game has to remember when trains came and went.
2. **Only the plan.** Less to build, but it does not show what goes on.
3. **A picture as a file.** Good to print, but it stands still.

Changing times by dragging lines is left for later, once it has shown that the graph reads well.

## What is remembered

- `Fleet` keeps each stop of each train of a timetable: when it came to a stand and when it began to move again, in seconds of the game. After a day that is forgotten. It is saved with the game, and older games begin without it.
- Between two stops the line is straight. A train on its way is drawn up to where it is, by how far it is from both stations.

## Lines

- They come from the timetables: the stations of a train, with those it runs through on the shortest way without stopping. A line that is a part of another one is left out. The one with the most trains comes first.
- A station that contains the place where the way begins or ends does not count as one that is run through.
- They are looked for again only when the track or the stations of a timetable change, which takes 9 ms in Brno.

## Looks

- Three kinds of trains have a colour: long-distance, local, and goods trains. All others are grey. More colours could not be told apart with every colour blindness, so the number of the train is written along its line.
- Numbers that would run into each other are left out, and so are those of stretches that are too short. Pointing at a train tells the rest.
- The view moves with the time of day until it is dragged. The wheel zooms around the mouse, from 20 minutes to a day.
