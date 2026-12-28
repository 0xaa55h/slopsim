//! Plays the game by moving the mouse and pressing keys, step by step, and takes pictures.

use super::{Canvas, InPlay};
use bevy::ecs::system::SystemState;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput, NativeKey};
use bevy::input::mouse::{MouseButtonInput, MouseMotion, MouseWheel};
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use bevy::window::{CursorEntered, CursorLeft, CursorMoved, PrimaryWindow, WindowEvent};
use bevy::winit::{EventLoopProxy, EventLoopProxyWrapper, WinitSettings, WinitUserEvent};
use bevy_egui::input::{
    EguiContextPointerPosition, EguiInputEvent, FocusedNonWindowEguiContext, HoveredNonWindowEguiContext,
};
use bevy_egui::{EguiContext, egui};
use game::camera_rig::CameraRig;
use glam::Vec3;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// Until everything new has been drawn once, and shaders have been made.
const FIRST_WAIT: f32 = 6.0;
/// Until the camera stands still and everything asked for is there.
const BEFORE_PICTURE: f32 = 0.5;
/// Until a tooltip appears.
const HOVER: f32 = 1.0;

pub enum Step {
    Wait(f32),
    /// The same, but meanwhile the game only draws when it wants to.
    Rest(f32),
    Shoot(String),
    /// Presses a key and lets it go.
    Tap(KeyCode),
    /// Does the same while Shift or Control is held.
    TapWith(KeyCode, KeyCode),
    Hold(KeyCode),
    LetGo(KeyCode),
    /// Clicks a button of the interface, and moves the mouse away again. One in a menu has the name of that before it,
    /// with a slash between them.
    Press(String),
    /// Rests on a button until its tooltip appears.
    Hover(String),
    /// Moves the mouse to a place on the ground.
    Point(Vec2),
    /// Moves it to a place above the ground.
    PointAt(Vec3),
    Click(Vec2),
    RightClick(Vec2),
    Drag(Vec2, Vec2),
    /// Writes into the field of the interface that was clicked.
    Write(String),
    Do(Box<dyn FnOnce(&mut World) + Send + Sync>),
    /// Everything that is only known by now.
    Then(Box<dyn FnOnce(&mut World) -> Vec<Step> + Send + Sync>),
    // What the others are made of.
    MoveTo(Option<Vec2>),
    Button(ButtonState),
    RightButton(ButtonState),
    Key(KeyCode, ButtonState),
    Frame,
}

pub fn act(act: impl FnOnce(&mut World) + Send + Sync + 'static) -> Step {
    Step::Do(Box::new(act))
}

pub fn then(steps: impl FnOnce(&mut World) -> Vec<Step> + Send + Sync + 'static) -> Step {
    Step::Then(Box::new(steps))
}

pub fn press(name: &str) -> Step {
    Step::Press(name.into())
}

pub fn shoot(name: &str) -> Step {
    Step::Shoot(name.into())
}

#[derive(Resource)]
struct Player {
    steps: VecDeque<Step>,
    until: Instant,
    folder: PathBuf,
}

/// Does all of this, and then closes the game.
pub fn play(app: &mut App, folder: PathBuf, steps: Vec<Step>) {
    std::fs::create_dir_all(&folder).expect("the folder can be made");
    let mut steps = VecDeque::from(steps);
    steps.push_front(Step::Wait(FIRST_WAIT));
    // The last picture is still being written.
    steps.push_back(Step::Wait(1.0));
    app.insert_resource(Player { steps, until: Instant::now(), folder }).add_systems(First, go_on);
}

