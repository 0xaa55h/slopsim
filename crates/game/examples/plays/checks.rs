//! Uses every tool as a player would, and checks what comes of it.

use super::{film, fleet, look_at, pass as pass_until, with_rig, zoom};
use crate::common::player::Step::{self, Click, Drag, Frame, Point, PointAt, RightClick, Tap, TapWith, Wait, Write};
use crate::common::player::{act, press, shoot, then};
use bevy::ecs::message::MessageCursor;
use bevy::input::ButtonState;
use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::input::touch::TouchPhase;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use bevy_egui::EguiManagedTextures;
use game::camera_rig::{CameraRig, MAX_SIZE, MIN_SIZE};
use game::clock::Clock;
use game::film::{Film, Shot};
use game::keys::Action;
use game::landscape::Plants;
use game::railway::Railway;
use game::settings::{Settings, SettingsFile};
use game::signals::ElectricSigns;
use game::terrain::Terrain;
use game::tools::{Selection, Tools, TrackMode};
use game::tracks::Overheads;
use game::ui::{Interface, Menu};
use sim::map::{Map, PlantKind};
use sim::math::right_of;
use sim::signals::SignalType;
use sim::stations::{BuildingKind, PlatformWish, StationStyle};
use sim::tile_grid::GroundType;
use sim::tracks::overhead::SignalMount;
use sim::tracks::{Catenary, TrackAnchor, TrackCurve, TrackEquipment, TrackNetwork, planner};
use sim::trains::{self, Fleet, Train, Vehicle};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

pub static FAILURES: AtomicUsize = AtomicUsize::new(0);

/// Numbers to compare with later.
#[derive(Resource, Default)]
struct Notes(BTreeMap<&'static str, f32>);

fn note(name: &'static str, count: impl FnOnce(&mut World) -> f32 + Send + Sync + 'static) -> Step {
    act(move |world| {
        let number = count(world);
        world.get_resource_or_init::<Notes>().0.insert(name, number);
    })
}

fn noted(world: &World, name: &str) -> f32 {
    world.resource::<Notes>().0[name]
}

fn check(name: &'static str, is_right: impl FnOnce(&mut World) -> bool + Send + Sync + 'static) -> Step {
    act(move |world| {
        let is_right = is_right(world);
        println!("{} {name}", if is_right { "ok  " } else { "FAIL" });
        if !is_right {
            FAILURES.fetch_add(1, Ordering::Relaxed);
        }
    })
}

fn network(world: &World) -> &TrackNetwork {
    world.resource::<Railway>().network()
}

fn trains(world: &World) -> &Fleet {
    &world.resource::<Railway>().fleet
}

/// Without the tracks into the tunnels.
fn laid(world: &World) -> usize {
    network(world).segments().values().filter(|segment| !segment.fixed).count()
}

fn mode(world: &World) -> TrackMode {
    world.resource::<Tools>().mode()
}

fn selection(world: &World) -> Selection {
    world.resource::<Tools>().selection()
}

fn plan(world: &World) -> Vec<Vehicle> {
    world.resource::<Tools>().options.vehicles()
}

fn rig(world: &mut World) -> &CameraRig {
    world.query::<&CameraRig>().single(world).expect("there is a camera")
}

fn is_seen(world: &mut World, button: &str) -> bool {
    crate::common::player::find(world, button).is_some()
}

/// The train that was placed first of those there are.
fn first(world: &World) -> &Train {
    trains(world).trains().values().next().expect("there is a train")
}

fn standing(world: &World) -> usize {
    world.resource::<Overheads>().lines().values().map(|line| line.supports.len()).sum()
}

fn describe(world: &World) -> String {
    let signal = network(world).signals().values().next().expect("there is a signal");
    trains(world).control().aspect_of(signal).describe()
}

fn only_signal(world: &World) -> sim::signals::TrackSignal {
    *network(world).signals().values().next().expect("there is a signal")
}

fn click(x: f32, z: f32) -> Step {
    Click(Vec2::new(x, z))
}

fn undo() -> Step {
    TapWith(KeyCode::ControlLeft, KeyCode::KeyZ)
}

fn presses(names: &str) -> impl Iterator<Item = Step> + '_ {
    names.split_whitespace().map(press)
}

fn pass(seconds: f32) -> Step {
    super::pass(seconds, |_| false)
}

/// Games are saved in this folder, which has to be empty.
pub fn play(saves: PathBuf) -> (Railway, Vec<Step>) {
    let mut steps = vec![with_rig(|rig| rig.jump_to(Vec2::ZERO, None)), zoom(8), Wait(1.0)];
    for part in [view, laying, equipment, removing, signals, masts, parallels, planner_and_trains, letters] {
        steps.extend(part());
    }
    for part in [filming, ranking, loading, choosing, rostering, building, naming, planting, painting, time] {
        steps.extend(part());
    }
    steps.extend(saving(saves));
    steps.extend(limits());
    (Railway::default(), steps)
}

/// A letter that was not needed before is drawn into a picture of them. The graphics card has to get it
/// in the same frame, as there might not be another one.
fn letters() -> Vec<Step> {
    #[derive(Resource)]
    struct Before(MessageCursor<AssetEvent<Image>>);
    vec![
        act(|world| {
            let before = world.resource::<Messages<AssetEvent<Image>>>().get_cursor_current();
            world.insert_resource(Before(before));
            let mode = mode(world);
            world.resource_mut::<Interface>().announce("ÆØÞßðþ".into(), mode);
        }),
        check("new letters are seen at once", |world| {
            let mut before = world.remove_resource::<Before>().expect("it was noted").0;
            let letters: Vec<_> = world.resource::<EguiManagedTextures>().values().map(|t| t.handle.id()).collect();
            let mut events = before.read(world.resource::<Messages<AssetEvent<Image>>>());
            events.any(|event| letters.iter().any(|id| event.is_modified(*id)))
        }),
    ]
}

fn view() -> Vec<Step> {
    let mut steps = vec![
        check("a new map has only its four tunnel tracks", |w| network(w).segments().len() == 4 && laid(w) == 0),
        check("the grid starts hidden", |w| !w.resource::<Terrain>().is_grid_visible),
        Tap(KeyCode::KeyG),
        check("G shows the grid", |w| w.resource::<Terrain>().is_grid_visible),
        Tap(KeyCode::KeyG),
        check("G hides the grid again", |w| !w.resource::<Terrain>().is_grid_visible),
    ];
    for (key, name, x, y) in [
        (KeyCode::KeyW, "W moves the view up", 0.0, -1.0),
        (KeyCode::KeyD, "D moves the view right", 1.0, 0.0),
        (KeyCode::KeyA, "A moves the view left", -1.0, 0.0),
        (KeyCode::KeyS, "S moves the view down", 0.0, 1.0),
    ] {
        steps.extend([
            Step::Hold(key),
            Wait(0.2),
            Step::LetGo(key),
            Frame,
            check(name, move |w| {
                let rig = rig(w);
                let sight = rig.sight(Vec2::splat(1152.0));
                let at = |place: Vec2| sight.pixel_of(Vec3::new(place.x, 0.0, place.y));
                let moved = at(rig.target_focus()) - at(Vec2::ZERO);
                moved.length() > 0.01 && moved.normalize().dot(Vec2::new(x, y)) > 0.99
            }),
            look_at(0.0, 0.0),
            Wait(0.4),
        ]);
    }
    steps.extend([
        click(0.0, 0.0),
        check("clicks do nothing while no tool is chosen", |w| laid(w) == 0 && selection(w) == Selection::Nothing),
        press("MenuView/ShowGrid"),
        check("a menu shows the grid", |w| w.resource::<Terrain>().is_grid_visible && !is_seen(w, "ShowGrid")),
        press("MenuView/ShowGrid"),
        check("and hides it", |w| !w.resource::<Terrain>().is_grid_visible),
        press("MenuGame"),
        Step::Hover("MenuTracks".into()),
        check("the mouse goes from one open menu to the next", |w| is_seen(w, "ItemLay") && !is_seen(w, "ShowSaves")),
        press("MenuTracks"),
        check("another click closes it", |w| !is_seen(w, "ItemLay")),
    ]);
    steps
}

fn laying() -> Vec<Step> {
    let joints = |w: &World| {
        let ends =
            network(w).segments().values().filter(|s| !s.fixed).flat_map(|s| [s.node_at(false), s.node_at(true)]);
        ends.collect::<std::collections::BTreeSet<_>>().len()
    };
    vec![
        Tap(KeyCode::KeyT),
        check("T starts laying", |w| mode(w) == TrackMode::Lay),
        click(-40.0, 0.0),
        click(20.0, 0.0),
        check("two clicks lay a track", |w| laid(w) == 1),
        click(80.0, 8.0),
        check("a third click continues it", move |w| laid(w) == 2 && joints(w) == 3),
        click(82.0, 60.0),
        check("an impossible curve is not built", |w| laid(w) == 2),
        undo(),
        check("Ctrl+Z undoes", |w| laid(w) == 1),
        click(20.0, 0.0),
        click(80.0, 8.0),
        check("laying goes on from the old end after undo", move |w| laid(w) == 2 && joints(w) == 3),
        RightClick(Vec2::ZERO),
        check("a right click ends the chain and keeps the tool", |w| mode(w) == TrackMode::Lay),
        click(80.0, 40.0),
        check("so that the next click only starts another", |w| laid(w) == 2),
        RightClick(Vec2::ZERO),
        press("MenuView"),
        click(60.0, 60.0),
        check("a click beside an open menu closes it and starts nothing", |w| !is_seen(w, "Tunnel") && laid(w) == 2),
        press("MenuView"),
        RightClick(Vec2::new(60.0, 60.0)),
        check("and so does a right click", |w| !is_seen(w, "Tunnel") && mode(w) == TrackMode::Lay),
        press("MenuView"),
        Tap(KeyCode::Escape),
        check("Esc closes only the menu", |w| !is_seen(w, "Tunnel") && mode(w) == TrackMode::Lay),
        press("Paint"),
        check("the panel changes the tool and lays nothing underneath", |w| {
            mode(w) == TrackMode::Paint && laid(w) == 2
        }),
    ]
}

