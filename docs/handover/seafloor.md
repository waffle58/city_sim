# Sea floor (map bake)

**Done:** `tools/mapbake/seafloor.py`, now the last bake stage (wired in `bake.py`; a full bake was not run). The shipped
`mapssources/presets/cape_flattery.csmap` is swapped, map id `MAP_ID + 2`. The old one is in `BACKUP/map_seafloor_2027-01-01/`.

* Redo in 8 s: `python tools/mapbake/seafloor.py BACKUP/map_seafloor_2027-01-01/cape_flattery.csmap OUT.csmap`. The input must be an
  untreated map. Raise `seafloor.VERSION` when a changed map ships.
* The bed already came from real surveys and was deep offshore (to 343 m). The shallow part was the first 800 m.
* Profile: `SHELF_M` / `SHELF_DEPTH`. Water hides the bed from about 10 m (`murk` 0.45).

| From shore | Median before | Median now | Shallowest 1% now |
|---|---|---|---|
| under 90 m | | unchanged | |
| 150-250 m | 4.8 m | 11.1 m | 6.2 m |
| 250-350 m | 7.3 m | 16.8 m | 11.7 m |
| 350-500 m | 10.3 m | 21.8 m | 16.8 m |
| 500-800 m | 15.2 m | 27.0 m | 22.2 m |
| over 3.2 km | 58.8 m | 52.2 m | 38.1 m |

**Checked:** all sections but HGT0 and HGT1 byte-identical; in those, same encoding and no changed cell on land, in lakes, at river
points or within 90 m of the shore (HGT0). `validate.py` passes, sim tests 192 pass. Start position and default roads the same;
in the game's ground within 300 m each way of the start, only points under the sea differ (nearest 334 m from the centre).
GPU within 0.1 ms in six views. Picture: `docs/planning/seafloor/ingame_before_after.jpg`; new bench view `ocean_high`.

**For ships:** keep them at least 350 m from shore (16 m draught), or dredge; docks nearer than that need dug ground.

**For the water colour step:** open water is now opaque beyond about 200 m from shore, so its brightness there is only
`deep_color` and the sky reflection. The strip inside 90 m still shows sand.

**Not done:** existing saves keep the map stored in them. Docks, ships and depth display do not exist yet.
