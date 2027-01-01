# Handover (session of 2027-01-01)

## Start here
1. Start a session with `/model sonnet` and `/effort low`: the main session is the **delegator**.
2. Read this file, then [COVERAGE.md](COVERAGE.md) (state of every aspect) and the notes in `docs/handover/` //Also skim other files like critique md and roads md to aid in delegation
   for the role you are about to fill. Read nothing else unless the step needs it.
3. First check: `tools/dev.sh build`, then the run-all tests (see "Last recorded test results").
   Agents from this session cannot be resumed in a new one: use fresh agents pointed at their role notes.

## Team (definitions in `.claude/agents/`)
| Role | Agent type | Model / effort | Owns |
|---|---|---|---|
| Delegator (1) | main session | sonnet / low | hands out steps, checks, commits, keeps COVERAGE.md |
| World (1-2) | world-builder | opus / high | terrain, water, sky, vegetation shaders, Rust geometry |
| UI (1) | game-builder | sonnet / medium | `godot/ui`, `godot/app` |
| Mechanics/roads (1) | game-builder | sonnet / medium | `godot/tools`, `crates/sim`, `crates/bridge/src/api` |
| Research, critique | researcher | sonnet / low or medium | docs only |
| Token and usage audits | researcher | haiku | docs only |

## Standing rules from the user
* Agents (delegator not counted): 4 is ideal, 5 the max; a 6th triggers an audit (normal or abnormal).
  With 3 or fewer, try to reach 4 by starting queued work or splitting a big task.
* Agents check in and out: `tools/roster.sh in <name> "<task>"`, `out <name>`, `list` gives the active count.
* Token and usage audits go to haiku, including when an agent passes 20 minutes. Research is sonnet.
* The 5-hour usage limit comes first. Commit and push often, via `overhaul-clean`, never `main`.
* Agent questions go to the researcher: research first, infer the best choice; only impossible ones go to the user.
* The researcher also critiques key images (few, small contact sheet). Terrain/water problems too big to fix in passing: call a world-builder.
* Agents cooperate where files meet (terrain/water, terrain/foliage colours, roads/UI, roads/water saves).
* Godot only through `tools/dev.sh` (opens off-screen; `DEV_WINDOW=show` to watch). Never minimized: it stops drawing.
* Road profiles are the signature feature: never lose capability. UI: modular city-builder toolbars, no key hints.
* Every asset logged in its folder's `SOURCES.md` (downloaded, created or combined).
* Large seamless textures, stochastic tiling and breakup; heightmap artifact-free; hand shaping allowed in an own save
  and may be pushed to the template (back it up, keep reproducible).
* Terrain, water, trees and ground cover must be player editable. Conifer forest floor, Cascadia plants, gentle directional wind.

## Token habits (EFFICIENCY.md)
* Biggest waste: long-lived agents (150-240k context re-read every step). One step per agent, then notes and a fresh one.
* Grep then ranged reads; never re-read an unchanged image or rerun an unchanged build; one ~1000 px contact sheet.
* Do not resume a finished heavy agent for a small job.

## Git
* Work branch `overhaul` (local only; its history has files over GitHub's 100 MB limit, so do not push it).
* `overhaul-clean` is pushed to remote `sim_test` (github.com/waffle58/city_sim, **public**). It omits `resourcetemp/`
  and `mapssources/presets/cape_flattery.csmap` (236 MB, keep the local copy). To update it: temporary index, add all,
  `git rm --cached` those two, `commit-tree` on top of `overhaul-clean`, push with
  `-c http.version=HTTP/1.1 -c http.postBuffer=1048576000`. Agents never commit; the delegator does.

## Key commands
* `tools/dev.sh build | import | godot <args>`; `cargo test -p sim -p city_bridge`
* Bench: `tools/dev.sh godot res://dev/bench.tscn -- --label=x --views=a,b --no-fly --time=14.0` (RX 580, 1080p, 60 fps)
* The `road_surface.gdshader` import error is stale editor cache, harmless.

## Terrain: done (agent's tests)
Clipmap, culled grid, 12 ground materials with stochastic tiling, sun/sky/haze by hour. No cracks; 2.5-3.0 ms.
Heights match lidar (median error 0.01 m on land), template not reshaped; cape cliffs are 50-70 degrees in the data.
Water and foliage include `terrain_clipmap.gdshaderinc` and call `terrain_height(xz)`; river beds come from control G.
Open: far canopy (foliage), sun shafts, cloud shadows on ground, TAA motion vectors on High preset unchecked.

## Today's work (9b40a75..d3d3c74)
Lake tool, road elevation and bridges, map views, beach foam, underwater, god rays, canopy light, grass off roads,
autosave and quit prompt, road clipping fixes, planning sheets, vehicle and building research.
The WIP commit 3638beb says build and tests were not re-run. Bugs: [BUGS_2027-01-01.md](BUGS_2027-01-01.md)
(found by reading code; items marked Fixed are not recorded as verified). Uncommitted road and overlay edits exist.

## Running now
Graphics pass 2 (CRITIQUE 5-8, High preset, popping); road bugs and planning sheet; overlay view fixes.

## Role notes
| Role | Notes |
|---|---|
| Roads and tools | [ROADS.md](ROADS.md): highways, start spur, lake tool, elevation and bridges; road tools still open |
| UI | [handover/ui.md](handover/ui.md) |
| Water | [handover/water.md](handover/water.md) |
| Foliage and graphics | [handover/foliage.md](handover/foliage.md), [FOLIAGE.md](FOLIAGE.md): editable scatter not started |
| Autosave, tests, export | [handover/persistence-tests.md](handover/persistence-tests.md): export needs Godot export templates |

## Last recorded test results (not re-run since later work)
`tools/dev.sh test`: Rust 207 pass; most scenes pass; `tool_cost_test` failed on "road is built on real terrain".
[persistence-tests.md](handover/persistence-tests.md) also records `layout_test` failures in a partial run.

## Next session
Work from [COVERAGE.md](COVERAGE.md); audit and model plan in [SESSION_AUDIT.md](SESSION_AUDIT.md).
