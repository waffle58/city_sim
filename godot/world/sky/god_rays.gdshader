shader_type spatial;
// Shafts of sunlight: every pixel looks towards the sun on screen and gathers
// the open sky on the way, so hills and trees cut dark streaks into the glow.
// Inside a wood also the beams between the boughs, through the same gaps that light the ground.
render_mode unshaded, blend_add, depth_test_disabled, depth_draw_never, cull_disabled, fog_disabled;

#include "res://world/terrain/terrain_clipmap.gdshaderinc"
#include "res://world/sky/weather.gdshaderinc"
#include "res://world/sky/canopy_light.gdshaderinc"

uniform sampler2D depth_map : hint_depth_texture, filter_nearest, repeat_disable;
uniform vec2 sun_uv = vec2(0.5);
uniform vec3 colour : source_color = vec3(1.0, 0.85, 0.6);
uniform float strength = 0.0;
uniform float beams = 0.0;
uniform vec3 to_sun = vec3(0.0, 1.0, 0.0);
uniform sampler2D cover_mask : filter_linear_mipmap, repeat_disable;
uniform vec3 cover_mask_area;

const int STEPS = 20;
// Longest look towards the sun, in screen heights.
const float REACH = 0.7;
const int BEAM_STEPS = 14;
const float BEAM_REACH_M = 42.0;
// Share of sunlight scattered by a metre of forest air.
const float BEAM_AIR = 0.0042;

varying flat float v_beams;

void vertex() {
	vec3 eye = MAIN_CAM_INV_VIEW_MATRIX[3].xyz;
	float wood = textureLod(cover_mask, (eye.xz - cover_mask_area.xy) * cover_mask_area.z, 0.0).r;
	v_beams = beams * smoothstep(0.25, 0.6, wood) * (1.0 - smoothstep(20.0, 45.0, eye.y - terrain_height(eye.xz)));
	// Nothing to draw: every corner behind the camera.
	POSITION = max(v_beams, strength) > 0.01 ? vec4(VERTEX.xy, 1.0, 1.0) : vec4(0.0, 0.0, -10.0, 1.0);
}

void fragment() {
	vec2 aspect = vec2(VIEWPORT_SIZE.x / VIEWPORT_SIZE.y, 1.0);
	vec2 sunward = (sun_uv - SCREEN_UV) * aspect;
	float away = length(sunward);
	float glow = exp(-away * 2.2);
	float open = 0.0;
	if (glow * strength > 0.01) {
		vec2 stride = sunward / max(away, 0.001) * min(away, REACH) / float(STEPS) / aspect;
		// A different start in each pixel hides the steps.
		vec2 at = SCREEN_UV + stride * fract(52.98 * fract(dot(FRAGCOORD.xy, vec2(0.0671, 0.00584))));
		for (int i = 0; i < STEPS; i++) {
			// Reversed depth: nothing drawn is 0.
			open += step(textureLod(depth_map, at, 0.0).r, 0.0000001);
			at += stride;
		}
		open /= float(STEPS);
	}
	ALBEDO = colour * open * open * glow * strength;
	if (v_beams > 0.01) {
		vec4 end = INV_PROJECTION_MATRIX * vec4(SCREEN_UV * 2.0 - 1.0, textureLod(depth_map, SCREEN_UV, 0.0).r, 1.0);
		vec3 along = end.xyz / max(end.w, 1.0e-6);
		float far = length(along);
		along = mat3(INV_VIEW_MATRIX) * (along / far);
		float stride = min(far, BEAM_REACH_M) / float(BEAM_STEPS);
		vec3 at = INV_VIEW_MATRIX[3].xyz;
		vec2 slant = to_sun.xz / max(to_sun.y, 0.05);
		// The gaps along the view ray lie on a straight line too.
		vec2 place = gap_place(at, slant);
		vec2 pace = along.xz - slant * along.y;
		float reach = stride * fract(52.98 * fract(dot(FRAGCOORD.xy, vec2(0.0671, 0.00584))));
		float lit = 0.0;
		for (int i = 0; i < BEAM_STEPS; i++) {
			vec3 gap = gap_sway(place + pace * reach);
			lit += smoothstep(0.4, 0.6, textureLod(canopy_gaps, gap.xy, 0.0).r + gap.z);
			reach += stride;
		}
		// Brightest towards the sun, faint from the side.
		float toward = dot(along, to_sun);
		float phase = 0.25 + 1.6 * pow(max(toward * 0.5 + 0.5, 0.0), 6.0);
		ALBEDO += canopy_sun.rgb * vec3(1.0, 0.97, 0.72) * lit * stride * BEAM_AIR * phase * v_beams;
	}
}
