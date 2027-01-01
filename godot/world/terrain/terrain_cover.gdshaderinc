// Which ground lies where. The terrain paints with these rules and the plants grow by them
// (meadow.gdshader; world/vegetation/scatter.gd repeats the forest ones on the CPU).
// `medium` and `small` are the noise map at 311 m and 83 m; rough_edge is medium + small - 1.

const int COASTAL_GRASS = 0;
const int DRY_GRASS = 1;
const int CONIFER_FLOOR = 2;
const int MOSSY_FLOOR = 3;
const int SLASH = 4;

// Share of forest floor, from the cover mask.
float cover_trees(float mask, float rough_edge) {
	return smoothstep(0.25, 0.65, mask + rough_edge * 0.35);
}

// Forest floor from damp hollows to light gaps: 0 bare soil, 1 needles, 2 moss, 3 thin grass.
float cover_floor(float mask, float medium, float small) {
	float litter = clamp((medium * 0.45 + small * 0.55 - 0.5) * 2.6 + 0.5 + (0.5 - mask) * 0.3, 0.0, 1.0);
	return smoothstep(0.16, 0.28, litter) + smoothstep(0.52, 0.66, litter) + smoothstep(0.78, 0.9, litter);
}

// How much greener than grey the map picture is.
float cover_green(vec3 picture) {
	return picture.g / max(0.5 * (picture.r + picture.b), 0.002) - 1.0;
}

// Layer of open ground.
int cover_open(float green, float rough_edge, float above_sea) {
	float by_sea = 1.0 - smoothstep(25.0, 60.0, above_sea + rough_edge * 20.0);
	if (green + rough_edge * 0.2 < 0.12 && by_sea < 0.5) {
		return SLASH;
	}
	return by_sea + rough_edge > 0.5 ? COASTAL_GRASS : DRY_GRASS;
}
