//! What the player does to the map with the mouse and the keyboard: building, removing, setting
//! routes, sending trains, and selecting things while no tool is chosen.

mod area_view;
mod demolition;
mod glow;
mod ground_tool;
pub mod mode;
pub mod options;
mod plant_tool;
mod scene;
mod signal_tool;
mod station_tool;
mod track_tool;
mod train_tool;
mod view;

pub use mode::TrackMode;
pub use options::{Options, SignalWish};
pub use station_tool::metres;
pub use train_tool::distance;
pub use view::{Hint, Numbers};

use crate::camera_rig::{CameraRig, CameraRigSystems};
use crate::clock::Clock;
use crate::film::{Film, Shot};
use crate::keys::{Action, Key as Letter, Keys};
use crate::landscape::Plants;
use crate::mouse::Mouse;
use crate::railway::Railway;
use crate::saves::{FileWish, Saves};
use crate::scenarios::SCENARIOS;
use crate::settings::Settings;
use crate::signals::{ElectricSigns, LimitSigns, foot_of};
use crate::terrain::Terrain;
use crate::tracks::{Overheads, TracksSystems};
use crate::ui::{Interface, Menu, MenuWish};
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::prelude::*;
use bevy::window::RequestRedraw;
use bevy_egui::input::EguiWantsInput;
use ground_tool::GroundTool;
use plant_tool::PlantTool;
use scene::{Preview, Scene, TRAIN_PICK};
use signal_tool::{IN_NEUTRAL, SignalTool, find_signal};
use sim::math::min_by_key;
use sim::signals::{LimitSign, SignalType, TrackSignal};
use sim::tracks::electrification;
use sim::trains::{Fleet, Timetable, find_uncoupling_problem};
use station_tool::{StationTool, find_building, find_platform};
use track_tool::TrackTool;
use train_tool::TrainTool;

/// Pixels the mouse has to move with its button down to count as dragging.
const DRAG_PIXELS: f32 = 25.0;

/// Choose the shots of a film.
const SHOT_KEYS: [KeyCode; Shot::ALL.len()] =
    [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4, KeyCode::Digit5, KeyCode::Digit6];

pub struct ToolsPlugin;

impl Plugin for ToolsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Tools>()
            .init_resource::<Wishes>()
            .init_resource::<Saves>()
            .add_plugins(view::ViewPlugin)
            .add_systems(Update, act.in_set(ToolsSystems).before(TracksSystems).before(CameraRigSystems));
    }
}

/// Afterwards everything the player has asked for is done.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ToolsSystems;

/// Something the player wants to happen, picked in the interface or by a key.
#[derive(Clone, Debug, PartialEq)]
pub enum Wish {
    /// Chooses a tool, or drops it if it is chosen already.
    Toggle(TrackMode),
    ShowNextTunnel,
    Undo,
    ToggleGrid,
    ToggleRoster,
    ToggleStations,
    ToggleCategories,
    /// Moves a category up, or else down.
    ShiftCategory(i32, bool),
    AddCategory(String),
    RenameCategory(i32, String),
    RemoveCategory(i32),
    /// For the selected train. None lets it go by its vehicles.
    GiveCategory(Option<i32>),
    ToggleTimetables,
    ToggleGraph,
    OpenTimetable(i32),
    AddTimetable,
    /// Takes the place of the one with its number.
    ChangeTimetable(Timetable),
    RemoveTimetable(i32),
    /// Adds a station to a timetable, given by their numbers.
    AddCall(i32, i32),
    /// From now on clicks on the map add stations to this timetable.
    CollectCalls(Option<i32>),
    EstimateTimes(i32),
    /// For the selected train.
    GiveTimetable(Option<i32>),
    ResumeTimetable,
    SetTime(u32),
    Deselect,
    RemoveSelected,
    ChangeSignal {
        kind: SignalType,
        speed: i32,
        is_hung: bool,
    },
    TurnSignal,
    /// A vehicle of the selected train, by its place in it.
    PickCar(usize),
    /// Divides the selected train before a vehicle.
    Uncouple(usize),
    /// Loads a wagon of the selected train, given by its number, or all of them, or else empties them.
    Load(Option<i32>, bool),
    CallOn,
    StopTrain,
    RenameStation(i32, String),
    /// An empty name gives it back the one by its place.
    NameSignal(i32, String),
    /// Watches the selected train.
    Film,
    Shoot(Shot),
    LeaveFilm,
    File(FileWish),
    Menu(MenuWish),
    /// Selects a vehicle, given by the numbers of its train and its own, and looks at it.
    ShowCar(i32, i32),
    /// Selects a station and looks at it.
    ShowStation(i32),
    ShowSignal(i32),
    /// Looks at the middle of a segment.
    ShowTrack(i32),
    /// Opens the large diagram of a station, or closes it.
    ToggleDiagram(i32),
    LookAtSelected,
}

