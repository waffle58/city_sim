# Session audit, 2027-01-01

## Token use (subagents only; the delegator's own use was not measured)
| Agent | Messages | Re-read (cache) | Written | Final context |
|---|---|---|---|---|
| Roads and tools (sonnet) | 77 | 9.1M | 56k | 188k |
| Foliage (opus) | 54 | 8.6M | 95k | 257k |
| Water (opus) | 45 | 6.8M | 116k | 264k |
| UI (sonnet) | 39 | 4.3M | 47k | 163k |
| Autosave and tests (sonnet) | 22 | 1.4M | 16k | 82k |
| Last haiku check | 5 | 0.2M | 4k | 45k |

Total listed: 30.3M re-read, 0.33M written, over about 90 minutes. Earlier, finished helpers are not listed.
Four long-lived agents account for about 95%.

## Findings
* Cost came from agents kept alive and re-tasked by message, not from model output. Each resume re-reads everything.
* Many mid-task messages added steps and stretched single agents across unrelated jobs.
* Full-size images read by UI (3), water and foliage despite the contact sheet rule.
* Haiku was cheap and useful for audits and critiques; its claims still need checking.

## Rules for next session
* One step per agent. Hand back near 100k context or 30 tool calls; never resume a finished heavy agent.
* Batch the user's small requests into the next agent's brief instead of messaging a running one.
* At most 3 builders at once, plus haiku.
* Images: contact sheet only.

## Order and models
1. Fix `tool_cost_test`, clear trees on the start patch, lake tool button: one sonnet, low to medium.
2. Visual check of everything by haiku on one sheet, and by the user in game. Nothing visual was checked by the delegator.
3. Roads: elevation, bridges, draw map bridge meshes, then road tools: sonnet medium; opus only for terrain holes (tunnels).
4. Editable scatter and ground paint: opus high for ids and rendering, then sonnet for tools.
5. Foliage 0.6 ms over budget, presets, popping, dim interiors: opus high, short.
6. Water beach foam, underwater look, cheap god rays, views toolbar: sonnet medium (opus only if a shader step fails twice).
7. 12-view benchmark, then one code review.
