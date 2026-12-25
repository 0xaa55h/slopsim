// The sky behind everything else, brighter towards the horizon and around the sun.

import bevy_pbr::render::{
    forward_io::{Vertex, VertexOutput, decompress_vertex},
    mesh_view_bindings::{lights, view},
};

struct SkyColors {
    horizon: vec4<f32>,
    top: vec4<f32>,
    ground: vec4<f32>,
    sun: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> sky: SkyColors;

const HALF_PI: f32 = 1.5707963;
// How quickly the colour of the horizon is left behind: up the sky, down the ground and around the sun.
const SKY_CURVE: f32 = 1.0 / 0.15;
const GROUND_CURVE: f32 = 1.0 / 0.02;
const SUN_CURVE: f32 = 1.0 / 0.15;
// In radians from the middle of the sun to its edge, and to where its glow ends.
const SUN_SIZE: f32 = 0.0087;
const SUN_GLOW: f32 = 0.5236;

@vertex
fn vertex(compressed: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let corner = decompress_vertex(compressed, compressed.instance_index).position.xy;
    // As far as anything can be.
    out.position = vec4(corner, 0.0, 1.0);
    let near = view.world_from_clip * vec4(corner, 1.0, 1.0);
    out.world_position = vec4(near.xyz / near.w, 1.0);
    out.world_normal = vec3(0.0, 1.0, 0.0);
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = compressed.instance_index;
    return out;
}

fn leaving(part: f32, curve: f32) -> f32 {
    return saturate(1.0 - pow(1.0 - saturate(part), curve));
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let ahead = normalize(in.world_position.xyz - view.world_position);
    let up = asin(clamp(ahead.y, -1.0, 1.0)) / HALF_PI;
    if up < 0.0 {
        return vec4(mix(sky.horizon.rgb, sky.ground.rgb, leaving(-up, GROUND_CURVE)), 1.0);
    }
    let color = mix(sky.horizon.rgb, sky.top.rgb, leaving(up, SKY_CURVE));
    let from_sun = acos(clamp(dot(lights.directional_lights[0].direction_to_light, ahead), -1.0, 1.0));
    let glow = leaving((from_sun - SUN_SIZE) / (SUN_GLOW - SUN_SIZE), SUN_CURVE);
    return vec4(mix(sky.sun.rgb, color, glow), 1.0);
}