/// What is still to be done.
#[derive(Resource, Debug, Default)]
pub struct Wishes(pub Vec<Wish>);

/// What the player has clicked on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Selection {
    #[default]
    Nothing,
    Signal(i32),
    /// The numbers of a train and of a vehicle in it, if one was clicked.
    Train(i32, Option<i32>),
    Platform(i32),
    Building(i32),
    /// A station or a stop as a whole.
    Station(i32),
}

impl Selection {
    /// Nothing if it is gone.
    fn still_in(self, fleet: &Fleet) -> Self {
        let network = fleet.network();
        let is_there = match self {
            Self::Nothing => true,
            Self::Signal(id) => network.signals().contains_key(&id),
            Self::Train(id, _) => fleet.trains().contains_key(&id),
            Self::Platform(id) => network.platforms().contains_key(&id),
            Self::Building(id) => network.buildings().contains_key(&id),
            Self::Station(id) => fleet.control().station(id).is_some(),
        };
        if is_there { self } else { Self::Nothing }
    }

    /// Where it is, if it is there.
    fn place(self, fleet: &Fleet) -> Option<Vec2> {
        let network = fleet.network();
        match self.still_in(fleet) {
            Self::Nothing => None,
            Self::Signal(id) => Some(foot_of(network, &network.signals()[&id])),
            Self::Train(id, car) => {
                let train = fleet.train(id);
                let stances = fleet.stances_of(train);
                let index = train.cars().iter().position(|c| Some(c.id) == car).unwrap_or(stances.len() / 2);
                Some(stances[index].middle())
            }
            Self::Platform(id) => {
                let platform = &network.platforms()[&id];
                let middle = platform.length() / 2.0;
                Some(platform.point_at(middle, platform.width_at(middle) / 2.0))
            }
            Self::Building(id) => Some(network.buildings()[&id].place),
            Self::Station(id) => fleet.control().station(id).map(|station| station.middle(network)),
        }
    }
}

/// How often the track and the trains have been changed.
type Changes = (u64, u64);

fn changes_of(fleet: &Fleet) -> Changes {
    (fleet.network().revision(), fleet.recouplings())
}

#[derive(Resource, Debug, Default)]
pub struct Tools {
    mode: TrackMode,
    pub options: Options,
    selection: Selection,
    tracks: TrackTool,
    signals: SignalTool,
    stations: StationTool,
    plants: PlantTool,
    ground: GroundTool,
    trains: TrainTool,
    /// The train that has got a point to go to since the tool was chosen. The next one comes after it.
    adds_to: Option<i32>,
    /// Where the button went down, if that click started a track or a part of a station.
    drag_from: Option<Vec2>,
    /// Trains placed since the last change to the track, so that undo takes them away first. Undoing
    /// it later would take away vehicles that are part of another train by now.
    placed: Vec<i32>,
    placed_after: Changes,
    next_tunnel: usize,
    /// The timetable that gets the stations that are clicked.
    collects_for: Option<i32>,
}

impl Tools {
    pub fn mode(&self) -> TrackMode {
        self.mode
    }

    pub fn selection(&self) -> Selection {
        self.selection
    }

    /// The selected vehicle, by its number.
    pub fn selected_car(&self) -> Option<i32> {
        if let Selection::Train(_, car) = self.selection { car } else { None }
    }

    pub fn collects_calls_for(&self) -> Option<i32> {
        self.collects_for
    }

    /// Whether something has its start but not its end yet.
    fn is_building(&self) -> bool {
        self.tracks.has_start() || self.stations.has_start()
    }

    pub fn toggle(&mut self, mode: TrackMode) {
        self.set_mode(if self.mode == mode { TrackMode::Off } else { mode });
    }

    pub fn set_mode(&mut self, mode: TrackMode) {
        self.mode = mode;
        self.adds_to = None;
        self.collects_for = None;
        self.tracks.cancel();
        self.signals.cancel();
        self.stations.cancel();
        self.plants.end();
        self.ground.end();
        if mode != TrackMode::Off && !mode.is_errand() {
            self.selection = Selection::Nothing;
        }
    }

    /// Drops the tool and whatever is selected, before another game is loaded.
    pub fn reset(&mut self) {
        self.set_mode(TrackMode::Off);
        self.selection = Selection::Nothing;
        self.placed.clear();
    }

    fn deselect(&mut self) {
        self.selection = Selection::Nothing;
        if self.mode.is_errand() {
            self.set_mode(TrackMode::Off);
        }
    }

    /// Forgets what is gone.
    fn settle(&mut self, fleet: &Fleet) {
        self.selection = self.selection.still_in(fleet);
        self.collects_for = self.collects_for.filter(|id| fleet.timetables().contains_key(id));
        if self.mode.is_errand() && !matches!(self.selection, Selection::Train(..)) {
            self.set_mode(TrackMode::Off);
        }
    }