fn equipment() -> Vec<Step> {
    let mut steps: Vec<_> = presses("Catenary2 MenuView/Tunnel").collect();
    steps.extend([
        check("the tunnel button shows a tunnel", |w| rig(w).target_focus().length() > 1500.0),
        look_at(0.0, 0.0),
        Wait(0.8),
    ]);
    steps.extend(presses("MenuTraffic/ItemSignal Signal10 Faster"));
    steps.push(check("speed boards are chosen by icon and step", |w| {
        let wish = w.resource::<Tools>().options.signal;
        wish.kind == SignalType::SpeedBoard && wish.speed() == 90
    }));
    steps.extend(presses("Signal0 Faster Faster Faster Faster"));
    steps.push(check("signals get their speed step by step", |w| w.resource::<Tools>().options.signal.speed() == 60));
    steps.extend(presses("Slower Slower Slower Slower Mount1"));
    steps.push(check("they can be hung up", |w| w.resource::<Tools>().options.signal.is_hung));
    steps.extend(presses("Mount0 MenuTracks/ItemPaint"));
    steps.extend([
        check("a menu has the tools", |w| mode(w) == TrackMode::Paint && !is_seen(w, "ItemPaint")),
        click(-10.0, 0.0),
        check("refitting changes the whole piece", |w| {
            let mut own = network(w).segments().values().filter(|segment| !segment.fixed);
            own.all(|segment| segment.equipment.catenary == Catenary::Ac25kV)
        }),
    ]);
    steps
}

fn removing() -> Vec<Step> {
    vec![
        Tap(KeyCode::KeyX),
        click(-10.0, 0.0),
        check("remove takes the whole piece", |w| laid(w) == 0),
        undo(),
        check("removed track comes back", |w| laid(w) == 2),
    ]
}

fn signals() -> Vec<Step> {
    let count = |w: &World| network(w).signals().len();
    let mut steps = vec![
        Tap(KeyCode::KeyN),
        click(-20.0, 3.0),
        check("a click on the right of the track places a signal for that direction", move |w| {
            count(w) == 1 && network(w).heading_of(&only_signal(w)).cos() > 0.9
        }),
        click(-20.0, -3.0),
        check("a click on the other side serves the other direction", move |w| count(w) == 2),
        undo(),
        Tap(KeyCode::KeyR),
        click(-20.0, 3.0),
        check("R turns the signal around", move |w| count(w) == 2),
        undo(),
        Tap(KeyCode::KeyR),
        Tap(KeyCode::KeyC),
        click(-20.0, 3.0),
        click(80.0, 8.0),
        check("two clicks set a route to the end of the track", |w| {
            trains(w).control().route_from(only_signal(w).id).is_some()
        }),
        Tap(KeyCode::KeyO),
        click(10.0, 0.0),
        check("occupying marks the section up to the signal", |w| {
            describe(w) == "Stůj" && trains(w).control().occupied().len() == 2
        }),
        click(10.0, 0.0),
        check("freeing it keeps the route", |w| {
            let control = trains(w).control();
            control.routes().len() == 1 && control.occupied().is_empty()
        }),
        Tap(KeyCode::KeyC),
        check("the route clears the signal", |w| describe(w) == "Opakování návěsti Výstraha"),
        click(-20.0, 3.0),
        check("clicking its start again cancels the route", |w| trains(w).control().routes().is_empty()),
        Tap(KeyCode::KeyO),
        click(-32.0, 0.0),
        check("track can be marked as occupied", |w| trains(w).control().occupied().len() == 1),
        click(-32.0, 0.0),
        check("and as free", |w| trains(w).control().occupied().is_empty()),
        Tap(KeyCode::Escape),
        click(-20.0, 3.0),
        check("without a tool a click selects a signal", |w| {
            selection(w) == Selection::Signal(only_signal(w).id) && is_seen(w, "TurnSignal")
        }),
    ];
    steps.extend(presses(
        "SelectedSignal1 SelectedFaster SelectedFaster SelectedFaster SelectedFaster SelectedFaster SelectedFaster",
    ));
    steps.push(check("its type and speed can be changed", |w| {
        let signal = only_signal(w);
        signal.kind == SignalType::Exit && signal.speed == 80
    }));
    let mount = |w: &World| w.resource::<Overheads>().mount_of(network(w), &only_signal(w));
    steps.extend([
        check("it stands on the ground", move |w| mount(w) == SignalMount::Ground),
        press("SelectedMount1"),
        check("it can be hung from the catenary", move |w| only_signal(w).is_hung && mount(w) != SignalMount::Ground),
        press("SelectedMount0"),
        check("and put back", move |w| !only_signal(w).is_hung && mount(w) == SignalMount::Ground),
        act(|w| {
            fleet(w).edit(|network| {
                let (from, to) = (network.anchor_at(Vec2::ZERO, 1.0), TrackAnchor::free(Vec2::new(90.0, -20.0)));
                let branch = planner::plan(network, &from, &to, false);
                assert!(branch.is_valid(), "{:?}", branch.problem);
                network.build(from, to, branch.curves, TrackEquipment::default());
            })
        }),
        Frame,
        press("SelectedSignal3"),
        check("it cannot become a block signal before a switch", |w| only_signal(w).kind == SignalType::Exit),
        act(|w| assert!(fleet(w).edit(|network| network.undo()))),
        Frame,
        press("SelectedSignal3"),
        check("without the switch it can", |w| only_signal(w).kind == SignalType::Block),
        press("SelectedSignal1"),
        note("ahead", |w| f32::from(u8::from(only_signal(w).ahead))),
        press("TurnSignal"),
        check("it can be turned and stays selected", |w| {
            let signal = only_signal(w);
            f32::from(u8::from(signal.ahead)) != noted(w, "ahead") && selection(w) == Selection::Signal(signal.id)
        }),
        press("TurnSignal"),
        Tap(KeyCode::Escape),
        check("Escape closes the window", |w| selection(w) == Selection::Nothing && !is_seen(w, "TurnSignal")),
    ]);
    steps
}

fn masts() -> Vec<Step> {
    /// Where the wire is held, away from the ends of its track.
    fn hang(world: &World) -> Vec2 {
        let hangs = world.resource::<Overheads>().lines().values().flat_map(|line| {
            let curve = line.segment.curve;
            let is_inside = move |along: f32| along > 3.0 && along < curve.length - 3.0;
            line.hangs.iter().map(|hang| hang.along).filter(move |a| is_inside(*a)).map(move |a| curve.point_at(a))
        });
        hangs.min_by(|a, b| a.length().total_cmp(&b.length())).expect("there is a mast")
    }
    vec![
        Tap(KeyCode::KeyN),
        press("Mount1"),
        // The signal will divide the track there.
        note("mast x", |w| hang(w).x),
        note("mast z", |w| hang(w).y),
        then(|w| vec![Click(hang(w) + Vec2::new(3.0, 2.0))]),
        check("a click near a mast hangs a signal on it", |w| {
            let network = network(w);
            let mast = Vec2::new(noted(w, "mast x"), noted(w, "mast z"));
            let at_mast = |s: &&sim::signals::TrackSignal| network.nodes()[&s.node_id].position.distance(mast) < 0.1;
            network.signals().len() == 2
                && network.signals().values().filter(|s| s.is_hung).filter(at_mast).count() == 1
        }),
        undo(),
        press("Mount0"),
        Tap(KeyCode::Escape),
        note("standing", |w| standing(w) as f32),
        note("laid", |w| laid(w) as f32),
        Tap(KeyCode::KeyX),
        then(|w| {
            let feet = w.resource::<Overheads>().lines().values().flat_map(|line| {
                let curve = line.segment.curve;
                line.supports
                    .iter()
                    .map(move |s| (curve.point_at(s.along), right_of(curve.heading_at(s.along)) * s.feet[0]))
            });
            let (place, aside) = feet.min_by(|a, b| a.0.length().total_cmp(&b.0.length())).expect("there is a mast");
            vec![Click(place + aside)]
        }),
        check("remove takes a mast, not the track beside it", |w| {
            standing(w) as f32 == noted(w, "standing") - 1.0 && laid(w) as f32 == noted(w, "laid")
        }),
        undo(),
        check("which undo puts back", |w| standing(w) as f32 == noted(w, "standing")),
        click(-20.0, 2.5),
        check("remove picks the signal, not the track", |w| {
            network(w).signals().is_empty() && laid(w) as f32 == noted(w, "laid")
        }),
    ]
}

