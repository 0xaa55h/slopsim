//! Scenes with trains, one demo of the C# version after the other.

use super::scenes::{Scene, View, above, build, building, film, flat, lay, place, platform, zoomed};
use game::railway::Railway;
use game::signals::electric_signs::place_of;
use glam::Vec3;
use sim::math::vec2;
use sim::signals::electric_signs;
use sim::signals::{ElectricSignKind, SignalType};
use sim::stations::{BuildingKind, PlatformWish, StationStyle};
use sim::tracks::overhead;
use sim::tracks::{Catenary, TrackAnchor, TrackCurve, TrackEquipment, TrackNetwork};
use sim::trains::{self, Destination, Vehicle};
use std::f32::consts::PI;

const ESO: Vehicle = &trains::ESO_CESKE_DRAHY;
const ESO_BLUE: Vehicle = &trains::ESO_ORIGINAL;
const ESO_YELLOW: Vehicle = &trains::ESO_REGIOJET;
const COACH: Vehicle = &trains::BPEE;
const COMFORT: Vehicle = &trains::BMPZ;
const OPEN: Vehicle = &trains::OPEN_WAGON;
const FLAT: Vehicle = &trains::FLAT_WAGON;

pub fn all() -> Vec<Scene> {
    vec![
        scene(
            || locomotives(false),
            vec![
                above("loco_default", 0.0, 0.0, zoomed(0), 0),
                above("loco_curve", -52.0, 34.0, 15.0, 0),
                film("loco_front", [16.0, 4.5, 16.0], [2.0, 2.4, 4.0], 35.0),
                film("loco_side", [-2.0, 3.2, 32.0], [-2.0, 2.6, 6.0], 35.0),
                film("loco_blue", [17.0, 6.0, -14.0], [1.5, 2.6, 0.0], 35.0),
                film("loco_regiojet", [38.0, 5.0, 20.0], [24.0, 2.4, 5.0], 35.0),
            ],
        ),
        scene(
            || locomotives(true),
            vec![
                film("754_front", [16.5, 2.6, 64.5], [2.0, 2.3, 60.0], 35.0),
                film("754_rear", [-15.0, 3.0, 65.0], [-2.0, 2.3, 60.0], 35.0),
                film("754_white", [43.0, 3.4, 66.0], [26.0, 2.4, 60.0], 35.0),
                film("754_above", [12.0, 10.0, 70.0], [0.0, 2.6, 60.0], 35.0),
                film("754_bogie", [6.0, 1.6, 66.0], [4.5, 1.6, 60.0], 35.0),
                flat("754_right", [0.0, 2.4, 60.0], 12.0, 17.0),
                flat("754_left", [0.0, 2.4, 60.0], -12.0, 17.0),
                flat("754_white_right", [25.0, 2.4, 60.0], 12.0, 17.0),
                flat("754_white_left", [25.0, 2.4, 60.0], -12.0, 17.0),
                film("163_front", [17.0, 3.2, 97.0], [2.0, 2.4, 90.0], 35.0),
                film("163_left", [-16.0, 3.4, 81.0], [-1.0, 2.4, 90.0], 35.0),
                film("163_cd", [43.0, 3.4, 97.0], [26.0, 2.4, 90.0], 35.0),
                film("163_wrong_wire", [48.0, 8.0, 126.0], [14.0, 3.0, 110.0], 35.0),
                film("coach_end", [-45.5, 2.2, -35.2], [-38.0, 2.5, -40.0], 35.0),
                film("coach_door", [-34.5, 2.6, -45.0], [-37.5, 2.2, -40.0], 35.0),
                film("coach_joint", [-14.0, 3.2, -32.0], [-16.0, 2.3, -40.0], 35.0),
                film("coach_train", [62.0, 7.0, -20.0], [28.0, 1.5, -40.0], 35.0),
                film("coach_bogie", [-33.0, 1.6, -34.0], [-36.0, 1.4, -40.0], 35.0),
                film("coach_above", [-60.0, 16.0, -22.0], [-20.0, 1.5, -42.0], 35.0),
                film("coach_bend", [-20.0, 14.0, -50.0], [-45.0, 1.5, -74.0], 35.0),
                flat("coach_right", [-3.4, 2.6, -40.0], 9.0, 25.5),
                flat("coach_left", [-3.4, 2.6, -40.0], -9.0, 25.5),
            ],
        ),
        scene(
            || {
                let mut railway = straight(&[(6.0, false)]);
                place(&mut railway, (22.0, 6.0), true, &[ESO_YELLOW]);
                railway
            },
            vec![flat("loco_right", [22.0, 3.1, 0.0], 60.0, 16.4), flat("loco_left", [22.0, 3.1, 0.0], -60.0, 16.4)],
        ),
        scene(
            express,
            vec![
                film("express_front", [21.0, 3.6, 7.5], [5.5, 2.2, 0.0], 35.0),
                film("express_head_on", [21.0, 2.2, 0.6], [8.0, 2.2, 0.0], 35.0),
                film("express_white_end", [-19.0, 3.4, 7.5], [-5.5, 2.2, 0.0], 35.0),
                film("express_above", [9.0, 11.0, 13.0], [0.0, 2.6, 0.0], 35.0),
                film("express_bogie", [6.0, 1.4, 6.0], [5.0, 1.2, 0.0], 35.0),
                film("express_corner", [12.4, 2.6, 4.2], [8.4, 2.3, 0.6], 35.0),
                film("express_train", [72.0, 6.0, 76.0], [34.0, 1.8, 60.0], 35.0),
                film("express_joint", [6.0, 3.0, 68.0], [3.8, 2.2, 60.0], 35.0),
                film("express_coach_end", [-58.0, 3.0, 65.0], [-48.0, 2.3, 60.0], 35.0),
                film("express_door", [5.5, 2.6, 65.5], [7.0, 2.0, 60.0], 35.0),
                film("express_coupled", [34.0, 3.0, 70.0], [30.0, 2.2, 60.0], 35.0),
                film("express_bend", [-28.0, 9.0, 112.0], [-55.0, 1.5, 134.0], 35.0),
                flat("express_loco_right", [0.0, 2.5, 0.0], 9.0, 19.4),
                flat("express_loco_left", [0.0, 2.5, 0.0], -9.0, 19.4),
                flat("express_coach_right", [17.1, 2.5, 60.0], 9.0, 27.0),
                flat("express_coach_left", [17.1, 2.5, 60.0], -9.0, 27.0),
            ],
        ),
        scene(
            freight,
            vec![
                above("freight_game", 0.0, 0.0, zoomed(0), 0),
                film("freight_cities", [-38.0, 3.6, 11.0], [-57.0, 2.0, 0.0], 35.0),
                film("freight_cities_cab", [-47.6, 2.8, 5.0], [-51.6, 2.3, 0.6], 35.0),
                film("freight_db", [1.0, 2.6, 9.0], [-17.0, 2.0, 0.0], 35.0),
                film("freight_db_head", [-3.0, 2.4, 1.5], [-11.0, 2.1, 0.0], 35.0),
                film("freight_open", [9.0, 3.0, 14.0], [19.0, 1.8, 0.0], 35.0),
                film("freight_open_above", [30.0, 9.0, 10.0], [20.5, 1.8, 0.0], 35.0),
                film("freight_open_end", [32.0, 2.6, 4.0], [26.5, 1.9, 0.0], 35.0),
                film("freight_flat", [70.0, 3.4, 13.0], [60.0, 1.0, 0.0], 35.0),
                film("freight_flat_left", [51.0, 2.6, 7.0], [55.0, 1.2, 0.0], 35.0),
                film("freight_train", [56.0, 7.0, 78.0], [8.0, 1.5, 60.0], 35.0),
                film("freight_coupled", [20.0, 3.0, 68.0], [15.0, 1.6, 60.0], 35.0),
                flat("freight_cities_right", [-60.0, 2.3, 0.0], 9.0, 19.4),
                flat("freight_cities_left", [-60.0, 2.3, 0.0], -9.0, 19.4),
                flat("freight_db_right", [-20.0, 2.3, 0.0], 9.0, 19.4),
                flat("freight_db_left", [-20.0, 2.3, 0.0], -9.0, 19.4),
                flat("freight_open_right", [20.0, 2.3, 0.0], 9.0, 15.0),
                flat("freight_open_left", [20.0, 2.3, 0.0], -9.0, 15.0),
                flat("freight_flat_right", [60.0, 2.3, 0.0], 9.0, 15.0),
                // It took the place of the one from the film.
                flat("freight_flat_left", [60.0, 2.3, 0.0], -9.0, 15.0),
            ],
        ),
        scene(
            newcomers,
            vec![
                film("newcomer_383", [-38.0, 3.6, 11.0], [-57.0, 2.0, 0.0], 35.0),
                film("newcomer_383_end", [-44.0, 2.6, 2.5], [-51.5, 2.1, 0.0], 35.0),
                film("newcomer_388", [2.0, 3.6, 11.0], [-17.0, 2.0, 0.0], 35.0),
                film("newcomer_388_end", [-4.0, 2.6, 2.5], [-11.5, 2.2, 0.0], 35.0),
                film("newcomer_388_cab", [-10.0, 3.0, 7.5], [-12.6, 2.2, 0.8], 35.0),
                film("newcomer_388_above", [-10.0, 12.0, 12.0], [-20.0, 2.6, 0.0], 35.0),
                film("newcomer_388_regiojet", [42.0, 3.6, 11.0], [23.0, 2.0, 0.0], 35.0),
                film("newcomer_388_regiojet_rear", [4.0, 3.4, 9.0], [15.0, 2.2, 0.0], 35.0),
                film("newcomer_train", [54.0, 6.0, 78.0], [12.0, 1.5, 60.0], 35.0),
                flat("newcomer_383_right", [-60.0, 2.3, 0.0], 9.0, 19.4),
                flat("newcomer_383_left", [-60.0, 2.3, 0.0], -9.0, 19.4),
                flat("newcomer_388_right", [-20.0, 2.3, 0.0], 9.0, 19.4),
                flat("newcomer_388_left", [-20.0, 2.3, 0.0], -9.0, 19.4),
                flat("newcomer_388_regiojet_right", [20.0, 2.3, 0.0], 9.0, 19.4),
                flat("newcomer_388_regiojet_left", [20.0, 2.3, 0.0], -9.0, 19.4),
            ],
        ),
        scene(
            coaches,
            vec![
                film("coach_regiojet", [-92.0, 3.4, 11.0], [-113.0, 2.2, 0.0], 35.0),
                film("coach_first", [-60.0, 3.4, 11.0], [-81.0, 2.2, 0.0], 35.0),
                film("coach_bicycles", [-28.0, 3.4, 11.0], [-49.0, 2.2, 0.0], 35.0),
                film("coach_green", [4.0, 3.4, 11.0], [-17.0, 2.2, 0.0], 35.0),
                film("coach_control", [44.0, 3.0, 8.0], [30.0, 2.2, 0.0], 35.0),
                film("coach_control_front", [40.5, 2.6, 2.8], [32.0, 2.3, 0.0], 35.0),
                film("coach_control_high", [42.0, 7.0, 7.0], [29.0, 2.6, 0.0], 35.0),
                film("coach_control_rear", [-2.0, 3.6, 9.0], [13.0, 2.2, 0.0], 35.0),
                film("coach_jet", [82.0, 7.0, 76.0], [36.0, 2.0, 60.0], 35.0),
                film("coach_train", [-14.0, 6.0, 74.0], [-58.0, 2.0, 60.0], 35.0),
                flat("coach_regiojet_right", [-110.0, 2.3, 0.0], 9.0, 27.0),
                flat("coach_regiojet_left", [-110.0, 2.3, 0.0], -9.0, 27.0),
                flat("coach_first_right", [-78.0, 2.3, 0.0], 9.0, 27.0),
                flat("coach_bicycles_right", [-46.0, 2.3, 0.0], 9.0, 27.0),
                flat("coach_green_right", [-14.0, 2.3, 0.0], 9.0, 27.0),
                flat("coach_control_right", [20.0, 2.3, 0.0], 9.0, 27.6),
                flat("coach_control_left", [20.0, 2.3, 0.0], -9.0, 27.6),
                flat("coach_control_cab", [29.5, 2.3, 0.0], 9.0, 9.0),
                flat("coach_old_right", [54.0, 2.3, 0.0], 9.0, 27.0),
            ],
        ),
        scene(
            goods,
            vec![
                film("goods_covered", [-32.0, 3.6, 12.0], [-54.0, 2.0, 0.0], 35.0),
                film("goods_covered_end", [-43.0, 3.2, 5.0], [-49.0, 2.4, 0.0], 35.0),
                film("goods_covered_above", [-46.0, 11.0, 12.0], [-59.0, 2.4, 0.0], 35.0),
                film("goods_container", [0.0, 5.0, 12.0], [-17.0, 1.4, 0.0], 35.0),
                film("goods_containers", [40.0, 4.6, 12.0], [22.0, 2.0, 0.0], 35.0),
                film("goods_containers_rear", [4.0, 4.0, 9.0], [14.0, 2.2, 0.0], 35.0),
                film("goods_tank", [80.0, 3.8, 11.0], [63.0, 2.2, 0.0], 35.0),
                film("goods_tank_rear", [46.0, 4.6, 7.0], [54.5, 2.4, 0.0], 35.0),
                film("goods_train", [62.0, 7.0, 80.0], [10.0, 1.5, 60.0], 35.0),
                flat("goods_covered_right", [-60.0, 2.3, 0.0], 9.0, 23.8),
                flat("goods_covered_left", [-60.0, 2.3, 0.0], -9.0, 23.8),
                flat("goods_container_right", [-20.0, 2.3, 0.0], 9.0, 20.0),
                flat("goods_containers_right", [20.0, 2.3, 0.0], 9.0, 20.0),
                flat("goods_containers_left", [20.0, 2.3, 0.0], -9.0, 20.0),
                flat("goods_tank_right", [60.0, 2.3, 0.0], 9.0, 17.0),
                flat("goods_tank_left", [60.0, 2.3, 0.0], -9.0, 17.0),
            ],
        ),
        scene(
            railcars,
            vec![
                above("railcar_game", 0.0, 0.0, zoomed(0), 0),
                film("railcar_810", [-64.0, 3.2, 8.5], [-78.5, 2.0, 0.0], 35.0),
                film("railcar_810_end", [-68.0, 2.9, 3.0], [-73.5, 1.9, 0.0], 35.0),
                film("railcar_810_above", [-72.0, 9.0, 9.0], [-79.0, 2.4, 0.0], 35.0),
                film("railcar_trio", [105.0, 3.8, 11.0], [80.0, 2.0, 0.0], 35.0),
                film("railcar_trio_end", [97.5, 3.0, 3.2], [91.2, 2.0, 0.0], 35.0),
                film("railcar_trio_joint", [80.0, 3.4, 9.0], [73.0, 2.0, 0.0], 35.0),
                film("railcar_unit", [29.0, 3.6, 10.0], [8.0, 2.0, 0.0], 35.0),
                film("railcar_unit_rear", [-20.0, 3.4, 9.0], [-5.0, 2.0, 0.0], 35.0),
                film("railcar_010", [-52.0, 3.2, 8.0], [-41.0, 2.0, 0.0], 35.0),
                film("railcar_train", [22.0, 4.0, 70.0], [3.0, 1.8, 60.0], 35.0),
                flat("railcar_810_from_right", [-80.0, 2.3, 0.0], 9.0, 14.4),
                flat("railcar_810_from_left", [-80.0, 2.3, 0.0], -9.0, 14.4),
                flat("railcar_010_from_right", [-40.0, 2.3, 0.0], 9.0, 14.4),
                flat("railcar_010_from_left", [-40.0, 2.3, 0.0], -9.0, 14.4),
                flat("railcar_unit_from_right", [5.0, 2.3, 0.0], 9.0, 29.0),
                flat("railcar_unit_from_left", [5.0, 2.3, 0.0], -9.0, 29.0),
                flat("railcar_trio_from_right", [70.0, 2.3, 0.0], 9.0, 43.0),
                flat("railcar_trio_from_left", [70.0, 2.3, 0.0], -9.0, 43.0),
            ],
        ),
        scene(
            shunters,
            vec![
                above("shunter_game", 0.0, 0.0, zoomed(0), 0),
                film("shunter_742", [-64.0, 3.4, 11.0], [-79.5, 2.0, 0.0], 35.0),
                film("shunter_742_end", [-67.5, 3.2, 3.5], [-74.0, 2.2, 0.0], 35.0),
                film("shunter_742_above", [-72.0, 11.0, 9.0], [-79.0, 2.6, 0.0], 35.0),
                film("shunter_7427", [-58.0, 3.6, 13.0], [-41.0, 2.0, 0.0], 35.0),
                film("shunter_7427_front", [-26.0, 3.6, 9.0], [-39.0, 2.2, 0.0], 35.0),
                film("shunter_7427_cab", [-43.0, 4.6, 5.5], [-37.5, 3.2, 0.5], 35.0),
                film("shunter_210", [16.0, 3.6, 11.0], [0.5, 2.0, 0.0], 35.0),
                film("shunter_210_end", [12.0, 3.0, 3.5], [6.0, 2.0, 0.0], 35.0),
                film("shunter_210_cab", [5.0, 5.4, 6.0], [0.0, 3.2, 0.0], 35.0),
                film("shunter_210_red", [24.0, 3.4, 11.0], [39.0, 2.0, 0.0], 35.0),
                film("shunter_111", [62.0, 5.0, 72.0], [50.0, 2.0, 60.0], 35.0),
                film("shunter_train", [-30.0, 5.0, 134.0], [-52.0, 1.6, 120.0], 35.0),
                flat("shunter_742_from_right", [-80.0, 2.3, 0.0], 9.0, 14.0),
                flat("shunter_742_from_left", [-80.0, 2.3, 0.0], -9.0, 14.0),
                flat("shunter_7427_from_right", [-40.0, 2.3, 0.0], 9.0, 14.0),
                flat("shunter_7427_from_left", [-40.0, 2.3, 0.0], -9.0, 14.0),
                flat("shunter_210_from_right", [0.0, 2.3, 0.0], 9.0, 14.8),
                flat("shunter_210_from_left", [0.0, 2.3, 0.0], -9.0, 14.8),
                flat("shunter_210_red_from_right", [40.0, 2.3, 0.0], 9.0, 14.8),
                flat("shunter_210_red_from_left", [40.0, 2.3, 0.0], -9.0, 14.8),
            ],
        ),
        scene(yard, vec![above("yard_start", -60.0, 10.0, 150.0, 0), above("yard_whole", 0.0, 5.0, 520.0, 0)]),
        scene(|| electric(-1000.0), {
            let mut views = vec![
                above("electric_rig", -45.0, 0.0, zoomed(-7), 0),
                film("electric_lower", [-59.0, 5.2, 1.0], [-51.0, 6.6, 0.0], 50.0),
                film("electric_raise", [41.0, 5.2, 1.0], [49.0, 6.6, 0.0], 50.0),
                film("electric_gantry", [33.0, 5.0, 65.0], [49.0, 7.0, 65.0], 50.0),
                film("electric_side", [-50.0, 6.2, 7.0], [-50.0, 6.6, 0.0], 50.0),
                film("electric_wire_end", [-165.0, 3.0, -22.0], [-150.0, 6.0, -25.0], 50.0),
            ];
            views.extend(electric_sign_views());
            views
        }),
        scene(|| electric(0.0), vec![film("electric_coasting", [10.0, 5.0, -14.0], [-6.0, 3.0, 0.0], 50.0)]),
        scene(|| electric(90.0), vec![film("electric_fed_again", [100.0, 5.0, -14.0], [78.0, 3.0, 0.0], 50.0)]),
    ]
}

