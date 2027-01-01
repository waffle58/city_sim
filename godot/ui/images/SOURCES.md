# Interface images

| File | Origin | Licence |
|---|---|---|
| `cape_flattery_map.webp` | Title map, drawn here by `python tools/plan_sheet.py title` from `mapssources/presets/cape_flattery.csmap` (baked by `tools/mapbake`; `fetch.py` names the downloads). Heights: USGS 3DEP and NOAA NCEI DEM mosaic. Water and names: USGS National Hydrography Dataset. Woods, rock and sand: ESA WorldCover 10 m 2021 and Meta/WRI canopy height. Roads: the splines supplied in `mapssources/`. Lettering set in Georgia | USGS and NOAA data: public domain. ESA WorldCover: CC BY 4.0, "(c) ESA WorldCover project 2021 / Contains modified Copernicus Sentinel data (2021) processed by ESA WorldCover consortium". Meta/WRI canopy height: CC BY 4.0. Roads and river splines: OpenStreetMap (c) OpenStreetMap contributors, ODbL 1.0, confirmed by the user 2027-01-01 |
| `cape_flattery.webp` | No longer used.  Cropped, recoloured and scaled from the project's own `mapssources/colorsat.png` (aerial imagery supplied with the project) | As supplied with the project; the imagery provider is not recorded there |
| `trees/0.png` to `trees/5.png` | Cards of the tree tool, one per species. Rendered here from the project's own tree meshes by `godot/dev/bake/bake_tree_cards.gd` | As the meshes: see `godot/assets/vegetation/SOURCES.md` |

Icons in `../icons/` and `../theme.tres` were drawn for this project.

`../icons/wind.svg` and `../icons/flow.svg` were drawn for this project.
