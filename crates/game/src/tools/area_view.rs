//! Shows on the map how far stations reach: the selected one, and weaker all of them while their list is open.

use super::glow::{Glow, Glows};
use super::{Selection, Tools, ToolsSystems};
use crate::film::Film;
use crate::lettering::Style;
use crate::model::Part;
use crate::model_builder::{ModelBuilder, facing};
use crate::railway::{Railway, Version};
use crate::scenery::Scenery;
use crate::tracks::to_world;
use crate::ui::Interface;
use bevy::asset::RenderAssetUsages;
use bevy::light::NotShadowCaster;
use bevy::mesh::PrimitiveTopology;
use bevy::prelude::*;
use bevy::window::RequestRedraw;
use sim::math::right_of;
use sim::signals::{SignalType, TrackSignal};
use sim::stations::{StationArea, StationLayout};
use sim::tracks::TrackNetwork;
use std::collections::BTreeMap;
use std::f32::consts::{FRAC_PI_2, PI};

/// Just above the rails, so that it lies over all of the track.
const HEIGHT: f32 = 0.6;
const BORDER_WIDTH: f32 = 1.4;

pub struct AreaPlugin;

impl Plugin for AreaPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (show_areas, show_signs).after(ToolsSystems));
    }
}

/// What is on the map now.
#[derive(Default)]
struct Shown {
    version: Option<Version>,
    /// For every station whether it is the selected one, and what it is made of.
    areas: BTreeMap<i32, (bool, Vec<Entity>)>,
}

fn show_areas(
    tools: Res<Tools>,
    interface: Res<Interface>,
    (railway, film): (Res<Railway>, Res<Film>),
    glows: Res<Glows>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut commands: Commands,
    mut shown: Local<Shown>,
    mut redraw: MessageWriter<RequestRedraw>,
) {
    let selected = if let Selection::Station(id) = tools.selection() { Some(id) } else { None };
    let is_any = !film.is_on() && (selected.is_some() || interface.is_list_of_stations_open());
    if !is_any && shown.areas.is_empty() {
        return;
    }
    let version = is_any.then(|| railway.network_version());
    let network = railway.network();
    let mut wanted: BTreeMap<i32, &StationLayout> = BTreeMap::new();
    if is_any {
        let is_wanted = |station: &&StationLayout| {
            !station.is_beyond && (interface.is_list_of_stations_open() || selected == Some(station.id))
        };
        let stations = railway.fleet.control().stations().iter().filter(is_wanted);
        wanted.extend(stations.map(|station| (station.id, station)));
    }
    let is_new = shown.version != version;
    shown.version = version;
    let gone: Vec<i32> = shown
        .areas
        .iter()
        .filter(|(id, (is_selected, _))| is_new || !wanted.contains_key(id) || *is_selected != (selected == Some(**id)))
        .map(|(id, _)| *id)
        .collect();
    let mut has_changed = !gone.is_empty();
    for part in gone.into_iter().filter_map(|id| shown.areas.remove(&id)).flat_map(|(_, parts)| parts) {
        commands.entity(part).despawn();
    }
    for (id, station) in wanted {
        if shown.areas.contains_key(&id) {
            continue;
        }
        has_changed = true;
        let is_selected = selected == Some(id);
        let area = StationArea::of(network, station);
        let glow = if is_selected { [Glow::Area, Glow::AreaBorder] } else { [Glow::OtherArea, Glow::OtherBorder] };
        let ground = area.triangles.iter().flatten().map(|corner| to_world(*corner, HEIGHT));
        let border =
            area.borders.iter().flat_map(|line| strip_along(line)).map(|corner| to_world(corner, HEIGHT + 0.05));
        let parts: Vec<Entity> = [ground.collect::<Vec<_>>(), border.collect()]
            .into_iter()
            .zip(glow)
            .filter(|(corners, _)| !corners.is_empty())
            .map(|(corners, glow)| {
                let look = (Mesh3d(meshes.add(mesh_of(corners))), glows.material(glow), NotShadowCaster);
                commands.spawn((Name::new("StationArea"), look)).id()
            })
            .collect();
        shown.areas.insert(id, (is_selected, parts));
    }
    if has_changed {
        redraw.write(RequestRedraw);
    }
}