    /// Takes back one step: what was begun, then the tool, or else what is selected. Tells whether there was any.
    fn go_back(&mut self) -> bool {
        if self.tracks.cancel() || self.collects_for.take().is_some() {
            return true;
        }
        if self.mode == TrackMode::Off {
            let was_selected = self.selection != Selection::Nothing;
            self.deselect();
            return was_selected;
        }
        if !self.signals.cancel() && !self.stations.cancel() {
            self.set_mode(TrackMode::Off);
        }
        true
    }

    /// Does whatever R does to the tool.
    fn vary(&mut self) {
        match self.mode {
            TrackMode::Lay => self.tracks.change_side(),
            TrackMode::Crossover => self.tracks.flip_crossover(),
            TrackMode::Train => self.trains.turn(),
            TrackMode::Building => self.stations.turn(),
            TrackMode::Plant => self.plants.vary(),
            TrackMode::Ground => self.options.ground = self.options.ground.next(),
            _ => self.signals.flip(),
        }
    }

    fn undo(&mut self, fleet: &mut Fleet) {
        // The joint a chain continues from may vanish.
        self.tracks.cancel();
        self.stations.cancel();
        self.plants.end();
        self.ground.end();
        if self.placed_after == changes_of(fleet) {
            while let Some(id) = self.placed.pop() {
                if fleet.trains().contains_key(&id) {
                    fleet.remove(id);
                    return;
                }
            }
        }
        fleet.edit(|network| network.undo());
    }

    fn select(&mut self, fleet: &Fleet, scene: &Scene) {
        let (network, ground) = (fleet.network(), scene.ground());
        self.selection = if let Some(train) = fleet.find(ground, TRAIN_PICK) {
            let stances = fleet.stances_of(train);
            let cars = train.cars().iter().zip(&stances);
            let nearest = min_by_key(cars, |(_, stance)| stance.middle().distance(ground));
            Selection::Train(train.id(), nearest.map(|(car, _)| car.id))
        } else if let Some(signal) = find_signal(network, ground, scene.pick_range()) {
            Selection::Signal(signal.id)
        } else if let Some(building) = find_building(network, ground) {
            Selection::Building(building.id)
        } else if let Some(platform) = find_platform(network, ground) {
            Selection::Platform(platform.id)
        } else {
            Selection::Nothing
        };
    }

    fn click(&mut self, fleet: &mut Fleet, scene: &Scene) {
        let options = &self.options;
        match self.mode {
            TrackMode::Off => match self.collects_for {
                Some(timetable) => {
                    if let Ok(station) = find_station(fleet, scene) {
                        fleet.add_call(timetable, station);
                    }
                }
                None => self.select(fleet, scene),
            },
            TrackMode::Destination | TrackMode::Couple => {
                let Selection::Train(id, _) = self.selection.still_in(fleet) else { return };
                let adds = self.adds_to == Some(id);
                match train_tool::send(fleet, id, self.mode, scene, adds) {
                    // Nothing can come after coupling.
                    Some(plan) if plan.destination.couple_to.is_none() => self.adds_to = Some(id),
                    Some(_) => self.set_mode(TrackMode::Off),
                    None => {}
                }
            }
            TrackMode::Lay => self.tracks.lay(fleet, scene, options),
            TrackMode::Crossover => self.tracks.build_crossover(fleet, scene, options),
            TrackMode::Paint => track_tool::refit(fleet, scene, options),
            TrackMode::Train => {
                if fleet.find(scene.ground(), TRAIN_PICK).is_some() {
                    self.select(fleet, scene);
                } else if let Some(id) = self.trains.place(fleet, scene, options) {
                    if self.placed_after != changes_of(fleet) {
                        self.placed.clear();
                        self.placed_after = changes_of(fleet);
                    }
                    self.placed.push(id);
                    // The next step is to plan its trip.
                    self.selection = Selection::Train(id, None);
                }
            }
            TrackMode::Signal => self.signals.place(fleet, scene, options.signal),
            TrackMode::Route => self.signals.click_route(fleet, scene),
            TrackMode::Occupy => signal_tool::occupy(fleet, scene),
            TrackMode::Platform | TrackMode::Crosswalk | TrackMode::Building => {
                self.stations.click(self.mode, fleet, scene, options);
            }
            TrackMode::Plant => {
                self.plants.begin(false, fleet, scene, options);
            }
            TrackMode::Ground => {
                if self.ground.begin(fleet, scene, options) {
                    // Undo takes the paint away before trains that were there first.
                    self.placed.clear();
                }
            }
            TrackMode::Remove => demolition::click(fleet, scene, options, &mut self.plants),
        }
    }

    /// The button is let go. Dragging from start to end is as good as two clicks.
    fn release(&mut self, fleet: &mut Fleet, scene: Option<&Scene>) {
        if self.is_building()
            && let (Some(from), Some(scene)) = (self.drag_from, scene)
            && scene.mouse.distance(from) > DRAG_PIXELS
        {
            self.click(fleet, scene);
        }
        self.drag_from = None;
        self.plants.end();
        self.ground.end();
    }

