# Performance and engine research

Research snapshot: 2026-12-23. This is an engineering comparison, not a claim that any cited project's private implementation is known. Public developer documentation and source repositories are distinguished from inference.

## Executive assessment

Do not migrate away from Godot based on the current frame-rate regression. The evidence so far says the rendering path introduced with road/terrain rendering is the first suspect, but the tests have not isolated a Godot engine limitation from a project-level renderer or GPU-driver issue. The current application is already using a hybrid architecture: Rust owns simulation and geometry data, while Godot owns the interactive 3D editor, scene, camera, materials, and rendering. That is a reasonable split for a city builder with a strong editing workflow.

A replacement is worth evaluating only if controlled tests show a repeatable engine-level limitation that cannot be worked around cleanly. Bevy is the most natural Rust-native comparison, but it would require replacing much of the editor and authoring workflow. A custom wgpu renderer would offer maximum control and maximum implementation burden. Neither should be assumed faster without a representative benchmark.

## What other city projects demonstrate

### Megacity (Rust + Bevy)

Repository: https://github.com/dzautner/megacity

The project describes a fixed 10 Hz simulation, a 256×256 cell grid, 8×8 spatial chunks, full-rate rendering, LOD-based culling, Bezier road source geometry, grid rasterization for cell queries, and a CSR graph for A* pathfinding. It also uses a modular plugin architecture and Criterion benchmarks for simulation ticks, pathfinding, grid operations, traffic, serialization, and frame rendering.

Useful lessons:
- Simulation tick rate and render frame rate should be independent. City simulation does not need to execute at display refresh rate.
- Chunking should be a shared spatial foundation for queries, visibility, streaming, and LOD rather than a renderer-only patch.
- Keep source road geometry separate from rasterized/query representations and rendering meshes.
- Benchmark major simulation and rendering systems independently.
- Modular subsystem ownership makes profiling and future parallel work easier.

Limits: this is a Bevy project and its architecture is not proof that Bevy outperforms Godot for the same scene, GPU, assets, or camera.

### citysim (Rust renderer)

Repository: https://github.com/sirmmo/citysim

The public project notes that terrain, roads, and buildings live in GPU buffers and are rebuilt only when the city changes. Buildings use instancing, with one draw call per model, and the project includes a frame benchmark mode that reports average frame time and a breakdown.

Useful lessons:
- Treat city geometry as persistent render data; do not reconstruct it every frame.
- Separate simulation changes from rendering uploads. Upload only when source data changes.
- Instancing is useful for repeated building models, but should be applied to repeated assets rather than arbitrary unique road geometry.
- Provide a reproducible frame benchmark and subsystem breakdown.

Limits: this is a compact project and does not establish the correct strategy for a large editable world with interactive road manipulation.

### Pocket City 2: large-city rendering

Developer article: https://blog.pocketcitygame.com/dev-notes-rendering-large-3d-cities-on-mobile-for-pocket-city-2/

The developer experimented with billboards/atlases, combined meshes, chunking, and LOD. The final strategy used combined world meshes in chunks with LOD and visibility filtering. A separate free-roam camera path used original meshes because the combined-chunk strategy performed worse for that perspective view.

Useful lessons:
- Chunk size, camera style, and culling strategy interact; one batching strategy does not win for every camera.
- Chunk-level mesh combination can reduce object and submission overhead, but overly large chunks harm culling.
- LOD is part of the core city renderer, not a late cosmetic feature.
- Keep alternative representations where camera modes have materially different visibility behavior.

### SIMPHL city-builder technical notes

Developer article: https://www.chrismccole.com/blog/city-builder-technical-challenges-of-simphl

The developer describes a Unity city with many building objects and reports that reducing object count mattered more than some mesh/material combination attempts.

Useful lesson: measure scene-object and submission overhead independently from triangle count and shader cost. A simple-looking scene does not guarantee low engine overhead.

## Godot-specific findings

### Godot's own profiling facilities

Godot's Visual Profiler distinguishes rendering CPU time from GPU time. The standard Profiler is needed for scripting and physics work; Visual Profiler does not cover all script/physics CPU work. Built-in Performance monitors expose frame/render counters and custom monitors, but some monitors are debug-only or updated with delay.

References:
- https://docs.godotengine.org/en/latest/tutorials/scripting/debug/debugger_panel.html
- https://docs.godotengine.org/en/stable/classes/class_performance.html

Godot also documents Tracy, Perfetto, and Instruments tracing workflows for engine profiling, but these workflows require building the engine from source. This is useful for engine-level investigation, but is not a lightweight first step for this project.

Reference: https://docs.godotengine.org/en/latest/engine_details/development/profiling/

### Renderer and driver choice