/// Boards at the borders of the selected station.
fn show_signs(
    tools: Res<Tools>,
    (railway, film): (Res<Railway>, Res<Film>),
    mut scenery: Scenery,
    mut shown: Local<Option<(i32, Version, Entity)>>,
) {
    let version = railway.network_version();
    let station = match tools.selection() {
        Selection::Station(id) if !film.is_on() => railway.fleet.control().station(id),
        _ => None,
    };
    let station = station.filter(|station| !station.entries.is_empty() && !station.is_beyond);
    if shown.as_ref().map(|(id, of, _)| (*id, *of)) == station.map(|station| (station.id, version)) {
        return;
    }
    if let Some((.., model)) = shown.take() {
        scenery.remove(model);
    }
    *shown = station
        .map(|station| (station.id, version, scenery.add("StationBorders", signs_for(railway.network(), station))));
}

fn mesh_of(corners: Vec<Vec3>) -> Mesh {
    let normals = vec![Vec3::Y; corners.len()];
    // Triangles are seen from above whichever way they turn.
    let corners: Vec<Vec3> = corners
        .as_chunks::<3>()
        .0
        .iter()
        .flat_map(|[a, b, c]| if (b - a).cross(c - a).y < 0.0 { [*a, *c, *b] } else { [*a, *b, *c] })
        .collect();
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, corners)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
}

/// Triangles along a closed line, inside of it.
fn strip_along(line: &[Vec2]) -> Vec<Vec2> {
    let count = line.len();
    let side = |i: usize| {
        let (before, at, after) = (line[(i + count - 1) % count], line[i], line[(i + 1) % count]);
        let (first, second) = ((at - before).normalize_or_zero().perp(), (after - at).normalize_or_zero().perp());
        let middle = (first + second).normalize_or_zero();
        // Longer in corners, so that the line stays as wide.
        at + middle * BORDER_WIDTH / middle.dot(first).max(0.5)
    };
    (0..count)
        .flat_map(|i| {
            let next = (i + 1) % count;
            let (a, b, c, d) = (line[i], line[next], side(next), side(i));
            [a, b, c, a, c, d]
        })
        .collect()
}

/// Boards with the name of the station beside its entry signals, to be read from both sides.
fn signs_for(network: &TrackNetwork, station: &StationLayout) -> Vec<Part> {
    const ASIDE: f32 = 7.0;
    const SIZE: Vec2 = Vec2::new(7.0, 1.5);
    const TOP: f32 = 4.6;
    let (white, blue) = (Color::srgb(0.96, 0.96, 0.95), Color::srgb(0.08, 0.25, 0.55));
    let model = ModelBuilder::make(|b| {
        let entries = station.entries.iter().filter_map(|id| network.signals().get(id));
        for signal in entries.filter(|signal: &&TrackSignal| signal.kind == SignalType::Entry) {
            let heading = network.heading_of(signal);
            let foot = network.nodes()[&signal.node_id].position + right_of(heading) * ASIDE;
            for side in [-0.4, 0.4] {
                let post = to_world(foot + right_of(heading) * SIZE.x * side, 0.0);
                b.cylinder(post, post + Vec3::Y * TOP, 0.09, 8, white);
            }
            // Its front looks at arriving trains.
            let middle = to_world(foot, TOP - SIZE.y / 2.0);
            let turn = -heading - FRAC_PI_2;
            b.block_at(facing(middle, turn), SIZE.extend(0.16), blue);
            for back in [0.0, PI] {
                let face = facing(middle, turn + back) * glam::Affine3A::from_translation(Vec3::Z * 0.1);
                b.write_within(face, station.shown_name(), SIZE.x * 0.9, SIZE.y * 0.8, white, Style::USUAL);
            }
        }
    });
    Part::all(model)
}
