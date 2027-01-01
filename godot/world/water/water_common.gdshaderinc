#include "res://world/terrain/terrain_clipmap.gdshaderinc"

// Shared by every water surface. Colours are premultiplied: the surface adds its
// own light and lets the ground through by 1 - ALPHA, so no screen copy is needed.

uniform sampler2DArray waves_map : repeat_enable, filter_linear_mipmap_anisotropic;
uniform sampler2D foam_map : repeat_enable, filter_linear_mipmap;
// Light scattered back by deep and by shallow water.
uniform vec3 deep_color : source_color = vec3(0.15, 0.27, 0.30);
uniform vec3 shallow_color : source_color = vec3(0.30, 0.43, 0.41);
// How fast the ground disappears, per metre of depth.
uniform float murk = 0.45;

const vec3 FOAM_COLOR = vec3(0.74, 0.77, 0.77);
const float WAVE_TILE = 48.0;
const float RIPPLE_TILE = 6.0;
const float FOAM_TILE = 12.0;

// Broad noise, about 0..1 with features of a tenth of `tile`: the foam picture's patches without its bubbles.
float broad_noise(vec2 at, float tile) {
	vec2 turned = vec2(at.x * 0.8 + at.y * 0.6, at.y * 0.8 - at.x * 0.6);
	float sum = textureLod(foam_map, at / tile, 5.0).g + textureLod(foam_map, turned / (tile * 0.73), 5.0).g;
	return clamp((sum - 0.56) * 2.0 + 0.5, 0.0, 1.0);
}

// Two random shifts of a tiling picture and how far to blend between them, so
// that it never repeats: xy and zw in tiles. The patches are a tenth of `size`.
vec4 stochastic_shift(vec2 at, float size, out float blend) {
	float patch_index = broad_noise(at, size) * 9.0;
	float i = floor(patch_index);
	blend = smoothstep(0.2, 0.8, patch_index - i);
	return fract(sin(vec4(i, i, i + 1.0, i + 1.0) * vec4(3.17, 7.31, 3.17, 7.31)) * 17.3);
}

// Slope of one wave layer, turned by `turn` = (cos, sin) against tiling.
vec2 wave_slope(vec2 at, float layer, float tile, vec2 turn, vec2 drift, vec4 shift, float blend) {
	vec2 uv = (vec2(at.x * turn.x + at.y * turn.y, at.y * turn.x - at.x * turn.y) - drift) / tile;
	vec2 dx = dFdx(uv);
	vec2 dy = dFdy(uv);
	vec2 n = mix(textureGrad(waves_map, vec3(uv + shift.xy, layer), dx, dy).rg,
		textureGrad(waves_map, vec3(uv + shift.zw, layer), dx, dy).rg, blend) * 2.0 - 1.0;
	return vec2(n.x * turn.x - n.y * turn.y, n.y * turn.x + n.x * turn.y);
}

// r lace, g bubbles.
vec2 foam_picture(vec2 uv, vec4 shift, float blend) {
	vec2 dx = dFdx(uv);
	vec2 dy = dFdy(uv);
	return mix(textureGrad(foam_map, uv + shift.xy, dx, dy).rg, textureGrad(foam_map, uv + shift.zw, dx, dy).rg, blend);
}

vec3 water_body(float depth) {
	return mix(shallow_color, deep_color, 1.0 - exp(-depth * 0.3));
}
