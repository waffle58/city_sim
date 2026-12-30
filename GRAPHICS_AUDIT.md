# Graphics and World-Rendering Audit — PR 11 (80)

Status: initial source audit; findings are provisional until checked in Godot 4.7.2 and against controlled captures.

## Scope

This audit accompanies PR 11 (80), Shared graphics and world-rendering foundation. It covers the current Godot Forward+ scene, lighting/environment, directional shadows, road and terrain materials/geometry, current mesh rebuild paths, and the future shared renderer architecture. The goal is to replace demonstrably flawed rendering methods while building the architecture needed for a large streamed city.

## Current source observations

### Scene lighting and shadows

- `godot/main.tscn` defines a `WorldEnvironment` with a procedural sky, `ambient_light_source = 3`, `ambient_light_energy = 0.8`, filmic tonemapping, and SSAO enabled (radius 1.0, intensity 1.0, power 1.5, detail 0.2).
- **Correction to the initial audit:** Godot 4.7 enum value 3 is `AMBIENT_SOURCE_SKY`, not disabled. Value 1 is disabled and value 2 is constant color. The serialized scene and Graphics-panel check agree: sky ambient is selected. The earlier claim of a source/history mismatch was incorrect and must not drive a code change.
- With `ambient_light_source = SKY` and the default `ambient_light_sky_contribution = 1.0`, the configured `ambient_light_energy = 0.8` and ambient color do not control the sky-derived ambient contribution. The sky's energy and distribution are the relevant inputs. Audit the actual sky contribution and procedural sky response before adjusting energy.
- The scene defines one `DirectionalLight3D`, `light_energy = 1.0`, shadows enabled, `directional_shadow_mode = 1`, maximum shadow distance 140 m, and fade start 0.8. Godot 4.7 defines mode 1 as `SHADOW_PARALLEL_2_SPLITS` (two PSSM cascades), not an unknown mode. Mode 0 is one orthogonal map; mode 2 is four parallel splits.
- The serialized scene omits explicit split, blend, bias, normal-bias, pancake, angular-size, and shadow-filter settings, so engine defaults/project settings are currently part of the visual result. Record effective runtime values rather than assuming defaults across engine versions.
- `godot/editor_ui.gd` exposes live toggles for sunlight, directional shadows, sky ambient, SSAO, and tone mapping, plus a sunrise-to-sunset slider. It also exposes maximum shadow distance and the first PSSM split. The sun slider sets elevation from 5° to 60° and azimuth from -90° to +90°; it never tests below-horizon or night conditions.
- The Graphics panel's sun slider directly overwrites `rotation_degrees` with a simplified fixed-tilt arc. It is a diagnostic control, not a geographic/time-of-day solar model. It also means tests must use the same slider position and avoid relying on the scene's serialized light transform.
- `godot/shadow_test_tool.gd` provides a 2 m cube with asphalt, concrete, and neutral grey choices, plus a non-shadow-casting preview. It is useful but insufficient by itself: it lacks a known multi-size caster set, a fixed calibration floor, labelled distance markers, and automated capture/test states.
- No replacement shadow algorithm has yet been implemented. Godot's built-in PSSM remains the current baseline until controlled comparison proves a better supported configuration.

### Road and terrain presentation

