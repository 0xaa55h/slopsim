//! What the simulated player does.

#[path = "../build_scenarios.rs"]
mod build_scenarios;
pub mod checks;

use crate::common::player::Step::{self, Click, Hold, Hover, LetGo, Point, PointAt, Tap, Wait};
use crate::common::player::{act, press, shoot, then};
use crate::common::scenes::{self, build, lay, place};
use bevy::prelude::*;
use game::camera_rig::CameraRig;
use game::clock::Clock;
use game::film::Film;
use game::railway::Railway;
use game::tools::{Hint, Selection, Tools, TrackMode};
use game::tracks::Overheads;
use game::ui::Interface;
use sim::math::right_of;
use sim::saves::SavedView;
use sim::signals::SignalType;
use sim::stations::{BuildingKind, PlatformWish, StationStyle};
use sim::tile_grid::GroundType;
use sim::tracks::{Catenary, Sleepers, TrackEquipment, TrackNetwork};
use sim::trains::{self, Destination, Fleet, Vehicle};

const ESO: Vehicle = &trains::ESO_CESKE_DRAHY;
const ESO_BLUE: Vehicle = &trains::ESO_ORIGINAL;
const ESO_YELLOW: Vehicle = &trains::ESO_REGIOJET;
const COACH: Vehicle = &trains::BPEE;

type Play = (Railway, Vec<Step>);

fn fleet(world: &mut World) -> Mut<'_, Fleet> {
    world.resource_mut::<Railway>().map_unchanged(|railway| &mut railway.fleet)
}

fn with_rig(change: impl FnOnce(&mut CameraRig) + Send + Sync + 'static) -> Step {
    act(move |world| change(&mut world.query::<&mut CameraRig>().single_mut(world).expect("there is a camera")))
}

fn look_at(x: f32, z: f32) -> Step {
    with_rig(move |rig| rig.jump_to(Vec2::new(x, z), None))
}

fn zoom(steps: i32) -> Step {
    with_rig(move |rig| rig.zoom_by(steps))
}

/// Lets time pass, unless this is true already.
fn pass(seconds: f32, is_enough: impl Fn(&Fleet) -> bool + Send + Sync + 'static) -> Step {
    act(move |world| {
        let mut fleet = fleet(world);
        for _ in 0..(seconds * 10.0) as i32 {
            if is_enough(&fleet) {
                break;
            }
            fleet.advance(0.1);
        }
    })
}

/// Clicks the first vehicle of a train, wherever it is by now.
fn click_on(train: i32) -> Step {
    then(move |world| {
        let fleet = fleet(world);
        vec![Click(fleet.stances_of(fleet.train(train))[0].middle())]
    })
}

fn signal(network: &mut TrackNetwork, x: f32, z: f32, kind: SignalType, range: f32) {
    let anchor = network.anchor_at(Vec2::new(x, z), range);
    network.place_signal(&anchor, 0.0, kind, 0, false);
}

/// Every tool and window, and vehicles being joined.
pub fn interface() -> Play {
    let wired = TrackEquipment::wired(Catenary::Dc3kV);
    let mut railway = build(|network| {
        lay(network, (-400.0, 0.0), (400.0, 0.0), wired);
        lay(network, (-150.0, 12.0), (150.0, 12.0), wired);
        lay(network, (-150.0, 12.0), (-260.0, 0.0), wired);
        lay(network, (150.0, 12.0), (260.0, 0.0), wired);
        signal(network, 40.0, 0.0, SignalType::Exit, 1.0);
    });
    let express = place(&mut railway, (-60.0, 0.0), true, &[ESO_YELLOW, COACH, COACH, COACH]);
    place(&mut railway, (10.0, 12.0), true, &[COACH, COACH]);
    let diesel = place(&mut railway, (80.0, 12.0), false, &[&trains::BREJLOVEC_CESKE_DRAHY]);
    place(&mut railway, (200.0, 0.0), true, &[ESO_BLUE]);
    let picked = railway.fleet.train(express).cars()[2].id;

    let presses = |names: &str| names.split(' ').map(press).collect::<Vec<_>>();
    let mut steps = vec![shoot("ui_idle")];
    for (key, name) in [
        (KeyCode::KeyT, "lay"),
        (KeyCode::KeyN, "signals"),
        (KeyCode::KeyC, "routes"),
        (KeyCode::KeyB, "platforms"),
        (KeyCode::KeyX, "remove"),
        (KeyCode::KeyL, "planner"),
    ] {
        steps.extend([Tap(key), shoot(&format!("ui_{name}"))]);
    }
    steps.extend(presses("Kind0_1 Vehicle754_cd Family1 Vehiclebpee_cd Vehiclebpee_cd"));
    steps.push(shoot("ui_planner_train"));
    steps.extend(presses("Family0 Kind0_0"));
    steps.extend([Hover("Vehicle362_cd".into()), shoot("ui_tooltip_livery")]);
    steps.extend([press("Model1"), Hover("Model1".into()), shoot("ui_tooltip_model")]);
    steps.extend(presses("Family1 Kind1_1"));
    steps.push(shoot("ui_planner_freight"));
    steps.extend(presses(
        "Kind1_0 ClearTrain Family0 Kind0_0 Model2 Vehicle384_cd Family1 Model1 Vehiclebmpz_cd Vehiclebmpz_cd Vehiclebmpz_cd",
    ));
    steps.push(shoot("ui_planner_express"));
    steps.extend(presses("ClearTrain Family0 Kind0_2 Vehicle810_cd Model1 Vehicle814_cd Model2 Vehicle8142_cd"));
    steps.push(shoot("ui_planner_units"));
    steps.extend([Tap(KeyCode::KeyN), Wait(0.2), Hover("Signal3".into()), shoot("ui_tooltip_signal")]);
    steps.extend([Step::MoveTo(None), Tap(KeyCode::Escape), Tap(KeyCode::KeyF), shoot("ui_roster")]);
    steps.extend([press(&format!("Row{picked}")), Wait(0.8), shoot("ui_roster_picked")]);
    steps.extend([press("Uncouple1"), shoot("ui_uncoupled")]);
    steps.extend([Tap(KeyCode::KeyF), Tap(KeyCode::Escape), look_at(40.0, 10.0), Wait(0.8)]);
    steps.extend([
        Click(Vec2::new(80.0, 12.0)),
        Tap(KeyCode::KeyU),
        Point(Vec2::new(10.0, 12.0)),
        shoot("ui_coupling"),
    ]);
    steps.extend([Click(Vec2::new(10.0, 12.0)), shoot("ui_under_way")]);
    steps.extend([pass(60.0, move |fleet| fleet.train(diesel).trip().is_none()), shoot("ui_coupled")]);
    steps.push(act(move |world| {
        let cars = fleet(world).train(diesel).cars().len();
        assert_eq!(cars, 3, "the diesel has coupled");
    }));
    steps.extend([Click(Vec2::new(40.0, 2.5)), shoot("ui_signal")]);
    steps.push(act(|world| {
        let selection = world.resource::<Tools>().selection();
        let problem = "Vlak 1 už by před ním nestihl zastavit".to_string();
        world.resource_mut::<Interface>().refuse(problem, selection);
    }));
    steps.push(shoot("ui_signal_refused"));
    (railway, steps)
}

