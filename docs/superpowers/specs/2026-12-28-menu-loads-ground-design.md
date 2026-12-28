# Menu strip, trips over several points, loaded wagons and painting the ground

Requested and approved 2026-12-28.

## Trips over several points

- Every click with the tool for planning a trip adds another point. The first click after the tool is chosen still replaces the trip the train had.
- The right button or Esc ends it. Coupling ends it too, as nothing can come after it.
- Shift does one thing only: it switches between going as a train and shunting.

## Menu strip

- A strip of about 28 px along the top takes the place of the bar of 48 px along the bottom. Windows stay clear of it.
- Its menus are Hra, Úpravy, Koleje, Doprava, Vlaky, Krajina and Zobrazit. Each opens a list of items with an icon, a name and a key.
- Signals are in Doprava, buildings, trees and the ground in Krajina, and removing in Úpravy.
- What the trains do, the time and its speeds stay visible in the strip. News are shown there as well.
- What the chosen tool offers, and its help, is in a tray under the strip.
- It has to fit into the smallest window, which is 820 px wide.

### Choosing the timetable of a train

A list that scrolls, with a field to search in, takes the place of the buttons. Its height is limited, so the window never leaves the screen.

## Loaded wagons

- Whether a wagon is loaded is a state of the vehicle, not another type in the catalogue. It can be changed while a train is put together and on a train that stands on the map.
- Eas-u carries coal, 58 t. Rmms carries logs, 50 t. Both weights are estimates.
- The load counts towards the weight of the train, so it pulls away more slowly.
- It is saved with the game. Wagons of older games are empty.

## Painting the ground

- The map is flat, so this is about its surface: grass, dirt and rock, which the shader can draw already.
- The brush is one tile of 4 m or a circle of 10, 25 or 50 m. Dragging goes on painting, and one step of undo takes back the whole stroke.
- What is painted is saved with the game. Older games are all grass.
- All 26 letters are taken, so the tool has no key. It is in the menu Krajina.

## Approaches

1. **A state of the vehicle, and one strip with menus (chosen).**
2. **A loaded wagon as another type.** Simpler, but a wagon could not be loaded on the map.
3. **A strip with a second line for tools.** Every tool is one click away, but it is no narrower than the bar.

## Afterwards

An analysis of which units, locomotives, coaches and wagons are worth adding for what the game already does. It only recommends; nothing is added yet.
