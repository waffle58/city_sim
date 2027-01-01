# Next update research pool

Files:
1. [01_water.md](01_water.md): the Cities: Skylines water bar, real water, cheap fakes
2. [02_wind_and_overlays.md](02_wind_and_overlays.md)
3. [03_roads_junctions.md](03_roads_junctions.md)
4. [04_tunnels_underpasses.md](04_tunnels_underpasses.md)
5. [05_comforts_and_ui.md](05_comforts_and_ui.md): includes the editor Game view problem
6. [06_missing_expectations.md](06_missing_expectations.md)
7. [07_city_basics.md](07_city_basics.md): minimum playable city (zoning, demand, traffic, utilities, money, first minutes)

Marks: seen / inferred; "snippet" means a search summary, not the page itself. Several forum links are not mapped claim-to-thread. No pictures saved; links only, licences unverified.

## Ten most important
1. Water bar: world handles (pick, drag level, move, resize, right-click remove) with live preview (01; Water Features mod, CS2 editor).
2. Water must visibly respond (fill, drain, spill); an animated level lerp can fake it without a fluid sim (01, inferred).
3. Editor Game view: likely the Fixed Size default plus a 1920x1080 window override; reproduce before fixing (05, cause inferred).
4. Fix "river layers lagging" with a profile and a many-rivers benchmark; flow maps cost about two texture fetches (01, 06).
5. Wind view is arrows in one constant direction; make it a terrain-aware speed field on a shared overlay texture (02).
6. Every overlay needs a legend with units, cursor readout and a capture test that proves it draws (02).
7. Players expect Move It-style editing and full undo; CS2 was criticised for lacking both (06).
8. Roads: parallel, grid, replace, toggleable snaps, node drag, sized roundabouts on a node (03).
9. US values: 11-12 ft lanes, 90-180 ft single-lane roundabout, yellow centre, white edge; local grade/radius figures unverified (03).
10. Tunnels: mask-discard hole only at portals, closed bore mesh, headwalls hide edges, minimum cover enforced, no underground view (04).
