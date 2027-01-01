# UI redesign: research notes

Layout ideas only. Draw our own icons and art, or use the sets below; copy nothing from any game. No pictures were downloaded.

## 1. Cities: Skylines II layout

| Element | What the source says | Source |
|---|---|---|
| Toolbar and demand | Zone demand bars sit at the bottom of the screen; the milestone number in a circle to their left opens Progression | [GameSkinny](https://www.gameskinny.com/tips/10-beginners-tips-in-cities-skylines-2/) (search excerpt only; page refused fetch) |
| Economy panel | Opened from a money icon at the bottom right, or Z | unverified (search summary, exact page not identified) |
| Info views | Button at top left, or I; about 33 views; a related view opens with its build menu | [gameplay.tips](https://gameplay.tips/guides/cities-skylines-ii-info-views-guide.html) (search excerpt only; 404 on fetch) |
| 2026 restyle | Toolbar recoloured with rounder shapes; demand bars given more emphasis; more expressive icons | [Paradox, upcoming visual updates](https://www.paradoxinteractive.com/games/cities-skylines-ii/news/upcoming-visual-updates) |

Unverified: build menu tab and asset grid layout, population and money balance positions, all CS2 pixel sizes.

## 2. Proposed layout at 1920x1080 (our own; sizes are design proposals, not sourced)

- **Rail, left:** 56 px wide, 12 px from the edge, vertically centred, 20 px radius. 44 px buttons, 24 px icons, 4 px gaps, thin dividers between groups: build (roads, zones, buildings, terrain, water), views (info, photo), system at the bottom. Active item: accent fill plus a 3 px bar. Name tooltip on hover.
- **Build flyout:** opens beside the rail (x = 76), 320 px wide, height to content, max 640 px. Category tabs on top, 3-column grid of 88 px tiles (icon or thumbnail, name, cost). Only one open; Esc or a second click closes it.
- **Info panel:** right side, 300 px, only when something is selected. Title, 2 to 4 key figures, collapsible sections.
- **Diagnostics box:** bottom left beside the rail, about 240x72 px: population and change, money and change per hour, three demand bars (R, C, I) 8 px wide, 40 px tall. Collapsible. Label each bar so colour is not the only cue.
- **Type:** 14 px body, 12 px minimum, 18 px figures. Scale with one UI-scale setting.
- Keeps the project's existing rule: clickable menus, no key hints.

## 3. Liquid glass in Godot 4, cheaply

Apple describes Liquid Glass as a translucent material that reflects and refracts its surroundings, used for a control layer above content ([Apple Newsroom](https://www.apple.com/newsroom/2025/06/apple-introduces-a-delightful-and-elegant-new-software-design/), search excerpt). We imitate the look, not their assets.

How ([Godot screen-reading shaders](https://docs.godotengine.org/en/stable/tutorials/shaders/screen-reading_shaders.html)):
- `sampler2D screen : hint_screen_texture, filter_linear_mipmap;` then `textureLod(screen, SCREEN_UV, 3.0)`. Godot builds the blurred mips; without a mipmap filter no blur appears.
- In 2D the screen is copied once, at the first node that reads it. Overlapping glass does not see the glass beneath unless a `BackBufferCopy` sits between them. So: never stack glass; draw buttons and tiles as plain translucent fills on top.

Recipe for one shared ShaderMaterial (our own):
1. Blur: one read at LOD 2.5 to 3.5; if blocky, 4 diagonal taps averaged.
2. Tint: mix with a dark blue-grey (about `#141A22`) at 0.65 to 0.75.
3. Edge highlight: rounded-rectangle signed distance; 1 px light rim, brighter at the top left.
4. Refraction: offset UV outward by a few pixels only in the outer 8 to 10 px.
5. Soft shadow from `StyleBoxFlat`, no extra shader.
6. A "solid panels" option (no screen read) for low quality and accessibility.

A reference shader exists: [godotshaders Frosted Glass](https://godotshaders.com/?p=7890), code MIT ([terms](https://godotshaders.com/license/)); images excluded. The fetched excerpt looked incomplete; write our own.

Legibility ([WCAG 2.2](https://www.w3.org/WAI/WCAG22/Understanding/contrast-minimum.html)): text 4.5:1, large text (18 pt, or 14 pt bold) 3:1; aim for 3:1 on icons and bars (SC 1.4.11, referenced there). Check against the worst background (bright sky, snow, water). By my calculation, white text over `#141A22` at 0.7 on pure white gives about 6:1; at 0.6 about 4.4:1, which fails. Keep the tint at 0.65 or more.

GPU cost on an RX 580 (256 GB/s, about 193 GT/s, [search sources such as technical.city](https://technical.city/en/video/Radeon-RX-580); no official AMD page checked):
- Fixed part: one screen copy plus mip chain per frame while any glass is visible.
- Variable part: panel pixels. The rail and box are under 5% of the screen; with flyout and info panel about 22%.
- Estimate: well under 1 ms at 1080p. **Unverified**; measure with `RenderingServer.viewport_set_measure_render_time` with glass on and off, panels open.

## 4. Icons and fonts

| Asset | Licence | Notes |
|---|---|---|
| [Lucide](https://lucide.dev/license) | ISC; Feather-derived icons MIT | Keep the notices |
| [Tabler Icons](https://github.com/tabler/tabler-icons) | MIT | 24 px grid, 2 px stroke, 7,114 icons; **suggested**, widest choice |
| [Phosphor](https://github.com/phosphor-icons/core) | MIT | Several weights, including duotone |
| [Material icons](https://github.com/google/material-design-icons) | Apache 2.0 | Attribution not required |
| [Inter](https://github.com/rsms/inter) | SIL OFL 1.1 | **Suggested**; has tabular figures; reserved font name |
| [Atkinson Hyperlegible Next](https://github.com/googlefonts/atkinson-hyperlegible-next) | SIL OFL 1.1 | Alternative for legibility |

Ship each licence file with the game. Road-specific icons will likely need drawing ourselves, on the same grid and stroke.