fn scene(railway: fn() -> Railway, views: Vec<(&'static str, View)>) -> Scene {
    Scene { railway, props: |_| Vec::new(), views }
}

fn wired() -> TrackEquipment {
    TrackEquipment::wired(Catenary::Dc3kV)
}

/// A single curve that is joined to nothing.
fn lay_alone(network: &mut TrackNetwork, from: (f32, f32), length: f32, curvature: f32, equipment: TrackEquipment) {
    let curve = TrackCurve::new(from.into(), 0.0, length, curvature);
    let (start, end) = (TrackAnchor::free(curve.start), TrackAnchor::free(curve.end()));
    network.build(start, end, vec![curve], equipment);
}

/// Straight tracks, 300 m long, some of them with a wire.
fn straight(tracks: &[(f32, bool)]) -> Railway {
    build(|network| {
        for (z, is_wired) in tracks {
            lay_alone(network, (-150.0, *z), 300.0, 0.0, if *is_wired { wired() } else { TrackEquipment::default() });
        }
    })
}

/// Classes 362, 163 and 754, and trains with old coaches.
fn locomotives(has_all: bool) -> Railway {
    let bare = TrackEquipment::default();
    let mut railway = build(|network| {
        lay_alone(network, (-80.0, 0.0), 160.0, 0.0, wired());
        lay_alone(network, (-80.0, 6.0), 160.0, 0.0, bare);
        lay_alone(network, (-80.0, 30.0), 160.0, 1.0 / 190.0, wired());
        lay_alone(network, (-80.0, -40.0), 160.0, 0.0, wired());
        lay_alone(network, (-80.0, -70.0), 160.0, -1.0 / 190.0, wired());
        if has_all {
            lay_alone(network, (-80.0, 60.0), 160.0, 0.0, bare);
            lay_alone(network, (-80.0, 90.0), 160.0, 0.0, wired());
            lay_alone(network, (-80.0, 110.0), 160.0, 0.0, TrackEquipment::wired(Catenary::Ac25kV));
        }
    });
    place(&mut railway, (0.0, 0.0), true, &[ESO_BLUE]);
    place(&mut railway, (-2.0, 6.0), true, &[ESO]);
    place(&mut railway, (-20.0, 0.0), false, &[ESO]);
    place(&mut railway, (-55.0, 31.5), true, &[ESO_BLUE]);
    place(&mut railway, (22.0, 6.0), true, &[ESO_YELLOW]);
    place(&mut railway, (22.0, 0.0), false, &[ESO_YELLOW]);
    if has_all {
        place(&mut railway, (0.0, 60.0), true, &[&trains::BREJLOVEC_CESKE_DRAHY]);
        place(&mut railway, (25.0, 60.0), true, &[&trains::BREJLOVEC_WHITE_CABS]);
        place(&mut railway, (0.0, 90.0), true, &[&trains::PERSHING_GREEN]);
        place(&mut railway, (25.0, 90.0), true, &[&trains::PERSHING_CESKE_DRAHY]);
        place(&mut railway, (0.0, 110.0), true, &[&trains::PERSHING_GREEN]);
        place(&mut railway, (25.0, 110.0), true, &[ESO_BLUE]);
        place(&mut railway, (5.0, -40.0), true, &[ESO, COACH, COACH, COACH]);
        place(&mut railway, (-40.0, -74.2), true, &[ESO, COACH, COACH]);
    }
    railway
}

fn express() -> Railway {
    let vectron = &trains::VECTRON;
    let mut railway = build(|network| {
        // Without a wire nothing stands before the camera.
        lay_alone(network, (-150.0, 0.0), 300.0, 0.0, TrackEquipment::default());
        lay_alone(network, (-150.0, 60.0), 300.0, 0.0, wired());
        lay_alone(network, (-150.0, 120.0), 160.0, 1.0 / 190.0, wired());
    });
    place(&mut railway, (0.0, 0.0), true, &[vectron]);
    place(&mut railway, (0.0, 60.0), true, &[vectron, COMFORT, COMFORT, COMFORT]);
    place(&mut railway, (-65.0, 139.0), true, &[vectron, COMFORT, COMFORT]);
    railway
}

fn freight() -> Railway {
    let red = &trains::VECTRON_DB;
    let mut railway = straight(&[(0.0, false), (60.0, true)]);
    for (x, vehicle) in [(-60.0, &trains::VECTRON_CITIES), (-20.0, red), (20.0, OPEN), (60.0, FLAT)] {
        place(&mut railway, (x, 0.0), true, &[vehicle]);
    }
    place(&mut railway, (0.0, 60.0), true, &[red, OPEN, OPEN, FLAT, FLAT, OPEN]);
    railway
}

/// Class 388, and the Vectron of ČD Cargo.
fn newcomers() -> Railway {
    let traxx = &trains::TRAXX_CARGO;
    let mut railway = straight(&[(0.0, false), (60.0, true)]);
    for (x, vehicle) in [(-60.0, &trains::VECTRON_CARGO), (-20.0, traxx), (20.0, &trains::TRAXX_REGIOJET)] {
        place(&mut railway, (x, 0.0), true, &[vehicle]);
    }
    place(&mut railway, (0.0, 60.0), true, &[traxx, OPEN, OPEN, FLAT, FLAT, OPEN]);
    railway
}

/// Covered, container and tank wagons.
fn goods() -> Railway {
    let (covered, flat, tank) = (&trains::COVERED_WAGON, &trains::CONTAINER_WAGON, &trains::TANK_WAGON);
    let mut railway = straight(&[(0.0, false), (60.0, true)]);
    for (x, vehicle) in [(-60.0, covered as Vehicle), (-20.0, flat), (60.0, tank)] {
        place(&mut railway, (x, 0.0), true, &[vehicle]);
    }
    let containers = place(&mut railway, (20.0, 0.0), true, &[flat]);
    let train = place(&mut railway, (0.0, 60.0), true, &[&trains::TRAXX_CARGO, tank, tank, flat, covered]);
    for id in [containers, train] {
        railway.fleet.set_loaded(id, None, true).expect("it stands");
    }
    railway
}

fn coaches() -> Railway {
    let (second, first, control) = (&trains::BPMZ, &trains::AVMZ, &trains::AFMPZ);
    let mut railway = straight(&[(0.0, false), (60.0, true)]);
    let row = [(-110.0, second as Vehicle), (-78.0, first), (-46.0, &trains::BDMPEE), (-14.0, &trains::BMEE)];
    for (x, vehicle) in row.into_iter().chain([(20.0, control as Vehicle), (54.0, COACH)]) {
        place(&mut railway, (x, 0.0), true, &[vehicle]);
    }
    place(&mut railway, (-85.0, 60.0), true, &[&trains::TRAXX_REGIOJET, first, second, second]);
    place(&mut railway, (30.0, 60.0), true, &[control, COMFORT, COMFORT]);
    railway
}

fn railcars() -> Railway {
    let mut railway = straight(&[(0.0, false), (60.0, false)]);
    place(&mut railway, (-80.0, 0.0), true, &[&trains::ORCHESTRION]);
    place(&mut railway, (-40.0, 0.0), true, &[&trains::TRAILER_010]);
    place(&mut railway, (5.0, 0.0), true, &trains::REGIONOVA_814.unit());
    place(&mut railway, (70.0, 0.0), true, &trains::REGIONOVA_TRIO.unit());
    place(&mut railway, (0.0, 60.0), true, &[&trains::ORCHESTRION, &trains::TRAILER_010]);
    railway
}

fn shunters() -> Railway {
    let (cat, rebuilt, iron) = (&trains::KOCOUR, &trains::KOCOUR_REBUILT, &trains::ZEHLICKA_111);
    let mut railway = straight(&[(0.0, false), (60.0, true), (120.0, false)]);
    for (i, vehicle) in [cat, rebuilt, &trains::ZEHLICKA_210, &trains::ZEHLICKA_210_RED, iron].into_iter().enumerate() {
        place(&mut railway, (-80.0 + 40.0 * i as f32, 0.0), true, &[vehicle]);
    }
    place(&mut railway, (40.0, 60.0), true, &[iron, OPEN, OPEN]);
    place(&mut railway, (-60.0, 120.0), true, &[cat, FLAT, OPEN]);
    place(&mut railway, (40.0, 120.0), true, &[rebuilt, OPEN, FLAT]);
    railway
}

/// A station with a yard beside it.
fn yard() -> Railway {
    let bare = TrackEquipment::default();
    let mut railway = build(|network| {
        for (from, to, equipment) in [
            ((-1400.0, 0.0), (1400.0, 0.0), wired()),
            ((-400.0, -10.0), (400.0, -10.0), wired()),
            ((-500.0, 0.0), (-400.0, -10.0), wired()),
            ((400.0, -10.0), (500.0, 0.0), wired()),
            // The first siding goes on west as a headshunt.
            ((-560.0, 10.0), (330.0, 10.0), bare),
            ((-210.0, 15.0), (210.0, 15.0), bare),
            ((-130.0, 20.0), (130.0, 20.0), bare),
            ((-50.0, 25.0), (150.0, 25.0), bare),
            ((-430.0, 0.0), (-330.0, 10.0), bare),
            ((330.0, 10.0), (430.0, 0.0), bare),
            ((-285.0, 10.0), (-210.0, 15.0), bare),
            ((210.0, 15.0), (285.0, 10.0), bare),
            ((-205.0, 15.0), (-130.0, 20.0), bare),
            ((130.0, 20.0), (205.0, 15.0), bare),
            ((-125.0, 20.0), (-50.0, 25.0), bare),
        ] {
            lay(network, from, to, equipment);
        }
        let (east, west) = (0.0, PI);
        for (x, z, heading, kind) in [
            (-700.0, 0.0, east, SignalType::Entry),
            (700.0, 0.0, west, SignalType::Entry),
            (370.0, 0.0, east, SignalType::Exit),
            (390.0, -10.0, east, SignalType::Exit),
            (-370.0, 0.0, west, SignalType::Exit),
            (-390.0, -10.0, west, SignalType::Exit),
            (320.0, 10.0, east, SignalType::Exit),
            (-365.0, 6.0, west, SignalType::Exit),
            (-340.0, 10.0, east, SignalType::Shunting),
            (-200.0, 10.0, west, SignalType::Shunting),
            (-120.0, 15.0, west, SignalType::Shunting),
            (-45.0, 20.0, west, SignalType::Shunting),
            (-45.0, 25.0, west, SignalType::Shunting),
            (200.0, 10.0, east, SignalType::Shunting),
            (125.0, 15.0, east, SignalType::Shunting),
            (120.0, 20.0, east, SignalType::Shunting),
        ] {
            let on_track = network.find(vec2(x, z), 2.4).expect("there is track");
            let anchor = network.anchor_at(network.point_at(on_track), 1.0);
            network.place_signal(&anchor, heading, kind, 0, false);
        }
        let wish = PlatformWish { style: StationStyle::Modern, has_roof: true, width: None };
        platform(network, (-110.0, 0.0), (110.0, -9.0), -1.0, wish);
        building(network, (0.0, -26.0), BuildingKind::Town);
        building(network, (-440.0, 26.0), BuildingKind::SignalBox);
    });
    place(&mut railway, (20.0, -10.0), true, &[&trains::ORCHESTRION, &trains::TRAILER_010]);
    place(&mut railway, (-1000.0, 0.0), true, &[ESO, COACH, COACH, COACH]);
    place(&mut railway, (120.0, 10.0), true, &[FLAT, FLAT, OPEN]);
    place(&mut railway, (60.0, 15.0), true, &[OPEN, OPEN, OPEN, OPEN]);
    place(&mut railway, (0.0, 25.0), false, &[&trains::KOCOUR]);
    place(&mut railway, (60.0, 25.0), false, &[&trains::KOCOUR_REBUILT]);
    railway
}

/// Where one kind of wire ends and another begins. The train has gone at least as far as this.
fn electric(until: f32) -> Railway {
    let mut railway = build(|network| {
        for z in [0.0, 5.0, 60.0, 65.0, 70.0] {
            lay(network, (-1000.0, z), (-50.0, z), wired());
            lay(network, (-50.0, z), (50.0, z), TrackEquipment::wired(Catenary::Neutral));
            lay(network, (50.0, z), (1000.0, z), TrackEquipment::wired(Catenary::Ac25kV));
        }
        let bare = TrackEquipment::default();
        lay(network, (-300.0, 5.0), (-150.0, 30.0), bare);
        lay(network, (-300.0, 0.0), (-150.0, -25.0), bare);
        lay(network, (-150.0, -25.0), (0.0, -25.0), wired());
        lay(network, (-400.0, 130.0), (300.0, 130.0), bare);
    });
    let train = place(&mut railway, (-260.0, 0.0), true, &[ESO, COACH, COACH]);
    let network = railway.network();
    let far = network.find(vec2(700.0, 0.0), 1.0).expect("there is track");
    let far = Destination::on_track(network, far);
    let plan = railway.fleet.send(train, &far);
    assert!(plan.is_valid(), "{:?}", plan.problem);
    let nose = |railway: &Railway| railway.fleet.place_ahead(railway.fleet.train(train), 0.0).0.x;
    while nose(&railway) <= until {
        railway.fleet.advance(0.1);
    }
    railway
}

/// From a little before the first sign of its kind, the way a driver looks.
fn electric_sign_views() -> Vec<(&'static str, View)> {
    let railway = electric(-1000.0);
    let signs = electric_signs::plan(railway.fleet.control(), &overhead::plan(railway.network()));
    [("electric_switch", ElectricSignKind::NoWireRight), ("electric_prepare", ElectricSignKind::PrepareToLower)]
        .into_iter()
        .map(|(name, kind)| {
            let sign = signs.iter().find(|sign| sign.kind == kind && sign.heading.cos() > 0.0).expect("there is one");
            let [x, y, z] = Vec3::from(place_of(sign).translation).to_array();
            film(name, [x - 9.0, y - 1.5, z + 1.0], [x, y, z], 50.0)
        })
        .collect()
}