fn go_on(world: &mut World) {
    // Whoever sits at this computer has a mouse too.
    world.resource_mut::<Messages<WindowEvent>>().clear();
    world.resource_mut::<Messages<CursorMoved>>().clear();
    world.resource_mut::<Messages<CursorLeft>>().clear();
    world.resource_mut::<Messages<CursorEntered>>().clear();
    world.resource_mut::<Messages<MouseButtonInput>>().clear();
    world.resource_mut::<Messages<MouseMotion>>().clear();
    world.resource_mut::<Messages<MouseWheel>>().clear();
    world.resource_mut::<Messages<KeyboardInput>>().clear();

    let mut player = world.remove_resource::<Player>().expect("it is always put back");
    let camera = world.query_filtered::<Entity, With<CameraRig>>().single(world).expect("there is a camera");
    world.insert_resource(HoveredNonWindowEguiContext(camera));
    world.insert_resource(FocusedNonWindowEguiContext(camera));
    // One step in each frame at most, as the game looks at the mouse once a frame.
    while player.until <= Instant::now() {
        let Some(step) = player.steps.pop_front() else {
            world.write_message(AppExit::Success);
            break;
        };
        let (before, is_done) = perform(step, world, camera, &mut player);
        for step in before.into_iter().rev() {
            player.steps.push_front(step);
        }
        if is_done {
            break;
        }
    }
    world.insert_resource(player);
}

/// Returns the steps it is made of, and whether something was done that needs a frame of its own.
fn perform(step: Step, world: &mut World, camera: Entity, player: &mut Player) -> (Vec<Step>, bool) {
    use ButtonState::{Pressed, Released};
    let steps = match step {
        Step::Tap(key) => vec![Step::Key(key, Pressed), Step::Frame, Step::Key(key, Released)],
        Step::TapWith(held, key) => {
            vec![Step::Key(held, Pressed), Step::Tap(key), Step::Key(held, Released)]
        }
        Step::Hold(key) => vec![Step::Key(key, Pressed)],
        Step::LetGo(key) => vec![Step::Key(key, Released)],
        // The interface may only just have changed.
        Step::Press(name) if name.contains('/') => name.split('/').map(press).collect(),
        Step::Press(name) => vec![Step::Frame, then(move |world| press_at(find_or_fail(world, &name)))],
        Step::Hover(name) => {
            let at = find_or_fail(world, &name);
            vec![Step::MoveTo(Some(at + 3.0)), Step::MoveTo(Some(at)), Step::Wait(HOVER)]
        }
        Step::Point(ground) => vec![Step::PointAt(Vec3::new(ground.x, 0.0, ground.y))],
        Step::PointAt(place) => vec![Step::MoveTo(Some(seen_at(world, place)))],
        Step::Click(ground) => {
            vec![Step::Point(ground), Step::Frame, Step::Button(Pressed), Step::Button(Released), Step::Frame]
        }
        Step::RightClick(ground) => {
            vec![Step::Point(ground), Step::Frame, Step::RightButton(Pressed), Step::RightButton(Released), Step::Frame]
        }
        Step::Write(text) => {
            world.write_message(EguiInputEvent { context: camera, event: egui::Event::Text(text) });
            return (Vec::new(), true);
        }
        Step::Drag(from, to) => {
            let mut steps = vec![Step::Point(from), Step::Frame, Step::Button(Pressed)];
            steps.extend((1..=10).map(|i| Step::Point(from.lerp(to, i as f32 / 10.0))));
            steps.extend([Step::Frame, Step::Button(Released), Step::Frame]);
            steps
        }
        Step::Then(steps) => steps(world),
        Step::Shoot(name) => {
            let path = player.folder.join(format!("{name}.png"));
            let take = act(move |world| {
                let canvas = world.resource::<Canvas>().0.clone();
                world.spawn(Screenshot::image(canvas)).observe(save_to_disk(path));
            });
            vec![Step::Wait(BEFORE_PICTURE), take, Step::Wait(0.2)]
        }
        Step::Do(act) => {
            act(world);
            return (Vec::new(), true);
        }
        Step::Wait(seconds) => {
            player.until = Instant::now() + Duration::from_secs_f32(seconds);
            return (Vec::new(), true);
        }
        Step::Rest(seconds) => {
            let settings = world.resource::<InPlay>().0.clone();
            world.insert_resource(settings);
            player.until = Instant::now() + Duration::from_secs_f32(seconds);
            // Nothing else would wake it.
            let (until, game) = (player.until, EventLoopProxy::clone(world.resource::<EventLoopProxyWrapper>()));
            std::thread::spawn(move || {
                std::thread::sleep(until - Instant::now());
                game.send_event(WinitUserEvent::WakeUp).expect("the game is running");
            });
            return (vec![act(|world| world.insert_resource(WinitSettings::continuous()))], true);
        }
        Step::Frame => return (Vec::new(), true),
        Step::MoveTo(place) => {
            move_to(world, camera, place);
            return (Vec::new(), true);
        }
        Step::Button(state) => {
            use_button(world, MouseButton::Left, state);
            return (Vec::new(), true);
        }
        Step::RightButton(state) => {
            use_button(world, MouseButton::Right, state);
            return (Vec::new(), true);
        }
        Step::Key(key, state) => {
            let window = window(world);
            let logical_key = meaning_of(key);
            let text = match &logical_key {
                Key::Character(text) if state.is_pressed() => Some(text.clone()),
                _ => None,
            };
            world.write_message(KeyboardInput { key_code: key, logical_key, state, text, repeat: false, window });
            return (Vec::new(), true);
        }
    };
    (steps, false)
}