fn parallels() -> Vec<Step> {
    let is_laid = |w: &World, more: f32| laid(w) as f32 == noted(w, "laid") + more;
    let wire = |w: &World| {
        let network = network(w);
        let place = network.find(Vec2::new(0.0, -45.0), 1.0).expect("there is track");
        network.segment(place.segment_id).equipment.catenary
    };
    let mut steps = vec![
        Tap(KeyCode::KeyT),
        click(-40.0, 6.0),
        click(82.0, 13.0),
        check("a parallel track is laid along the whole neighbour", move |w| is_laid(w, noted(w, "laid"))),
        undo(),
        check("and undone in one step", move |w| is_laid(w, 0.0)),
        Drag(Vec2::new(-40.0, -50.0), Vec2::new(40.0, -50.0)),
        check("dragging lays a track", move |w| is_laid(w, 1.0)),
        undo(),
    ];
    for z in [-50.0, -45.0] {
        steps.extend([click(-40.0, z), click(40.0, z), RightClick(Vec2::ZERO)]);
    }
    steps.extend([
        check("two parallel tracks for a crossover", move |w| is_laid(w, 2.0)),
        Tap(KeyCode::KeyP),
        press("Catenary3"),
        click(0.0, -45.0),
        check("a click makes a neutral section", move |w| wire(w) == Catenary::Neutral),
        act(|w| {
            fleet(w).edit(|network| {
                let beyond = TrackCurve::new(Vec2::new(40.0, -45.0), 0.0, 60.0, 0.0);
                let start = network.anchor_at(beyond.start, 1.0);
                let equipment = TrackEquipment::wired(Catenary::Ac25kV);
                network.build(start, TrackAnchor::free(beyond.end()), vec![beyond], equipment);
            })
        }),
        Wait(0.1),
        check("signs appear by themselves where the wire goes on", |w| w.resource::<ElectricSigns>().all().len() == 3),
        undo(),
        undo(),
        Wait(0.1),
        check("undo takes both back", move |w| {
            wire(w) == Catenary::Ac25kV && w.resource::<ElectricSigns>().all().is_empty()
        }),
        press("Catenary2"),
    ]);
    steps
}

fn planner_and_trains() -> Vec<Step> {
    let is_laid = |w: &World, more: f32| laid(w) as f32 == noted(w, "laid") + more;
    let count = |w: &World| trains(w).trains().len();
    let mut steps = vec![
        Tap(KeyCode::KeyL),
        click(0.0, -50.0),
        click(5.0, -50.0),
        check("one click places a locomotive, a second one does not fit there", move |w| count(w) == 1),
        Tap(KeyCode::KeyX),
        click(35.0, -50.0),
        check("track under a locomotive is not removed", move |w| is_laid(w, 2.0)),
        click(0.0, -50.0),
        check("remove takes the locomotive, not its track", move |w| count(w) == 0 && is_laid(w, 2.0)),
        Tap(KeyCode::KeyL),
        click(0.0, -50.0),
        undo(),
        check("undo takes back the locomotive before any track", move |w| count(w) == 0 && is_laid(w, 2.0)),
    ];
    let mut plans = |names: &'static str, name: &'static str, wanted: Vec<Vehicle>| {
        steps.extend(presses(names));
        steps.push(check(name, move |w| {
            let is_right = plan(w).iter().map(|v| v.icon).eq(wanted.iter().map(|v| v.icon));
            if !is_right {
                println!("     {:?}", plan(w).iter().map(|v| v.icon).collect::<Vec<_>>());
            }
            is_right
        }));
    };
    let two: [Vehicle; 2] = [&trains::ESO_REGIOJET, &trains::ESO_CESKE_DRAHY];
    let with = |more: &[Vehicle]| [&two[..], more].concat();
    plans("Vehicle362_regiojet PlannedCar0 Vehicle362_cd", "the planner adds and takes away vehicles", with(&[]));
    plans("Family1 Vehiclebpee_cd", "it offers coaches in a group of their own", with(&[&trains::BPEE]));
    plans(
        "Kind1_1 Vehicleeas_cdc Model1 Vehiclermms_elzel",
        "and freight wagons in another",
        with(&[&trains::BPEE, &trains::OPEN_WAGON, &trains::FLAT_WAGON]),
    );
    let engines: [Vehicle; 3] = [&trains::BPEE, &trains::BREJLOVEC_WHITE_CABS, &trains::PERSHING_GREEN];
    plans(
        "PlannedCar4 PlannedCar3 Kind1_0 Family0 Kind0_1 Vehicle754_white Kind0_0 Model1 Vehicle163_green",
        "and locomotives by their drive, class and livery",
        with(&engines),
    );
    plans(
        "Model2 Vehicle193_db",
        "the Vectron in its other liveries",
        with(&[&engines[..], &[&trains::VECTRON_DB]].concat()),
    );
    plans(
        "Model4 Vehicle210_red Kind0_1 Model2 Vehicle7427_cdc",
        "and shunting locomotives",
        with(&[&engines[..], &[&trains::VECTRON_DB, &trains::ZEHLICKA_210_RED, &trains::KOCOUR_REBUILT]].concat()),
    );
    let railcar: &[Vehicle] = &[&trains::ORCHESTRION];
    let (trio, unit) = (trains::REGIONOVA_TRIO.unit(), trains::REGIONOVA_814.unit());
    plans(
        "PlannedCar7 PlannedCar6 PlannedCar5 Kind0_2 Vehicle810_cd Model2 Vehicle8142_cd Model1 Vehicle814_cd",
        "units are added as a whole",
        with(&[&engines[..], railcar, &trio[..], &unit[..]].concat()),
    );
    plans("PlannedCar7", "and removed as a whole", with(&[&engines[..], railcar, &unit[..]].concat()));
    plans("PlannedCar7 PlannedCar5 PlannedCar4 PlannedCar3 PlannedCar2", "until the first two are left", with(&[]));
    let ten_units = ["Vehicle814_cd"; 10].join(" ").leak();
    plans(ten_units, "a train may have any number of vehicles", with(&unit.repeat(10)));
    // Those further on are out of sight.
    let ten_firsts = ["PlannedCar2"; 10].join(" ").leak();
    plans(ten_firsts, "and they can all be taken away again", with(&[]));

    let id = |w: &World| first(w).id();
    steps.extend([
        click(-15.0, -50.0),
        check("the planned train is placed and selected", move |w| {
            count(w) == 1 && first(w).cars().len() == 2 && matches!(selection(w), Selection::Train(t, _) if t == id(w))
        }),
        check("locomotives under the right wire have power", |w| trains(w).has_power(first(w))),
        act(|w| {
            let segments: Vec<i32> = first(w).segments().collect();
            fleet(w).edit(|network| network.set_equipment(&segments, TrackEquipment::default()));
        }),
        check("without the wire they have none", |w| !trains(w).has_power(first(w))),
        act(|w| assert!(fleet(w).edit(|network| network.undo()))),
        press("SendTrain"),
        check("its trip can be planned at once", |w| mode(w) == TrackMode::Destination),
        click(12.0, -50.0),
        check("a click on the track sends it there", |w| {
            first(w).trip().is_some_and(|trip| trip.destination.node_id.is_none()) && mode(w) == TrackMode::Destination
        }),
        RightClick(Vec2::new(12.0, -50.0)),
        check("a right click ends that and keeps the train selected", move |w| {
            mode(w) == TrackMode::Off && matches!(selection(w), Selection::Train(t, _) if t == id(w))
        }),
        press("SendTrain"),
        click(40.0, -50.0),
        check("a click on the end of the track sends it there", move |w| {
            let is_selected = matches!(selection(w), Selection::Train(t, _) if t == id(w));
            first(w).trip().is_some_and(|t| t.destination.node_id.is_some())
                && first(w).orders().is_empty()
                && is_selected
        }),
        Tap(KeyCode::Escape),
        pass(60.0),
        check("it drives there by itself", |w| {
            let train = first(w);
            train.notice() == Some("V cíli") && trains(w).stances_of(train)[0].front.x > 25.0
        }),
        check("its statistics grow", |w| first(w).driven() > 25.0 && first(w).driving_time() > 5.0),
    ]);
    steps
}

