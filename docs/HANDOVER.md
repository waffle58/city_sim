# Handover (session closed 2027-01-01, after the first beta)

## Start here
1. Start a session with `/model sonnet` and `/effort medium`: the main session is the **delegator**.
2. Read this file, then [COVERAGE.md](COVERAGE.md) (state of every aspect) and the notes in `docs/handover/` for the
   role you are about to fill. Read nothing else unless the step needs it.
3. First check: `tools/dev.sh build`, then `tools/dev.sh test` (see "Test results").
   Agents from earlier sessions cannot be resumed in a new one: use fresh agents pointed at their role notes.

## Team (definitions in `.claude/agents/`)
| Role | Agent type | Model / effort | Owns |
|---|---|---|---|
| Delegator (1) | main session | sonnet / medium | hands out steps, times and checks agents, commits, pushes |
| World (1-2) | world-builder | opus / high | terrain, water, sky, vegetation shaders, Rust geometry |
| Mechanics, UI (1-2) | game-builder | sonnet / medium; opus override for multi-system work | `godot/tools`, `godot/ui`, `godot/app`, `crates` |
| Planning, design | planner | sonnet / medium | `docs/planning` |
| Research | researcher | haiku / high | docs only |
| Audits | auditor | haiku / high | read-only |
| Records, chores | clerk | haiku / high | updates, board, handover |

Balance: Haiku is nearly free, so give it the gathering and chores. Timers, flushing and pre-refresh rules are in
[AGENT_GUIDE.md](AGENT_GUIDE.md).

## Standing rules from the user
* Agents (delegator not counted): 4 is ideal, 5 the max; a 6th triggers an audit (normal or abnormal).
  With 3 or fewer, try to reach 4 by starting queued work or splitting a big task.
* Agents check in and out: `tools/roster.sh in <name> "<task>"`, `out <name>`, `list` gives the active count.
* Token and usage audits go to haiku (medium or high), including when an agent passes 20 minutes. Research is haiku on high; sonnet if its findings are thin.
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
* Code review pass: due now, in wave A of the next update.

## Token habits (EFFICIENCY.md)
* Biggest waste: long-lived agents (150-240k context re-read every step). One step per agent, then notes and a fresh one.
* Grep then ranged reads; never re-read an unchanged image or rerun an unchanged build; one ~1000 px contact sheet.
* Do not resume a finished heavy agent for a small job.