/// A train that sets off, has to wait while the game is paused, goes on, and is then taken away. The
/// only play with sound.
pub fn sound() -> Play {
    let mut railway = build(|network| {
        lay(network, (-700.0, 0.0), (900.0, 0.0), TrackEquipment::wired(Catenary::Dc3kV));
    });
    let train = place(&mut railway, (0.0, 0.0), true, &[ESO, COACH]);
    let steps = vec![
        act(move |world| {
            let mut fleet = fleet(world);
            let position = fleet.network().find(Vec2::new(800.0, 0.0), 1.0).expect("there is track");
            let target = Destination::on_track(fleet.network(), position);
            fleet.send(train, &target);
        }),
        Wait(8.0),
        Tap(KeyCode::Space),
        Wait(3.0),
        Tap(KeyCode::Space),
        Wait(5.0),
        act(move |world| {
            fleet(world).remove(train);
        }),
        Wait(3.0),
    ];
    (railway, steps)
}

/// A train on its way.
pub fn trip() -> Play {
    let wired = TrackEquipment::wired(Catenary::Dc3kV);
    let mut railway = build(|network| {
        lay(network, (-700.0, 0.0), (900.0, 0.0), wired);
        lay(network, (-140.0, 0.0), (-60.0, 15.0), wired);
        lay(network, (260.0, 0.0), (180.0, 15.0), wired);
        lay(network, (-60.0, 15.0), (180.0, 15.0), wired);
        signal(network, -160.0, 0.0, SignalType::Entry, 1.0);
        signal(network, 20.0, 0.0, SignalType::Exit, 1.0);
        signal(network, 60.0, 37.0, SignalType::Exit, 15.0);
        signal(network, 330.0, 0.0, SignalType::Block, 1.0);
        signal(network, 700.0, 0.0, SignalType::Entry, 1.0);
    });
    place(&mut railway, (-20.0, 0.0), true, &[ESO_YELLOW]);
    place(&mut railway, (-230.0, 0.0), true, &[ESO, COACH, COACH]);

    let mut steps = vec![shoot("trip_idle")];
    for (key, name) in [(KeyCode::KeyT, "laying"), (KeyCode::KeyN, "signals"), (KeyCode::KeyC, "routes")] {
        steps.extend([Tap(key), shoot(&format!("trip_{name}"))]);
    }
    steps.extend([Tap(KeyCode::KeyL), Point(Vec2::new(45.0, 0.0)), shoot("trip_planner_empty")]);
    steps.extend(["Vehicle362_cd", "Family1", "Vehiclebpee_cd", "Vehiclebpee_cd"].map(press));
    steps.extend([Point(Vec2::new(45.0, 0.0)), shoot("trip_planner"), Tap(KeyCode::Escape)]);
    steps.extend([Click(Vec2::new(20.0, 2.5)), shoot("trip_signal"), look_at(-190.0, 0.0), shoot("trip_elsewhere")]);
    steps.extend([Click(Vec2::new(-230.0, 0.0)), Tap(KeyCode::KeyJ), zoom(8), look_at(60.0, 0.0), Wait(0.8)]);
    let target = Vec2::new(330.0, 2.5);
    steps.extend([Point(target), shoot("trip_destination"), Click(target), shoot("trip_sent")]);
    steps.extend([pass(26.0, |_| false), zoom(-9), look_at(-60.0, 14.0), shoot("trip_under_way")]);
    steps.extend([Tap(KeyCode::KeyN), shoot("trip_signal_tool"), Tap(KeyCode::Escape)]);

    // Choosing a tool has dropped the train.
    steps.extend([click_on(2), Tap(KeyCode::KeyK)]);
    // The first film has to wait for its shaders.
    steps.push(Wait(3.0));
    let shots = ["Cut", "Cab", "Chase", "Side", "Trackside", "Drone"];
    for (key, name) in (1..).zip(shots) {
        steps.extend([Tap(digit(key)), shoot(&format!("trip_film_{name}"))]);
    }
    // Pushed by its locomotive, so that a coach leads.
    steps.extend([
        film(|world| place_on(world, 560.0, true, &[COACH, ESO])),
        Tap(digit(2)),
        shoot("trip_pushed_Cab"),
        Tap(digit(4)),
        shoot("trip_pushed_Side"),
    ]);
    // Going back, so that its last vehicle, the locomotive, leads with its rear end.
    steps.push(act(|world| {
        let id = world.resource::<Film>().train().expect("a film runs");
        let mut fleet = fleet(world);
        let position = fleet.network().find(Vec2::new(450.0, 0.0), 1.0).expect("there is track");
        let target = Destination::on_track(fleet.network(), position);
        fleet.send(id, &target);
    }));
    steps.extend([pass(6.0, |_| false), Tap(digit(2)), shoot("trip_reversed_Cab")]);
    steps.extend([
        film(|world| place_on(world, 650.0, true, &[&trains::BREJLOVEC_CESKE_DRAHY, COACH])),
        Tap(digit(2)),
        shoot("trip_diesel_Cab"),
        Tap(digit(3)),
        shoot("trip_diesel_Chase"),
        Tap(KeyCode::Escape),
        look_at(60.0, 0.0),
        Wait(0.8),
        Tap(KeyCode::KeyX),
        then(|world| vec![Point(nearest_mast(world, Vec2::new(60.0, 0.0)))]),
        shoot("trip_remove_mast"),
    ]);
    (railway, steps)
}

