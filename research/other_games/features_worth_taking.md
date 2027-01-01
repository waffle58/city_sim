# Features worth taking from other builders

Collected 2026-12-31. Game facts carry a link. "What we would do better" and "Effort" are our own judgement.
Effort: S = one tool or panel, M = several systems touched, L = a system of its own.
"Seen in picture" means the fact comes from a store screenshot in this folder, not from text.

## Do these first

| Game | Feature | How it works | Why players like it | What we would do better | Effort |
|---|---|---|---|---|---|
| NewCity | Planner mode | Roads are drafted first. Each shows its price with accept and discard buttons, and one button completes all (seen in picture `newcity/planner_mode_with_cost_per_road`). A [patch note](https://steamdb.info/patchnotes/6442538) also names the mode. | Skylines players [ask for road blueprints](https://steamcommunity.com/app/255710/discussions/0/1333474229084137705) so that trial and error does not bankrupt them | Draft roads, terrain and lots together. Show earthwork cost and slope while drafting. | M |
| Anno 1800 | Blueprint buildings | Ghost buildings cost nothing and do not run. The upgrade tool builds them by click or drag. Only unlocked buildings can be placed. ([developer post](https://www.anno-union.com/x-marks-the-spot/)) | Lets players [lay out districts before spending](https://www.anno-union.com/x-marks-the-spot/) | Same draft layer as roads, so one plan holds both | M, shared with the row above |
| BeamNG Road Architect | Lane list per side | Left and right lanes are separate lists. Each lane has type, width and height. Changes show at once on a sample road. ([docs](https://documentation.beamng.com/world_editor/tools/road_architect/profile_editing)) | Not sourced: it is a modding tool | Same data, but edited on the real road, and able to change along its length | M |
| CityEngine | Drag lanes on the road | Drag a lane edge to change width. Drag a lane to move it. Drop it past the kerb line and it becomes sidewalk. ([docs](https://doc.arcgis.com/en/cityengine/latest/help/street-designer-edit-lanes.htm)) | Not sourced: professional tool | Put this in a game, with metres shown and undo | M |
| Transport Fever 3 | Lane tool and free junctions | Lanes split and merge along a road. Roads meet off-centre, in any number. Players set which lanes connect, crossings, turn lanes and signal phases. All optional. ([developer blog](https://www.transportfever3.com/news/dev-blog-episode-3-infrastructure/)) | PCGamesN called it what Skylines 2 fans [have wanted for years](https://www.pcgamesn.com/transport-fever-3/traffic-announcement) | Good junctions by default from the lane data, then the same controls by hand | L |

## Roads and land

| Game | Feature | How it works | Why players like it | What we would do better | Effort |
|---|---|---|---|---|---|
| SimCity 4 with NAM | Drag to convert | A starter piece plus dragging turns a normal road into one of 13 wider types ([docs](https://www.sc4nam.com/docs/feature-guides/network-widening-mod/)) | Not sourced | Drag any profile along an existing road to convert it. No starter pieces. | S |
| SimCity 4 with NAM | Turn lanes and slip lanes by dragging | Ready-made junction sets can be placed, rotated and changed later without bulldozing ([docs](https://www.sc4nam.com/docs/feature-guides/turning-lanes/)) | Not sourced | Pull a slip lane out of a corner. Works at any angle; NAM needs right angles here. | M |
| SimCity 2013 | Spacing guides | Guides appear while drawing and show where the next parallel road should go ([player guide](https://simcityversity.blogspot.com/2013/02/simcity-201-roads-ii.html)) | Not sourced | Guides follow curves and show the lot depth they leave | S |
| SimCity 2013 | Roads carry utilities | Roads carry water, power and sewage ([Wikipedia](https://en.wikipedia.org/wiki/SimCity_(2013_video_game))). The road type also sets how dense its buildings get. | Not sourced | Keep it as default, show it in an underground view | M |
| Workers & Resources | Roads are built in stages by machines | Dirt is free and instant. Asphalt is slow, needs a paver and roller, and dump trucks bring the asphalt. ([player thread](https://steamcommunity.com/app/784150/discussions/0/4041481663548247167)) Players disagree on whether gravel must come first. | Reviews praise its [depth and planning](https://www.gamepressure.com/newsroom/workers-resources-delivers-what-cities-2-fails-and-its-not-commun/z76854) | Visible earthworks, gravel, then paving, as a look only. Make the supply chain optional. | M for the look, L for supply |
| Foundation | Paths appear where people walk | Repeated trips wear the grass into a trail. New homes consider nearby paths. ([PCGamesN](https://www.pcgamesn.com/foundation/roads-desire-paths-city-builders)) | It reads as natural. Some players still [want a road tool](https://steamcommunity.com/app/690830/discussions/0/600769423993795579). | Worn shortcuts on lots and parks only. Never where the player did not expect a road. | S |
| Foundation | Brush-painted zones | Areas are painted freely and villagers choose the house spots ([PC Gamer](https://www.pcgamer.com/uk/foundation-is-a-freeform-medieval-city-builder-with-no-grids-to-follow)) | No grid to fight | Paint land use over real lot lines | M |
| Manor Lords | Uneven plots | The player sets points around an area. It splits into plots, and the count can be changed. Deep plots can hold a back-yard extension. ([Game8](https://game8.co/games/Manor-Lords/archives/451369), from search summary; [wiki](https://wiki.hoodedhorse.com/Manor_Lords/Backyard_extension)) The four-corner rule is unconfirmed. | A Skylines 2 player [names it as the better model](https://steamcommunity.com/app/949230/discussions/0/4511002214529515635). Others find plots [hard to control](https://steamcommunity.com/app/1363080/discussions/0/4524512863775599726/). | Lots cut from the road edge by themselves. Drag a lot line to adjust. Snap to right angles on request. | L |
| Citystate II | Lot preview | Zoning shows lot lines, size and a front arrow before placing (seen in picture) | Not sourced | Add slope and drive access warnings per lot | S |
| Townscaper | Blocks that bend | Uneven four-sided cells plus fitting rules choose parts that match their neighbours ([Game Developer](https://www.gamedeveloper.com/game-platforms/how-townscaper-works-a-story-four-games-in-the-making)) | Not sourced | Use for corner and wedge lots that square buildings leave empty | L |

## Water

| Game | Feature | How it works | Why players like it | What we would do better | Effort |
|---|---|---|---|---|---|
| Timberborn | Water that reacts to building | Since Update 6 water is fully 3D. It flows over buildings, through tunnels and along aqueducts. Sluices work by themselves. ([press release](https://mechanistry.com/press/wonders-of-water-timberborn-update-6-adds-3d-water-physics-new-skyward-engineering-and-official-mod-support)) | Not sourced | We have real rivers and tides to work from. Start with water levels, culverts and flooding on the height map. Full 3D water is not worth its cost here. | L |
| Timberborn | Green banks | Ground near water is green, far ground is bare (seen in picture) | Not sourced | Drive soil wetness, plants and ground colour from distance to water | S |

## Views and feedback

| Game | Feature | How it works | Why players like it | What we would do better | Effort |
|---|---|---|---|---|---|
| SimCity 2013 | Data layers | Maps for water, power, pollution, police and more ([Wikipedia](https://en.wikipedia.org/wiki/SimCity_(2013_video_game))). The matching view opens when a tool needs it. | PC Gamer's review called them [beautiful](https://pcgamer.com/simcity-review) | Same idea, with the building and its cause both named on click | M |
| Foundation, Planet Zoo, Planet Coaster 2 | Drain the world of colour | The world turns pale. Only what matters keeps colour. (seen in pictures) | Not sourced | One shared view system, so a new view is one small data file | M |
| Frostpunk 2 | Far zoom becomes a map | Temperature and district views turn the city into flat colour areas (seen in pictures) | Not sourced | Fade into the map by zoom, with no mode switch | M |
| Frostpunk 2 | Grid only while placing | Hex tiles show in the placement view (seen in picture). Districts [start with six tiles and can grow](https://www.gamepressure.com/frostpunk-2/building/ze115f1). | Not sourced | Show grid and contours only near the cursor | S |
| NewCity | Transit map | City becomes a white map with coloured lines (seen in picture) | Not sourced | Make it printable and shareable | S |
| Tiny Glade | Handles on the object | Arrows for width, height, turning and roof shape sit on the building (seen in picture) | A review says [finding its quirks is the real endgame](https://www.pcgamer.com/games/city-builder/tiny-glade-wont-stop-delighting-me-with-new-discoveries) | Same for roads and lots: pull the kerb, pull the lot line | M |
| Tiny Glade | Edits play out | A developer says it is pleasant to [watch something being built up in front of you](https://80.lv/articles/exclusive-tiny-glade-developers-discuss-bevy-proceduralism-publishers-cozy-games) | As stated by the developer | A short settle for kerbs, signs and trees after an edit. Under 0.3 s and can be turned off. | S |

## Tools and sharing

| Game | Feature | How it works | Why players like it | What we would do better | Effort |
|---|---|---|---|---|---|
| Planet Zoo | One terrain panel | Push, pull, flatten and smooth, with size and strength, beside a ring brush that follows the ground (seen in picture) | Not sourced | Add target height, target slope and live cut and fill volume | S |
| Planet Coaster 2 | Draw and stamp squares | Plazas can be drawn or stamped ([player guide](https://planetcoaster.com/player-guides/building-your-park), from search summary). Update 7 [improved path building](https://worthplaying.com/article/2025/9/2/news/147459-planet-coaster-2-update-7-later-this-month-will-add-improved-path-building-tools-3-axis-grid-rotation-challenge-mode-and-more-trailer). | Path making was still called [fiddly](https://www.gamerguides.com/planet-coaster-2/previews/preview) | Any closed road or path loop can be filled as a paved square | M |
| NewCity, Metropolis 1998 | Building designer | Players design buildings in the game. Metropolis 1998 saves them as shared blueprints with random colours. ([NewCity](https://store.steampowered.com/app/1067860/), [Metropolis 1998](https://store.steampowered.com/app/2287430/), not released) | Not sourced | Later. Same small-file sharing as road types. | L |
| City Bus Manager | Real map data | The play field is [OpenStreetMap](https://store.steampowered.com/app/1364210/) data, including points of interest | The store sells it on playing in your own town | We have a real place in 3D. Name its rivers, capes and roads. | S |

## Looked at, little to take

| Game | Finding |
|---|---|
| Cities XL | Useful pictures of roads on slopes and coasts. One review mentions [three zoning shapes](https://fullcleared.com/?p=2282) without naming them. Free-form zoning is unconfirmed. |
| Tropico 6 | Bridges, tunnels, cable cars and many islands ([store page](https://store.steampowered.com/app/492720/)). No road shaping tool found. |
| Farthest Frontier | Crop rotation, soil fertility, weeds and rocks ([store page](https://store.steampowered.com/app/1044720/)). Good farm pictures, no tool we lack. |
| Highrise City | Claims over 30,000 buildings per city and 15,000 vehicles per scene ([store page](https://store.steampowered.com/app/1489970/)). These are the maker's numbers, not tested. |
| Citystate II | 51 policies with 204 options ([store page](https://store.steampowered.com/app/1352850/)). Deep politics is outside our plan. |
