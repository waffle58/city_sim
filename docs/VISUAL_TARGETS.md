# Visual targets

Numbers to build and judge against, taken from the checked claims in `research/findings/`. Entries marked *(est.)* are our own estimates, so a better measurement or the satellite image wins.

## Forest

| Thing | Target |
|---|---|
| Species near the cape | western hemlock 75-80% of stems, Sitka spruce 5-10%, redcedar about 10%, red alder 5% in old stands and about 20% in regrowth, Douglas-fir 5% at most |
| Coastal spruce belt | 10-30% spruce *(upper end est.)*, fading inland except up river valleys, none above 610 m |
| Flat wet ground by Lake Ozette | redcedar, with a lower, patchier, lighter canopy; hills carry dense dark hemlock |
| Crown width | conifers 15-25% of height *(est.)*, not the 35-50% of stock game trees; alder clearly wider |
| Height by stand age | 10 m at 20 years, 18 at 30, 25 at 40, 32 at 50, 37 at 60; old coastal spruce averages about 64 m beside 44 m hemlock |
| Visible canopy stems | 600-900/ha young, 250-400/ha at 60 years *(est.)*, 200-250/ha old growth |
| Plantations | nearly uniform height inside one stand |
| Age mix over the map | about half dense young forest, 25-30% maturing, about 10% old, 4-10% open cuts |
| Clearcuts | 10-49 ha, a few to 97 ha, straight edges along roads and ridges; about 12 standing trees and 5 logs per hectare, mostly in clumps; 15-35 m tree strip along every stream |
| Alder | unbroken strips along rivers below 450 m, rounded light-green domes, 30-35 m at most |
| Open Pacific edge | spruce shortened and leaning inland within 100-200 m of the shore *(est.)* |

The tree library has no redcedar yet. Until it does, use a broader, yellower hemlock with a grey spike top.

## Colour (linear base colour)

| Surface | Value |
|---|---|
| Conifer canopy | 0.03-0.05 *(est.)*. The darkest large surface on land |
| Alder / grass | 0.06-0.08 / 0.08-0.12 *(est.)* |
| Dry / wet sand | 0.25-0.30 / about half that *(est.)*, grey-tan, same hue, with a sharp wavy boundary. Never yellow |
| Asphalt | fresh 0.04, worn 0.12. Old roads are clearly lighter than the forest |
| Cape rock | buff-grey sandstone and pebbly conglomerate; darker grey-green at Point of Arches. Never black basalt columns |

## Coast and water

| Thing | Target |
|---|---|
| Sea cliffs | 15-90 m, near vertical, with a shallow rock shelf and breaking water at the foot |
| Hobuck and Tsoo-Yess beaches | about 200 m wide, slope about 1:50, low grass dunes behind, little driftwood |
| Surf on sand | 2-3 foam lines over about 100 m in calm weather, 180 m in an average winter |
| Surf on rock | white collar 5-20 m wide *(est.)* |
| Point of Arches | 30 or more stacks in a line running out to sea |
| Strait shore | mostly rock shelf 50-150 m wide; sand inside Neah Bay |
| Lake Ozette | surface 10.4 m above sea (y = 510.4), 98 m deep, 30.6 km2, three islands |
| Hoko River | about 30 m wide at 8 km from the sea, 35-45 m near the mouth *(est.)*; summer water fills about half the channel, pale gravel bars show; slope 0.002 |
| Sooes River | about 30 m near the mouth *(est.)* |

## Light and weather

* Overcast is the normal look: about 65% of days, 20% broken cloud, 15% clear. Judge every material under overcast first, then sun.
* The noon sun never passes 65 degrees and is 18 degrees in late December. Default screenshot sun: 35-45 degrees.
* Summer mornings: low cloud on the sea and in the valleys, ridges standing above it, gone by midday.
* Ground, bark and roads are slightly damp by default.

## Roads and towns

| Thing | Target |
|---|---|
| SR 112 | narrow shoulders, trees and brush 1-3 m from the pavement, cut banks on the uphill side, no mown verge |
| Hoko-Ozette Road | 6.1-6.7 m of worn pavement *(est.)*, plain concrete bridges about 8.7 m wide |
| Logging roads | 6 m formed width, 3.5-4.5 m of crushed rock *(est.)*, two ruts, grassy centre on unused spurs |
| Neah Bay | about 300-350 houses along one waterfront street with a few blocks behind; 2-3 storeys at most *(est.)* |

## Lessons from Cities: Skylines II's slow launch

* Shadows were about 40 of 88 ms in a published frame capture, with every object casting into every cascade. Skip casters under 2-3 shadow texels *(est.)*, use reduced meshes in far cascades, and keep impostor trees out of the shadow maps.
* Small props with 17,000-100,000 vertices and no reduced version did much of the damage. Any mesh over 500 triangles needs a far version and a cull distance.
* Shadow presets that changed nothing shipped. Every quality setting must visibly or measurably change something, checked by the benchmark.
* Later patches gained 5-18%. Detail levels have to be designed in from the start.