fn filming() -> Vec<Step> {
    let eye = |w: &mut World| w.resource::<Film>().seat().map(|seat| seat.place);
    let mut steps = vec![
        press("FilmTrain"),
        Wait(0.5),
        check("a button starts the film", |w| {
            w.resource::<Film>().train() == Some(first(w).id()) && !is_seen(w, "MenuEdit") && is_seen(w, "LeaveFilm")
        }),
    ];
    let keys = [
        (KeyCode::Digit1, "1 goes through all shots"),
        (KeyCode::Digit2, "2 shows the way from the cab"),
        (KeyCode::Digit3, "3 shows the train from behind"),
        (KeyCode::Digit4, "4 shows it from the side"),
        (KeyCode::Digit5, "5 waits for it beside the track"),
        (KeyCode::Digit6, "6 flies around it"),
    ];
    for ((key, name), shot) in keys.into_iter().zip(Shot::ALL) {
        steps.extend([
            Tap(key),
            Frame,
            check(name, move |w| {
                w.resource::<Film>().shot() == Some(shot) && eye(w).is_some_and(|eye| eye.y > 1.0) && time_speed(w) == 1
            }),
        ]);
        if shot == Shot::Cab {
            steps.push(check("from inside, just behind the windscreen", move |w| {
                let eye = eye(w).expect("a film runs");
                let train = first(w);
                let stance = trains(w).stances_of(train)[0];
                let way = if train.is_reversed() { -1.0 } else { 1.0 };
                let ahead = (eye.xz() - stance.middle()).dot((stance.front - stance.rear).normalize()) * way;
                (6.8..7.3).contains(&ahead)
            }));
            steps.push(check("in a cab that is there only for that", |w| cabs(w) == 1));
        }
    }
    let is_shot = |w: &World, shot| w.resource::<Film>().shot() == Some(shot);
    steps.extend([
        press("Time3"),
        check("a button makes time faster in a film", move |w| time_speed(w) == 10 && is_shot(w, Shot::Drone)),
        Tap(KeyCode::Space),
        Frame,
        check("Space pauses it", |w| time_speed(w) == 0),
        Tap(KeyCode::Space),
        TapWith(KeyCode::ShiftLeft, KeyCode::Digit2),
        Frame,
        check("Shift and 2 choose a speed and no shot", move |w| time_speed(w) == 3 && is_shot(w, Shot::Drone)),
        TapWith(KeyCode::ShiftLeft, KeyCode::Digit1),
        Frame,
        check("Shift and 1 bring it back", move |w| time_speed(w) == 1 && is_shot(w, Shot::Drone)),
        note("before", |w| laid(w) as f32),
        Tap(KeyCode::KeyX),
        undo(),
        check("nothing can be built or undone meanwhile", |w| {
            mode(w) == TrackMode::Off && laid(w) as f32 == noted(w, "before") && trains(w).trains().len() == 1
        }),
        Tap(KeyCode::KeyK),
        Frame,
        check("K leaves it again", |w| !w.resource::<Film>().is_on() && cabs(w) == 0 && is_seen(w, "MenuEdit")),
        check("and the view is from above again", |w| {
            let projection = w.query_filtered::<&Projection, With<CameraRig>>().single(w).expect("there is a camera");
            matches!(projection, Projection::Orthographic(_))
        }),
        Tap(KeyCode::KeyK),
        check("and K starts it", |w| w.resource::<Film>().is_on()),
        press("LeaveFilm"),
        check("a button leaves it", |w| !w.resource::<Film>().is_on()),
        Tap(KeyCode::KeyK),
        Tap(KeyCode::Escape),
        check("Escape leaves it with the train still selected", |w| {
            !w.resource::<Film>().is_on() && matches!(selection(w), Selection::Train(..))
        }),
        look_at(0.0, 0.0),
        Wait(0.6),
    ]);
    steps
}

fn cabs(world: &mut World) -> usize {
    world.query::<&Name>().iter(world).filter(|name| name.as_str() == "Cab").count()
}

/// The list of who goes first, and the category of a train.
fn ranking() -> Vec<Step> {
    let names = |w: &World| -> Vec<String> {
        trains(w).categories().all().iter().map(|category| category.name.clone()).collect()
    };
    let id = |w: &World, name: &str| {
        trains(w).categories().all().iter().find(|category| category.name == name).expect("it is in the list").id
    };
    let on =
        move |button: &'static str, name: &'static str| then(move |w| vec![press(&format!("{button}{}", id(w, name)))]);
    let is_at = move |w: &World, name: &str, place: usize| names(w).get(place).is_some_and(|other| other == name);
    vec![
        press("MenuTrains/OpenTimetables"),
        press("ShowCategories"),
        Frame,
        check("the list of timetables leads to the priorities", |w| {
            is_seen(w, "NewCategory") && !is_seen(w, "AddTimetable")
        }),
        shoot("categories"),
        on("CategoryUp", "R"),
        check("a category can be moved up", move |w| is_at(w, "R", 6) && is_at(w, "EN", 7)),
        on("CategoryDown", "R"),
        check("and down", move |w| is_at(w, "R", 7) && is_at(w, "EN", 6)),
        press("NewCategory"),
        Write("Ex".into()),
        press("AddCategory"),
        check("a new one can be added", move |w| is_at(w, "Ex", 9)),
        press("NewCategory"),
        Write("Ex".into()),
        Tap(KeyCode::Enter),
        check("but only once", move |w| names(w).iter().filter(|name| *name == "Ex").count() == 1),
        on("Category", "Ex"),
        Write("Nex".into()),
        Tap(KeyCode::Enter),
        check("it can be renamed", move |w| is_at(w, "Nex", 9)),
        on("Category", "Nex"),
        Write("Pn".into()),
        on("CategoryUp", "Sp"),
        check("a click elsewhere keeps what was written", move |w| is_at(w, "Pn", 9) && is_at(w, "Sp", 7)),
        on("CategoryDown", "Sp"),
        on("RemoveCategory", "Os"),
        check("those that trains have by themselves stay", move |w| is_at(w, "Os", 10)),
        press("CloseCategories"),
        check("the list can be closed", |w| !is_seen(w, "NewCategory")),
        then(|w| vec![Click(trains(w).stances_of(first(w))[0].middle())]),
        press("ChooseCategory"),
        Frame,
        shoot("choose_category"),
        Step::Write("pn".into()),
        shoot("search_category"),
        Tap(KeyCode::Enter),
        Frame,
        check("a train can be given a category", |w| {
            let train = first(w);
            trains(w).name_of(train) == format!("Pn {}", train.id()) && !is_seen(w, "Give0")
        }),
        press("MenuTrains/OpenTimetables"),
        press("ShowCategories"),
        on("RemoveCategory", "Pn"),
        check("without its category it is a plain train again", |w| {
            first(w).category().is_none() && trains(w).name_of(first(w)).starts_with("Vlak")
        }),
        check("the list is as it was", |w| *trains(w).categories() == trains::Categories::default()),
        press("CloseCategories"),
    ]
}

/// Trains that leave the map through a tunnel and come out of one, from above and in films.
pub fn tunnels() -> (Railway, Vec<Step>) {
    let find = |name: &str| game::scenarios::SCENARIOS.iter().find(|own| own.name == name).expect("it is there");
    let (railway, view) = find("Jihlava – obě nádraží").begin();
    let map = *railway.map();
    let of = |fleet: &Fleet, number: i32| {
        let timetable = fleet.timetables().values().find(|own| own.number == number).expect("it is there").id;
        fleet.trains_of(timetable).next().map(|train| (train.id(), fleet.stances_of(train)[0].middle()))
    };
    let is_on = |fleet: &Fleet, at: Vec2| fleet.network().map().has(at, 0.0);
    let eye_is_outside = |w: &mut World| {
        let mut cameras = w.query_filtered::<(&Transform, &Camera), With<Camera3d>>();
        let eyes: Vec<Vec2> = cameras.iter(w).filter(|(_, c)| c.is_active).map(|(at, _)| at.translation.xz()).collect();
        let network = network(w);
        eyes.into_iter().all(|eye| network.map().has(eye, 0.0) && !network.obstacles().iter().any(|o| o.contains(eye)))
    };
    let timetables = railway.fleet.timetables().values();
    let changing = timetables.into_iter().find(|own| own.number == 664).expect("it changes its locomotive").id;
    let mut steps = vec![
        with_rig(move |rig| rig.enter(&map, view)),
        // The express goes west.
        pass_until(7200.0, move |fleet| {
            let train = of(fleet, 664).map(|(id, _)| fleet.train(id));
            train.is_some_and(|train| fleet.stances_of(train).iter().any(|stance| stance.middle().x < -1830.0))
        }),
        film(move |world| of(&fleet(world), 664).expect("it is under way").0),
        Wait(1.0),
    ];
    for (key, name) in [
        (KeyCode::Digit3, "leaving_chase"),
        (KeyCode::Digit4, "leaving_side"),
        (KeyCode::Digit5, "leaving_trackside"),
        (KeyCode::Digit6, "leaving_drone"),
    ] {
        steps.extend([
            Tap(key),
            Wait(1.5),
            check("the camera stays on the map and out of the hill", eye_is_outside),
            shoot(name),
        ]);
    }
    steps.extend([
        check("the film goes on while some of the train is there", |w| w.resource::<Film>().is_on()),
        Wait(12.0),
        check("it is over when the train has left the map", |w| !w.resource::<Film>().is_on()),
        pass_until(120.0, move |fleet| of(fleet, 664).is_none()),
        check("then the train is gone", move |w| of(trains(w), 664).is_none()),
        // The next local train comes from there.
        pass_until(3600.0, move |fleet| of(fleet, 1902).is_some()),
        act(move |world| {
            let (id, _) = of(trains(world), 1902).expect("it is there");
            let car = trains(world).train(id).cars()[0].id;
            world.resource_mut::<game::tools::Wishes>().0.push(game::tools::Wish::ShowCar(id, car));
        }),
        Wait(0.5),
        press("FilmTrain"),
        Frame,
        check("nothing is filmed beyond the map", |w| !w.resource::<Film>().is_on()),
        shoot("waiting_beyond"),
        pass_until(600.0, move |fleet| of(fleet, 1902).is_some_and(|(_, at)| is_on(fleet, at))),
        press("FilmTrain"),
        Wait(0.3),
        check("a train that comes out can be filmed", |w| w.resource::<Film>().is_on()),
        check("from before the tunnel", eye_is_outside),
        shoot("coming"),
        Wait(3.0),
        shoot("coming_later"),
        check("and later", eye_is_outside),
        press("LeaveFilm"),
        Tap(KeyCode::Escape),
        press("MenuTrains/OpenTimetables"),
        Frame,
        shoot("list"),
        // It is far down in the list.
        act(move |world| world.resource_mut::<Interface>().open_timetables(Some(changing))),
        Frame,
        Frame,
        shoot("timetable"),
    ]);
    (railway, steps)
}

