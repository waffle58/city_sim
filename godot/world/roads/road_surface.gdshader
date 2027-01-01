shader_type spatial;
// Road surfaces for player-built roads: asphalt, concrete, verge and paint.
render_mode skip_vertex_transform;
#include "res://world/sky/weather.gdshaderinc"
#include "res://world/sky/canopy_light.gdshaderinc"

uniform vec3 base_color : source_color = vec3(0.1);
uniform float base_roughness : hint_range(0.0, 1.0) = 0.9;
// How strongly stains and aggregate show.
uniform float wear = 0.3;
// Concrete panel length in metres, 0 for none.
uniform float joint_spacing = 0.0;
// Paint fades into this once it is thinner than a pixel.
uniform vec3 distant_color : source_color = vec3(0.1);
uniform float paint = 0.0;
// Layers above the asphalt win the depth test by this much more.
uniform float layer = 0.0;
uniform sampler2D noise_map : repeat_enable, filter_linear_mipmap_anisotropic;

varying vec3 world_position;

void vertex() {
	world_position = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	// Far terrain is coarser than the road, so pull the road towards the eye.
	// Scaling in view space keeps every vertex on the same screen position.
	VERTEX = (MODELVIEW_MATRIX * vec4(VERTEX, 1.0)).xyz;
	float away = length(VERTEX);
	VERTEX *= 1.0 - 0.006 * smoothstep(60.0, 1500.0, away) - 0.0004 * layer;
	NORMAL = normalize(MODELVIEW_NORMAL_MATRIX * NORMAL);
}

void fragment() {
	vec2 ground = world_position.xz;
	float broad = texture(noise_map, ground * 0.013).r - 0.5;
	float patchy = texture(noise_map, ground * 0.093 + 0.37).r - 0.5;
	float grain = texture(noise_map, ground * 2.3).r - 0.5;
	float away = length(VERTEX);
	vec3 color = base_color * (1.0 + wear * (broad * 1.1 + patchy * 1.3 + grain * 1.6));
	if (joint_spacing > 0.0) {
		float along = UV.y / joint_spacing;
		float gap = abs(fract(along) - 0.5) * joint_spacing;
		float width = max(0.012, fwidth(UV.y) * 0.7);
		float joint = smoothstep(joint_spacing * 0.5 - width, joint_spacing * 0.5, gap);
		color *= 1.0 - 0.35 * joint * (1.0 - smoothstep(40.0, 120.0, away));
	}
	if (paint > 0.0) {
		float pixel = min(length(dFdx(world_position)), length(dFdy(world_position)));
		float worn = smoothstep(0.05, 0.3, patchy + grain * 0.6);
		color = mix(color, distant_color, max(worn * 0.55, smoothstep(0.05, 0.28, pixel)));
	}
	color *= cloud_light(ground);
	// The light of the wood beside the road, as on the ground there.
	float wood = in_wood(ground) * (1.0 - smoothstep(180.0, 600.0, away));
	if (wood > 0.01) {
		EMISSION = color * GLOW_GROUND * canopy_sun.rgb * canopy_glow(world_position) * wood;
		color *= mix(1.0, INSIDE_SUN, wood);
		AO = mix(1.0, INSIDE_SKY, wood);
		AO_LIGHT_AFFECT = 0.25;
	}
	ALBEDO = color;
	ROUGHNESS = clamp(base_roughness + patchy * 0.12, 0.0, 1.0);
	SPECULAR = 0.35;
}
