shader_type spatial;
// Drawn over the whole screen while the camera is below a water surface: the view fades into the
// water's colour with distance, and the sun's light, bent by the waves, plays over the bed.
render_mode unshaded, blend_premul_alpha, depth_test_disabled, depth_draw_never, cull_disabled, fog_disabled;
#include "res://world/sky/weather.gdshaderinc"
#include "res://world/sky/canopy_light.gdshaderinc"

uniform sampler2D depth_map : hint_depth_texture, filter_nearest;
uniform sampler2D foam_map : repeat_enable, filter_linear_mipmap;
uniform float level = 0.0;

// Light lost per metre: red first.
const vec3 LOSS = vec3(0.16, 0.055, 0.06);
const float MURK = 0.045;

varying flat float v_day;

void vertex() {
	POSITION = vec4(VERTEX.xy, 1.0, 1.0);
	// Moonlight is far below this, an overcast day above it.
	v_day = mix(0.04, 1.0, smoothstep(0.4, 1.2, canopy_sun.g));
}

// Bright lines where waves gather the light: two drifting nets, brightest where they cross.
float caustics(vec2 at) {
	float a = textureLod(foam_map, at / 7.0 + vec2(0.021, 0.013) * TIME, 1.0).r;
	float b = textureLod(foam_map, at.yx / 9.3 - vec2(0.017, 0.023) * TIME, 1.0).r;
	return smoothstep(0.15, 0.9, a + b) * 0.6 + a * b * 2.0;
}

void fragment() {
	vec4 view = INV_PROJECTION_MATRIX * vec4(SCREEN_UV * 2.0 - 1.0, textureLod(depth_map, SCREEN_UV, 0.0).r, 1.0);
	view.xyz /= max(view.w, 1.0e-6);
	float away = length(view.xyz);
	vec3 ray = mat3(INV_VIEW_MATRIX) * (view.xyz / away);
	float below = max(level - CAMERA_POSITION_WORLD.y, 0.0);
	// The water ends at the surface, whatever lies beyond it.
	bool to_surface = ray.y > 0.001 && below / ray.y < away;
	if (to_surface) {
		away = below / ray.y;
	}
	vec3 colour = mix(vec3(0.012, 0.055, 0.065), vec3(0.10, 0.25, 0.25), smoothstep(-0.5, 0.7, ray.y));
	// Shafts of light of uneven width and strength, slowly changing.
	float angle = atan(ray.z, ray.x);
	float shafts = textureLod(cloud_noise, vec2(angle * 0.9, TIME * 0.006), 0.0).r * textureLod(cloud_noise, vec2(angle * 2.1 + 0.4, TIME * 0.011), 0.0).r;
	colour *= 1.0 + smoothstep(0.24, 0.45, shafts) * 0.7 * smoothstep(-0.25, 0.5, ray.y) * canopy_sun.w;
	colour *= v_day * mix(0.35, 1.0, exp(-below * 0.06));
	float fog = clamp(1.0 - exp(-away * MURK), 0.0, 1.0);
	vec3 light = colour * fog;
	if (!to_surface && away < 60.0) {
		vec3 bed = CAMERA_POSITION_WORLD + ray * away;
		float deep = max(level - bed.y, 0.0);
		// The bed's own light is not known here, so the net is added in the bed's likely colour.
		light += vec3(0.16, 0.20, 0.17) * caustics(bed.xz + bed.y * 0.3) * exp(-(deep + away) * LOSS) * smoothstep(0.0, 0.6, deep) * v_day;
	}
	float solid = fog;
	if (to_surface) {
		// From below the sky shows only in a round window overhead; beyond it the surface mirrors the deep.
		vec2 over = (CAMERA_POSITION_WORLD + ray * away).xz;
		float ripple = textureLod(foam_map, over / 9.0 + TIME * 0.02, 2.0).r - textureLod(foam_map, over.yx / 13.0 - TIME * 0.015, 2.0).r;
		float window = smoothstep(0.58, 0.74, ray.y + clamp(ripple, -0.4, 0.4) * 0.2);
		light += mix(vec3(0.045, 0.13, 0.14) * (1.0 + clamp(ripple, -0.3, 0.3)), vec3(0.24, 0.38, 0.40), window) * (1.0 - fog) * v_day;
		solid = 1.0 - (1.0 - fog) * window * 0.35;
	}
	ALBEDO = light;
	ALPHA = solid;
}
