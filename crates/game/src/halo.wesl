// The glow around a light that is lit.

import bevy_pbr::render::{
    forward_io::VertexOutput,
    mesh_view_bindings::view,
};

struct Halo {
    // Nothing while a flashing light is dark.
    strength: f32,
    // Metres within which it fades, as nearby it would only hide the signal.
    fades_within: f32,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> halo: Halo;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let glow = saturate(1.0 - 2.0 * distance(in.uv, vec2(0.5)));
    let depth = -(view.view_from_world * in.world_position).z;
    let alpha = glow * halo.strength * smoothstep(0.0, halo.fades_within, depth);
    return vec4(in.color.rgb, alpha);
}
