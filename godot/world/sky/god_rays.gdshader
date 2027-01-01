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

const int STEPS = 20;
// Longest look towards the sun, in screen heights.
const float REACH = 0.7;
const int BEAM_STEPS = 14;
const float BEAM_REACH_M = 42.0;
// Share of sunlight scattered by a metre of forest air.
const float BEAM_AIR = 0.0042;
// Crowns further off than this towards a low sun are not looked at.
const float BEAM_SHIFT_M = 60.0;

varying flat float v_beams;
varying flat vec2 v_crowns; // heights the crowns begin and end at, above sea

void vertex() {
	vec3 eye = MAIN_CAM_INV_VIEW_MATRIX[3].xyz;
	float ground = terrain_height(eye.xz);
	float top = crown_top(eye.xz);
	v_crowns = ground + top * vec2(0.45, 1.0);
	v_beams = beams * canopy_sun.w * smoothstep(5.0, 12.0, top) * (1.0 - smoothstep(0.7, 1.0, (eye.y - ground) / max(top, 1.0)));
	// No beams in the shade of a hill.
	if (v_beams > 0.01) {
		float clear = 1.0;
		float way = 60.0;
		for (int i = 0; i < 6; i++) {
			vec3 at = eye + to_sun * way;
			clear = min(clear, smoothstep(-0.06, 0.0, (at.y + top * 0.5 - terrain_height(at.xz)) / way));
			way *= 1.9;
		}
		v_beams *= clear;
	}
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
		vec3 eye = INV_VIEW_MATRIX[3].xyz;
		vec2 slant = to_sun.xz / max(to_sun.y, 0.05);
		// The gaps along the view ray lie on a straight line too.
		vec2 place = gap_place(eye, slant);
		vec2 low_slant = slant * min(1.0, BEAM_SHIFT_M / max(length(slant) * (v_crowns.y - v_crowns.x), 1.0));
		vec2 pace = along.xz - slant * along.y;
		float reach = stride * fract(52.98 * fract(dot(FRAGCOORD.xy, vec2(0.0671, 0.00584))));
		float lit = 0.0;
		for (int i = 0; i < BEAM_STEPS; i++) {
			vec3 gap = gap_sway(place + pace * reach);
			float open = smoothstep(0.4, 0.6, textureLod(canopy_gaps, gap.xy, 0.0).r + gap.z);
			if (open > 0.0) {
				// A beam needs crowns between this spot and the sun.
				vec3 at = eye + along * reach;
				float under = 1.0 - smoothstep(v_crowns.x, v_crowns.y, at.y);
				lit += open * under * in_wood(at.xz + low_slant * clamp(v_crowns.x - at.y, 0.0, v_crowns.y - v_crowns.x));
			}
			reach += stride;
		}
		// Bright only towards the sun.
		float toward = dot(along, to_sun);
		float phase = 0.06 + 1.8 * pow(max(toward * 0.5 + 0.5, 0.0), 8.0);
		ALBEDO += canopy_sun.rgb * vec3(1.0, 0.97, 0.72) * lit * stride * BEAM_AIR * phase * v_beams;
	}
}