/// The graph of all trains between two stations.
pub fn graph() -> (Railway, Vec<Step>) {
    let find = |name: &str| game::scenarios::SCENARIOS.iter().find(|own| own.name == name).expect("it is there");
    let mut railway = find("Jihlava – obě nádraží").begin().0;
    while railway.fleet.time().minute() < 8 * 60 + 25 {
        railway.fleet.advance(0.1);
    }
    let is_open = |w: &mut World| w.resource::<Interface>().is_graph_open();
    let (place, on_line) = (Vec2::new(620.0, 330.0), Vec2::new(1047.0, 220.0));
    let turn = |lines: f32| {
        act(move |world| {
            let window = world.query_filtered::<Entity, With<PrimaryWindow>>().single(world).expect("it is there");
            let (unit, phase) = (MouseScrollUnit::Line, TouchPhase::Moved);
            world.write_message(MouseWheel { unit, x: 0.0, y: lines, window, phase });
        })
    };
    let steps = vec![
        press("MenuTrains/OpenTimetables"),
        press("ShowGraph"),
        check("the graph takes the place of the list", is_open),
        shoot("graph"),
        press("GraphLine1"),
        shoot("other_line"),
        press("GraphLine0"),
        press("GraphSpan60"),
        shoot("one_hour"),
        press("GraphSpan1440"),
        shoot("whole_day"),
        press("GraphSpan180"),
        Step::MoveTo(Some(place)),
        Frame,
        shoot("pointed_at"),
        turn(5.0),
        Wait(0.5),
        shoot("zoomed"),
        Step::Button(ButtonState::Pressed),
        Step::MoveTo(Some(place - Vec2::new(150.0, 0.0))),
        Frame,
        Step::MoveTo(Some(place - Vec2::new(300.0, 0.0))),
        Frame,
        Step::Button(ButtonState::Released),
        Frame,
        shoot("dragged"),
        press("GraphNow"),
        press("GraphSpan180"),
        // On the line of R 655.
        Step::MoveTo(Some(on_line + 1.0)),
        Frame,
        Step::MoveTo(Some(on_line)),
        Wait(1.5),
        shoot("train"),
        Step::Button(ButtonState::Pressed),
        Step::Button(ButtonState::Released),
        Frame,
        check("a click opens its timetable", |w| {
            let open = w.resource::<Interface>().open_timetable();
            open.is_some_and(|id| trains(w).timetables()[&id].number == 655)
        }),
        shoot("train_open"),
        Step::MoveTo(None),
        Tap(KeyCode::Escape),
        check("Escape closes it", move |w| !is_open(w)),
    ];
    (railway, steps)
}

/// Two stations on one line, and a train that is to run between them.
pub fn timetables() -> (Railway, Vec<Step>) {
    use crate::common::scenes::{build, lay, place, platform};
    let mut railway = build(|network| {
        lay(network, (-700.0, 0.0), (700.0, 0.0), TrackEquipment::wired(Catenary::Dc3kV));
        for x in [-500.0, 400.0] {
            let wish = PlatformWish { style: StationStyle::Modern, has_roof: true, width: None };
            platform(network, (x, 0.0), (x + 100.0, 4.0), 1.0, wish);
        }
    });
    let ids: Vec<i32> = railway.fleet.network().stations().keys().copied().collect();
    let [west, east] = ids[..] else { panic!("there are two stations") };
    railway.fleet.name_station(west, "Jihlava město");
    railway.fleet.name_station(east, "Dobronín");
    let train = place(&mut railway, (-450.0, 0.0), true, &[&trains::ESO_CESKE_DRAHY, &trains::BPEE]);
    let only = |w: &World| trains(w).timetables().values().next().expect("there is a timetable").clone();
    let write = |line: &str, text: &str| [press(line), Write(text.into()), Tap(KeyCode::Enter), Frame];
    let train_window = move || {
        then(move |w| {
            let fleet = trains(w);
            vec![Click(fleet.stances_of(fleet.train(train))[0].middle())]
        })
    };

    let mut steps = vec![with_rig(|rig| rig.jump_to(Vec2::new(-450.0, 0.0), None)), zoom(4), Wait(1.0)];
    steps.extend([
        press("MenuTrains/OpenTimetables"),
        Frame,
        check("the bar opens the list of timetables", |w| is_seen(w, "AddTimetable")),
        shoot("timetables_empty"),
        press("AddTimetable"),
        Frame,
        check("a new one is shown at once", |w| is_seen(w, "CollectCalls") && !is_seen(w, "AddTimetable")),
        press("CollectCalls"),
        Point(Vec2::new(-380.0, 0.0)),
        shoot("timetables_on_map"),
        click(-380.0, 0.0),
        check("a click on the map adds a station", move |w| {
            only(w).calls.len() == 1 && only(w).calls[0].station == west && selection(w) == Selection::Nothing
        }),
        click(-380.0, 0.0),
        check("but not twice in a row", move |w| only(w).calls.len() == 1),
        RightClick(Vec2::new(-450.0, 60.0)),
        click(-450.0, 60.0),
        check("a right click ends it", move |w| {
            only(w).calls.len() == 1 && w.resource::<Tools>().collects_calls_for().is_none()
        }),
        press("ListStations"),
        press(&format!("AddCall{east}")),
        Frame,
        check("the list adds one, too, with a time", move |w| {
            let calls = only(w).calls;
            calls.len() == 2 && calls[1].station == east && calls[1].arrival > calls[0].departure
        }),
        press("ListStations"),
    ]);
    steps.extend(write("Departure0", "6:05"));
    steps.push(check("a time can be written", move |w| only(w).calls[0].departure == 6 * 60 + 5));
    steps.push(note("arrival", move |w| only(w).calls[1].arrival as f32));
    steps.extend(write("Arrival1", "nesmysl"));
    steps.push(check("nonsense changes nothing", move |w| only(w).calls[1].arrival as f32 == noted(w, "arrival")));
    steps.extend(write("Arrival1", "6.10"));
    steps.push(check("the other one as well", move |w| only(w).calls[1].arrival == 6 * 60 + 10));
    steps.extend(write("Stay1", "45"));
    steps.extend(write("TimetableEvery", "30"));
    steps.extend(write("TimetableNumber", "4801"));
    steps.extend([
        press("CallPlatform1"),
        check("how it runs can be chosen", move |w| {
            let own = only(w);
            own.calls[1].stay == 45 && own.every == Some(30) && own.number == 4801 && own.calls[1].platform == Some(1)
        }),
        press("TimetableCategory"),
        Frame,
        shoot("timetables_category"),
        then(move |w| {
            let list = trains(w).categories();
            let id = list.all().iter().find(|category| category.name == "R").expect("it is there").id;
            vec![press(&format!("TimetableGive{id}"))]
        }),
        check("it has a category and a name", move |w| trains(w).name_of_timetable(&only(w)) == "R 4801"),
        press("CallUp1"),
        check("stations change places, times do not", move |w| {
            let calls = only(w).calls;
            (calls[0].station, calls[0].departure, calls[1].arrival) == (east, 6 * 60 + 5, 6 * 60 + 10)
        }),
        press("CallUp1"),
        press("EstimateTimes"),
        check("times can be worked out", move |w| {
            let calls = only(w).calls;
            calls[0].station == west && calls[0].departure == 6 * 60 + 5 && calls[1].arrival < 6 * 60 + 10
        }),
        shoot("timetables_one"),
        train_window(),
        press("ChooseTimetable"),
        Frame,
        shoot("timetables_choose"),
        then(move |w| vec![press(&format!("Follow{}", only(w).id))]),
        check("a train is given a timetable", move |w| {
            let fleet = trains(w);
            fleet.name_of(fleet.train(train)) == "R 4801" && fleet.trains_of(only(w).id).count() == 1
        }),
        check("its own category matters no more", |w| !is_seen(w, "ChooseCategory")),
        shoot("timetables_waiting"),
        pass(4.0 * 60.0),
        check("it does not leave early", move |w| trains(w).train(train).trip().is_none()),
        pass(100.0),
        check("it leaves in time", move |w| trains(w).train(train).trip().is_some()),
        Frame,
        shoot("timetables_under_way"),
        act(move |w| w.resource_mut::<game::tools::Wishes>().0.push(game::tools::Wish::ShowStation(east))),
        Wait(1.0),
        shoot("timetables_station"),
        check("the station shows when trains leave", |w| is_seen(w, "StationDeparture0")),
        press("StationDeparture0"),
        Wait(1.0),
        press("StopTrain"),
        pass(60.0),
        Frame,
        check("the player goes before the timetable", |w| is_seen(w, "ResumeTimetable")),
        shoot("timetables_aside"),
        press("ResumeTimetable"),
        pass(200.0),
        check("then it goes on by it", move |w| {
            let fleet = trains(w);
            let (_, run, _) = fleet.run_of(fleet.train(train)).expect("it still has one");
            println!("     {run:?}");
            !run.is_aside && (run.call, run.arrived.is_some()) >= (1, true)
        }),
        Tap(KeyCode::KeyF),
        Frame,
        check("the list of vehicles takes the place of the timetables", |w| !is_seen(w, "ShowTimetables")),
        shoot("timetables_roster"),
        press("OpenTimetable"),
        Frame,
        check("the window of a train leads to its timetable", |w| is_seen(w, "EstimateTimes")),
        press("ShowTimetables"),
        Frame,
        shoot("timetables_list"),
        then(move |w| vec![press(&format!("Timetable{}", only(w).id))]),
        press("RemoveCall1"),
        Frame,
        shoot("timetables_problem"),
        check("a station can be removed", move |w| only(w).calls.len() == 1),
        press("RemoveTimetable"),
        Frame,
        check("and all of it, but not the train", move |w| {
            trains(w).timetables().is_empty() && trains(w).run_of(trains(w).train(train)).is_none()
        }),
        Tap(KeyCode::Escape),
        Tap(KeyCode::Escape),
        Frame,
        check("Escape closes the window", |w| !is_seen(w, "AddTimetable")),
        act(|w| w.resource_mut::<Clock>().set_speed(1)),
        with_rig(|rig| rig.jump_to(Vec2::ZERO, None)),
    ]);
    (railway, steps)
}

