# From Godot and C# to Rust

Requested 2026-12-24: the same game, look, Czech interface and saved games, without the Godot engine and .NET.

## Approaches

1. **Bevy (picked).** Brings the window, drawing, shadows and input. The game stays ordinary Rust data beside it.
2. **wgpu and winit alone.** Less to depend on, but shadows, text and materials would have to be written first.

The interface is made with egui: close to the old look, not the same to the pixel.

## Structure

- `crates/sim` is the whole game as numbers. It does not know Bevy. What changed is returned as lists or told by version
  numbers, not by events.
- `crates/game` is what is seen, heard and clicked. Everything goes through `Railway`, the one resource with the game in it.
  Files of `assets/` are built into the program.
- `tests/golden` holds what the C# version computed and drew, `tests/data` a real station.

## Commands

    cargo run --release                                    # the game; a saved game can be given
    cargo test --release --workspace
    cargo run --example play -- /some/folder checks        # plays with mouse and keys and checks what happens
    cargo run --example pictures -- /some/folder
    cargo run --release --example benchmark                # or with station or film; run it alone
    cargo run --example vehicle_pictures -- assets/icons/vehicles
    cargo run --example build_scenarios -- assets/scenarios
    cargo test -p game the_speakers -- --ignored           # opens the real speakers, without a sound

## What to know

- Frames are only drawn when something changes, see `redraw.rs`.
- An entity for every sleeper and tree would be too slow. `repeated.rs` keeps their places in one buffer.
- Faces run anticlockwise. Light was fitted by eye to the pictures of the C# version, see `daylight.rs`.
- `Scenery` has a queue of commands of its own: what it adds has to be moved through it as well.
- Sound goes to PulseAudio, or to ALSA where there is none.
- `VehicleType` holds only numbers; its model is found by its picture's name in `vehicles/mod.rs`. A new vehicle needs both, and
  its pictures in `ui/pictures.rs`.