    /// Shows what a click would do and returns the hint for it.
    fn preview(&self, fleet: &Fleet, scene: &Scene, preview: &mut Preview) -> String {
        let (network, options) = (fleet.network(), &self.options);
        match self.mode {
            TrackMode::Off if self.collects_for.is_some() => match find_station(fleet, scene) {
                Ok(station) => {
                    let name = fleet.station_named(station).unwrap_or_default();
                    format!("{name}. Klepnutím ji přidáš do jízdního řádu")
                }
                Err(problem) => problem.into(),
            },
            TrackMode::Off => describe(fleet, scene),
            TrackMode::Destination | TrackMode::Couple => match self.selection.still_in(fleet) {
                Selection::Train(id, _) => {
                    let adds = self.adds_to == Some(id);
                    train_tool::preview_destination(fleet, id, self.mode, scene, adds, preview)
                }
                _ => String::new(),
            },
            TrackMode::Lay => self.tracks.preview_laying(network, scene, options, preview),
            TrackMode::Crossover => self.tracks.preview_crossover(network, scene, options, preview),
            TrackMode::Paint => track_tool::preview_refit(fleet, scene, options, preview),
            TrackMode::Remove => demolition::preview(fleet, scene, options, preview),
            TrackMode::Train => self.trains.preview_placing(fleet, scene, options, preview),
            TrackMode::Signal => self.signals.preview_placing(fleet, scene, options.signal, preview),
            TrackMode::Route => self.signals.preview_route(fleet, scene, preview),
            TrackMode::Occupy => signal_tool::preview_occupying(fleet, scene, preview),
            TrackMode::Platform | TrackMode::Crosswalk | TrackMode::Building => {
                self.stations.preview(self.mode, network, scene, options, preview)
            }
            TrackMode::Plant => self.plants.preview_planting(network, scene, options, preview),
            TrackMode::Ground => ground_tool::preview(network.map(), scene, options, preview),
        }
    }

    /// Returns why it cannot be done, if it is about the selected signal.
    fn change_signal(&mut self, fleet: &mut Fleet, kind: SignalType, speed: i32, is_hung: bool) -> Option<String> {
        let Selection::Signal(id) = self.selection else { return None };
        let network = fleet.network();
        let signal = network.signals().get(&id)?;
        let changed = TrackSignal { kind, ..*signal };
        let is_same = (kind, speed) == (signal.kind, signal.speed);
        let mut problem = if is_same { None } else { fleet.find_stopping_problem(id) };
        if kind == SignalType::Block && signal.kind != kind {
            problem = problem.or_else(|| fleet.control().find_fault(&changed));
        }
        let place = network.nodes()[&signal.node_id];
        if changed.is_main() && electrification::is_inside_neutral(network, &network.anchor_at_node(&place)) {
            problem = problem.or_else(|| Some(IN_NEUTRAL.into()));
        }
        if problem.is_none() {
            fleet.edit(|network| network.change_signal(id, kind, speed, is_hung));
        }
        problem
    }

    /// Returns why it cannot be done, if there is a reason worth telling.
    fn turn_signal(&mut self, fleet: &mut Fleet) -> Option<String> {
        let Selection::Signal(id) = self.selection.still_in(fleet) else { return None };
        if !fleet.network().can_turn_signal(id) {
            return None;
        }
        let problem = fleet.find_stopping_problem(id);
        if problem.is_none() {
            self.selection = Selection::Signal(fleet.edit(|network| network.turn_signal(id)).id);
        }
        problem
    }

    /// Returns why it cannot be done, if there is a reason.
    fn remove_selected(&mut self, fleet: &mut Fleet) -> Option<String> {
        match self.selection.still_in(fleet) {
            // A station goes with its platforms, buildings and signals.
            Selection::Nothing | Selection::Station(_) => return None,
            Selection::Signal(id) => {
                if let Some(problem) = fleet.find_stopping_problem(id) {
                    return Some(problem);
                }
                fleet.edit(|network| network.remove_signal(id));
            }
            Selection::Train(id, _) => fleet.remove(id),
            Selection::Platform(id) => fleet.edit(|network| network.remove_platform(id)),
            Selection::Building(id) => fleet.edit(|network| network.remove_building(id)),
        }
        self.deselect();
        None
    }
}

