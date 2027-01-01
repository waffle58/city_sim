# Decisions while the owner was away (from 2027-01-01)

## Owner instructions
* Run autonomously and decide as needed.
* Water that needs the owner's check is saved and left; work elsewhere. So W2-W7 are held until W1 is judged
  (watch it with `docs/planning/w1/watch_water.cmd` once finished). C4 (tunnels) is held too, since it needs W2.
* Cleanup approved: saves moved to `BACKUP/`, then delete the files in `cleanup_list.md`.

## Decisions taken
* Roads: two fixed-height roads crossing 0.3 to 4.5 m apart are now refused with a reason (code review R2).
* M5 grassland: real grass, farms, marsh and headland (WorldCover, GAP) plus gentle logged land become natural plains,
  92 km2 of the playable square, including invented plains on level ground, a few more near the start. Steep logged
  land stays slash. The start pad keeps forest for about 400 m and its highway for about 100 m.
* M5 painted paths: streets in town grids (Neah Bay and similar, 316 `ROAD` records) are out of the map. Through roads,
  highways, forest spurs and tracks stay. Height sections are byte-identical; the start area did not move.

## Later owner instruction (same day)
* An agent may test and judge for the owner, W1 included. So water no longer waits: a judging agent rules on W1,
  and W2 onward follows if it passes (W2 still needs A06 first). Aim for 4 agents; audit before declaring no work.

## Sea floor depth (seafloor)
* The bed follows real surveys but stayed 3-14 m deep out to 800 m. Now: unchanged within 90 m of the shore (surf, beaches),
  then at least about 14 m at 250 m out, 19 m at 350 m, 24 m at 500 m and 34 m at 1.5 km. A laden freighter draws up to 16 m.
* Real depths past 40 m (343 m in the strait) are squeezed to about 60 m at most, so future piers and bridges stay sane.
  This is not about frame time, which did not change. The real depths are in `BACKUP/map_seafloor_2027-01-01/`.
