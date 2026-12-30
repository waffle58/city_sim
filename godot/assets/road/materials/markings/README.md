# Road marking geometry

Road marking geometry is generated independently of the asphalt/concrete source maps. The marking batches use the asphalt albedo and ORM textures through a paint-specific shader branch; they do not introduce a second paint texture set.

## Current scope

- Road profiles drive center dividers, lane separators, and solid edge lines, including their style and color.
- Markings are clipped at junction mouths. Two-arm bends use one sampled center path with profile offsets applied along its local normal, so edge lines retain their distance from the road edge through the curve.
- Dashed patterns use cumulative centerline metres and preserve phase across compatible segments and bend connectors.
- Crosswalk stripe and lane-arrow polygon generators are implemented but intentionally not placed. The intersection system will own their positions and directions.

## Geometry conventions

- Marking geometry follows the baked road centerline and tangent, so straight, quadratic, and cubic segments share one placement path.
- Rust road coordinates, profile widths, and marking distances use metres; bridge geometry maps them 1:1 to Godot's x/z world plane.
- Longitudinal distances are measured in cumulative centerline metres; lateral offsets are measured from the centerline along its left normal.
- Geometry is batched into one marking mesh rather than creating a node/material per marking.
- Junction-specific placement must come from explicit intersection topology; do not guess crosswalk or arrow locations from segment endpoints.

## Future marking categories

The geometry helpers cover center dividers, side lines, crosswalk bars, and forward lane arrows. Extend the category/configuration layer for turn arrows, stop bars, bus/bike markings, and other symbols when the intersection model defines their legal placement. White and yellow paint are material tint variants over the shared asphalt texture.

## Surface wear

The shared road shader has a dormant grayscale wear-mask input for cracks, patches, and edge wear. Keep damage as a surface overlay rather than modifying road topology or the base texture maps.
