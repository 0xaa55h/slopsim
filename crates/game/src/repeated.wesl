// Draws many copies of a model at once. The mesh already holds several copies, each vertex knows
// which one it belongs to, and where each copy stands comes from one buffer for the whole game.

import bevy_pbr::render::{
    forward_io::{Vertex, VertexOutput, decompress_vertex},
    mesh_functions,
    view_transformations::position_world_to_clip,
};

// The rows of a matrix that leads from the model into the world.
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

    // Some copies are stretched along their own axes; normals shrink where the model grows.
    let basis = transpose(mat3x3(place.x.xyz, place.y.xyz, place.z.xyz));
    let stretch = vec3(dot(basis[0], basis[0]), dot(basis[1], basis[1]), dot(basis[2], basis[2]));
    out.world_normal = normalize(basis * (vertex.normal / stretch));

@if(VERTEX_UVS_A)
    out.uv = vertex.uv;
@if(VERTEX_UVS_B)
    out.uv_b = vertex.uv_b;
@if(VERTEX_COLORS)
    out.color = vertex.color * place.tint;
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = compressed.instance_index;
    return out;
}
