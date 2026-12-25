// Puts the copies of a model where `repeated.wesl` puts them, for the sun to see them.

import bevy_pbr::{
    prepass::io::{Vertex, VertexOutput, decompress_vertex},
    render::{mesh_functions, view_transformations::position_world_to_clip},
};

struct Place {
    x: vec4<f32>,
    y: vec4<f32>,
    z: vec4<f32>,
    tint: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<storage, read> places: array<Place>;

@vertex
fn vertex(compressed: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let vertex = decompress_vertex(compressed, compressed.instance_index);
    let place = places[mesh_functions::get_tag(compressed.instance_index) + u32(vertex.uv_b.x)];
    let position = vec4(vertex.position, 1.0);
    let world = vec3(dot(place.x, position), dot(place.y, position), dot(place.z, position));
    out.world_position = vec4(world, 1.0);
    out.position = position_world_to_clip(world);
@if(UNCLIPPED_DEPTH_ORTHO_EMULATION) {
    out.unclipped_depth = out.position.z;
    // What is behind the sun's camera still has a shadow.
    out.position.z = min(out.position.z, 1.0);
}
@if(VERTEX_UVS_A)
    out.uv = vertex.uv;
@if(VERTEX_UVS_B)
    out.uv_b = vertex.uv_b;
@if(VERTEX_COLORS)
    out.color = vertex.color;
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = compressed.instance_index;
    return out;
}