/// Of each view in the play below.
const STOP_PICTURES: usize = 24;

/// Trains that stop at a signal, seen from near enough to see them swing.
pub fn stop() -> Play {
    let mut railway = build(|network| {
        lay(network, (-900.0, 0.0), (300.0, 0.0), TrackEquipment::wired(Catenary::Dc3kV));
        signal(network, 0.0, 0.0, SignalType::Exit, 1.0);
    });
    let train = place(&mut railway, (-300.0, 0.0), true, &[ESO, COACH, COACH, COACH]);
    let mut steps = vec![film(move |_| train), Wait(3.0)];
    for (key, name) in [(4, "Side"), (2, "Cab")] {
        steps.extend([
            act(move |world| {
                let mut fleet = fleet(world);
                let x = if key == 4 { 0.0 } else { 300.0 };
                let node = fleet.network().nodes().values().min_by(|a, b| {
                    a.position.distance(Vec2::new(x, 0.0)).total_cmp(&b.position.distance(Vec2::new(x, 0.0)))
                });
                let there = Destination::joint(node.expect("there are joints").id);
                assert!(fleet.send(train, &there).is_valid());
            }),
            Tap(digit(key)),
            pass(5.0, |_| false),
            pass(90.0, move |fleet| {
                let train = fleet.train(train);
                train.trip().is_some() && train.speed() < 2.5
            }),
            // It takes about 3.5 s to stand.
            Wait(2.6),
        ]);
        // Pictures take a while, so the time stands still for them.
        for i in 0..STOP_PICTURES {
            steps.extend([with_clock(0), shoot(&format!("stop_{name}_{i:02}")), with_clock(1), Wait(0.1)]);
        }
    }
    (railway, steps)
}

fn with_clock(speed: u32) -> Step {
    act(move |world| world.resource_mut::<Clock>().set_speed(speed))
}

fn digit(number: usize) -> KeyCode {
    [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4, KeyCode::Digit5, KeyCode::Digit6][number - 1]
}

/// Starts a film about a train.
fn film(train: impl FnOnce(&mut World) -> i32 + Send + Sync + 'static) -> Step {
    act(move |world| {
        let train = train(world);
        world.resource_mut::<Film>().start(train);
    })
}

fn place_on(world: &mut World, x: f32, forward: bool, vehicles: &[Vehicle]) -> i32 {
    let mut fleet = fleet(world);
    let position = fleet.network().find(Vec2::new(x, 0.0), 1.0).expect("there is track");
    fleet.place(position, forward, vehicles).expect("there is room")
}

/// Where the foot of the mast nearest to a place is.
fn nearest_mast(world: &World, place: Vec2) -> Vec2 {
    let feet = world.resource::<Overheads>().lines().values().flat_map(|line| {
        let curve = line.segment.curve;
        line.supports.iter().map(move |support| {
            let on_track = curve.point_at(support.along);
            (on_track, on_track + right_of(curve.heading_at(support.along)) * support.feet[0])
        })
    });
    let nearest = feet.min_by(|a, b| a.0.distance(place).total_cmp(&b.0.distance(place)));
    nearest.expect("there is a mast").1
}

const EAST: f32 = 0.0;
const WEST: f32 = std::f32::consts::PI;

/// Building with the platform tools, and a train on its way to a platform.
pub fn station() -> Play {
    let mut railway = scenes::stations();
    let arriving = place(&mut railway, (110.0, -40.0), false, &[ESO_YELLOW, COACH]);
    let drag = |key, start: Vec2, end: Vec2| [Tap(key), Wait(0.3), Click(start), Point(end)];
    let mut steps = vec![zoom(-6), look_at(130.0, 5.0)];
    steps.extend(drag(KeyCode::KeyB, Vec2::new(75.0, -3.0), Vec2::new(112.0, -3.0)));
    steps.push(shoot("station_tool_platform"));
    steps.extend(drag(KeyCode::KeyM, Vec2::new(90.0, -4.0), Vec2::new(90.0, 13.0)));
    steps.push(shoot("station_tool_crosswalk"));
    let target = Vec2::new(-20.0, -40.0);
    steps.extend([
        zoom(3),
        look_at(20.0, -40.0),
        Wait(0.8),
        Tap(KeyCode::Escape),
        Tap(KeyCode::Escape),
        Click(Vec2::new(110.0, -40.0)),
        Tap(KeyCode::KeyJ),
        Point(target),
        shoot("station_destination"),
        Click(target),
        pass(9.0, |_| false),
        film(move |_| arriving),
        Wait(3.0),
        Tap(digit(2)),
        shoot("station_arriving"),
        Tap(KeyCode::Escape),
        pass(60.0, move |fleet| fleet.train(arriving).trip().is_none()),
        look_at(-20.0, -40.0),
        shoot("station_arrived"),
    ]);
    (railway, steps)
}

