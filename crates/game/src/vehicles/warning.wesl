// A sign over something in the world. It has the same size from everywhere, and nothing hides it.

import bevy_pbr::render::{
    forward_io::{Vertex, VertexOutput, decompress_vertex},
    mesh_functions,
    mesh_view_bindings::view,
    view_transformations::position_world_to_clip,
};

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var picture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var picture_sampler: sampler;
// Pixels of the screen for each pixel of the interface.
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var<uniform> scale: f32;

@vertex
fn vertex(compressed: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let vertex = decompress_vertex(compressed, compressed.instance_index);
    out.world_position = mesh_functions::get_world_from_local(compressed.instance_index) * vec4(0.0, 0.0, 0.0, 1.0);
    let place = position_world_to_clip(out.world_position.xyz);
    let pixels = 2.0 * scale * vertex.position.xy / view.viewport.zw;
    // As near as anything can be.
    out.position = vec4(place.xy + pixels * place.w, place.w, place.w);
    out.world_normal = vec3(0.0, 1.0, 0.0);
    out.uv = vertex.uv;
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = compressed.instance_index;
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    return textureSample(picture, picture_sampler, in.uv);
}