/// The station under the mouse, or why no train can call there.
fn find_station(fleet: &Fleet, scene: &Scene) -> Result<i32, &'static str> {
    /// Metres from the nearest track.
    const NEAR: f32 = 30.0;
    let (network, ground) = (fleet.network(), scene.ground());
    // A tunnel stands for the station that its line leads to.
    if let Some(tunnel) = network.tunnels().iter().find(|tunnel| tunnel.hill().contains(ground)) {
        let beyond = fleet.control().stations().iter().filter(|station| station.is_beyond);
        let nearest = min_by_key(beyond, |station| station.middle(network).distance(tunnel.portal));
        return nearest.map(|station| station.id).ok_or("Z tohohle tunelu žádné vlaky nejezdí");
    }
    let platform = find_platform(network, ground).map(|platform| platform.station_id);
    let id = platform.or_else(|| find_building(network, ground).map(|building| building.station_id)).or_else(|| {
        let segment = network.find(ground, NEAR)?.segment_id;
        // Two stops may be on one piece of track.
        let there = fleet.control().stations().iter().filter(|station| station.segments.contains(&segment));
        min_by_key(there, |station| station.middle(network).distance(ground)).map(|station| station.id)
    });
    let id = id.ok_or("Klepni na stanici, její kolej nebo nástupiště")?;
    network.stations().contains_key(&id).then_some(id).ok_or("Tahle stanice nemá nástupiště ani budovu")
}

/// What is under the mouse while no tool is chosen.
fn describe(fleet: &Fleet, scene: &Scene) -> String {
    let (network, ground) = (fleet.network(), scene.ground());
    if let Some(train) = fleet.find(ground, TRAIN_PICK) {
        return format!("{}. Klepnutím vybereš", fleet.name_of(train));
    }
    if let Some(signal) = find_signal(network, ground, scene.pick_range()) {
        let name = crate::ui::full_name_of(fleet, signal);
        return if signal.kind.is_speed_board() {
            format!("{name}, {} km/h", signal.speed)
        } else if signal.kind == SignalType::EtcsLocation {
            name
        } else {
            format!("{name}: {}", fleet.control().aspect_of(signal).describe())
        };
    }
    let station = |id: i32| network.stations().get(&id).map(|station| &station.name);
    if let Some(building) = find_building(network, ground)
        && let Some(home) = station(building.station_id)
    {
        return format!("{}, stanice {home}. Klepnutím vybereš", building.kind.name());
    }
    if let Some(platform) = find_platform(network, ground)
        && let Some(home) = station(platform.station_id)
    {
        return format!("Nástupiště {}, stanice {home}. Klepnutím vybereš", platform.number);
    }
    if let Some(sign) = scene.signs.find_under(&scene.sight, scene.mouse) {
        return sign.describe().into();
    }
    let limit = scene.limits.find_under(&scene.sight, scene.mouse);
    limit.map_or_else(String::new, |_| LimitSign::describe().into())
}

/// Everything the player does with the mouse and the keyboard comes in here.
#[derive(bevy::ecs::system::SystemParam)]
struct Hands<'w, 's> {
    mouse: Res<'w, Mouse>,
    buttons: Res<'w, ButtonInput<MouseButton>>,
    codes: Res<'w, ButtonInput<KeyCode>>,
    keys: MessageReader<'w, 's, KeyboardInput>,
    interface: Res<'w, EguiWantsInput>,
}

impl Hands<'_, '_> {
    fn is_ctrl(&self) -> bool {
        self.codes.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight])
    }

    fn is_shift(&self) -> bool {
        self.codes.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight])
    }

    fn scene<'a>(&self, mouse: Vec2, rig: &CameraRig, screen: Vec2, land: &'a Land) -> Scene<'a> {
        Scene {
            overheads: &land.overheads,
            plants: &land.plants,
            signs: &land.signs,
            limits: &land.limits,
            sight: rig.sight(screen),
            limit: rig.limit(),
            mouse,
            is_ctrl: self.is_ctrl(),
            is_shift: self.is_shift(),
        }
    }
}

/// What stands on the map without being in the network.
#[derive(bevy::ecs::system::SystemParam)]
struct Land<'w> {
    overheads: Res<'w, Overheads>,
    plants: Res<'w, Plants>,
    signs: Res<'w, ElectricSigns>,
    limits: Res<'w, LimitSigns>,
}