/// Windows over a station, planting and felling.
pub fn land() -> Play {
    let at = |x: f32, z: f32, size: f32| with_rig(move |rig| rig.jump_to(Vec2::new(x, z), Some(size)));
    let mut steps = vec![at(20.0, -45.0, 90.0), Wait(0.8), Click(Vec2::new(20.0, -46.0)), press("MenuGame/ShowSaves")];
    steps.extend([shoot("land_windows"), press("MenuGame/ShowSaves"), Tap(KeyCode::Escape)]);
    steps.extend([Tap(KeyCode::KeyI), shoot("land_tool"), at(120.0, -90.0, 110.0), Tap(KeyCode::KeyY)]);
    steps.extend([press("PlantReach2"), Wait(0.6), Point(Vec2::new(110.0, -100.0)), shoot("land_planting")]);
    steps.extend([press("PlantReach0"), press("PlantKind2"), Wait(0.6), Point(Vec2::new(118.0, -80.0))]);
    steps.extend([shoot("land_planting_one"), Tap(KeyCode::KeyX), press("PlantReach2"), Wait(0.6)]);
    steps.extend([Point(Vec2::new(150.0, -130.0)), shoot("land_felling")]);
    (scenes::landscape(), steps)
}

/// A yard with a shunter that fetches wagons.
pub fn yard() -> Play {
    let bare = TrackEquipment { sleepers: Sleepers::Wood, ..TrackEquipment::default() };
    let wired = TrackEquipment::wired(Catenary::Dc3kV);
    let mut railway = build(|network| {
        lay(network, (-1400.0, 0.0), (1400.0, 0.0), wired);
        lay(network, (-400.0, -10.0), (400.0, -10.0), wired);
        lay(network, (-500.0, 0.0), (-400.0, -10.0), wired);
        lay(network, (400.0, -10.0), (500.0, 0.0), wired);
        // The first siding goes on west as a headshunt.
        for (from, to) in [
            ((-560.0, 10.0), (330.0, 10.0)),
            ((-210.0, 15.0), (210.0, 15.0)),
            ((-130.0, 20.0), (130.0, 20.0)),
            ((-50.0, 25.0), (150.0, 25.0)),
            ((-430.0, 0.0), (-330.0, 10.0)),
            ((330.0, 10.0), (430.0, 0.0)),
            ((-285.0, 10.0), (-210.0, 15.0)),
            ((210.0, 15.0), (285.0, 10.0)),
            ((-205.0, 15.0), (-130.0, 20.0)),
            ((130.0, 20.0), (205.0, 15.0)),
            ((-125.0, 20.0), (-50.0, 25.0)),
        ] {
            lay(network, from, to, bare);
        }
        use SignalType::{Entry, Exit, Shunting};
        for (x, z, heading, kind) in [
            (-700.0, 0.0, EAST, Entry),
            (700.0, 0.0, WEST, Entry),
            (370.0, 0.0, EAST, Exit),
            (390.0, -10.0, EAST, Exit),
            (-370.0, 0.0, WEST, Exit),
            (-390.0, -10.0, WEST, Exit),
            // Between the yard and the main track.
            (320.0, 10.0, EAST, Exit),
            (-365.0, 6.0, WEST, Exit),
            (-340.0, 10.0, EAST, Shunting),
            (-200.0, 10.0, WEST, Shunting),
            (-120.0, 15.0, WEST, Shunting),
            (-45.0, 20.0, WEST, Shunting),
            (-45.0, 25.0, WEST, Shunting),
            (200.0, 10.0, EAST, Shunting),
            (125.0, 15.0, EAST, Shunting),
            (120.0, 20.0, EAST, Shunting),
        ] {
            let at = network.find(Vec2::new(x, z), 2.4).expect("there is track");
            let point = network.segments()[&at.segment_id].curve.point_at(at.distance);
            let anchor = network.anchor_at(point, 1.0);
            network.place_signal(&anchor, heading, kind, 0, false);
        }
        let modern = PlatformWish { style: StationStyle::Modern, has_roof: true, width: None };
        scenes::platform(network, (-110.0, 0.0), (110.0, -9.0), -1.0, modern);
        scenes::building(network, (0.0, -26.0), BuildingKind::Town);
        scenes::building(network, (-440.0, 26.0), BuildingKind::SignalBox);
    });
    let open: Vehicle = &trains::OPEN_WAGON;
    let flat: Vehicle = &trains::FLAT_WAGON;
    place(&mut railway, (20.0, -10.0), true, &[&trains::ORCHESTRION, &trains::TRAILER_010]);
    place(&mut railway, (-1000.0, 0.0), true, &[ESO, COACH, COACH, COACH]);
    place(&mut railway, (120.0, 10.0), true, &[flat, flat, open]);
    let wagons = place(&mut railway, (60.0, 15.0), true, &[open; 4]);
    let shunter = place(&mut railway, (0.0, 25.0), false, &[&trains::KOCOUR]);
    place(&mut railway, (60.0, 25.0), false, &[&trains::KOCOUR_REBUILT]);

    let at = |x: f32, z: f32, size: f32| with_rig(move |rig| rig.jump_to(Vec2::new(x, z), Some(size)));
    let has_arrived = move |fleet: &Fleet| fleet.train(shunter).trip().is_none();
    let steps = vec![
        act(move |world| send_to_end(&mut fleet(world), shunter, Vec2::new(-560.0, 10.0))),
        pass(1.0, |_| false),
        at(-40.0, 20.0, 45.0),
        shoot("yard_white"),
        pass(600.0, has_arrived),
        at(-500.0, 10.0, 90.0),
        shoot("yard_headshunt"),
        act(move |world| {
            let mut fleet = fleet(world);
            let target = fleet.plan_coupling(shunter, wagons).destination;
            fleet.send(shunter, &target);
        }),
        pass(600.0, has_arrived),
        at(20.0, 15.0, 90.0),
        shoot("yard_coupled"),
        act(move |world| assert_eq!(fleet(world).train(shunter).cars().len(), 5, "the wagons are coupled")),
    ];
    (railway, steps)
}

