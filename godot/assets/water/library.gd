extends RefCounted
## Tiling water textures, all linear data.

## Layer 0 wind waves, layer 1 ripples. rg: world normal x and z, b height 0..1. Waves run towards (0.8, 0.6) in (u, v).
const WAVES := "res://assets/water/water_waves.res"
const WAVE_TILE_M: Array[float] = [48.0, 6.0]

## One layer. r: lacy foam left by breaking water, g: fine bubbles.
const FOAM := "res://assets/water/water_foam.res"
const FOAM_TILE_M := 12.0