fn act(
    mut hands: Hands,
    mut tools: ResMut<Tools>,
    mut railway: ResMut<Railway>,
    mut wishes: ResMut<Wishes>,
    mut interface: ResMut<Interface>,
    (mut clock, mut saves, mut film): (ResMut<Clock>, ResMut<Saves>, ResMut<Film>),
    mut terrain: ResMut<Terrain>,
    mut settings: ResMut<Settings>,
    view: Single<(&mut CameraRig, &Camera)>,
    land: Land,
    (mut redraw, mut exit): (MessageWriter<RequestRedraw>, MessageWriter<AppExit>),
) {
    let (mut rig, camera) = view.into_inner();
    let mut wishes = std::mem::take(&mut wishes.bypass_change_detection().0);
    let game = railway.bypass_change_detection();
    if interface.menu.is_some() {
        for key in hands.keys.read().filter(|key| key.state == ButtonState::Pressed && !key.repeat) {
            let is_free = !hands.interface.wants_keyboard_input();
            if let (Some(menu), Some(letter)) = (&mut interface.menu, Letter::pressed(key))
                && let Some(action) = menu.take_awaited()
            {
                settings.keys.assign(action, letter);
                continue;
            }
            let mut is_first = || interface.menu.as_mut().is_some_and(|menu| !menu.go_back());
            if key.logical_key == Key::Escape && is_free && is_first() {
                wishes.push(Wish::Menu(MenuWish::Close));
            }
        }
        if !wishes.is_empty() {
            for wish in wishes {
                match wish {
                    Wish::Menu(wish) => {
                        choose(wish, game, &mut tools, &mut interface, &mut clock, &mut saves, &mut rig, &mut exit);
                    }
                    Wish::File(wish) => {
                        saves.perform(wish, game, &mut tools, &mut interface, &mut rig);
                        if interface.menu.is_none() {
                            clock.set_speed(1);
                        }
                    }
                    _ => {}
                }
            }
            tools.set_changed();
            railway.set_changed();
        }
        redraw.write(RequestRedraw);
        return;
    }
    if film.is_on() {
        direct(&mut film, &mut hands, &settings.keys, wishes, &mut clock, &game.fleet, &mut rig);
        redraw.write(RequestRedraw);
        return;
    }
    let mut has_acted = !wishes.is_empty();
    // Drawing is only told of changes when there may be some.
    let hand = tools.bypass_change_detection();
    let selected = hand.selection;

    if hands.interface.wants_keyboard_input() {
        hands.keys.clear();
    }
    let is_ctrl = hands.is_ctrl();
    for key in hands.keys.read().filter(|key| key.state == ButtonState::Pressed) {
        match &key.logical_key {
            Key::Escape => {
                if !key.repeat && !interface.close_popups() && !hand.go_back() && !interface.close_windows() {
                    wishes.push(Wish::Menu(MenuWish::Open));
                }
                has_acted = true;
            }
            Key::Character(text) => {
                let letter = text.chars().next().and_then(|letter| letter.to_uppercase().next()).unwrap_or(' ');
                let action = settings.keys.action_of(letter).filter(|_| !is_ctrl && !key.repeat);
                let wish = match action {
                    Some(action) => wish_of(action, hand, &game.fleet),
                    None if is_ctrl => wish_with_ctrl(letter, key.repeat),
                    None => None,
                };
                if let Some(wish) = wish {
                    interface.close_popups();
                    wishes.push(wish);
                    has_acted = true;
                } else if action == Some(Action::Vary) {
                    hand.vary();
                    has_acted = true;
                }
            }
            _ => {}
        }
    }
    for wish in wishes {
        match wish {
            Wish::SetTime(speed) => clock.set_speed(speed),
            Wish::ToggleGrid => terrain.is_grid_visible = !terrain.is_grid_visible,
            Wish::ToggleRoster => interface.toggle_roster(),
            Wish::ToggleCategories => interface.toggle_categories(),
            Wish::ToggleStations => interface.toggle_stations(),
            Wish::ToggleTimetables => interface.toggle_timetables(),
            Wish::ToggleGraph => interface.toggle_graph(),
            Wish::OpenTimetable(id) => interface.open_timetables(Some(id)),
            Wish::ToggleDiagram(id) => interface.toggle_diagram(id),
            Wish::ShowNextTunnel => {
                let tunnels = [game.map().tunnels(), game.network().tunnels().to_vec()].concat();
                if !tunnels.is_empty() {
                    rig.jump_to(tunnels[hand.next_tunnel % tunnels.len()].portal, None);
                    hand.next_tunnel += 1;
                }
            }
            Wish::Film => {
                if let Selection::Train(id, _) = hand.selection.still_in(&game.fleet) {
                    hand.set_mode(TrackMode::Off);
                    let mut stances = game.fleet.stances_of(game.fleet.train(id)).into_iter();
                    if stances.any(|at| game.map().has(at.middle(), 0.0)) {
                        film.start(id);
                    } else {
                        interface.announce("Vlak je ještě za tunelem. Počkej, až vyjede".into(), hand.mode);
                    }
                }
            }
            Wish::Menu(MenuWish::Open) => {
                interface.menu = Some(Menu::new(Some(clock.speed())));
                interface.close_windows();
                clock.set_speed(0);
            }
            Wish::File(wish) => saves.perform(wish, game, hand, &mut interface, &mut rig),
            wish => perform(wish, hand, game, &mut interface, &mut rig),
        }
    }

    // Without its window nobody would see what is added.
    if hand.collects_for != interface.open_timetable() {
        hand.collects_for = None;
    }

    let mut on_map = hands.mouse.on_map();
    // A click beside an open menu only closes it.
    if hands.buttons.any_just_pressed([MouseButton::Left, MouseButton::Right])
        && on_map.is_some()
        && interface.close_popups()
    {
        on_map = None;
        has_acted = true;
    }
    if let Some(screen) = camera.logical_viewport_size() {
        let scene = |mouse| hands.scene(mouse, &rig, screen, &land);
        let fleet = &mut game.fleet;
        if hands.buttons.just_pressed(MouseButton::Left)
            && let Some(mouse) = on_map
        {
            let was_building = hand.is_building();
            hand.click(fleet, &scene(mouse));
            hand.drag_from = (!was_building && hand.is_building()).then_some(mouse);
            has_acted = true;
        }
        if hands.buttons.just_released(MouseButton::Left) {
            hand.release(fleet, hands.mouse.at().map(scene).as_ref());
            has_acted = true;
        } else if hand.plants.is_working()
            && let Some(mouse) = on_map
        {
            has_acted |= hand.plants.drag(fleet, &scene(mouse), &hand.options);
        } else if hand.ground.is_working()
            && let Some(mouse) = on_map
            && hand.ground.drag(fleet, &scene(mouse), &hand.options)
        {
            hand.placed.clear();
            has_acted = true;
        }
        if hands.buttons.just_pressed(MouseButton::Right) && on_map.is_some() {
            hand.go_back();
            has_acted = true;
        }
    }

    hand.settle(&game.fleet);
    if has_acted || hand.selection != selected {
        tools.set_changed();
        railway.set_changed();
        redraw.write(RequestRedraw);
    }
}