fn rostering() -> Vec<Step> {
    let rows = |w: &mut World| {
        let ids: Vec<i32> = trains(w).trains().values().flat_map(|train| train.cars()).map(|car| car.id).collect();
        ids.into_iter().filter(|id| is_seen(w, &format!("Row{id}"))).count()
    };
    let other = |w: &World| trains(w).trains().values().nth(1).expect("there are two trains").id();
    let row = |nth: usize| {
        then(move |w| {
            let train = trains(w).trains().values().nth(nth).expect("there are two trains");
            vec![press(&format!("Row{}", train.cars()[0].id))]
        })
    };
    vec![
        Tap(KeyCode::KeyF),
        Frame,
        check("F lists every vehicle", move |w| rows(w) == 2),
        press("Filter3"),
        check("no wagons are parked", move |w| rows(w) == 0),
        press("Filter0"),
        press("Uncouple1"),
        Frame,
        check("a click between two vehicles uncouples them", move |w| {
            trains(w).trains().len() == 2 && first(w).cars().len() == 1 && rows(w) == 2
        }),
        row(1),
        check(
            "a click in the list selects a vehicle",
            move |w| matches!(selection(w), Selection::Train(id, Some(_)) if id == other(w)),
        ),
        row(0),
        look_at(0.0, 0.0),
        Wait(0.6),
        press("CloseRoster"),
        check("the list can be closed", move |w| rows(w) == 0),
        press("CoupleTrain"),
        check("a train can be sent to couple", |w| mode(w) == TrackMode::Couple),
        then(move |w| {
            let other = trains(w).train(other(w));
            vec![Click(trains(w).stances_of(other)[0].middle())]
        }),
        check("with a click on what it is to fetch", |w| mode(w) == TrackMode::Off),
        pass(20.0),
        check("and they are one train again", |w| {
            let is_selected = matches!(selection(w), Selection::Train(id, _) if id == first(w).id());
            trains(w).trains().len() == 1 && first(w).cars().len() == 2 && is_selected
        }),
        press("RemoveTrain"),
        check("the window can remove it", |w| trains(w).trains().is_empty() && !is_seen(w, "RemoveTrain")),
    ]
}

fn building() -> Vec<Step> {
    let is_laid = |w: &World, more: f32| laid(w) as f32 == noted(w, "laid") + more;
    let mut steps = vec![
        Tap(KeyCode::KeyV),
        click(0.0, -47.5),
        check("one click builds a crossover", move |w| mode(w) == TrackMode::Crossover && is_laid(w, 6.0)),
        undo(),
        undo(),
        undo(),
        check("which undoes in one step", move |w| is_laid(w, 0.0)),
        press("MenuLand/ItemPlatform"),
        press("PlatformStyle1"),
        click(-35.0, 3.0),
        click(15.0, 3.0),
        check("two clicks build a platform", |w| {
            let platforms = network(w).platforms();
            platforms.len() == 1
                && platforms.values().all(|p| p.has_roof && p.style == StationStyle::Modern && p.length() > 45.0)
        }),
        Tap(KeyCode::KeyM),
        press("CrosswalkStyle1"),
        click(-10.0, -4.0),
        click(-10.0, 4.0),
        check("and two more a crosswalk", |w| {
            let crosswalks = network(w).crosswalks();
            crosswalks.len() == 1 && crosswalks.values().all(|c| c.style == StationStyle::Old)
        }),
        Tap(KeyCode::KeyX),
        click(-10.0, 0.0),
        check("remove takes the crosswalk, not the track under it", move |w| {
            network(w).crosswalks().is_empty() && is_laid(w, 0.0)
        }),
        click(0.0, 4.0),
        check("and the platform", move |w| network(w).platforms().is_empty() && is_laid(w, 0.0)),
    ];
    steps.extend((0..4).map(|_| undo()));
    steps.push(check("all of which undoes", move |w| {
        network(w).platforms().is_empty() && network(w).crosswalks().is_empty() && is_laid(w, 0.0)
    }));
    steps
}

/// It has moved to behind the platform.
fn click_building() -> Step {
    then(|w| vec![Click(network(w).buildings().values().next().expect("there is a building").place)])
}

fn naming() -> Vec<Step> {
    let name = |w: &World| network(w).stations().values().next().map(|station| station.name.clone());
    vec![
        Tap(KeyCode::KeyB),
        click(-35.0, 3.0),
        click(15.0, 3.0),
        Tap(KeyCode::KeyI),
        press("BuildingKind3"),
        click(-10.0, 9.0),
        check("a click puts up a building of the station", |w| {
            let (buildings, platforms) = (network(w).buildings(), network(w).platforms());
            let station = platforms.values().next().map(|platform| platform.station_id);
            buildings.len() == 1
                && buildings.values().all(|b| b.kind == BuildingKind::SignalBox && Some(b.station_id) == station)
        }),
        Tap(KeyCode::Escape),
        click_building(),
        check("a click selects it", |w| matches!(selection(w), Selection::Building(_)) && is_seen(w, "RemovePlace")),
        press("StationName"),
        note("x", |w| rig(w).target_focus().x),
        Write("Wsetgín".into()),
        Tap(KeyCode::KeyW),
        Tap(KeyCode::KeyG),
        Tap(KeyCode::Digit2),
        check("writing its name does not move the map or change anything else", |w| {
            rig(w).target_focus().x == noted(w, "x")
                && mode(w) == TrackMode::Off
                && !w.resource::<Terrain>().is_grid_visible
                && time_speed(w) == 1
        }),
        press("StationName"),
        TapWith(KeyCode::ControlLeft, KeyCode::KeyA),
        Write("Vsetín".into()),
        click(-10.0, 3.0),
        check("the new name holds once the map is clicked", move |w| {
            name(w).as_deref() == Some("Vsetín") && matches!(selection(w), Selection::Platform(_))
        }),
        note("x", |w| rig(w).target_focus().x),
        note("z", |w| rig(w).target_focus().y),
        note("size", |w| rig(w).target_size()),
        with_rig(|rig| rig.jump_to(Vec2::new(200.0, 60.0), None)),
        press("LookAtSelected"),
        check("the magnifier shows what is selected", |w| rig(w).target_focus().distance(Vec2::new(-10.0, 3.0)) < 15.0),
        press("OpenStation"),
        check("the window of a platform leads to that of its station", |w| {
            matches!(selection(w), Selection::Station(_)) && is_seen(w, "ShowDiagram") && !is_seen(w, "RemovePlace")
        }),
        with_rig(|rig| rig.jump_to(Vec2::new(200.0, 60.0), None)),
        press("SmallDiagram"),
        check("a click on a track in its diagram shows that", |w| rig(w).target_focus().distance(Vec2::ZERO) < 100.0),
        press("ShowDiagram"),
        check("its diagram has a window of its own", |w| is_seen(w, "CloseDiagram")),
        press("CloseDiagram"),
        Tap(KeyCode::Escape),
        Tap(KeyCode::KeyZ),
        check("Z lists all stations", |w| selection(w) == Selection::Nothing && is_seen(w, "CloseStations")),
        then(|w| {
            let id = *network(w).stations().keys().next().expect("there is one");
            vec![
                press(&format!("Station{id}")),
                check("a click on one selects it", move |w| selection(w) == Selection::Station(id)),
            ]
        }),
        Tap(KeyCode::KeyZ),
        check("Z closes the list again", |w| !is_seen(w, "CloseStations")),
        Tap(KeyCode::Escape),
        then(|w| {
            let [x, z, size] = ["x", "z", "size"].map(|name| noted(w, name));
            vec![with_rig(move |rig| rig.jump_to(Vec2::new(x, z), Some(size)))]
        }),
        click(-10.0, 3.0),
        press("RemovePlace"),
        check("the window removes what is selected", |w| {
            network(w).platforms().is_empty() && !is_seen(w, "RemovePlace")
        }),
        undo(),
        check("which undoes", |w| network(w).platforms().len() == 1),
    ]
}