- `godot/roads.gd` requests revision-aware road chunks. Rust builds only chunks whose signatures changed on a worker; Godot converts and uploads at most two changed/removed chunks per frame, then acknowledges them. Tangents are supplied by Rust with a `SurfaceTool` fallback for legacy/malformed data.
- The road renderer batches separate surface families (asphalt, concrete, sidewalk, sidewalk cap, markings, yellow markings) and loads shared material resources. Spatial dirty-chunk replacement is implemented; it is no longer a network-wide rebuild.
- The shared road shader uses Godot's built-in Burley diffuse and Schlick-GGX specular response with back-face culling. It supports albedo/ORM/normal sampling and optional stochastic hex tiling. The stochastic path samples and blends three transformed texture lookups for albedo, ORM, and optionally normal data; this is a likely shader-cost candidate to profile, not automatically a defect.
- Asphalt enables stochastic tiling, uses an 8 m × 8 m material scale, and has a dark neutral tint. Its resource inherits shader defaults for AO and normal maps, so both are enabled unless explicitly overridden; verify the packed map channels and tangent basis.
- Concrete uses road-aligned mesh UVs at a 2 m × 2 m scale, albedo tint 2.3, desaturation 0.82, normal strength 0.65, and explicitly enables both normal mapping and AO. This is not a source discrepancy: later PR #71 planning specifically intended to re-enable the concrete normal and AO maps after geometry/tangent corrections. The remaining question is whether the imported textures, tangent basis, ORM channel packing, and AO strength are correct.
- The shader applies ORM red directly as AO, green as roughness, and blue as metallic. If the ORM red channel contains baked/global darkening or is incorrectly packed, it can compound SSAO and directional shadows. Verify texture import color spaces and inspect channel histograms/visualizations before retaining AO.
- Tangent-space normal maps depend on `SurfaceTool.generate_tangents()` using the exact UVs and normals supplied to each generated road surface. The sidewalk cap deliberately skips tangent generation. Keep this contract or move to a tested alternative such as a generated orthonormal tangent basis; do not change UV projection and tangent generation independently.
- `godot/terrain.gd` uses chunk keys and per-chunk revisions, fetches chunk mesh arrays, constructs ArrayMesh resources with LOD index buffers, and retains MeshInstances in a chunk dictionary. This localized-update behavior is worth preserving, but the current replacement path assigns the new mesh directly to the existing instance and does not stage/retain an old mesh after a failed or invalid build.
- Terrain currently receives a `StandardMaterial3D` from the scene: per-pixel shading, grey-green albedo, culling disabled. It is a simple base material rather than a terrain PBR texture system. There is no dedicated terrain shader or terrain material catalogue in the current path.
- PR #71's geometry/material contract corrects graded road normals, uses matching UVs/tangent bases, and distinguishes asphalt world-XZ mapping from road-aligned concrete mapping. Preserve these conventions unless a controlled test demonstrates a defect.
- PRs #70–75 document previous failed or inconclusive lighting/culling experiments. In particular, road back-face culling was reverted after roads disappeared, then re-enabled after winding corrections in PR #75. The current shared road shader is `cull_back`; validate winding per surface family before further culling changes.


## Problems identified and proposed method substitutions

The table separates source-confirmed issues from hypotheses requiring runtime evidence. Proposed substitutions are the intended direction for this PR, not claims that the new methods have already been implemented.

