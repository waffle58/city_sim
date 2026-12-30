# Road marking geometry

Road marking geometry is generated independently of the asphalt/concrete source maps. The marking batches use the asphalt albedo and ORM textures through a paint-specific shader branch; they do not introduce a second paint texture set.

## Current scope

- Road profiles drive center dividers, lane separators, and solid edge lines, including their style and color.
- Markings are clipped at junction mouths. On two-arm bends, solid edge lines follow the sampled junction road-return boundary with a fixed inward offset; center and lane markings use a shared curved path with profile offsets along its local normal.
- Dashed patterns use cumulative centerline metres and preserve phase across compatible segments and bend connectors.
- Crosswalk stripe and lane-arrow polygon generators are implemented but intentionally not placed. The intersection system will own their positions and directions.

## Geometry conventions

- Approach markings follow the baked centerline and tangent. Bend edge connectors follow the junction's authoritative road-return samples, while center/lane connectors follow a shared sampled curve.
- Rust road coordinates, profile widths, and marking distances use metres; bridge geometry maps them 1:1 to Godot's x/z world plane.
- Longitudinal distances are measured in cumulative centerline metres; lateral offsets are measured from the centerline along its left normal.
- Geometry is batched into marking meshes rather than creating a node/material per stripe.
- Junction-specific placement must come from explicit intersection topology; do not guess crosswalk or arrow locations from segment endpoints.

## Future marking categories

The geometry helpers cover center dividers, side lines, crosswalk bars, and forward lane arrows. Extend the category/configuration layer for turn arrows, stop bars, bus/bike markings, and other symbols when the intersection model defines their legal placement. White and yellow paint are material tint variants over the shared asphalt texture.

## Surface wear

The shared road shader has a dormant grayscale wear-mask input for cracks, patches, and edge wear. Marking surfaces sample only the shared asphalt albedo for restrained grain; they skip the asphalt ORM/normal lookups and use nonmetallic, high-roughness paint values. Keep damage as a surface overlay rather than modifying road topology or the base texture maps.