fn planting() -> Vec<Step> {
    let planted = |w: &World| network(w).planted().len() as f32;
    let mut steps = vec![Tap(KeyCode::KeyY), press("PlantKind4"), click(-30.0, -28.0)];
    steps.push(check("a click plants a bush", move |w| {
        planted(w) == 1.0 && network(w).planted().iter().all(|plant| plant.kind == PlantKind::Bush)
    }));
    steps.extend(presses("PlantKind1 PlantReach1"));
    steps.extend([
        click(10.0, -32.0),
        note("circle", move |w| planted(w)),
        check("or a circle of trees", |w| {
            let near = w.resource::<Plants>().within(Vec2::new(10.0, -32.0), 10.0).len() as f32;
            noted(w, "circle") > 4.0 && near >= noted(w, "circle") - 1.0
        }),
        undo(),
        check("which undoes in one step", move |w| planted(w) == 1.0),
        Drag(Vec2::new(-20.0, -36.0), Vec2::new(10.0, -36.0)),
        note("row", move |w| planted(w)),
        check("dragging plants a row of them", |w| noted(w, "row") > noted(w, "circle") * 1.5),
        Tap(KeyCode::KeyX),
        press("PlantReach0"),
        // Where its middle is seen, which is not where it stands.
        then(|w| {
            let tree = network(w).planted().iter().find(|plant| plant.kind == PlantKind::Spruce);
            let tree = tree.expect("some were planted");
            let middle = Vec3::new(tree.place.x, tree.size / 2.0, tree.place.y);
            vec![
                PointAt(middle),
                Frame,
                Step::Button(bevy::input::ButtonState::Pressed),
                Step::Button(bevy::input::ButtonState::Released),
                Frame,
            ]
        }),
        check("remove fells the tree that is clicked", move |w| planted(w) == noted(w, "row") - 1.0),
        note("segments", |w| network(w).segments().len() as f32),
        press("PlantReach3"),
        click(-5.0, -34.0),
        check("or all in a circle, but no track", move |w| {
            planted(w) < 3.0 && network(w).segments().len() as f32 == noted(w, "segments")
        }),
        undo(),
        check("which undoes", move |w| planted(w) == noted(w, "row") - 1.0),
        undo(),
        undo(),
        undo(),
        check("all undone", move |w| planted(w) == 0.0),
        press("PlantReach0"),
        Tap(KeyCode::Escape),
    ]);
    steps
}

/// The ground at a place, as the player sees it.
fn ground_at(world: &World, x: f32, z: f32) -> GroundType {
    let grid = world.resource::<Terrain>().grid();
    let shown = grid.tile(grid.world_to_tile(Vec3::new(x, 0.0, z)));
    let own = network(world).ground().get(&network(world).map().tile_at(Vec2::new(x, z)));
    assert_eq!(own.copied().unwrap_or_default(), shown, "what is shown is what is there");
    shown
}

fn painting() -> Vec<Step> {
    let painted = |w: &World| network(w).ground().len() as f32;
    vec![
        press("MenuLand/ItemGround"),
        check("the ground is painted with a tool of its own", |w| mode(w) == TrackMode::Ground),
        click(30.0, 30.0),
        check("a click paints one tile", move |w| painted(w) == 1.0 && ground_at(w, 30.0, 30.0) == GroundType::Dirt),
        Tap(KeyCode::KeyR),
        Drag(Vec2::new(-30.0, 30.0), Vec2::new(26.0, 34.0)),
        check("dragging paints a line of what R has chosen", move |w| {
            painted(w) >= 14.0
                && (0..14).all(|i| {
                    let along = i as f32 / 13.0;
                    ground_at(w, -30.0 + 56.0 * along, 30.0 + 4.0 * along) == GroundType::Rock
                })
        }),
        undo(),
        check("which undoes in one step", move |w| painted(w) == 1.0 && ground_at(w, 0.0, 32.0) == GroundType::Grass),
        press("GroundKind1"),
        press("GroundReach2"),
        click(0.0, 40.0),
        check("a large brush paints a circle", move |w| {
            painted(w) > 100.0 && ground_at(w, 18.0, 52.0) == GroundType::Dirt
        }),
        press("GroundKind0"),
        press("GroundReach1"),
        click(0.0, 40.0),
        check("grass takes paint away", move |w| {
            ground_at(w, 0.0, 40.0) == GroundType::Grass && ground_at(w, 18.0, 52.0) == GroundType::Dirt
        }),
        undo(),
        undo(),
        undo(),
        check("all undone", move |w| painted(w) == 0.0 && ground_at(w, 30.0, 30.0) == GroundType::Grass),
        Tap(KeyCode::Escape),
    ]
}

/// Wagons get their load in the planner or while they stand.
fn loading() -> Vec<Step> {
    let loads = |w: &World| -> Vec<bool> {
        let last = trains(w).trains().values().last().expect("there is a train");
        last.cars().iter().map(|car| car.is_loaded).collect()
    };
    vec![
        note("trains", |w| trains(w).trains().len() as f32),
        Tap(KeyCode::KeyL),
        press("ClearTrain"),
        press("Family1"),
        press("Kind1_1"),
        press("Model0"),
        press("Vehicleeas_cdc"),
        press("Cargo1"),
        press("Vehicleeas_cdc"),
        press("Model1"),
        press("Vehiclermms_elzel"),
        check("the planner has loaded and empty wagons", |w| {
            let cars = &w.resource::<Tools>().options.cars;
            cars.iter().map(|car| car.is_loaded).eq([false, true, true])
        }),
        // On the free track beside the other train.
        click(0.0, -45.0),
        check("they are placed as they were planned", move |w| {
            trains(w).trains().len() as f32 == noted(w, "trains") + 1.0 && loads(w) == [false, true, true]
        }),
        check("and weigh as much", |w| {
            let last = trains(w).trains().values().last().expect("there is a train");
            (last.mass() - 2.0 * 21.96 - 20.26 - 108.0).abs() < 0.01
        }),
        Tap(KeyCode::Escape),
        press("LoadTrain"),
        check("standing wagons are all loaded at once", move |w| loads(w) == [true; 3]),
        press("LoadTrain"),
        check("and emptied", move |w| loads(w) == [false; 3]),
        press("SelectedCar1"),
        press("LoadCar"),
        check("or one at a time", move |w| loads(w) == [false, true, false]),
        press("RemoveTrain"),
        Tap(KeyCode::KeyL),
        press("Cargo0"),
        press("ClearTrain"),
        press("Family0"),
        Tap(KeyCode::Escape),
    ]
}

/// However many timetables there are, all can be reached.
fn choosing() -> Vec<Step> {
    let is_whole = |w: &mut World, name: &str| {
        let room = w.query::<&Window>().single(w).expect("there is a window").resolution.size();
        crate::common::player::find(w, name).is_some_and(|at| at.cmpge(Vec2::ZERO).all() && at.cmplt(room).all())
    };
    vec![
        act(|w| {
            let mut fleet = fleet(w);
            for _ in 0..40 {
                fleet.add_timetable();
            }
        }),
        then(|w| vec![Click(trains(w).stances_of(first(w))[0].middle())]),
        press("ChooseTimetable"),
        check("a long list opens whole on the screen", move |w| is_whole(w, "FindFollow") && is_whole(w, "Follow0")),
        shoot("timetable_picker"),
        then(|w| {
            let (_, wanted) = trains(w).timetables().last_key_value().expect("there are 40");
            vec![Step::Write(trains(w).name_of_timetable(wanted)), Tap(KeyCode::Enter), Frame]
        }),
        check("a search finds the one that is wanted", |w| {
            let wanted = trains(w).timetables().last_key_value().map(|(id, _)| *id);
            trains(w).run_of(first(w)).map(|(timetable, ..)| timetable.id) == wanted && !is_seen(w, "FindFollow")
        }),
        press("ChooseTimetable"),
        check("it opens where the chosen one is", |w| {
            let last = trains(w).timetables().last_key_value().map(|(id, _)| format!("Follow{id}"));
            is_seen(w, &last.expect("there are 40")) && !is_seen(w, "Follow0")
        }),
        Step::Write("zadny".into()),
        Tap(KeyCode::Enter),
        Frame,
        check("and the first takes it away", |w| trains(w).run_of(first(w)).is_none()),
        press("ChooseTimetable"),
        click(-20.0, 60.0),
        check("a click on the map only closes the list", |w| {
            !is_seen(w, "FindFollow") && matches!(selection(w), Selection::Train(..))
        }),
        act(|w| {
            let mut fleet = fleet(w);
            for id in fleet.timetables().keys().copied().collect::<Vec<_>>() {
                fleet.remove_timetable(id);
            }
        }),
    ]
}

fn time_speed(world: &World) -> u32 {
    world.resource::<Clock>().speed()
}

fn time() -> Vec<Step> {
    vec![
        check("time passes as it does", |w| time_speed(w) == 1),
        Tap(KeyCode::Space),
        check("Space pauses", |w| time_speed(w) == 0),
        press("Time3"),
        check("a button makes it faster", |w| time_speed(w) == 10),
        Tap(KeyCode::Space),
        Tap(KeyCode::Space),
        check("after a pause it is as fast as before", |w| time_speed(w) == 10),
        Tap(KeyCode::Digit1),
        check("1 brings it back", |w| time_speed(w) == 1),
        note("seconds", |w| trains(w).time().seconds() as f32),
        Wait(2.0),
        check("it goes on while no train is under way", |w| {
            let passed = trains(w).time().seconds() as f32 - noted(w, "seconds");
            passed >= 1.0 && trains(w).trains().values().all(|train| train.trip().is_none())
        }),
        Tap(KeyCode::Space),
        Frame,
        note("seconds", |w| trains(w).time().seconds() as f32),
        Wait(1.5),
        check("and stands still in a pause", |w| trains(w).time().seconds() as f32 == noted(w, "seconds")),
        Tap(KeyCode::Space),
        shoot("time"),
    ]
}

