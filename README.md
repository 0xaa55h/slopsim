# Slopsim

A railway simulator that follows Czech rules. Lay track, put up signals, build stations, and send trains by hand or by
timetable. Written in Rust with [Bevy](https://bevy.org). The interface is in Czech.

![A class 362 locomotive of České dráhy with two coaches, seen from the side](docs/screenshots/train.webp)

| Trackside view | Station of Jihlava | Train graph |
|---|---|---|
| ![A train coming round a curve](docs/screenshots/trackside.webp) | ![Jihlava with its track diagram, departures and a timetable](docs/screenshots/station.webp) | ![Planned and real runs of trains over time](docs/screenshots/graph.webp) |

## What is in it

- **Track:** curves, switches, crossovers and tunnels, with 25 kV AC or 3 kV DC catenary, or none.
- **Signals:** Czech main, distant, repeating and shunting signals, with routes, speeds and interlocking.
- **Trains:** Czech locomotives, railcars, coaches and wagons that can be coupled, uncoupled and shunted. Among them are
  classes 163, 362, 384, 388, 742, 754, 810 and the Regionova.
- **Timetables:** trains run by them, change locomotives on the way, and enter and leave the map through tunnels. A train
  graph compares the plan with what really happened.
- **Freight:** open wagons with coal, flat ones with logs or containers, covered and tank wagons, loaded or empty. A loaded train pulls away more slowly.
- **Land:** plant trees and paint the ground with dirt and rock.
- **Films:** follow a train from its cab, from beside the track or from the air.
- **Scenarios:** Jihlava, Jihlava with both of its stations, and Brno. Or start on an empty map of 4, 6 or 8 km.

## Running it

You need Rust 1.97.1 or newer, and a graphics card that Bevy supports. On Linux you may also need
[Bevy's system packages](https://github.com/bevyengine/bevy/blob/main/docs/linux_dependencies.md) and the PulseAudio
development files.

    git clone https://github.com/0xaa55h/slopsim.git
    cd slopsim
    cargo run --release

To open a saved game directly:

    cargo run --release -- path/to/game.json

Saved games and settings are kept in `slopsim` inside `~/.local/share` (or `$XDG_DATA_HOME`) on Linux,
`~/Library/Application Support` on macOS and `%APPDATA%` on Windows.

## Controls

Everything is also in the menus along the top. These are the defaults, and letters can be changed in the settings.

| Key | What it does |
|---|---|
| W A S D, mouse wheel | Move and zoom the view |
| Q, E | Turn the view |
| Left click | Use the tool, or select |
| Right click, Esc | Go back a step; Esc also closes menus and windows and opens the main menu |
| Space | Pause |
| 1, 2, 3 | Time at 1×, 3× or 10× (with Shift in a film) |
| Ctrl+Z, Ctrl+S | Undo, save |
| T, V, P | Lay track, add a crossover, refit track |
| N, C, O | Place signals, set a route, mark track as occupied |
| L | Put a train on the track |
| J, U | Send the selected train somewhere, or to couple vehicles. Every further click adds a point to its trip |
| Shift | Send it as a shunting move instead of a train, or the other way around |
| B, M, I, Y | Build a platform, a crossing or a building, plant trees |
| X | Remove |
| R | Change how the tool works, such as its direction |
| F, Z | List vehicles, list stations |
| H, G | Go to the next tunnel, show the grid |
| K | Film the selected train; 1 to 6 choose the shot |

## Development

- `crates/sim` is the whole simulation, without anything seen or heard. It does not depend on Bevy.
- `crates/game` is what is seen, heard and clicked.
- `assets` is built into the program.
- `tools` holds the scripts that draw icons and textures and import track from OpenStreetMap.
- `docs/superpowers/specs` explains how things work and why.

Useful commands:

    cargo test --release --workspace
    cargo run --release --example benchmark                        # run it alone
    cargo run --release --example build_scenarios -- assets/scenarios
    cargo run --example pictures -- /some/folder

To build the game for Windows, Linux and macOS, run the *Release builds* workflow by hand from the Actions tab of GitHub.
The finished files are attached to its run.

## License

The code is under the [MIT License](LICENSE). These parts are not covered by it:

- **Map data:** the scenarios in `assets/scenarios`, and the Jihlava and Brno data in `tests`, are based on data
  © [OpenStreetMap contributors](https://www.openstreetmap.org/copyright), available under the
  [ODbL](https://opendatacommons.org/licenses/odbl/1-0/).
- **Fonts:** [Barlow](assets/fonts/OFL.txt) and [Open Sans](assets/fonts/OFL-OpenSans.txt) are under the SIL Open Font
  License 1.1.
- **Names, logos and liveries** of České dráhy, ČD Cargo, Deutsche Bahn, RegioJet and other companies belong to their
  owners. This project is not connected with or endorsed by them.
- **Sound:** the locomotive recording `assets/sounds/eso_362.wav`.
