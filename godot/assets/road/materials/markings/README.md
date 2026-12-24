# Road marking geometry

Road marking shape and placement are generated as geometry, independently of the asphalt/concrete source maps. The visible marking batch uses the same asphalt albedo and ORM textures as the road surface through a paint-specific shader branch; it does not introduce a second paint texture set.

## Current scope

- The current renderer emits only the center divider for multi-lane roads.
- The divider is a dashed strip centered on the carriageway, with a small endpoint clearance near connected junction nodes.
- Side/edge line geometry is implemented as a disabled renderer option.
- Crosswalk stripe and lane-arrow polygon generators are implemented but intentionally not placed. The intersection system will own their positions and directions.

## Geometry conventions

- Marking geometry follows the baked road centerline and tangent, so straight, quadratic, and cubic segments share one placement path.
- Longitudinal distances are measured in cumulative centerline metres; lateral offsets are measured from the centerline along its left normal.
- Geometry is batched into one marking mesh rather than creating a node/material per marking.
- Junction-specific placement must come from explicit intersection topology; do not guess crosswalk or arrow locations from segment endpoints.

## Future marking categories

The geometry helpers cover center dividers, side lines, crosswalk bars, and forward lane arrows. Extend the category/configuration layer for turn arrows, stop bars, bus/bike markings, and other symbols when the intersection model defines their legal placement. White and yellow paint are material tint variants over the shared asphalt texture.

## Surface wear

The shared road shader has a dormant grayscale wear-mask input for cracks, patches, and edge wear. Keep damage as a surface overlay rather than modifying road topology or the base texture maps.
