shader_type spatial;
render_mode cull_disabled, unshaded, skip_vertex_transform;

// Casts the sun's shadows for impostors: one card in the plane of the atlas frame nearest to the
// light, tested with a single sample. Instance data as in tree_far.gdshader.
#include "res://world/terrain/terrain_clipmap.gdshaderinc"
#include "res://assets/vegetation/materials/foliage_common.gdshaderinc"
#include "res://assets/vegetation/materials/impostor_frames.gdshaderinc"
#include "res://assets/vegetation/materials/impostor_hull.gdshaderinc"
#include "res://world/sky/weather.gdshaderinc"
#include "res://world/sky/canopy_light.gdshaderinc"

uniform sampler2DArray impostor_albedo : source_color, filter_linear_mipmap, repeat_disable;
uniform float half_widths[17];

varying vec3 v_at;
varying highp vec2 v_gap;

void vertex() {
	vec3 origin = MODEL_MATRIX[3].xyz;
	origin.y = terrain_height(origin.xz);
	vec2 fade = shadow_tier(origin, MAIN_CAM_INV_VIEW_MATRIX[3].xyz);
	// Far off a stand shades the ground just as well with half its trees, then a quarter.
	// Each at its own distance, so no ring of shadows vanishes at once.
	float away = distance(origin, MAIN_CAM_INV_VIEW_MATRIX[3].xyz) * (0.8 + 0.4 * fract(sin(dot(origin.xz, vec2(39.35, 11.13))) * 24634.63));
	bool spare = (INSTANCE_ID & (away > 250.0 ? 3 : (away > 120.0 ? 1 : 0))) != 0;
	if (spare || fade.x <= 0.0 || fade.y <= 0.0) {
		POSITION = vec4(0.0, 0.0, -10.0, 1.0);
	} else {
		float width = length(MODEL_MATRIX[0].xyz);
		float height = length(MODEL_MATRIX[1].xyz);
		float half_width = half_widths[int(INSTANCE_CUSTOM.y + 0.5)];
		vec2 yaw = vec2(MODEL_MATRIX[0].x, MODEL_MATRIX[0].z) / width;
		mat3 turn = mat3(vec3(yaw.x, 0.0, yaw.y), vec3(0.0, 1.0, 0.0), vec3(-yaw.y, 0.0, yaw.x));
		vec3 light = INV_VIEW_MATRIX[2].xyz;
		vec3 toward = light * turn;
		toward.y = max(toward.y, 0.0005);
		vec2 cell = floor(direction_to_grid(normalize(toward)) + 0.5);
		vec3 facing = frame_direction(cell);
		vec3 right;
		vec3 up;
		frame_axes(facing + vec3(0.0, 0.0, 1.0e-5), right, up);
		float reach = min(0.5 * length(facing.xz) + half_width * facing.y, FRAME_HALF_HEIGHT);
		float side = VERTEX.x * hull_width(cell, INSTANCE_CUSTOM.y, UV2);
		vec3 corner = right * side * half_width + up * VERTEX.y * reach;
		v_at = vec3((cell + vec2(side, -VERTEX.y * reach / FRAME_HALF_HEIGHT) * 0.496 + 0.5) / FRAME_GRID, INSTANCE_CUSTOM.y);
		vec3 world = origin + vec3(0.0, height * 0.5, 0.0) + turn * (corner * vec3(width, height, width));
		// The card is moved back behind most of the crown, so only the lowest boughs of its own tree are shaded.
		world -= light * height * (0.25 * abs(light.y) + half_width * 0.6);
		v_gap = gap_place(world, light.xz / max(light.y, 0.05));
		VERTEX = (VIEW_MATRIX * vec4(world, 1.0)).xyz;
		POSITION = PROJECTION_MATRIX * vec4(VERTEX, 1.0);
	}
}

void fragment() {
	if (texture(impostor_albedo, v_at, 0.5).a < 0.5 || sun_gap(v_gap)) {
		discard;
	}
}
