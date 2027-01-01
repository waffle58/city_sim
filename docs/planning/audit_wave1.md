# Wave 1 audit (audit1, 2027-01-01)

Read-only audit; no Godot or cargo run (tests running). Sources: next_update_plan.md, handovers a01 a02 a14 a15 m5 roadfix,
code_review.md, FEEDBACK_beta.md, decisions_log.md, w1/notes.md, git status and ls-files. Confirmed = read in files; suspected = inferred.

## Unmet Build or Verify lines

- A01 (done, partial). Confirmed. "By eye in the editor" not done. Screens under 1920x1080 or with Windows scaling not covered.
- A02. Confirmed. One 17.4 ms frame left panning the river with flow on. layout_test not rerun; legend not seen.
- A03. Confirmed. Not started: no handover, no commit.
- A04. Confirmed. Ramp wedge picture not reproduced; GPU driver link unproven. "Closed or listed at A13" still open.
- A05. Confirmed. Build table done (cleanup_list.md). Verify (cargo test, export, rebake input check) not run.
  Stale root docs still tracked: BUGS.md, PLANNED_FEATURES.md, ROAD_EDITING_DESIGN.md. token-saver.agent.md deleted only in the working tree.
  Commit c91bd11 removed just ROAD_INTERSECTION_AUDIT.md.
- A14. Confirmed. Open: beam strength in dense old wood; low-sun open-sky shafts; tree_test assertion; full dev.sh test;
  CPU +0.3-1.0 ms unmeasured.
- A15. Confirmed. Water does not read weather (uniform `wind` clash in water_open.gdshader). Clouds and gusts use mean wind.
  No sun-effect height control. views_test, tools_test and full test not rerun. Regional tree bending not viewed.
- M5. Confirmed. Full bake not run; grassland.py rewrites only COLR, COL1, MASK, ROAD, not trees as the plan asks.
  Driftwood and shore boulders still follow a height shore test (scatter.gd ~274), owned by the active drift agent.
  overview.png and cape_flattery*.webp are stale.
- Roadfix. Confirmed. tools_test rerun not done. R3 (undercuts) and R4 (undo by position) not started.
- W1 (in progress, w1c). Confirmed. "Lake up 2 m" basin bare of trees before water; await fix not run; white streak on trench.
  Owner judgement pending. W2-W7 and C4 held by decisions_log.
- Not started, no handover: A06-A13, A16, M1-M4, M6, B1-B8, C1-C6.

## Loose ends (no owner)

- Save findings S1-S5 (code_review). Confirmed. Only A10 (not started, owns save.rs) would touch them. S2 and S3 unscheduled.
- Ramp wedge (road_structures.gd). Confirmed in code. Roads owner, unscheduled.
- GPU driver timeout link unproven; add_road_node finite check (part of S5). Suspected, low.
- FEEDBACK 3 (water tool quality, W4) and 2 (river lag, A03) not started. Confirmed.
- FEEDBACK "shortcut in project folder" for launch: Play.cmd modified; completeness unverified. Suspected.
- Uncommitted tree at snapshot: about 50 modified, 26 untracked. Confirmed. Conflicts with "commit often".

## Debug leftovers (not deleted)

- godot/dev/_drift_bench.gd and .tscn: belong to the active "drift" agent. Keep.
- godot/dev/proto_water/ and docs/planning/w1/watch_water.cmd: active w1c agent. Keep.
- tools/mapbake: tracked scratch scripts d1-d3, t1-t4, v1-v3, tx, look, frame, check_reg, t3dep. Suspected scratch; check before removal.
- target/dev.lock/pid holds 25828; no matching process seen in tasklist. Suspected stale; check before removal.
- BACKUP/ (moved saves and old map): approved, keep.

## Jobs that can run now (no GPU, no cargo, no shared files)

1. A05 root docs: remove BUGS.md, PLANNED_FEATURES.md, ROAD_EDITING_DESIGN.md, token-saver.agent.md after owner OK. Docs only.
2. S2 and S3 (save.rs, menu.gd delete_save): trash .bak and .tmp with the city; delete .bak only when final exists.
3. Ramp wedge (road_structures.gd only): taper or recolour the bank.
4. R3 (earthworks.rs undercuts): skip only stations near a level meeting.
5. R4 (road_tool.gd _undo_build): use snapshot_roads and restore_roads.
6. Clerk: record this audit in COVERAGE.md and BACKLOG.md (unwrap list closed), docs only.

Hold: A15 water-weather uniform rename (conflicts with w1c water shaders); S4 clock save (bridge and save.rs, conflicts with job 2).
Verification for jobs 2-5 needs cargo test and tools_test after tests finish.
