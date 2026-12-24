# Interface

Redesigned 2026-12-23. The player asked for something like Cities: Skylines II combined with
OpenTTD, with simpler icons, a bottom bar and a manager of all vehicles.

- **Bar** along the whole bottom edge: tools on the left, a line in the middle that says what the
  chosen tool wants or, without one, what the trains are doing, and on the right the list of
  time (pause, 1, 3 and 10 times), vehicles, tunnels, undo and saved games.
- **Tray** sits on the bar above the tools: tabs of the group and the options of the tool, in columns.
- **Windows** have a title bar to drag them by and close on the left, as in OpenTTD. One shows the
  selected signal or train (right), one all vehicles (left, F).
- **Vehicles are drawn from the side to scale**, coupled as they are on the track. The pictures are
  made from the models by `tools/VehiclePictures.tscn`; run it after changing one.
- **Look:** slate plates with one lit and one shaded edge (`Bevel`), wine red title bars like old
  coaches, what is chosen in the ivory of enamel signs. Green and amber only for what trains do.
  Lettering is Barlow Semi Condensed (SIL Open Font License, `fonts/OFL.txt`).
- **Icons** are flat shapes of one colour, drawn by `tools/draw_icons.py`. Only signals have colours.
- **Size:** fixed in pixels, whatever the size of the window (changed 2026-12-23). To make all of it
  larger, set `window/stretch/scale` in the project settings. The window cannot be made smaller than
  820 x 500, where everything still fits.
- Only the bar, the tray and windows catch the mouse. Nothing is redrawn while nothing changes.
- Colours and shapes live in `src/Ui/GameTheme.cs`, windows build on `GameWindow`.

## Planner in groups and longer tooltips (2026-12-24)

- `VehicleCatalogue`: locomotives (electric, diesel) or wagons (passenger, freight), then the classes of that kind, then
  the liveries of the chosen class as pictures. A click on a picture adds the vehicle. It is made from `VehicleType.All`.
- There are no freight wagons yet; their page says so.
- Vehicles show their drive, voltages, speed, power, pull, length and weight in the tooltip, everywhere they are pictured.
- Signal icons tell what the signal is for, where it stands and what clears it.
