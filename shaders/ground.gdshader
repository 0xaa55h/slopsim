shader_type spatial;
render_mode specular_disabled;

// One texel per tile; the red byte is the GroundType value, plus 4 if a tile around it differs.
uniform sampler2D tile_types : filter_nearest, repeat_disable, hint_default_black;
uniform int map_tiles = 256;
uniform float tile_size = 4.0;
uniform bool show_grid = false;
// Tiles covered by one repeat of a ground texture, and its pixels per tile.
uniform float texture_tiles = 4.0;
uniform float pixels_per_tile = 32.0;

uniform vec3 grass_tint : source_color = vec3(1.0);
// Nearest filtering would tear the pixels to shreds that jump about whenever the camera moves low over the ground.
uniform sampler2D grass_texture : source_color, filter_linear_mipmap_anisotropic, repeat_enable;
uniform sampler2D dirt_texture : source_color, filter_linear_mipmap_anisotropic, repeat_enable;
uniform sampler2D rock_texture : source_color, filter_linear_mipmap_anisotropic, repeat_enable;

varying vec2 tile_pos;

float hash(ivec2 p) {
	uint n = uint(p.x) * 374761393u + uint(p.y) * 668265263u;
	n = (n ^ (n >> 13u)) * 1274126177u;
	return float((n ^ (n >> 16u)) & 0xffffu) / 65535.0;
}

float smooth_noise(vec2 p) {
	ivec2 cell = ivec2(floor(p));
	vec2 f = smoothstep(0.0, 1.0, fract(p));
	return mix(
		mix(hash(cell), hash(cell + ivec2(1, 0)), f.x),
		mix(hash(cell + ivec2(0, 1)), hash(cell + ivec2(1, 1)), f.x), f.y);
}

int tile_at(ivec2 tile) {
	tile = clamp(tile, ivec2(0), ivec2(map_tiles - 1));
	return int(round(texelFetch(tile_types, tile, 0).r * 255.0));
}

int type_at(ivec2 tile) {
	return tile_at(tile) & 3;
}

// Blends the four nearest tiles and picks the strongest type, so patches get
// rounded, ragged borders instead of following tile edges.
int blended_type(vec2 pos) {
	// Most tiles are surrounded by their own type. The offsets below stay under half a
	// tile, so no border can reach those and the costly part can be skipped.
	int tile = tile_at(ivec2(floor(pos)));
	if (tile < 4) {
		return tile;
	}

	// Work in whole texture pixels to keep the borders pixel-styled.
	pos = (floor(pos * pixels_per_tile) + 0.5) / pixels_per_tile;
	pos += (vec2(smooth_noise(pos * 2.3), smooth_noise(pos * 2.3 + 71.0)) - 0.5) * 0.7;
	pos += (vec2(smooth_noise(pos * 9.0), smooth_noise(pos * 9.0 + 37.0)) - 0.5) * 0.25;

	vec2 corner = pos - 0.5;
	ivec2 base = ivec2(floor(corner));
	vec2 f = fract(corner);
	vec3 weights = vec3(0.0);
	weights[type_at(base)] += (1.0 - f.x) * (1.0 - f.y);
	weights[type_at(base + ivec2(1, 0))] += f.x * (1.0 - f.y);
	weights[type_at(base + ivec2(0, 1))] += (1.0 - f.x) * f.y;
	weights[type_at(base + ivec2(1, 1))] += f.x * f.y;

	if (weights.z >= weights.x && weights.z >= weights.y) {
		return 2;
	}
	return weights.y >= weights.x ? 1 : 0;
}

// Keeps texture pixels sharp when seen from near: only the seams between them are blended,
// over the width of one screen pixel.
vec2 sharpened(vec2 uv, vec2 dx, vec2 dy) {
	float size = texture_tiles * pixels_per_tile;
	vec2 at = uv * size;
	vec2 width = max(sqrt(dx * dx + dy * dy) * size, vec2(0.0001));
	vec2 seam = floor(at + 0.5);
	return (seam + clamp((at - seam) / width, -0.5, 0.5)) / size;
}

void vertex() {
	tile_pos = VERTEX.xz / tile_size + float(map_tiles) * 0.5;
}

void fragment() {
	int type = blended_type(tile_pos);

	// Explicit gradients: sampling inside branches has no reliable mip level.
	vec2 uv = tile_pos / texture_tiles;
	vec2 dx = dFdx(uv);
	vec2 dy = dFdy(uv);
	uv = sharpened(uv, dx, dy);

	vec3 color;
	if (type == 2) {
		color = textureGrad(rock_texture, uv, dx, dy).rgb;
	} else if (type == 1) {
		color = textureGrad(dirt_texture, uv, dx, dy).rgb;
	} else {
		color = textureGrad(grass_texture, uv, dx, dy).rgb * grass_tint;
	}

	// Broad, smooth shading that ignores tile borders.
	float shade = smooth_noise(tile_pos * 0.13) * 0.6 + smooth_noise(tile_pos * 0.37 + 19.0) * 0.4;
	color *= mix(0.92, 1.08, shade);

	if (show_grid) {
		vec2 width = max(fwidth(tile_pos), vec2(0.0001));
		vec2 edge = abs(fract(tile_pos - 0.5) - 0.5) / width;
		float line = 1.0 - smoothstep(0.5, 1.5, min(edge.x, edge.y));
		// Fade out before lines get dense enough to shimmer.
		line *= 1.0 - smoothstep(0.08, 0.25, max(width.x, width.y));
		color *= 1.0 - 0.22 * line;
	}

	ALBEDO = color;
	ROUGHNESS = 1.0;
}
