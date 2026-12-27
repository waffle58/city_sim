# Continuous-sun SunField supplement

**PR:** 14 (84)  
**Version:** `0.03-14-84-PreAlpha`  
**Status:** design and benchmark plan only  
**Parent:** PR 13 (83), merged to master but intentionally not runtime-validated

## Problem statement

The SunField input geometry may be static while the sun direction changes continuously. These are different update dimensions:

- A terrain/building edit changes the occlusion source data and invalidates affected geometry samples.
- Sun azimuth/elevation changes the directional visibility solution. It does not require re-rasterizing unchanged geometry, but it does require either recomputing or querying a representation that supports the new direction.

A full CPU directional sweep on every rendered sun update is therefore not an acceptable assumed architecture. It must be compared with representations that amortize or move directional evaluation.

## Candidate A: azimuth-binned horizon field

For each receiver cell, store a horizon elevation (or equivalent obstruction measure) for a set of azimuth directions. At runtime, the current sun elevation is compared against the horizon value, while the current azimuth selects/interpolates neighboring direction slices.

Advantages:
- Geometry-to-horizon work can be amortized across many sun updates.
- Sun elevation remains continuous at runtime.
- No full CPU rebuild is required for every small sun rotation.
- Natural fit for distant terrain and static broad occluders.

Risks:
- Memory grows with sample count × azimuth-bin count.
- Coarse angular bins can distort or leak shadows at silhouettes.
- Interpolation can create false-lit cells; conservative max selection can over-shadow.
- Geometry edits may invalidate horizon data along long directional paths, not only the edited cell.
- A horizon value per cell still cannot represent arbitrary overhangs or multiple independent vertical layers.

Prototype this with a small number of azimuth bins first, then increase angular resolution only if visual error justifies memory and build cost. Measure angular error over a full sun rotation; do not infer smoothness from a static screenshot.

## Candidate B: GPU current-direction evaluation

Keep the height/occlusion source resident on the GPU and compute the current direction's field or visibility in a GPU pass. This avoids sending a full CPU-generated field for every sun change.

Advantages:
- Uses the GPU for massively parallel per-cell work.
- Avoids recurring CPU-to-GPU full-field transfer if source data remains resident.
- Can follow the sun every frame.

Risks:
- A directional sweep has data dependencies; a parallel implementation is not automatically trivial.
- Per-receiver ray marching is easier to parallelize but may require many samples per cell.
- GPU compute, memory bandwidth, synchronization, and texture formats must be measured on the RX 580.
- This does not by itself solve complex 3D geometry or dynamic casters.

Compare at least one dependency-aware compute approach with a bounded-step ray-march approach. Keep Godot resource creation and upload on the main thread unless the engine API explicitly supports another ownership model.

## Candidate C: hybrid PSSM + SunField

Retain Godot PSSM for near-field geometry, moving objects, and complex mesh casters. Evaluate SunField/horizon data as a coarse distant-terrain or broad-static-occlusion contribution.

Advantages:
- Preserves a proven continuously updated path for complex and dynamic geometry.
- Limits the experimental representation to the content it can express well.
- Provides a direct PSSM visual/performance baseline.

Risks:
- Combining two shadow contributions can cause seams, double-darkening, or inconsistent penumbrae.
- The distance split and blending must be stable as the camera and sun move.
- Two systems can cost more than one if their responsibilities overlap.

This is a comparison candidate, not a production decision. PSSM remains unchanged until measured evidence supports a different configuration.

## Benchmark design

### Separate extent from sample density

Use world extents of 512 m, 2 km, 16 km, and 80 km. Run two independent sweeps:

1. **Fixed world-space cell size:** preserve 0.5 m, 1 m, or 2 m cells as the world extent grows. This reveals the real sample-count and memory scaling.
2. **Fixed sample count:** preserve selected grids such as 512², 1024², and 2048² while increasing world extent. This reveals the quality loss and changed shadow reach when cell size grows.

Always report world-space cell size alongside grid dimensions. A 512² field covering 80 km is not equivalent in detail to a 512² field covering 512 m.

### Plane and caster scenes

Use a giant flat receiver plane as a separate GPU coverage/rendering test. It can reveal shadow-map coverage, camera-distance, and rendering behavior, but it does not meaningfully exercise SunField occlusion accuracy on its own.

Add repeatable caster arrangements:
- Isolated pillars at known heights and distances.
- Long walls at multiple orientations.
- Building-like clusters with varied footprints and heights.
- Sparse canopy-like occluders as a stress case for future layered representations.

Keep a receiver-only flat plane baseline so the cost of the receiver geometry is distinguishable from the cost of casters and shadow representation.

### Sun-motion workload

Use deterministic continuous sweeps through azimuth and elevation, including shallow morning/evening angles and high midday angles. Run slow day-cycle and accelerated day-cycle profiles. Measure 10, 30, and 60 sun-direction updates per second while the visible sun transform continues smoothly. Do not disguise a stale shadow field by throttling the sun itself.

### Measurements

Record separately:
- CPU full-build/precompute time.
- CPU per-angle update/query time.
- Geometry-edit invalidation and rebuild time.
- Peak and steady-state memory, including temporary work buffers.
- CPU-to-GPU bytes uploaded and upload duration.
- GPU compute/shader time and total GPU frame time.
- CPU process/frame time and frame-time percentiles.
- Visual error against an independent ray-march reference.

For correctness, report false-lit and false-shadow rates separately, plus shadow-boundary displacement. Cover cardinal and diagonal azimuths, randomized height fields, field edges, shallow elevations, and high elevations. The existing PR 83 diagonal disagreement warning remains unresolved until a reproducible Rust reference test is run.

## World-size arithmetic and guardrails

The current roadmap baseline is 512 m × 512 m at 2 m/cell, or 256² samples. At the same 2 m/cell density:
- 16 km × 16 km requires 8,000² samples.
- 80 km × 80 km requires 40,000² samples.

One dense f32 array at those sizes is approximately 256 MB and 6.4 GB respectively, before height input, output, temporary work buffers, multiple layers, or direction bins. Do not allocate an 80 km full-resolution field as one dense array for a benchmark. Large-world tests must distinguish a large GPU receiver plane from a bounded CPU sample window or multi-resolution/ring representation.

## Decision gate

Do not choose a production architecture until:
1. The current SunField recurrence is compared against an independent ray-march reference and its diagonal errors are explained.
2. At least one azimuth-binned horizon prototype and one GPU current-direction prototype are compared on the same input scenes, or a documented technical reason rules one out.
3. The hybrid PSSM baseline is captured with identical camera, viewport, resolution, sun vectors, and casters.
4. CPU, GPU, upload, memory, and visual-quality results are recorded separately on target hardware.

No candidate in this document is validated or approved for production. PR 14 makes the next experiments measurable; it does not change runtime rendering.
