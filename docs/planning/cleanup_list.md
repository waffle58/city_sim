# Cleanup list (A05)

Measured 2027-01-01 with du on branch `overhaul`. List only: nothing deleted or moved. Owner approves before any action.
A test run is in progress (`target/dev.lock/pid` present): no build, and no delete under `target/` until it ends.

| Path | Size | Action | Risk |
|---|---|---|---|
| tools/mapbake/cache | 2.6 GB | delete and regenerate: `python tools/mapbake/fetch.py` (downloads, keeps existing files) | medium: needs network; confirm sources still reachable |
| target/release | 3.4 GB | delete and regenerate: release build via `tools/dev.sh` (after test run) | low |
| target/debug | 2.9 GB | delete and regenerate: `cargo build` (after test run; not in the plan list) | low |
| target/export | 979 MB | delete and regenerate: `tools/dev.sh export` (after test run) | low-medium: contains `saves/` (227 MB); check it is test output first |
| target/test_worlds | 227 MB | delete (disposable test worlds) after test run | low |
| target/export_templates | 105 MB | keep | high: re-download is slow |
| godot/.godot | 391 MB | delete and regenerate by opening the project in Godot (import cache, git-ignored) | low: close Godot first |
| .git loose temp objects (3 `tmp_obj_*`) | 71 MB | delete the 3 files, or `git gc --prune=now` with no git process running | low |
| .git pack | 3.3 GB | keep | high: shrinking needs history rewrite on a public repo |
| captures/ | 6.1 MB (captures/tests) | already done (plan said 1.2 GB); delete tests/ if wanted | low |
| target/*.csmap old copies | 0 | already done (none found) | none |
| BACKUP/, backups/, resourcetemp/, saves/ (root) | absent | already done (plan said 1 GB, 2.7 GB, 0.7 GB); docs say BACKUP/backups is the user's to flush | none |
| mapssources/ | 376 MB | keep (tracked sources; presets/ 226 MB incl. cape_flattery.csmap, kept per HANDOVER) | high |
| research/ | 71 MB | keep (catalogues tracked; images git-ignored, 67 MB) | medium |
| BUGS.md | 6 KB | keep until docs/AUDIT, BACKLOG, COVERAGE and next_update_plan stop linking it | medium |
| PLANNED_FEATURES.md | 221 KB | keep; linked by 9 docs (AUDIT, BACKLOG, COVERAGE, LEGACY_ROADS, architecture_decisions, legacy_city, next_update_plan, UPDATES, BUGS) | high |
| ROAD_EDITING_DESIGN.md | 18 KB | keep; linked only by PLANNED_FEATURES.md and UPDATES.md | medium |
| ROAD_INTERSECTION_AUDIT.md | 10 KB | delete: no references found | low |
| token-saver.agent.md | 2 KB | delete: only linked from next_update_plan.md (plan text, not a live link) | low |

Summary: regenerate-or-delete candidates total about 10.6 GB (mapbake cache 2.6, target/release 3.4, target/debug 2.9, target/export 1.0, test_worlds 0.2, godot/.godot 0.4, git temp 0.07). Root stale docs total about 0.26 MB. Already done: captures, csmap copies, BACKUP/backups/resourcetemp/saves at root, most git garbage (1.9 GB in plan, 71 MB now).

Order: (1) now: git temp objects, ROAD_INTERSECTION_AUDIT.md, token-saver.agent.md after approval; (2) after the test run: target/test_worlds, target/export, target/release, target/debug, then rebuild with tools/dev.sh; (3) close Godot, then godot/.godot; (4) mapbake cache last, with network.
Verify after any delete: `cargo test`, `tools/dev.sh export` works, and one mapbake fetch resolves; write sizes before and after in the handover.