/// Shunting to a signal with the hints for it, and the sign it must not pass.
pub fn shunting() -> Play {
    let mut railway = build(|network| {
        let plain = TrackEquipment::default();
        lay(network, (-600.0, 0.0), (600.0, 0.0), plain);
        lay(network, (-100.0, 0.0), (0.0, 10.0), plain);
        signal(network, -300.0, 0.0, SignalType::Entry, 1.0);
        signal(network, -20.0, 0.0, SignalType::Shunting, 1.0);
        signal(network, 150.0, 0.0, SignalType::Exit, 1.0);
    });
    let train = place(&mut railway, (-180.0, 0.0), true, &[&trains::KOCOUR]);
    let told = |text: &'static str| {
        act(move |world| {
            let hint = &world.resource::<Hint>().text;
            assert!(hint.contains(text), "{text:?} is not in {hint:?}");
        })
    };
    let steps = vec![
        zoom(-5),
        look_at(-100.0, 0.0),
        Wait(0.5),
        click_on(train),
        press("SendTrain"),
        Point(Vec2::new(-20.0, 0.0)),
        Wait(0.3),
        told("Posun, "),
        told("se Shiftem pojede jako vlak"),
        shoot("shunting_hint"),
        Hold(KeyCode::ShiftLeft),
        Wait(0.3),
        told("Klepnutím vlak vypravíš"),
        LetGo(KeyCode::ShiftLeft),
        Point(Vec2::new(150.0, 0.0)),
        Wait(0.3),
        told("se Shiftem na posun"),
        Hold(KeyCode::ShiftLeft),
        Wait(0.3),
        told("Posun, "),
        Click(Vec2::new(150.0, 0.0)),
        LetGo(KeyCode::ShiftLeft),
        pass(60.0, move |fleet| fleet.train(train).speed() > 11.0),
        act(move |world| assert!(fleet(world).train(train).trip().is_some_and(|trip| trip.is_shunting))),
        shoot("shunting_under_way"),
        // The tool stays for a further point.
        act(|world| assert_eq!(world.resource::<Tools>().mode(), TrackMode::Destination)),
        pass(200.0, move |fleet| fleet.train(train).trip().is_none()),
        look_at(-250.0, 0.0),
        Wait(0.5),
        Hold(KeyCode::ShiftLeft),
        Point(Vec2::new(-275.0, 0.0)),
        Wait(0.3),
        told("Posun smí jen k označníku"),
        LetGo(KeyCode::ShiftLeft),
        Tap(KeyCode::Escape),
        with_rig(|rig| rig.jump_to(Vec2::new(-250.0, 0.0), Some(12.0))),
        PointAt(Vec3::new(-250.0, 0.8, -2.5)),
        Wait(0.5),
        told("Označník"),
        shoot("shunting_limit_sign"),
    ];
    (railway, steps)
}

/// A locomotive that is told to go past a switch and back onto the other track.
pub fn points() -> Play {
    let mut railway = build(|network| {
        let plain = TrackEquipment::default();
        lay(network, (-600.0, 0.0), (600.0, 0.0), plain);
        lay(network, (-100.0, 0.0), (0.0, 10.0), plain);
        signal(network, -300.0, 0.0, SignalType::Entry, 1.0);
    });
    let train = place(&mut railway, (-40.0, 0.0), true, &[&trains::KOCOUR]);
    let told = |text: &'static str| {
        act(move |world| {
            let hint = &world.resource::<Hint>().text;
            assert!(hint.contains(text), "{text:?} is not in {hint:?}");
        })
    };
    let orders = |count: usize| {
        act(move |world| {
            assert_eq!(fleet(world).train(train).orders().len(), count);
            assert!(fleet(world).train(train).trip().is_some());
        })
    };
    let (past, beside) = (Vec2::new(-108.0, 0.0), Vec2::new(-3.0, 9.8));
    let steps = vec![
        with_clock(0),
        zoom(-3),
        look_at(-65.0, -5.0),
        Wait(0.5),
        click_on(train),
        press("SendTrain"),
        Hold(KeyCode::ShiftLeft),
        Point(past),
        Wait(0.3),
        told("Posun, "),
        Click(past),
        orders(0),
        // Every further click adds a point. Shift only chooses between a train and shunting.
        LetGo(KeyCode::ShiftLeft),
        Point(beside),
        Wait(0.3),
        told("Bod 2, jako vlak, "),
        told("se Shiftem na posun"),
        Hold(KeyCode::ShiftLeft),
        Wait(0.3),
        told("Bod 2, posun, "),
        told("Předtím popojede o "),
        shoot("points_hint"),
        Click(beside),
        orders(1),
        Click(past),
        orders(2),
        LetGo(KeyCode::ShiftLeft),
        Step::RightClick(past),
        act(|world| assert_eq!(world.resource::<Tools>().mode(), TrackMode::Off)),
        Wait(0.3),
        shoot("points_ahead"),
        act(|world| assert_eq!(world.resource::<game::tools::Numbers>().0.len(), 3)),
        with_clock(1),
        pass(200.0, move |fleet| fleet.train(train).orders().len() == 1),
        shoot("points_first_done"),
        pass(200.0, move |fleet| fleet.train(train).trip().is_none()),
        act(|world| assert!(world.resource::<game::tools::Numbers>().0.is_empty())),
        press("SendTrain"),
        Click(Vec2::new(-180.0, 0.0)),
        Click(beside),
        orders(1),
        // The first click after the tool is chosen again forgets the points.
        Tap(KeyCode::Escape),
        press("SendTrain"),
        Click(Vec2::new(-200.0, 0.0)),
        orders(0),
    ];
    (railway, steps)
}