fn press_at(place: Vec2) -> Vec<Step> {
    vec![
        Step::MoveTo(Some(place)),
        Step::Frame,
        Step::Button(ButtonState::Pressed),
        Step::Button(ButtonState::Released),
        Step::Frame,
        Step::MoveTo(None),
        Step::Frame,
    ]
}

fn window(world: &mut World) -> Entity {
    world.query_filtered::<Entity, With<PrimaryWindow>>().single(world).expect("there is a window")
}

fn use_button(world: &mut World, button: MouseButton, state: ButtonState) {
    let window = window(world);
    let input = MouseButtonInput { button, state, window };
    // The interface reads the first, the game the second.
    world.write_message(WindowEvent::from(input));
    world.write_message(input);
}

fn move_to(world: &mut World, camera: Entity, place: Option<Vec2>) {
    let window = window(world);
    let event = match place {
        Some(position) => {
            world.write_message(CursorMoved { window, position, delta: None });
            let position = egui::pos2(position.x, position.y);
            if let Some(mut pointer) = world.get_mut::<EguiContextPointerPosition>(camera) {
                pointer.position = position;
            }
            egui::Event::PointerMoved(position)
        }
        None => {
            world.write_message(CursorLeft { window });
            egui::Event::PointerGone
        }
    };
    world.write_message(EguiInputEvent { context: camera, event });
}

/// The middle of a button, if it is on the screen.
pub fn find(world: &mut World, name: &str) -> Option<Vec2> {
    let mut context = world.query::<&mut EguiContext>().single_mut(world).expect("there is an interface");
    let middle = context.get_mut().read_response(egui::Id::new(name))?.rect.center();
    Some(Vec2::new(middle.x, middle.y))
}

fn find_or_fail(world: &mut World, name: &str) -> Vec2 {
    find(world, name).unwrap_or_else(|| panic!("no {name}"))
}

fn seen_at(world: &mut World, place: Vec3) -> Vec2 {
    let mut state = SystemState::<Single<(&CameraRig, &Camera)>>::new(world);
    let (rig, camera) = state.get(world).expect("there is a camera").into_inner();
    rig.sight(camera.logical_viewport_size().expect("it has a size")).pixel_of(place)
}

fn meaning_of(key: KeyCode) -> Key {
    let name = format!("{key:?}");
    match key {
        KeyCode::Escape => Key::Escape,
        KeyCode::Enter => Key::Enter,
        KeyCode::Space => Key::Space,
        KeyCode::ControlLeft => Key::Control,
        KeyCode::ShiftLeft => Key::Shift,
        _ => match name.strip_prefix("Key").or(name.strip_prefix("Digit")) {
            Some(letter) => Key::Character(letter.to_lowercase().into()),
            None => Key::Unidentified(NativeKey::Unidentified),
        },
    }
}
