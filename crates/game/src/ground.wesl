import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};

struct Ground {
    grass_tint: vec3<f32>,
    show_grid: u32,
    map_tiles: i32,
    tile_size: f32,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> ground: Ground;
// One texel per tile; its value is the type of ground, plus 4 if a tile around it differs.
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var tile_types: texture_2d<u32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var grass_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var dirt_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var rock_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(105) var ground_sampler: sampler;

// Tiles covered by one repeat of a ground texture, and its pixels per tile.
const TEXTURE_TILES: f32 = 4.0;
const PIXELS_PER_TILE: f32 = 32.0;

fn hash(p: vec2<i32>) -> f32 {
    var n = u32(p.x) * 374761393u + u32(p.y) * 668265263u;
    n = (n ^ (n >> 13u)) * 1274126177u;
    return f32((n ^ (n >> 16u)) & 0xffffu) / 65535.0;
}

fn smooth_noise(p: vec2<f32>) -> f32 {
    let cell = vec2<i32>(floor(p));
    let f = smoothstep(vec2(0.0), vec2(1.0), fract(p));
    return mix(
        mix(hash(cell), hash(cell + vec2(1, 0)), f.x),
        mix(hash(cell + vec2(0, 1)), hash(cell + vec2(1, 1)), f.x),
        f.y,
    );
}

fn tile_at(tile: vec2<i32>) -> u32 {
    let inside = clamp(tile, vec2(0), vec2(ground.map_tiles - 1));
    return textureLoad(tile_types, inside, 0).r;
}

fn type_at(tile: vec2<i32>) -> u32 {
    return tile_at(tile) & 3u;
}

// Blends the four nearest tiles and picks the strongest type, so patches get
// rounded, ragged borders instead of following tile edges.
fn blended_type(tile_pos: vec2<f32>) -> u32 {
    // Most tiles are surrounded by their own type. The offsets below stay under half a
    // tile, so no border can reach those and the costly part can be skipped.
    let tile = tile_at(vec2<i32>(floor(tile_pos)));
    if tile < 4u {
        return tile;
    }

    // Work in whole texture pixels to keep the borders pixel-styled.
    var pos = (floor(tile_pos * PIXELS_PER_TILE) + 0.5) / PIXELS_PER_TILE;
    pos += (vec2(smooth_noise(pos * 2.3), smooth_noise(pos * 2.3 + 71.0)) - 0.5) * 0.7;
    pos += (vec2(smooth_noise(pos * 9.0), smooth_noise(pos * 9.0 + 37.0)) - 0.5) * 0.25;

    let corner = pos - 0.5;
    let base = vec2<i32>(floor(corner));
    let f = fract(corner);
    var weights = vec3(0.0);
    weights[type_at(base)] += (1.0 - f.x) * (1.0 - f.y);
    weights[type_at(base + vec2(1, 0))] += f.x * (1.0 - f.y);
    weights[type_at(base + vec2(0, 1))] += (1.0 - f.x) * f.y;
    weights[type_at(base + vec2(1, 1))] += f.x * f.y;

    if weights.z >= weights.x && weights.z >= weights.y {
        return 2u;
    }
    return select(0u, 1u, weights.y >= weights.x);
}

// Keeps texture pixels sharp when seen from near: only the seams between them are blended,
// over the width of one screen pixel.
fn sharpened(uv: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> vec2<f32> {
    let size = TEXTURE_TILES * PIXELS_PER_TILE;
    let at = uv * size;
    let width = max(sqrt(dx * dx + dy * dy) * size, vec2(0.0001));
    let seam = floor(at + 0.5);
    return (seam + clamp((at - seam) / width, vec2(-0.5), vec2(0.5))) / size;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    let tile_pos = in.world_position.xz / ground.tile_size + f32(ground.map_tiles) * 0.5;
    let kind = blended_type(tile_pos);

    // Explicit gradients: sampling inside branches has no reliable mip level.
    let plain_uv = tile_pos / TEXTURE_TILES;
    let dx = dpdx(plain_uv);
    let dy = dpdy(plain_uv);
    let tile_width = fwidth(tile_pos);
    let uv = sharpened(plain_uv, dx, dy);

    var color: vec3<f32>;
    if kind == 2u {
        color = textureSampleGrad(rock_texture, ground_sampler, uv, dx, dy).rgb;
    } else if kind == 1u {
        color = textureSampleGrad(dirt_texture, ground_sampler, uv, dx, dy).rgb;
    } else {
        color = textureSampleGrad(grass_texture, ground_sampler, uv, dx, dy).rgb * ground.grass_tint;
    }

    // Broad, smooth shading that ignores tile borders.
    let shade = smooth_noise(tile_pos * 0.13) * 0.6 + smooth_noise(tile_pos * 0.37 + 19.0) * 0.4;
    color *= mix(0.92, 1.08, shade);

    if ground.show_grid != 0u {
        let width = max(tile_width, vec2(0.0001));
        let edge = abs(fract(tile_pos - 0.5) - 0.5) / width;
        // Fade out before lines get dense enough to shimmer.
        let line = (1.0 - smoothstep(0.5, 1.5, min(edge.x, edge.y)))
            * (1.0 - smoothstep(0.08, 0.25, max(width.x, width.y)));
        color *= 1.0 - 0.22 * line;
    }

    var pbr_input = pbr_input_from_standard_material(in, is_front);
    pbr_input.material.base_color = vec4(color, 1.0);
    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