## Git
* Work branch `overhaul` (local only; its history has files over GitHub's 100 MB limit, so do not push it).
* `overhaul-clean` is pushed to remote `sim_test` (github.com/waffle58/city_sim, **public**). It omits `BACKUP/`
  (ignored) and `mapssources/presets/cape_flattery.csmap` (236 MB, keep the local copy). To update it: temporary index, add all,
  `git rm --cached --ignore-unmatch` the map file, `commit-tree` on top of `overhaul-clean`, push with
  `-c http.version=HTTP/1.1 -c http.postBuffer=1048576000`. Agents never commit; the delegator does.
* `main` is untouched.

## Key commands
* `tools/dev.sh build | import | godot <args> | test | export`; `cargo test -p sim -p city_bridge`
* Bench: `tools/dev.sh godot res://dev/bench.tscn -- --label=x --views=a,b --no-fly --time=14.0` (RX 580, 1080p, 60 fps)
* Release export: `tools/dev.sh export` writes `target/export/CitySim.exe`. Ship the whole folder (about 790 MB).
  Export templates live in `target/export_templates`; deleting `target/` means fetching them again.
  The exe saves to `saves/` beside itself.
* The `road_surface.gdshader` import error is stale editor cache, harmless.

## Current state (2027-01-01, First City wave 1-2 and wave 2, in progress)
* Base: first beta `0.05-26-Overhaul-Beta` (save version 26). Wave 1-2 and wave 2 work is **uncommitted** on `overhaul` (about 50 modified and 26 untracked files). Nothing committed or pushed this session.
* Done per handover notes (checks partly open): A06 split, A07 id rule, C5 city comforts, M2 part 1 with exits, roads R1-R4 with the ramp grade fix, seafloor depth, W1 water verdict (PASS WITH CONDITIONS, stand-in judge). Details in [COVERAGE.md](COVERAGE.md), "Next update".
* Open: plains ground, forest seam, morning sea (8 h), ramp wedge look, M2 edge scenery, Hoko link (deferred), W2 trench (`sea_test` FAILS), and save findings S4, S5. Save recovery fixes (savefix2) has no result note yet.
* Not run: the wave-end full test run, still to come. Most per-item reruns are also not recorded.
* Next: W2 trench, then W3 (gate) per the W1 verdict; A08 after A07.
* Cleanup (A05) approved by the user; build table done, delete checks not run. Audit: [planning/audit_wave1.md](planning/audit_wave1.md).
* `Play.cmd` is modified; its export check is unverified.

## Terrain: done (agent's tests)
Clipmap, culled grid, 12 ground materials with stochastic tiling, sun/sky/haze by hour. No cracks; 2.5-3.0 ms.
Heights match lidar (median error 0.01 m on land), template not reshaped; cape cliffs are 50-70 degrees in the data.
Water and foliage include `terrain_clipmap.gdshaderinc` and call `terrain_height(xz)`; river beds come from control G.
Open: far canopy (foliage), sun shafts, cloud shadows on ground, TAA motion vectors on High preset unchecked.

## Open items
* Beta checks not yet done: see the list in [COVERAGE.md](COVERAGE.md) (overhaul table, "Beta checks").
* Driver timeout crash: [CRASH_2027-01-01.md](CRASH_2027-01-01.md). Not confirmed fixed.
* Bugs: [BUGS_2027-01-01.md](BUGS_2027-01-01.md); items marked Fixed are not all verified.
* Known gaps: no sound; lakes and rivers cannot be edited after placing; no city rename or save as; no minimap or
  recentre; no key rebinding; saving runs on the main thread; tunnels, water underground or pooling, ponds, dams,
  shores and wetlands not done; roads drawn later ignore water.
* `tools/dev.sh` already holds a one-run-at-a-time lock; a game started by `Play.cmd` is outside it.

## Keeping the main session cheap
* Compact often; chat length is a large part of usage.
* Hand record-keeping (UPDATES, COVERAGE, HANDOVER) and petty checks to a low-effort clerk (Sonnet low or Haiku high).
* On each release update: `UPDATES.md` entry and the version comment below `SAVE_VERSION` in `crates/sim/src/save.rs`
  (now `0.05-26-Overhaul-Beta`).

## Role notes
| Role | Notes |
|---|---|
| Roads and tools | [ROADS.md](ROADS.md): highways, start spur, lake tool, elevation and bridges, junction markings; road tools still open |
| UI | [handover/ui.md](handover/ui.md) |
| Water | [handover/water.md](handover/water.md): lakes, rivers, creeks and canals tool |
| Foliage, trees and graphics | [handover/foliage.md](handover/foliage.md), [FOLIAGE.md](FOLIAGE.md): tree tool done; ground-cover painter still open |
| Autosave, exit, tests, export | [handover/persistence-tests.md](handover/persistence-tests.md) |

## Test results
At the beta, `tools/dev.sh test` passed in full (cargo tests, bridge build, every scene in `godot/dev/tests`). At session
close only the bridge build and cargo tests were rerun: the user had the game open. Log in `target/test.log`.
Pictures of the views and the performance figures are in [COVERAGE.md](COVERAGE.md) and the role notes.

## Next session
The next update is **First City (0.06 to 0.09)**, 43 projects. Read, in order:
1. [roadmap.md](../roadmap.md), section "Now": milestones, waves and open decisions.
2. [planning/next_update_plan.md](planning/next_update_plan.md): each project with files, agent, how to verify.
3. [FEEDBACK_beta.md](FEEDBACK_beta.md): the user's playtest notes. These come first.

The research behind it is in [research/next_update/INDEX.md](research/next_update/INDEX.md); many claims there are inferred.
Open decisions for the user are listed in the roadmap and plan: ask before building what depends on them.

Decide architecture in the order given in [planning/architecture_decisions.md](planning/architecture_decisions.md) before building.

State of every aspect: [COVERAGE.md](COVERAGE.md).

Before spawning any agent, read the per-role agent, model and task-size recommendations in [SESSION_AUDIT.md](SESSION_AUDIT.md).
