# Graphics and World-Rendering Audit — PR 11 (80)

Status: initial source audit; findings are provisional until checked in Godot 4.7.2 and against controlled captures.

## Scope

This audit accompanies PR 11 (80), Shared graphics and world-rendering foundation. It covers the current Godot Forward+ scene, lighting/environment, directional shadows, road and terrain materials/geometry, current mesh rebuild paths, and the future shared renderer architecture. The goal is to replace demonstrably flawed rendering methods while building the architecture needed for a large streamed city.

## Current source observations

### Scene lighting and shadows

- `godot/main.tscn` defines a `WorldEnvironment` with a procedural sky, `ambient_light_source = 3`, `ambient_light_energy = 0.8`, filmic tonemapping, and SSAO enabled (radius 1.0, intensity 1.0, power 1.5, detail 0.2).
- The same scene defines one `DirectionalLight3D`, `light_energy = 1.0`, shadows enabled, `directional_shadow_mode = 1`, maximum shadow distance 150 m, and fade start 0.8.
- The serialized ambient source value is significant: Godot enum value 3 is `AMBIENT_SOURCE_DISABLED`, while value 2 is `AMBIENT_SOURCE_SKY`. The merged PR #68 notes say the scene was corrected to value 2, but the currently fetched `main.tscn` still contains value 3. Treat this as a source/history inconsistency to resolve before interpreting ambient-light tests.
- `godot/editor_ui.gd` exposes live toggles for sunlight, directional shadows, sky ambient, SSAO, and tone mapping, plus a sunrise-to-sunset slider. It also exposes maximum shadow distance and the first PSSM split. These controls are useful diagnostics, but current defaults and UI state must be checked against the actual serialized scene and runtime.
- The scene's directional light transform is serialized as a raw Transform3D. The Graphics panel applies a fixed-tilt daylight path; geographic sun positioning and night lighting are not implemented.
- A shadow test tool is attached to the main scene. PR #76 describes it as a temporary 2 m shadow-casting cube placed on terrain, with a non-shadow-casting placement preview.

### Road and terrain presentation

- `godot/roads.gd` currently fetches a full road-network buffer when the global roads revision changes, constructs a new `ArrayMesh`, generates tangent bases with `SurfaceTool`, and assigns the replacement mesh to one `MeshInstance3D`. It records bridge-fetch, mesh-build, assignment, vertex, and triangle metrics.
- The road renderer batches separate surface families (asphalt, concrete, sidewalk, sidewalk cap, markings, yellow markings) and loads shared material resources. It still performs a network-wide rebuild rather than spatial dirty-region replacement.
- `godot/terrain.gd` uses chunk keys and per-chunk revisions, fetches chunk mesh arrays, constructs ArrayMesh resources with LOD index buffers, and retains MeshInstances in a chunk dictionary. This is a useful existing localized-update behavior to preserve, but its lifecycle is not yet shared with roads.
- PR #71's recorded geometry/material contract corrects graded road normals, uses matching UVs/tangent bases, and distinguishes asphalt world-XZ mapping from road-aligned concrete mapping. Preserve these conventions unless a controlled test demonstrates a defect.
- PRs #70–75 document previous failed or inconclusive lighting/culling experiments. In particular, road back-face culling was reverted after roads disappeared; the road shader currently uses disabled culling, while terrain retains its previously validated culling mode. Do not repeat that experiment without winding validation for every surface family.

## Initial audit findings and questions

1. **Ambient source mismatch:** verify the actual loaded environment value and whether the current scene file is stale or the merged PR #68 correction is absent. Do not tune sun/ambient energy until this is resolved.
2. **Sun transform and direction:** inspect the live light basis and emitted direction, confirm the slider rotation sign, and compare direct-light response on neutral materials with known normals.
3. **Shadow mode and cascade behavior:** establish the exact Godot enum represented by `directional_shadow_mode = 1`; inspect split count, near/far coverage, camera-dependent cascade fitting, stabilization, fade, bias, normal bias, and resolution settings. Do not infer the enum from the integer alone.
4. **Reported artifacts:** reproduce shadow disappearance/flicker and sunrise/sunset instability with fixed geometry and controlled camera/light movement. Separate cascade coverage, depth precision, bias, normal orientation, caster bounds, and material response.
5. **Material response:** inspect shader source and every material resource's albedo, normal, ORM bindings, UV mode, color-space hints, normal/AO enablement, roughness, and culling. The current source history contains prior mismatched tangent/UV and unbound albedo defects; verify current resources rather than assuming all historical fixes are present.
6. **Renderer architecture:** preserve terrain's localized chunk revision behavior as an input to the shared lifecycle. Replace the roads global revision path in PR 12, not by forcing road geometry generation into the terrain implementation.
7. **Performance:** use the current HUD's draw calls, process callbacks, frame time, render CPU/GPU frame time, and engine memory readings. The user's recent observation is 161 draw calls and 3.95 ms process callbacks; this is a baseline observation, not a controlled comparison.

## Replacement-method candidates (not yet selected)

- Keep Godot Forward+ and GPU-native PBR as the baseline unless measured limitations justify a change.
- Evaluate conventional directional shadow mapping with stabilized cascades and improved cascade fitting.
- Investigate SDSM only if it integrates cleanly with Godot's supported rendering path and produces a measurable improvement.
- Compare PCF/filtering choices and tune depth/normal bias systematically.
- Do not adopt VSM as the baseline; cache invalidation with a moving sun and dynamic geometry is a known concern for this project.
- Keep advanced GI, atmosphere, volumetric clouds, and custom compute rendering outside this initial replacement baseline.

## Required evidence before choosing methods

- Repeatable test scene/camera/resolution and fixed caster geometry.
- Morning, midday, and low-sun captures; static and moving sun tests.
- Near/far shadow detail, cascade transition, fade/cutoff, acne, peter-panning, and large-caster tests.
- Neutral material, asphalt, concrete, and terrain comparisons with independently controlled ambient/direct light.
- HUD captures with effects toggled independently; distinguish process callback time, render CPU/GPU frame time, and total frame time.
- Godot 4.7.2 runtime validation and RX 580 measurements before claiming performance wins.

## Open items

- [ ] Confirm the loaded ambient source and reconcile the serialized value/history mismatch.
- [ ] Inspect full environment, directional-light, and shadow settings in the live scene.
- [ ] Inspect all active road/terrain shaders and material resources.
- [ ] Reproduce shadow artifacts using the existing shadow test tool.
- [ ] Build a controlled baseline capture set.
- [ ] Select and implement the replacement lighting/shadow baseline.
- [ ] Define shared spatial region and render-data contracts from current road/terrain data ownership.
- [ ] Prototype safe replacement and stale-result rejection in one renderer path.

