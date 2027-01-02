# A09 and A10 briefs

Paths are `crates/sim/src` unless said. Basis: [D2, D3](architecture_decisions.md), [A08 brief](a07_a08_briefs.md).

## Order
1. A08 alone (opus), per its brief. Both steps below need `Sim::households`.
2. Then A09 and A10 together (two opus agents). A09 owns `sim.rs`, `sim/`, `tunables.rs`, `lib.rs`.
   A10 owns `save.rs`, new `save/`, `bridge/src/lib.rs`, `runner`, `names.rs`, `main.gd` and the save tests.
3. A10 touches no file of A09's except `mod` lines. Commit A09 first; version 27 ships with A10.

## A09 Ticks split into systems (M)
**Decided**
* `sim/tick.rs` becomes `sim/systems/{mod,movement,drift,couples,deaths,arrivals}.rs`, run in that order (today's order).
  `tick()` keeps its `(spawned, died)` return.
* `Tunables`: keep `sim_events_enabled` as master (default 0, so old cities stay off). Add u32 switches `move_enabled`,
  `drift_enabled`, `couples_enabled`, `deaths_enabled`, `arrivals_enabled`, all default 1, `#[serde(default = ..)]` to 1,
  settable and listed like the others. The master does not stop movement.
* A switched-off timed system still advances its `next_*_tick`, so switching on causes no burst.
* Slices: only drift. Person is due when `id % p == tick % p`, `p = eq_drift_period.max(1)`; one roll per visit, same
  mean rate as today. By id, not row. The `EVENT_EQ_TRIGGER` roll goes; its number 4 stays reserved.
* Couples, deaths and arrivals are already interval events; no slicing. Movement stays every person until A11.
* No timing wheel yet: nothing has a due time before jobs. B4 adds `next_due`. No `EVENT_*` is renumbered.

**Tests first** (`sim/systems/tests.rs`)
1. Master off: 2,000 ticks move people but change no EQ, household, death or count.
2. Each switch off alone: its column is unchanged, the other systems still act.
3. Drift: within any `p` ticks every living person is visited exactly once, also after deaths reorder rows.
4. Turning deaths on after 10,000 ticks off kills at most `max_death` in the next tick.
5. Two same-seed runs match; re-record fixed drift values, reason "drift is sliced".

## A10 Compact columnar shards [save 27] (L, two agents in turn)
**Layout**
| File | Columns (little-endian) |
|---|---|
| `meta.json` | as now, version 27; `next_site_id` dropped |
| `citizens/alive/NNNNN/identity.bin` | id, household, surname_from u32; female, native_born u8; aptitude, base_eq f32 |
| `citizens/alive/NNNNN/state.bin` | id u32; eq f32; pos, target 2xf32 |
| `citizens/dead/NNNNN/data.bin` | id, surname_from u32; eq f32; death_tick u64 |
| `households/NNNNN/data.bin` | id, home u32 |
| `roads`, `terrain`, `forest` | JSON and map file as now; `sites/` removed |

`NNNNN = id / 10_000`; rows sorted by id; empty shards not written. Members rebuilt from `household`, then `check`.

**Types**
* `save/columns.rs`: header magic `CSC1`, format u32, rows u32, column count u16, then per column name, type tag, byte
  length; then data. `enum Column { U8, U32, U64, F32, F32x2 }`, `write_columns`, `read_columns`. `id` is required, unknown
  columns are skipped, missing ones default. Hand-written with `to_le_bytes`: no new crate, no compression.
* `SaveSnapshot` (owned columns, roads, terrain and forest data, map `Arc`, meta) from `Sim::snapshot()`;
  `SaveSnapshot::write(dir)`. `Sim::save` is both, so callers and `save_new` keep working.
* Changed shards: build the bytes, compare with the same file in the current save; equal means `hard_link`, else write.
  A failed link writes. Files are never modified in place, so `.bak` stays sound. Keep `.tmp`, `complete`, `.bak` as now.
* Bridge: `save_world_async() -> bool` and `poll_save() -> int` (0 idle, 1 running, 2 saved, 3 failed). The in-game Save
  (`main.gd:297`) uses them and writes the clock on 2. `save_world` and `save_world_as` stay blocking. Any save, load or
  exit first joins the running worker.
* `load` accepts 27 only; older says "too old". Delete `migrate_legacy_road_widths`, its tests and version branches.
* Runner: `dump <file.bin>` prints header and rows as text.
* `names.rs`: a test pins length and hash of every name list; appending needs a new list version, never an edit.

**Tests first**, agent 1 (format and `save.rs`)
1. Column round trip for every type; unknown column skipped, missing defaulted, truncated or bad magic is an error.
2. 25,000 people with deaths and households: save, load, save gives identical bytes and equal state per id.
3. Change one person's EQ: one `state.bin` differs, every other citizen file is the same file (linked).
4. A killed save (`.tmp` without `complete`, and `.tmp` complete but not swapped) leaves a loadable city.
5. Version 26 folder is refused with the message.
6. Ignored release test: 1,000,000 rows, print size, full and unchanged write time, read time.

Agent 2 (worker, dump, names, Godot)
1. A snapshot written after further ticks equals the state at copy time.
2. `persistence_test` covers async save and poll; `menu_test.gd:98` reads the new household path.

**Done when** `cargo test -p sim -p city_bridge`, release build, `persistence_test` and `menu_test` pass, and
`docs/handover/a10.md` records the 1M numbers.