/// Stations: their list, the window of one, its diagram and its ground.
pub fn areas() -> Play {
    let railway = build_scenarios::jihlava(include_str!("../../../../tests/data/jihlava.json"));
    let id = *railway.network().stations().keys().next().expect("Jihlava is there");
    let steps = vec![
        with_rig(|rig| rig.jump_to(Vec2::new(-150.0, 0.0), Some(900.0))),
        Tap(KeyCode::KeyZ),
        Wait(1.0),
        shoot("areas_list"),
        press(&format!("Station{id}")),
        Wait(1.0),
        shoot("areas_window"),
        press("ShowDiagram"),
        Wait(0.5),
        shoot("areas_diagram"),
        press("CloseDiagram"),
        Tap(KeyCode::KeyZ),
        with_rig(|rig| rig.jump_to(Vec2::new(-302.0, -1191.0), Some(40.0))),
        Wait(1.0),
        shoot("areas_border"),
        with_rig(|rig| rig.rotate_quarter(2)),
        Wait(1.0),
        shoot("areas_border_back"),
        press("LookAtSelected"),
        Wait(1.0),
        act(|world| {
            let focus = world.query::<&CameraRig>().single(world).expect("there is a camera").target_focus();
            assert!(focus.distance(Vec2::ZERO) < 300.0, "{focus}");
        }),
        press("StationTrain1"),
        with_rig(|rig| rig.jump_to(Vec2::new(500.0, 500.0), Some(60.0))),
        press("LookAtSelected"),
        act(|world| {
            let place = {
                let fleet = fleet(world);
                fleet.stances_of(fleet.train(1))[0].middle()
            };
            let focus = world.query::<&CameraRig>().single(world).expect("there is a camera").target_focus();
            assert!(focus.distance(place) < 1.0, "{focus} instead of {place}");
        }),
        Wait(0.5),
        shoot("areas_train"),
    ];
    (railway, steps)
}

/// The names of signals on their plates, in windows and hints, and one that the player changes.
pub fn names() -> Play {
    let railway = build_scenarios::jihlava(include_str!("../../../../tests/data/jihlava.json"));
    let mut steps = Vec::new();
    // Whatever way they face, one of the four views shows it.
    for (name, x, z) in [("Se10", 25.0, 114.0), ("S10", 28.0, 6.0), ("S", -302.0, -1191.0)] {
        steps.push(with_rig(move |rig| rig.jump_to(Vec2::new(x, z), Some(9.0))));
        for turn in 0..4 {
            steps.extend([Wait(0.8), shoot(&format!("names_{name}_{turn}")), with_rig(|rig| rig.rotate_quarter(1))]);
        }
    }
    let name_of = |world: &mut World| {
        let Selection::Signal(id) = world.resource::<Tools>().selection() else { panic!("a signal is selected") };
        fleet(world).control().names().signal(id).map(str::to_owned)
    };
    steps.extend([
        with_rig(|rig| rig.jump_to(Vec2::new(25.0, 114.0), Some(30.0))),
        Wait(0.5),
        then(|world| {
            let fleet = fleet(world);
            let network = fleet.network();
            let (id, _) = network.signal_names().iter().find(|(_, name)| *name == "Se10").expect("it is there");
            let signal = network.signals()[id];
            vec![Click(network.nodes()[&signal.node_id].position)]
        }),
        shoot("names_window"),
        act(move |world| assert_eq!(name_of(world).as_deref(), Some("Se10"))),
        press("SignalName"),
        Step::TapWith(KeyCode::ControlLeft, KeyCode::KeyA),
        Step::Write("Se99".into()),
        Tap(KeyCode::Enter),
        Wait(0.3),
        act(move |world| assert_eq!(name_of(world).as_deref(), Some("Se99"))),
        shoot("names_changed"),
        press("SignalName"),
        Step::TapWith(KeyCode::ControlLeft, KeyCode::KeyA),
        Tap(KeyCode::Backspace),
        Tap(KeyCode::Enter),
        Wait(0.3),
        act(move |world| {
            let name = name_of(world).expect("it has the one by its place");
            assert!(name.starts_with("Se") && name != "Se99", "{name}");
        }),
        shoot("names_by_place"),
    ]);
    (railway, steps)
}

/// Trains without power, and one called on into a station that is taken.
pub fn electric() -> Play {
    let mut railway = build(|network| {
        let wire = TrackEquipment::wired;
        for z in [0.0, 5.0, 60.0, 65.0, 70.0] {
            lay(network, (-1000.0, z), (-50.0, z), wire(Catenary::Dc3kV));
            lay(network, (-50.0, z), (50.0, z), wire(Catenary::Neutral));
            lay(network, (50.0, z), (1000.0, z), wire(Catenary::Ac25kV));
        }
        lay(network, (-300.0, 5.0), (-150.0, 30.0), wire(Catenary::None));
        lay(network, (-300.0, 0.0), (-150.0, -25.0), wire(Catenary::None));
        lay(network, (-150.0, -25.0), (0.0, -25.0), wire(Catenary::Dc3kV));
        lay(network, (-400.0, 130.0), (300.0, 130.0), wire(Catenary::None));
        signal(network, -60.0, 130.0, SignalType::Entry, 1.0);
    });
    place(&mut railway, (80.0, 130.0), true, &[COACH, COACH]);
    let called = place(&mut railway, (-110.0, 130.0), true, &[&trains::BREJLOVEC_CESKE_DRAHY]);
    send_to_end(&mut railway.fleet, called, Vec2::new(300.0, 130.0));
    let is_called_on = |fleet: &Fleet| {
        let network = fleet.network();
        network.signals().values().any(|signal| fleet.control().is_calling_on(signal))
    };
    let steps = vec![
        zoom(-7),
        look_at(-60.0, 130.0),
        pass(60.0, move |fleet| fleet.train(called).trip().is_some_and(|trip| trip.may_call_on())),
        Wait(0.8),
        click_on(called),
        shoot("electric_waiting"),
        press("CallOnTrain"),
        pass(60.0, is_called_on),
        act(move |world| assert!(is_called_on(&fleet(world)), "the train is called on")),
        shoot("electric_called"),
    ];
    (railway, steps)
}