Godot 4 has Forward+, Mobile, and Compatibility renderers. Forward+ and Mobile use RenderingDevice and can run over Vulkan, Direct3D 12, or Metal; Compatibility uses OpenGL. The project currently selects Forward+ and explicitly chooses D3D12 on Windows. Renderer choice is not equivalent to engine choice: test Vulkan and D3D12 separately, and compare Forward+ with Mobile only if the material/lighting features required by the project remain supported.

References:
- https://docs.godotengine.org/en/4.7/engine_details/architecture/internal_rendering_architecture.html
- https://docs.godotengine.org/en/4.6/tutorials/rendering/renderers.html

The current machine's RX 580 and selected D3D12 path make a Vulkan-vs-D3D12 comparison worthwhile. This is a test hypothesis, not a diagnosis.

### GDScript, Rust, and GDExtension

Godot's own documentation recommends GDScript/C# where their performance is sufficient and native GDExtension for performance-heavy code. It also notes that algorithms, GPU work, and engine subsystems are frequent bottlenecks, not necessarily the scripting language itself.

References:
- https://docs.godotengine.org/en/stable/about/faq.html
- https://docs.godotengine.org/en/stable/about/list_of_features.html

The existing split—Rust simulation/geometry and Godot editor/render orchestration—already follows this general pattern. Replacing Godot with Bevy would not automatically remove GPU work or poor data flow; it would replace the rendering and editor systems and require rebuilding the tooling.

### External profiling and GDExtension caveat

Godot's built-in tracing profilers focus on engine builds. Public discussion around profiling GDExtension internals highlights that the engine's built-in profiler may show the GDExtension call as a boundary without exposing the internal Rust/C++ call tree. This reinforces the need for local instrumentation inside Rust modules, not just timing the GDScript call.

References:
- https://docs.godotengine.org/en/latest/engine_details/development/profiling/
- https://github.com/godotengine/godot-proposals/issues/15287

## Recommended architecture for City Sim

1. Keep Rust as the authoritative simulation and geometry layer. Keep the Godot layer responsible for input, editing UI, camera, scene objects, and GPU resource submission.
2. Make the profiler a shared service, but make measurement callsites local to each subsystem. GDScript files report their own callback/rebuild scopes. Rust modules report their own operations through a thread-local aggregator. The bridge only drains Rust samples.
3. Measure Godot-to-Rust call wall time at the GDScript callsite when boundary overhead matters, and measure Rust internals separately. These are inclusive measurements and must not be added together as if independent costs.
4. Track CPU-side work separately from GPU execution. A CPU duration around a draw submission is not a GPU timestamp. Continue to use Visual Profiler and external GPU tools for actual GPU timing.
5. Build representative test scenes and repeatable captures: empty terrain, terrain only, roads only, terrain+roads, camera idle/movement, hover/select, stationary/moving drag, road rebuild. Fix viewport, camera, driver, and scene state.
6. Test both Vulkan and D3D12 on the same Godot build and project settings. Record GPU time, rendering CPU time, script CPU time, frame-time percentiles, draw calls, primitives, and object counts.
7. Only after profiling, test spatial road chunking/dirty-region rebuilds, terrain/road LOD, object count, material/shader cost, and data upload volume as independent hypotheses.

## Engine-choice decision matrix

| Option | Main advantages | Main costs/risks | Fit today |
|---|---|---|---|
| Godot + Rust GDExtension | Mature editor, scene tools, UI, camera/input, materials, cross-platform renderer; preserves current project | Renderer abstraction/engine internals are less controllable; GDExtension profiling needs explicit instrumentation | Strongest practical fit while debugging current regression |
| Bevy | Rust-native ECS and render/app architecture; modular plugins; aligns with Rust simulation and Megacity example | No equivalent built-in full-featured editor workflow; must assemble UI, scene authoring, tools, and content pipeline | Best alternative for a deliberate Rust-first rebuild |
| Custom wgpu renderer | Full control over buffers, batching, culling, GPU memory, render graph | Must build editor, asset pipeline, UI, input, camera, debugging, and rendering features | Only justified by a proven engine limitation and long-term rendering requirements |
| Unity | Mature large-world tooling and broad rendering ecosystem; many city-builder precedents | C#-centric workflow and likely rewrite of Rust/Godot integration; licensing/product constraints must be reviewed | Possible commercial comparison, not the obvious migration from this codebase |

## Decision

Do not switch engines yet. First determine whether the regression is:
- script/bridge CPU time,
- Rust geometry extraction or simulation,
- Godot rendering CPU submission,
- GPU execution or driver behavior,
- excessive render objects/geometry/fragment work,
- synchronization or resource upload stalls.

The immediate experiment is the shared per-script/per-Rust profiler plus renderer/driver comparison. If the CPU-side scopes remain low while GPU time remains high, concentrate on rendering/driver tests rather than rewriting simulation code. If Godot's renderer remains the limiting factor after a minimal controlled scene and driver comparison, build a small Bevy/wgpu rendering prototype with the same terrain and road geometry before considering a migration.
