# Minimum playable city

Marks: **seen** = page fetched; **snippet** = search summary only; **inferred** = our judgement (numbers so marked are design proposals); **code** = read in crates/sim. No pictures saved.

## What the sim has today (code)
- `sim.rs`: citizens with households, couples, names, aptitude, deaths; growth is random, capped by `population_cap`, paid from a `food` counter.
- `Site {pos, kind: residential/commercial/industrial/service}`; civs pick a random site, walk at 8 m/s. No homes-to-jobs link, lots, money, demand or utilities seen.
- `pathfinding.rs`: Dijkstra on road nodes, one-way aware, cost = length, speed, rise. No congestion, turn cost or lanes; fresh vectors per query. `move_civs` routes synchronously on arrival.

## 1. Zoning and lots
- Seen: CS2 has fill, marquee and cell-paint tools, right-click de-zone, repaint without de-zoning ([CS2 zones](https://www.paradoxinteractive.com/games/cities-skylines-ii/features/zones-signature-buildings)).
- Smallest (inferred): R/C/I paint along road frontage; cells about 8 m, up to 4 deep (CS cell size unverified); lots 1x1 to 2x3; marquee plus right-click erase, like the tree brush.
- Wait: office, mixed use, densities, districts. Curved-road cell merging beyond "drop overlapping cells".
- Traps: recompute cells only for edited segments; lot overlap via spatial hash; batch buildings (MultiMesh per mesh).
- Real life: EPA planning benchmark lot 5,000-8,000 sq ft, about 460-740 m2 (snippet, [EPA appendix B](https://www.epa.gov/sites/production/files/2017-03/documents/appendix-b-benchmarks-used-in-conservation-planning.pdf)).

## 2. Growth and levels
- Seen: levels 1-5; higher level means higher upkeep and rent; looks change every other level ([CS2 zones](https://www.paradoxinteractive.com/games/cities-skylines-ii/features/zones-signature-buildings)).
- Snippet: CS1 level depends on education, land value, nearby services; pollution and noise block it ([CS1 zoning diary](https://admin-forum.paradoxplaza.com/forum/developer-diary/cities-skylines-dev-diary-2-zoning.804803), [guide](https://guidestrats.com/cities-skylines-how-to-get-skyscrapers/)).
- Smallest (inferred): empty lot, construction, occupied; 3 levels from service coverage plus land value; abandoned if power/water/jobs missing for a while.
- Wait: levels 4-5, rent, signature buildings. Traps: evaluate a slice of buildings per tick; add hysteresis so levels and abandonment do not flicker.

## 3. Population and demand
- Seen: R demand rises with newcomers and jobs, falls with unemployment and empty homes; C needs goods, purchasing power, workers; I needs workers, commerce need, resources; taxes shift it ([CS2 zones](https://www.paradoxinteractive.com/games/cities-skylines-ii/features/zones-signature-buildings)).
- Snippet: CS1's RCI bar is widely misread; it is tied to workers and unemployment ([Skylines Wikia](https://community.fandom.com/w:c:skylines:Zoning)). SimCity 4 formulas unverified.
- Smallest (inferred): three bars from vacant homes, open jobs, jobless share, unmet shopping; tooltip lists the reasons. Move-in only if a home and road link to an outside connection exist. Replaces the food counter.
- Real life: about 2.5 persons per household (snippet, EPA benchmark above).
- Wait: age, education, wealth classes. Traps: keep per-district/city counters updated on change, never rescan all citizens per frame.

## 4. Traffic
- Seen: CS2 routes by time, comfort, money, behaviour; cars spread over lanes, overtake, avoid blockages ([CS2 traffic AI](https://www.paradoxinteractive.com/games/cities-skylines-ii/features/traffic-ai)).
- Snippet: SimCity 2013 shortest-only routing caused jams and needed retuning ([PC Gamer](https://www.pcgamer.com/simcity-traffic-patc/)). IDM car following with MOBIL lane changes is the common agent model ([Treiber/Kesting et al.](https://arxiv.org/pdf/0805.0300)). CCH allows fast re-weighting of hierarchical routing ([Dibbelt et al.](https://arxiv.org/pdf/1402.0402)).
- Smallest (inferred): home-work and home-shop trips; lane polylines with connector curves; IDM following; fixed-cycle lights or stop/yield with node reservation; lane chosen at segment entry; despawn after long stuck.
- Wait: MOBIL overtaking, parking, transit, freight, emergency yielding.
- Performance (inferred, unmeasured): A* over directed lane/segment graph; queue routes with a per-tick budget; cache by origin/destination; add congestion to edge cost; no CH until a benchmark demands it. Cap visible cars (about 1-2k) and treat the rest statistically. Update far vehicles less often. Check whether `nearest_road_node` scans all nodes. Gridlock at junctions: do not enter unless the exit has room.

## 5. Power, water, sewage, services
- Seen: most roads carry cables and pipes, roadside buildings connect automatically; power lines have capacity, water pipes none; imports cover deficits at high cost; shortages cut well-being, health, efficiency ([CO diary 6](https://colossalorder.fi/news/development-diary-6-electricity-water/)).
- Smallest (inferred): road network is the utility network; one power plant, water pump, sewage outlet (downstream pollution later); supply vs demand per connected road component (union-find); icon when short. Then fire, police, clinic, school, garbage as coverage radius along roads, no vehicles.
- Wait: line capacity, groundwater, treatment, service vehicles. Traps: recompute components only on road edits; coverage by one bounded multi-source search, not per building.
- Real life: about 82 US gal (310 L) water per person per day at home ([EPA](https://www.epa.gov/watersense/how-we-use-water), snippet). Electricity per household and sewage factors unverified.

## 6. Money, taxes, costs
- Snippet: taxes are the main growth lever, loans add monthly interest, service trade is an expense ([CS2 economy diary](https://www.paradoxinteractive.com/games/cities-skylines-ii/news/dev-diary-economy-part-one)); Economy 2.0 removed subsidies and raised service upkeep ([diary 2](https://www.paradoxinteractive.com/games/cities-skylines-ii/news/dev-diary-economy-part-two)).
- Smallest (inferred): starting cash; build cost shown on the drag preview; road and building upkeep; tax slider per R/C/I; monthly balance panel; no-money blocks building, not the sim; sandbox toggle.
- Wait: loans, service budgets, policies, production chains. Traps: monthly aggregation from running totals; integer money.

## 7. Time, notifications, info views
- Time controls (pause, 1x, 2x, 3x; build while paused): convention, unverified by source. Fixed sim tick decoupled from frames; 3x must not triple cost per frame (inferred).
- Seen: CS2 pop-up cards draw attention to a new type of problem; its advisor groups Info Views and Notifications ([CO advisor diary](https://colossalorder.fi/news/behind-the-scenes-6-tutorials-advisor/)).
- Smallest (inferred): building icons (no power, water, road, workers, customers), click to jump; views for zones, power, water, traffic, land value using the overlay and legend from 02.
- Traps: icons in one MultiMesh, cluster when zoomed out, rate-limit toasts; update overlay textures on change.

## 8. First minutes
- Seen: CS2 teaches camera, then utilities, roads, zoning as a task list, each unlocking the next; can be switched off ([CO advisor diary](https://colossalorder.fi/news/behind-the-scenes-6-tutorials-advisor/)). Snippet: XP milestones unlock services and info views ([CS2 progression](https://www.paradoxinteractive.com/games/cities-skylines-ii/features/game-progression)).
- Smallest (inferred): map has a highway connection; checklist road, zone R, power, water/sewage, C and I, first tax report; skippable; first house within about 30 s at 1x.
- Wait: advisor library, milestones, unlock tree.

## Build order (inferred)
Road-linked lots and zones; buildings with residents and jobs; demand; commute routing with budget; lane following and junctions; utilities; money; icons, views, checklist. The first three already feel like a game.
