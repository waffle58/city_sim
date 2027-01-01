# A07 and A08 briefs

Paths are `crates/sim/src` after [a06_split.md](a06_split.md); grep the `fn` name. Run A07 then A08, opus, one agent each.
Both: write the listed tests first, `tools/dev.sh test`, no behaviour change except where stated, events stay off.

## A07 One id rule
**Own:** new `ids.rs`, `sim.rs`, `sim/`, id lines in `lib.rs`, `save.rs`, `bridge/src/api/citizens.rs`, `runner/src/main.rs`.

**Types (`ids.rs`)**
* `CitizenId(u32)`, `HouseholdId(u32)`: `#[repr(transparent)]`, `#[serde(transparent)]`, Copy, Eq, Ord, Hash, Debug.
* `IdKind` tag: Citizen = 1 (legacy value), Household = 2; 3-7 reserved for road node, segment, lot, building, vehicle.
* `IdMap`: `HashMap<u32, u32>` id to row. Never iterate it (determinism). Not saved; rebuilt on load.
* `public_code(kind, id: u32, seed) -> String`: 10 Crockford characters, copied from
  `git show 6731d83^:crates/sim/src/simc.rs` (`public_code_u64`, `derive_odd_key`, `encode_code`).
* Road ids stay `u32`: they already have maps, and typing them would churn all of `roads/`. Deliberate.

**Changes**
* `sim.rs`: `civ_ids`, `civ_surname_from`, `dead_civ_ids`, `household_ids`, member ids use the new types; add private
  `civ_rows`, `dead_rows`, `household_rows`; add `pub fn row_of(CitizenId) -> Option<usize>`, `rebuild_id_maps()`.
* `sim/population.rs`: `spawn_civ`, `kill_civ`, `cull_dead` (rebuild `dead_rows` after trimming), `create_household`,
  `add_member`, `remove_member`, `cull_household_if_empty`, `household_eq_mean`, `civ_household_of`,
  `household_members`, `form_couple`, `household_member_count`: every `.position(` goes through a map.
* `sim/inspect.rs`: `find_by_id` uses maps; `civ_id_display`, `dead_civ_id_display` return `public_code`.
* `sim/road_edit.rs` `spawn_civ_at_node`: returns `CitizenId`.
* Bridge `get_civ_route_buffer`, `spawn_civs_at_road` use `row_of`; GDScript still passes the plain number.
* Runner: input stays numeric; print number and code. `save.rs` `load`: call `rebuild_id_maps()`.

**Tests first:** maps match every column after 2,000 event ticks with deaths, and after save and load; codes are
unique over 1M ids and differ by kind; a dead and an unknown id look up correctly. Done when no id scan is left
(`grep -rn "position(|" sim sim.rs` and the bridge file).

## A08 Households rebuilt
**Own:** `sim.rs`, `sim/`, new `sim/households.rs`, and in `save.rs` only the household and dead-column lines.

**Needs from A07:** the two id types, `IdMap`, `row_of`, and all membership calls already behind
`sim/population.rs` functions, so only their bodies change.

**Types (`sim/households.rs`)**
* `Households { ids: Vec<HouseholdId>, home: Vec<HomeId>, members: Vec<Vec<CitizenId>>, rows: IdMap, next: u32 }`,
  one field `Sim::households` replacing `household_ids`, `member_starts`, `member_ids`, `next_household_id`.
* `HomeId(u32)` with `HomeId::NONE = u32::MAX` (not `Option`, so the column stays plain data). Always NONE until B3.
* Members kept sorted by id, so the list is rebuilt exactly from `civ_household`.
* Methods: `create`, `join`, `leave` (drops an empty household by `swap_remove`), `members -> &[CitizenId]`, `len`,
  `check(civ_ids, civ_household) -> Result<(), String>` (both directions, no duplicates, no empty rows).

**Changes**
* `population.rs`: move household functions out; `bulk_form_couples` uses `members().len()`.
* `check_invariants` and `save.rs` `load` call `check`; delete the packed-list checks in `load`.
* `save.rs` stays version 26 with the same layout (pack on write, unpack on load); `home` is not written until A10.
* Dead keep names: add `dead_civ_surname_from`, filled in `kill_civ`, written through the existing `surname_from`
  column (empty on load: use the id). `find_by_id` uses it for `surname` (today a dead wife reverts to birth name).
* Row order must stop mattering, because A10 loads rows in id order:
  `roll_death_victim` picks the k living ids with the lowest `stable_random` of (id, tick), one pass per death event;
  `cull_dead` drops the oldest by `(death_tick, id)`, not the front rows.
  Seed tests that compare two runs still pass; re-record any fixed value with that reason.
* Bridge and runner: update household calls (`runner/src/main.rs` households command).

**Tests first**
1. 100,000 spawned, paired at 100%, then all killed: time for 100,000 is under 20 times that for 10,000 (release).
2. `check` rejects: member without civ, civ without household, civ in two, empty household.
3. A paired then dead woman keeps her married surname, also after save and load.
4. Same sim with rows reversed (maps rebuilt) gives the same result per id after 2,000 event ticks.
5. Save and load keeps households, members and `next`.

## Prepare for A10 (do not build it)
Columns fixed width, one value per row; no nested or `Option` fields on people. A10 writes bools as `u8`.
| File, shard = id / 10,000 | Columns |
|---|---|
| citizen identity | id, household, surname_from, female, native_born, aptitude, base_eq |
| citizen state | id, eq, pos, target (`civ_route` is not saved) |
| dead | id, eq, death_tick, surname_from |
| household | id, home |

Member lists are not stored: rebuild from identity `household`, then `check`. `next` ids stay in `meta.json`.
A10 finds changed shards by comparing bytes, so A07 and A08 add no dirty flags.