/// Does what the player has chosen in the main menu.
fn choose(
    wish: MenuWish,
    game: &mut Railway,
    tools: &mut Tools,
    interface: &mut Interface,
    clock: &mut Clock,
    saves: &mut Saves,
    rig: &mut CameraRig,
    exit: &mut MessageWriter<AppExit>,
) {
    let (railway, view) = match wish {
        MenuWish::Open => return,
        MenuWish::Close => {
            // There is nothing to go back to before the first game.
            if let Some(speed) = interface.menu.as_ref().and_then(|menu| menu.speed_before) {
                interface.menu = None;
                interface.saves = None;
                clock.set_speed(speed);
            }
            return;
        }
        MenuWish::Quit => {
            exit.write(AppExit::Success);
            return;
        }
        MenuWish::Begin { map, catenary } => (Railway::with_line(map, catenary), None),
        MenuWish::BeginScenario(i) => SCENARIOS[i].begin(),
    };
    *game = railway;
    tools.reset();
    interface.begin_anew();
    saves.forget_name();
    rig.enter(game.map(), view);
    clock.set_speed(1);
}

/// Does what the player wants while a film runs.
fn direct(
    film: &mut Film,
    hands: &mut Hands,
    keys: &Keys,
    wishes: Vec<Wish>,
    clock: &mut Clock,
    fleet: &Fleet,
    rig: &mut CameraRig,
) {
    let mut is_over = false;
    let is_shift = hands.is_shift();
    for key in hands.keys.read().filter(|key| key.state == ButtonState::Pressed && !key.repeat) {
        // By place, as the number row gives letters on a Czech keyboard. With Shift they choose the speed of time.
        if let Some(shot) = SHOT_KEYS.iter().position(|code| *code == key.key_code && !is_shift) {
            film.show(Shot::ALL[shot]);
        }
        is_over |= match &key.logical_key {
            Key::Escape => true,
            Key::Character(text) => text.eq_ignore_ascii_case(&keys.letter(Action::Film).to_string()),
            _ => false,
        };
    }
    for wish in wishes {
        match wish {
            Wish::Shoot(shot) => film.show(shot),
            Wish::SetTime(speed) => clock.set_speed(speed),
            Wish::LeaveFilm => is_over = true,
            _ => {}
        }
    }
    if is_over {
        if let Some(train) = film.train().and_then(|id| fleet.trains().get(&id)) {
            rig.jump_to(fleet.stances_of(train)[0].middle(), None);
        }
        film.stop();
    }
}

/// These are the same whatever keys the player has chosen.
fn wish_with_ctrl(letter: char, is_repeated: bool) -> Option<Wish> {
    match letter {
        'Z' => Some(Wish::Undo),
        'S' if !is_repeated => Some(Wish::File(FileWish::SaveAgain)),
        _ => None,
    }
}

fn wish_of(action: Action, tools: &Tools, fleet: &Fleet) -> Option<Wish> {
    let has_engine = matches!(tools.selection.still_in(fleet), Selection::Train(id, _) if fleet.train(id).is_powered());
    match action {
        Action::ShowRoster => Some(Wish::ToggleRoster),
        Action::ShowStations => Some(Wish::ToggleStations),
        Action::ShowNextTunnel => Some(Wish::ShowNextTunnel),
        Action::Film => Some(Wish::Film),
        Action::Tool(mode) => (!mode.is_errand() || has_engine).then_some(Wish::Toggle(mode)),
        _ => None,
    }
}

