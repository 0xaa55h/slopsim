// Something the player is shown for a while, like planned track. Light does not matter to it.

import bevy_pbr::render::{
    forward_io::{Vertex, VertexOutput, decompress_vertex},
    mesh_functions,
    view_transformations::position_world_to_clip,
};

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> color: vec4<f32>;
// More than 0 for what nothing hides.
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var<uniform> is_on_top: f32;

@vertex
fn vertex(compressed: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let vertex = decompress_vertex(compressed, compressed.instance_index);
    let world_from_local = mesh_functions::get_world_from_local(compressed.instance_index);
    out.world_position = world_from_local * vec4(vertex.position, 1.0);
    out.position = position_world_to_clip(out.world_position.xyz);
    if is_on_top > 0.0 {
        // As near as anything can be.
        out.position.z = out.position.w;
    }
    out.world_normal = vec3(0.0, 1.0, 0.0);
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = compressed.instance_index;
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    return color;
}