fn saving(folder: PathBuf) -> Vec<Step> {
    let _ = std::fs::remove_dir_all(&folder);
    let files = {
        let folder = folder.clone();
        move || std::fs::read_dir(&folder).map_or(0, |files| files.count())
    };
    let counts = |w: &World| {
        let network = network(w);
        [network.segments().len(), network.signals().len(), network.buildings().len(), network.platforms().len()]
    };
    vec![
        press("MenuGame/ShowSaves"),
        press("SaveGame"),
        check("a button saves the game", {
            let files = files.clone();
            move |_| files() == 1
        }),
        note("segments", move |w| counts(w)[0] as f32),
        Tap(KeyCode::KeyX),
        click_building(),
        Tap(KeyCode::Escape),
        act(|w| {
            fleet(w).edit(|network| {
                let own: Vec<i32> = network.segments().keys().copied().collect();
                network.remove(&own);
            })
        }),
        with_rig(|rig| rig.jump_to(Vec2::new(500.0, 500.0), Some(300.0))),
        // Platforms stay when their track goes.
        check("then everything else is torn down", move |w| counts(w)[..3] == [4, 0, 0]),
        then(|w| if is_seen(w, "Load0") { Vec::new() } else { vec![press("MenuGame/ShowSaves")] }),
        press("Load0"),
        check("loading brings it back", move |w| {
            counts(w)[0] as f32 == noted(w, "segments")
                && counts(w)[2..] == [1, 1]
                && laid(w) as f32 == noted(w, "laid")
        }),
        check("with the view it was saved with", |w| {
            rig(w).target_focus().length() < 0.01 && rig(w).target_size() < 299.0 && !is_seen(w, "Load0")
        }),
        act(|w| {
            fleet(w).edit(|network| {
                let (building, platform) =
                    (*network.buildings().keys().next().unwrap(), *network.platforms().keys().next().unwrap());
                network.remove_building(building);
                network.remove_platform(platform);
            })
        }),
        TapWith(KeyCode::ControlLeft, KeyCode::KeyS),
        check("Ctrl+S saves over it", {
            let files = files.clone();
            move |_| {
                let file = std::fs::read_dir(&folder).unwrap().next().unwrap().unwrap().path();
                files() == 1 && !std::fs::read_to_string(file).unwrap().contains("Vsetín")
            }
        }),
        press("MenuGame/ShowSaves"),
        press("Delete0"),
        check("deleting asks first", {
            let files = files.clone();
            move |_| files() == 1
        }),
        press("Delete0"),
        check("and then deletes", {
            let files = files.clone();
            move |_| files() == 0
        }),
        press("MenuGame/ShowSaves"),
        check("the window closes", |w| !w.resource::<Interface>().is_saving()),
    ]
}

fn limits() -> Vec<Step> {
    vec![
        with_rig(|rig| (0..500).for_each(|_| rig.pan(-Vec2::Y, 0.1))),
        check("the view stops at the edge of the map", |w| rig(w).target_focus().abs().max_element() <= 2048.0),
        with_rig(|rig| (0..100).for_each(|_| rig.zoom_by(1))),
        check("it can only be so far", |w| rig(w).target_size() == MAX_SIZE),
        with_rig(|rig| (0..100).for_each(|_| rig.zoom_by(-1))),
        check("and so near", |w| rig(w).target_size() == MIN_SIZE),
    ]
}

/// Goes through the main menu as at the start of the game, which only the game itself begins with.
pub fn menu(folder: PathBuf) -> (Railway, Vec<Step>) {
    let _ = std::fs::remove_dir_all(&folder);
    let is_open = |w: &World| w.resource::<Interface>().menu.is_some();
    let map = |w: &World| *w.resource::<Railway>().map();
    let (railway, _) = game::scenarios::SCENARIOS[0].begin();
    let file = SettingsFile::at(folder.join("beside").join("settings.json"));
    let kept = file.clone();
    let letter = |w: &World, action| w.resource::<Settings>().keys.letter(action);
    let steps = vec![
        act(|w| w.resource_mut::<Interface>().menu = Some(Menu::new(None))),
        act(|w| w.insert_resource(file)),
        with_rig(|rig| rig.jump_to(Vec2::ZERO, Some(250.0))),
        Wait(1.0),
        shoot("home"),
        check("there is nothing to continue yet", |w| is_seen(w, "MenuNew") && !is_seen(w, "MenuContinue")),
        note("x", |w| rig(w).target_focus().x),
        Tap(KeyCode::Escape),
        Tap(KeyCode::KeyF),
        Tap(KeyCode::KeyG),
        Step::Hold(KeyCode::KeyD),
        Wait(0.3),
        Step::LetGo(KeyCode::KeyD),
        Tap(KeyCode::Space),
        // Beside the menu.
        click(-80.0, 80.0),
        check("keys and clicks do nothing to the railway behind it", move |w| {
            let is_still = rig(w).target_focus().x == noted(w, "x") && time_speed(w) == 1;
            is_open(w) && is_still && selection(w) == Selection::Nothing && !w.resource::<Terrain>().is_grid_visible
        }),
        press("MenuSettings"),
        shoot("settings"),
        press("Volume2"),
        press("Smooth0"),
        press("Jolt0"),
        press("Shadows2"),
        shoot("settings_changed"),
        check("settings are kept at once", move |w| {
            let settings = w.resource::<Settings>();
            (settings.volume, settings.jolt, settings.is_smooth) == (50, 0, false) && kept.read() == *settings
        }),
        check("and followed", |w| {
            w.query_filtered::<&Msaa, With<CameraRig>>().single(w).is_ok_and(|msaa| *msaa == Msaa::Off)
        }),
        press("SettingsKeys"),
        press("KeyTool(Lay)"),
        shoot("keys"),
        Tap(KeyCode::Escape),
        check("Escape keeps the key", move |w| {
            is_seen(w, "UsualKeys") && letter(w, Action::Tool(TrackMode::Lay)) == 'T'
        }),
        press("KeyTool(Lay)"),
        Tap(KeyCode::KeyK),
        check("another key can be chosen, and swaps with the one that had it", move |w| {
            letter(w, Action::Tool(TrackMode::Lay)) == 'K' && letter(w, Action::Film) == 'T'
        }),
        Tap(KeyCode::Escape),
        check("from the keys it goes back to the settings", |w| is_seen(w, "SettingsKeys")),
        press("MenuBack"),
        press("MenuScenarios"),
        shoot("scenarios"),
        Tap(KeyCode::Escape),
        check("Escape leads back", |w| is_seen(w, "MenuNew")),
        press("MenuNew"),
        press("MapSeed"),
        TapWith(KeyCode::ControlLeft, KeyCode::KeyA),
        Write("12".into()),
        press("MapSize1"),
        shoot("new"),
        press("BeginGame"),
        check("a new game has the map that was wanted", move |w| {
            !is_open(w) && map(w) == Map { tiles: 1536, ..Map::of(12) } && time_speed(w) == 1
        }),
        check("and a line without gaps", |w| network(w).dead_ends().is_empty() && trains(w).trains().is_empty()),
        Tap(KeyCode::KeyK),
        check("the chosen key chooses the tool", |w| w.resource::<Tools>().mode() == TrackMode::Lay),
        shoot("chosen_key"),
        Tap(KeyCode::KeyK),
        act(|w| *w.resource_mut::<Settings>() = Settings::default()),
        Tap(KeyCode::KeyH),
        zoom(3),
        Wait(1.5),
        shoot("tunnel"),
        with_rig(|rig| rig.jump_to(Vec2::ZERO, Some(4000.0))),
        Wait(1.5),
        shoot("map"),
        Tap(KeyCode::Digit2),
        Tap(KeyCode::KeyF),
        Tap(KeyCode::Escape),
        check("Escape closes a window first", move |w| !is_open(w) && !is_seen(w, "CloseRoster")),
        Tap(KeyCode::Escape),
        check("and then opens the menu, where the time stops", move |w| is_open(w) && time_speed(w) == 0),
        shoot("paused"),
        Tap(KeyCode::Escape),
        check("another one goes on as before", move |w| !is_open(w) && time_speed(w) == 3),
        press("MenuGame/ShowMenu"),
        press("MenuSave"),
        press("SaveName"),
        TapWith(KeyCode::ControlLeft, KeyCode::KeyA),
        Write("Tunely".into()),
        press("SaveGame"),
        check("it leads to saving", move |w| !is_open(w) && is_seen(w, "Load0")),
        press("MenuGame/ShowMenu"),
        press("MenuScenarios"),
        press("Scenario0"),
        check("a scenario takes its place", move |w| {
            !is_open(w) && map(w) == Map::default() && trains(w).trains().len() > 10 && !is_seen(w, "Load0")
        }),
        TapWith(KeyCode::ControlLeft, KeyCode::KeyS),
        check("and is not saved over the game before", |w| is_seen(w, "SaveGame")),
        Tap(KeyCode::Escape),
        press("MenuGame/ShowMenu"),
        press("MenuLoad"),
        shoot("load"),
        press("Load0"),
        check("a saved game of another size can be loaded", move |w| {
            !is_open(w) && map(w).tiles == 1536 && trains(w).trains().is_empty() && time_speed(w) == 1
        }),
        with_rig(|rig| rig.jump_to(Vec2::new(2900.0, 2900.0), Some(500.0))),
        Wait(1.0),
        shoot("corner"),
        press("MenuGame/ShowMenu"),
        press("MenuLoad"),
        press("Delete0"),
        press("Delete0"),
        check("and deleted in the menu", move |w| is_open(w) && !is_seen(w, "Load0")),
        Tap(KeyCode::Escape),
        Tap(KeyCode::Escape),
        check("nothing is left open", move |w| !is_open(w) && !is_seen(w, "SaveGame")),
    ];
    (railway, steps)
}