/// Trains that cannot go, from near and far.
pub fn power() -> Play {
    let wired = TrackEquipment::wired(Catenary::Dc3kV);
    let mut railway = build(|network| {
        lay(network, (-400.0, 0.0), (400.0, 0.0), wired);
        lay(network, (-150.0, 12.0), (150.0, 12.0), wired);
        lay(network, (-150.0, 12.0), (-260.0, 0.0), wired);
        lay(network, (150.0, 12.0), (260.0, 0.0), wired);
        signal(network, 40.0, 0.0, SignalType::Exit, 1.0);
        lay(network, (-150.0, -24.0), (150.0, -24.0), TrackEquipment::default());
        lay(network, (-150.0, -36.0), (150.0, -36.0), TrackEquipment::wired(Catenary::Ac25kV));
    });
    place(&mut railway, (-60.0, 0.0), true, &[ESO_YELLOW, COACH, COACH, COACH]);
    place(&mut railway, (10.0, 12.0), true, &[COACH, COACH]);
    place(&mut railway, (80.0, 12.0), false, &[&trains::BREJLOVEC_CESKE_DRAHY]);
    place(&mut railway, (200.0, 0.0), true, &[ESO_BLUE]);
    place(&mut railway, (-10.0, -24.0), true, &[ESO, COACH, COACH]);
    place(&mut railway, (60.0, -24.0), true, &[&trains::BREJLOVEC_WHITE_CABS]);
    place(&mut railway, (20.0, -36.0), true, &[&trains::PERSHING_GREEN]);
    place(&mut railway, (50.0, -36.0), true, &[ESO_BLUE]);
    let steps =
        vec![look_at(15.0, -20.0), Wait(0.6), shoot("ui_no_power"), zoom(12), Wait(0.8), shoot("ui_no_power_far")];
    (railway, steps)
}

/// Out of every cab, forwards and backwards.
pub fn cabs() -> Play {
    use trains::{
        KOCOUR, KOCOUR_REBUILT, OPEN_WAGON, ORCHESTRION, REGIONOVA_TRIO, TRAILER_010, VECTRON, ZEHLICKA_111,
        ZEHLICKA_210,
    };
    let mut railway = build(|network| {
        for z in [0.0, 120.0, 180.0, 240.0] {
            lay(network, (-150.0, z), (150.0, z), TrackEquipment::default());
        }
        for (z, wire) in [(60.0, Catenary::Dc3kV), (300.0, Catenary::Dc3kV), (360.0, Catenary::Ac25kV)] {
            lay(network, (-150.0, z), (150.0, z), TrackEquipment::wired(wire));
        }
    });
    let mut put = |x: f32, z: f32, vehicles: &[Vehicle]| place(&mut railway, (x, z), true, vehicles);
    let backwards = [("742", put(-80.0, 0.0, &[&KOCOUR])), ("7427", put(0.0, 0.0, &[&KOCOUR_REBUILT]))];
    let forwards = [
        ("shunter_cab_742", put(-60.0, 120.0, &[&KOCOUR, &trains::FLAT_WAGON, &OPEN_WAGON])),
        ("shunter_cab_7427", put(40.0, 120.0, &[&KOCOUR_REBUILT, &OPEN_WAGON, &trains::FLAT_WAGON])),
        ("shunter_cab_111", put(40.0, 60.0, &[&ZEHLICKA_111, &OPEN_WAGON, &OPEN_WAGON])),
        ("railcar_cab_810", put(0.0, 180.0, &[&ORCHESTRION, &TRAILER_010])),
        ("railcar_cab_trio", put(70.0, 240.0, &REGIONOVA_TRIO.unit())),
        ("express_cab", put(0.0, 300.0, &[&VECTRON, &trains::BMPZ, &trains::BMPZ, &trains::BMPZ])),
    ];
    let electric = put(0.0, 360.0, &[&ZEHLICKA_210]);
    let mut steps = vec![film(move |_| forwards[0].1), Wait(3.0)];
    for (name, train) in forwards {
        steps.extend([film(move |_| train), Tap(digit(2)), Wait(0.5), shoot(name)]);
    }
    for (name, train) in backwards.into_iter().chain([("210", electric)]) {
        steps.extend([
            act(move |world| {
                let mut fleet = fleet(world);
                let z = fleet.stances_of(fleet.train(train))[0].middle().y;
                send_to_end(&mut fleet, train, Vec2::new(-150.0, z));
                fleet.advance(0.1);
            }),
            film(move |_| train),
            Tap(digit(2)),
            shoot(&format!("shunter_cab_rear_{name}")),
        ]);
    }
    (railway, steps)
}

