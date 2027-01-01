extends RefCounted
## Ground texture arrays, one layer per entry of LAYERS (index = layer).
## SURFACE: rgb colour (sRGB), a height 0..1 for height blending.
## DETAIL: rg tangent normal (x right, y up in texture space, so +v is down), b roughness, a occlusion. Sample as linear data.

const GROUND_TABLE := preload("res://assets/terrain/ground_table.gd")
const LAYERS := GROUND_TABLE.LAYERS
const SURFACE := "res://assets/terrain/ground_surface.res"
const DETAIL := "res://assets/terrain/ground_detail.res"

enum {COASTAL_GRASS, DRY_GRASS, CONIFER_FLOOR, MOSSY_FLOOR, SLASH, RIVER_GRAVEL, SAND, WET_SAND, CLIFF, MOSSY_ROCK, DIRT_TRACK, MUD}