fn perform(wish: Wish, tools: &mut Tools, game: &mut Railway, interface: &mut Interface, rig: &mut CameraRig) {
    let fleet = &mut game.fleet;
    let train = match tools.selection.still_in(fleet) {
        Selection::Train(id, _) => Some(id),
        _ => None,
    };
    let problem = match wish {
        Wish::ChangeSignal { kind, speed, is_hung } => tools.change_signal(fleet, kind, speed, is_hung),
        Wish::TurnSignal => tools.turn_signal(fleet),
        Wish::RemoveSelected => tools.remove_selected(fleet),
        _ => None,
    };
    if let Some(problem) = problem {
        interface.refuse(problem, tools.selection);
    }
    match (wish, train) {
        (Wish::Toggle(mode), _) => tools.toggle(mode),
        (Wish::Undo, _) => tools.undo(fleet),
        (Wish::Deselect, _) => tools.deselect(),
        (Wish::RenameStation(id, name), _) => fleet.name_station(id, &name),
        (Wish::ShowStation(id), _) => {
            if let Some(station) = fleet.control().station(id) {
                // A large one does not fit on the screen, so it shows its middle.
                let size = (station.length * 0.5).clamp(90.0, 450.0);
                rig.jump_to(station.middle(fleet.network()), Some(size));
                tools.set_mode(TrackMode::Off);
                tools.selection = Selection::Station(id);
            }
        }
        (Wish::ShowSignal(id), _) if fleet.network().signals().contains_key(&id) => {
            tools.set_mode(TrackMode::Off);
            tools.selection = Selection::Signal(id);
            rig.jump_to(foot_of(fleet.network(), &fleet.network().signals()[&id]), None);
        }
        (Wish::ShowTrack(id), _) if fleet.network().has_segment(id) => {
            let curve = fleet.network().curve(id);
            rig.jump_to(curve.point_at(curve.length / 2.0), None);
        }
        (Wish::LookAtSelected, _) => {
            if let Some(place) = tools.selection.place(fleet) {
                rig.jump_to(place, None);
            }
        }
        (Wish::NameSignal(id, name), _) => fleet.edit(|network| network.name_signal(id, &name)),
        (Wish::ShowCar(id, car), _) if fleet.trains().contains_key(&id) => {
            tools.set_mode(TrackMode::Off);
            tools.selection = Selection::Train(id, Some(car));
            let train = fleet.train(id);
            let index = train.cars().iter().position(|c| c.id == car).unwrap_or(0);
            rig.jump_to(fleet.stances_of(train)[index].middle(), None);
        }
        (Wish::PickCar(index), Some(id)) => {
            tools.selection = Selection::Train(id, fleet.train(id).cars().get(index).map(|car| car.id));
        }
        (Wish::Uncouple(index), Some(id)) if find_uncoupling_problem(fleet.train(id)).is_none() => {
            // What cannot be parted now stays as it is.
            let _ = fleet.uncouple(id, index);
        }
        (Wish::Load(car, is_loaded), Some(id)) => {
            if let Err(problem) = fleet.set_loaded(id, car, is_loaded) {
                interface.announce(problem.into(), tools.mode);
            }
        }
        (Wish::ShiftCategory(id, is_up), _) => fleet.change_categories(|list| list.shift(id, is_up)),
        (Wish::AddCategory(name), _) => {
            if fleet.change_categories(|list| list.add(&name)).is_none() {
                interface.announce(format!("Kategorie {} už v seznamu je", name.trim()), tools.mode);
            }
        }
        (Wish::RenameCategory(id, name), _) => {
            if !fleet.change_categories(|list| list.rename(id, &name)) {
                interface.announce("Název musí být vyplněný a jiný než ostatní".into(), tools.mode);
            }
        }
        (Wish::RemoveCategory(id), _) => _ = fleet.remove_category(id),
        (Wish::GiveCategory(category), Some(id)) => fleet.set_category(id, category),
        (Wish::AddTimetable, _) => {
            let id = fleet.add_timetable();
            interface.open_timetables(Some(id));
        }
        (Wish::ChangeTimetable(changed), _) => fleet.change_timetable(changed.id, |own| *own = changed),
        (Wish::RemoveTimetable(id), _) => fleet.remove_timetable(id),
        (Wish::AddCall(id, station), _) => {
            if !fleet.add_call(id, station) {
                interface.announce("V této stanici vlak už je. Vyber jinou".into(), tools.mode);
            }
        }
        (Wish::CollectCalls(timetable), _) => {
            tools.set_mode(TrackMode::Off);
            tools.collects_for = timetable;
        }
        (Wish::EstimateTimes(id), _) => match fleet.estimate_times(id) {
            Ok(calls) => fleet.change_timetable(id, |timetable| timetable.calls = calls),
            Err(problem) => interface.announce(problem, tools.mode),
        },
        (Wish::GiveTimetable(timetable), Some(id)) => fleet.give_timetable(id, timetable),
        (Wish::ResumeTimetable, Some(id)) => fleet.resume_timetable(id),
        (Wish::CallOn, Some(id)) => fleet.call_on(id),
        (Wish::StopTrain, Some(id)) => fleet.stop(id),
        _ => {}
    }
}