/// The main station of Jihlava when its trains have gone where they were going.
/// A yard with loaded and empty wagons on painted ground.
pub fn freight() -> Play {
    let railway = freight_yard();
    let steps = vec![
        zoom(-4),
        look_at(8.0, 4.0),
        Wait(1.0),
        shoot("freight"),
        zoom(-4),
        look_at(16.0, 0.0),
        Wait(1.0),
        shoot("freight_near"),
        zoom(10),
        look_at(0.0, 20.0),
        press("MenuLand/ItemGround"),
        press("GroundReach2"),
        Point(Vec2::new(60.0, 60.0)),
        Wait(1.0),
        shoot("painting"),
    ];
    (railway, steps)
}

fn freight_yard() -> Railway {
    let mut railway = build(|network| {
        for z in [0.0, 5.0, 10.0] {
            lay(network, (-150.0, z), (150.0, z), TrackEquipment::default());
        }
        let map = *network.map();
        network.paint_ground(&map.tiles_within(Vec2::new(0.0, 22.0), 25.0), GroundType::Dirt, false);
        network.paint_ground(&map.tiles_within(Vec2::new(40.0, 26.0), 10.0), GroundType::Rock, false);
    });
    let wagons: [Vehicle; 4] = [&trains::OPEN_WAGON, &trains::OPEN_WAGON, &trains::FLAT_WAGON, &trains::FLAT_WAGON];
    let loaded = place(&mut railway, (0.0, 0.0), true, &[&[&trains::KOCOUR as Vehicle], &wagons[..]].concat());
    railway.fleet.set_loaded(loaded, None, true).expect("it stands");
    place(&mut railway, (0.0, 10.0), true, &wagons);
    railway
}

/// Everything has to fit even in the smallest window.
pub fn small() -> Play {
    let mut railway = freight_yard();
    for _ in 0..40 {
        railway.fleet.add_timetable();
    }
    let train = *railway.fleet.trains().keys().next().expect("there is one");
    let mut steps = vec![Wait(0.5)];
    for menu in ["MenuGame", "MenuEdit", "MenuTracks", "MenuTraffic", "MenuTrains", "MenuLand", "MenuView"] {
        steps.extend([press(menu), shoot(menu), Tap(KeyCode::Escape)]);
    }
    steps.extend([press("MenuTrains/ItemTrain"), press("Family1"), press("Kind1_1"), shoot("planner")]);
    steps.extend([press("MenuTrains/ShowRoster"), Wait(0.3), shoot("planner_and_roster"), press("CloseRoster")]);
    steps.extend([press("MenuTraffic/ItemSignal"), shoot("signal"), Tap(KeyCode::Escape)]);
    steps.extend([click_on(train), Wait(0.3), shoot("train"), press("ChooseTimetable"), Wait(0.3), shoot("picker")]);
    (railway, steps)
}

pub fn jihlava() -> Play {
    let railway = scenes::jihlava();
    let going: Vec<i32> = railway.fleet.trains().values().filter(|t| t.trip().is_some()).map(|t| t.id()).collect();
    let steps = vec![
        pass(600.0, move |fleet| going.iter().all(|id| fleet.train(*id).trip().is_none())),
        with_rig(|rig| rig.jump_to(Vec2::new(-20.0, -90.0), Some(110.0))),
        Wait(1.0),
        shoot("jihlava_arrived"),
    ];
    (railway, steps)
}

/// Sends a train to where the track ends.
fn send_to_end(fleet: &mut Fleet, train: i32, end: Vec2) {
    let node = fleet.network().anchor_at(end, 1.0).node_id.expect("the track ends there");
    let plan = fleet.send(train, &Destination::joint(node));
    assert!(plan.problem.is_none(), "{:?}", plan.problem);
}

/// The scenarios that come with the game, from above and from near.
pub fn scenarios() -> Play {
    let (railway, _) = game::scenarios::SCENARIOS[0].begin();
    let mut steps = Vec::new();
    let views = [
        (1, vec![("far", 0.0, 0.0, 3000.0), ("town", -640.0, 600.0, 260.0), ("halt", -1676.0, -119.0, 150.0)]),
        (
            2,
            vec![
                ("far", 0.0, 0.0, 5200.0),
                ("main", -690.0, -930.0, 420.0),
                ("throat", -520.0, -1110.0, 160.0),
                ("lower", -440.0, 0.0, 420.0),
                ("north", 1070.0, -2500.0, 400.0),
                ("south", -1070.0, 1620.0, 400.0),
            ],
        ),
    ];
    for (i, places) in views {
        steps.push(act(move |world| {
            let (railway, _) = game::scenarios::SCENARIOS[i].begin();
            world.insert_resource(railway);
        }));
        for (name, x, z, size) in places {
            steps.extend([
                act(move |world| {
                    let view = SavedView { focus: Vec2::new(x, z), size };
                    let map = *world.resource::<Railway>().map();
                    world
                        .query::<&mut CameraRig>()
                        .single_mut(world)
                        .expect("there is a camera")
                        .enter(&map, Some(view));
                }),
                Wait(2.0),
                shoot(&format!("{i}_{name}")),
            ]);
        }
        steps.extend([Tap(KeyCode::KeyZ), Wait(0.5), shoot(&format!("{i}_stations")), Tap(KeyCode::KeyZ)]);
        if i == 1 {
            // Its trains run by timetables.
            steps.extend([press("MenuTrains/OpenTimetables"), Wait(0.5), shoot("1_timetables")]);
            steps.extend([pass(14.0 * 60.0, |_| false), press("Timetable1")]);
            steps.push(act(|world| {
                let stations = fleet(world).network().stations().clone();
                let main = stations.values().find(|station| station.name == "Jihlava").expect("it is there").id;
                world.resource_mut::<game::tools::Wishes>().0.push(game::tools::Wish::ShowStation(main));
            }));
            steps.extend([Wait(2.0), shoot("1_departures"), Tap(KeyCode::Escape), Tap(KeyCode::Escape)]);
        }
    }
    (railway, steps)
}