| Area | Current problem / risk | Proposed replacement or correction |
|---|---|---|
| Ambient configuration | Initial audit incorrectly called enum value 3 disabled. It is Sky. The actual open question is sky contribution/energy balance, not the enum. | Keep `AMBIENT_SOURCE_SKY` for outdoor world lighting. Explicitly set and document sky contribution; tune procedural sky energy/distribution against a neutral calibration scene. Do not switch to flat color ambient as the production solution. |
| Indirect illumination | One global sky ambient term cannot reproduce local bounce or occlusion; SSAO is enabled and may compound darkening. | Near-term: controlled sky-based ambient plus restrained SSAO. Longer-term: evaluate baked/probe-based indirect lighting or a low-cost GI solution only after profiling and scene-scale tests. Do not introduce expensive real-time GI in this PR without evidence. |
| Directional shadows | Current mode is two-split PSSM, 150 m range, 80% fade start, with many effective settings inherited from defaults. Reported artifacts have not been isolated. | Keep built-in PSSM as the supported baseline; compare two versus four splits, tune split distribution, stabilization/fitting, blend, max distance, fade, bias/normal bias, pancake size, and filtering independently. Adopt the best measured configuration. |
| Shadow filtering | Current project relies on Godot's renderer shadow-filter settings; no custom PCF implementation exists. | Use Godot's supported PCF/PCSS quality setting as the first candidate. Avoid custom shadow shaders or RenderingDevice shadow pipelines unless built-in limits are demonstrated. |
| SDSM | Attractive for adaptive cascade distribution but not exposed as a drop-in DirectionalLight3D option in this project. | Do not promise SDSM as the replacement. Treat it as a research-only custom-renderer option with a substantial integration cost; built-in PSSM split tuning is the near-term substitute. |
| Sun/time of day | The debug slider uses a simple above-horizon arc and overwrites the scene transform. | Replace the diagnostic-only arc later with a single authoritative solar-direction function driven by time/date/latitude; for this PR, make test sun vectors explicit and deterministic. |
| Shadow test coverage | One 2 m cube does not expose size-dependent acne, peter-panning, cascade coverage, or distance transitions well. | Expand the test rig to a fixed calibration plane, multiple caster sizes/heights, labelled near/far placements, and repeatable sun/camera presets. Keep the preview non-shadow-casting. |
| Material occlusion | ORM red is applied directly as AO while SSAO is also active. Incorrect or overly strong AO can make surfaces muddy. | Validate ORM channel packing/import settings. Keep AO only when source maps are authored for it; otherwise set AO contribution to neutral (1.0) and rely on restrained SSAO/GI. Do not arbitrarily boost albedo to compensate. |
| Normal mapping | Tangent-space normals rely on matching generated tangents and UVs; wrong import settings or basis can invert/distort lighting. | Keep normal maps only on surfaces with verified UV/tangent basis and correct normal-map import. Validate using a normal-visualization diagnostic and a neutral rough material. |
| Stochastic road shader | Optional stochastic tiling performs multiple samples per map and blending; possible GPU cost, not proven to be a bottleneck. | Keep it as a quality option. Benchmark it against conventional tiling at identical resolution/material settings; use conventional tiling or distance/material LOD where stochastic cost is unjustified. |
| Terrain material | Terrain is currently a simple StandardMaterial3D, with no coherent terrain PBR/material-layer strategy. | Keep a neutral physically based base material for the lighting baseline; introduce a dedicated terrain material/shader system later with explicit albedo/roughness/normal/AO channel contracts. Do not invent terrain detail textures during this lighting audit. |
| Renderer lifecycle | Roads already use worker-built spatial chunks and bounded main-thread uploads. Terrain keeps per-chunk revisions but scans chunk counters after a world revision and assigns each changed mesh directly. | Preserve bounded road uploads. Consider staged terrain replacement and culling/streaming only when terrain editing or profiling requires them; do not confuse this with the lighting-method replacement. |

### Proposed baseline to prototype

1. Godot Forward+ with native PBR material response (Burley diffuse and Schlick-GGX specular) retained.
2. Procedural sky used as outdoor ambient/reflection source, with explicitly documented sky contribution and no compensating albedo multipliers.
3. Restrained SSAO tested both enabled and disabled; AO map contribution independently controlled and validated.
4. Godot built-in directional PSSM shadows, initially two splits, with systematic two-versus-four split and parameter comparisons.
5. Godot's built-in PCF/PCSS filtering quality settings evaluated before any custom shadow pipeline.
6. Deterministic sun direction presets and a repeatable shadow calibration rig.
7. No VSM baseline, no custom SDSM implementation, no real-time GI commitment, and no custom RenderingDevice renderer in this PR unless measurements justify the complexity.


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

- [x] Confirm the serialized ambient source: value 3 is Sky; correct the initial audit's enum mistake.
- [ ] Inspect runtime sky contribution and procedural sky energy/distribution.
- [ ] Validate concrete/asphalt ORM packing, import settings, normal maps, and tangent bases.
- [ ] Inspect full environment, directional-light, and shadow settings in the live scene.
- [ ] Inspect all active road/terrain shaders and material resources.
- [ ] Reproduce shadow artifacts using the existing shadow test tool.
- [ ] Build a controlled baseline capture set.
- [ ] Prototype and benchmark the proposed PSSM/filtering/ambient baseline; do not treat SDSM as a drop-in method.
- [ ] Define shared spatial region and render-data contracts from current road/terrain data ownership.
- [ ] Prototype safe replacement and stale-result rejection in one renderer path.

