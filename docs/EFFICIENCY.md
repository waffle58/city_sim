# Agent efficiency audit: game-builder (UI) vs world-builder

Source: subagent transcripts in `~/.claude/projects/c--Projects-city-sim/5979b65f-8dce-4c55-ba30-ecacb6813e8d/subagents/` (newest session). Counts are per message id. Cache-read is the re-read context, the main cost driver.

| Agent | Msgs | Cache-read | Cache-write | Output | Tool calls | Images | Biggest tool results |
|---|---|---|---|---|---|---|---|
| game-builder, Finish game UI (sonnet) | 18 | 1.37M | 126k | 30k | 30 | 2 | 312 KB `menu_new.png` (full size); 278 KB scratchpad image |
| game-builder, Finish tools and mechanics (sonnet) | 24 | 1.35M | 84k | 15k | 26 | 0 | 13 KB `cat` of several UI files; 7 KB and 6 KB greps and dumps of AGENT_GUIDE and HANDOVER |
| world-builder, Build water renderer (opus) | 14 | 1.02M | 90k | 29k | 25 | 3 | 500 KB `sheet.png` (read 3 times) |
| world-builder, Build terrain clipmap renderer (opus) | 11 | 0.96M | 148k | 53k | 20 | 3 | 585 KB and 513 KB scratch images |

## Answer

Partly true. The sonnet UI agent re-reads about 1.35x the context of an opus world-builder (1.37M vs 1.02M), but it writes less output than the terrain agent (30k vs 53k). It is not heavier per turn (about 76k context per message, against about 73k to 87k for opus). The extra cost comes from more turns and from full-size images.

## Causes

1. Full-size screenshots read into context (311 KB and 278 KB). AGENT_GUIDE asks for one contact sheet about 1000 px wide.
2. Many small Bash calls (22 to 23 per agent), each adding to the re-read context.
3. Large `cat` dumps of UI files and of the guide and handover docs, instead of grep and sed line ranges.
4. Same image re-read by opus water agent (3 times), showing the same issue is not UI-only.

## Fixes

1. Screenshots: always generate a contact sheet about 1000 px wide first; read full-size captures only for one specific question.
2. Batch shell work: one Bash call per step, grep or sed -n for line ranges, no `cat` of whole files.
3. Read the guide and handover by section, not in full, at agent start.
4. Give game-builder a fixed checklist of files per task, so it does not re-scan the UI tree.
5. Cap turns: ask for a summary file and a handback after about 12 tool calls, then delegate the rest to a new agent.

Audit method: script in scratchpad, read-only. No code changed.

## Check 2 (02:07 local, agents active in last 20 min)

Source: same script over subagent transcripts (scratchpad `tokcheck.py`). Cache-read and output are summed per message id; "last ctx" is the latest message's input plus cache.

| Agent id | Role (model) | Msgs | Cache-read | Output | Last ctx | Outliers |
|---|---|---|---|---|---|---|
| a86d8e034f33d75d5 | world-builder, water renderer (opus) | 34 | 3.97M | 110k | 241k | 7 images; `sheet.png` read 6 times; 500 KB Read; 6 Bash errors |
| a9c2a413ff259ba9a | world-builder, foliage (opus) | 41 | 5.43M | 78k | 219k | 10 images; `a.png` read 7 times; same build command repeated 3 times; 5 Bash errors |
| ae9fa691924237287 | game-builder, tools (sonnet) | 65 | 6.93M | 50k | 173k | 350 KB Read; build grep repeated 3 times |
| a3c8e0bb37c2deba7 | game-builder, UI (sonnet) | 32 | 3.22M | 45k | 156k | three full-size images (312, 278, 491 KB) |
| a48ba0ad14bbb7e3b | game-builder, autosave/tests (sonnet) | 9 | 0.44M | 11k | 67k | none |
| a3ec8a775ca813a5d | audit, coverage (sonnet) | 9 | 0.47M | 6k | 68k | none |
| ad9ae1c84c0ae6739 | researcher, bug lists (haiku) | 10 | 0.44M | 8k | 61k | none |
| a3f607d9efec6a13e | researcher, quick token check (haiku) | 3 | 0.07M | 3k | 40k | none |

Fixes:
1. a86d8e034f33d75d5: reuse one contact sheet and stop re-reading `sheet.png`; view a fresh sheet only after a change.
2. a9c2a413ff259ba9a: cache the build result and do not repeat the same build command; re-read `a.png` only after a new capture.
3. ae9fa691924237287: replace full-file Reads of the large UI and docs files with grep and sed line ranges.

Re-check in a few minutes after fixes land.

## Token audit 2027-01-01

| Agent | First prompt | Model | Msgs | Cache read | Output | Last ctx | Min since write | Recommendation |
|---|---|---|---|---|---|---|---|---|
| agent-a0 | Project c:\Projects\city_sim. Read docs/ROADS.md (your lane: | claude-sonnet-5-6 | 11 | 587,445 | 10,350 | 72,503 | 23.6 | finished/idle |
| agent-a0 | Project c:\Projects\city_sim. Read docs/ROADS.md (your lane: | claude-sonnet-5-6 | 21 | 1,779,085 | 25,406 | 117,139 | 1.5 | running: refresh via fresh agent (ctx over 100k) |
| agent-a1 | Project c:\Projects\city_sim. Read docs/handover/foliage.md  | claude-opus-5-6 | 25 | 2,600,294 | 39,033 | 152,356 | 1.4 | running: refresh via fresh agent (ctx over 100k) |
| agent-a2 | Project c:\Projects\city_sim. Read docs/handover/water.md an | claude-sonnet-5-6 | 33 | 2,566,888 | 21,645 | 105,506 | 7.2 | running: refresh via fresh agent (ctx over 100k) |
| agent-a4 | Project c:\Projects\city_sim, a city builder (Godot 4 + Rust | claude-haiku-5-5 | 9 | 381,621 | 7,899 | 61,376 | 3.6 | running: let finish |
| agent-a4 | Project c:\Projects\city_sim. Visual audit only: compare exi | claude-sonnet-5-6 | 5 | 191,506 | 3,059 | 51,081 | 7.4 | running: let finish |
| agent-a7 | Project c:\Projects\city_sim: realistic city builder (Godot  | claude-sonnet-5-6 | 11 | 634,339 | 6,152 | 86,282 | 0.1 | running: let finish |
| agent-a9 | Project c:\Projects\city_sim (city builder; road profiles ar | claude-sonnet-5-6 | 10 | 579,497 | 6,995 | 82,421 | 10.9 | finished/idle |
| agent-ac | Token audit only. Agent transcripts are JSONL files (*.outpu | claude-haiku-5-5 | 10 | 434,257 | 7,826 | 54,220 | 0.0 | running: let finish |
| agent-ae | Project c:\Projects\city_sim. You are the UI lane (godot/ui, | claude-sonnet-5-6 | 12 | 659,103 | 10,612 | 72,112 | 0.5 | running: let finish |
| agent-ae | Project c:\Projects\city_sim. Follow-up to docs/research/veh | claude-haiku-5-5 | 5 | 190,316 | 3,358 | 52,329 | 2.8 | running: let finish |

## Token audit 2027-01-01 (running and recent agents)

| Agent | Status | Model | First prompt | Msgs | Cache read | Output | Last ctx | Wall min | Min since write |
|---|---|---|---|---|---|---|---|---|---|
| a0bf5cce0cc65c807 | running | sonnet-5-6 | Project c:\Projects\city_sim. Read docs/BUGS_2027- | 5 | 190,724 | 4,241 | 58,783 | 12 | 0.0 |
| a40ea5362bba33bca | running | sonnet-5-6 | Project c:\Projects\city_sim. Read docs/BUGS_2027- | 9 | 408,054 | 8,906 | 61,344 | 11 | 1.6 |
| a71b0fe21081884ed | running | haiku-5-5 | Usage audit only. Run python -I C:\Users\waffle\Ap | 5 | 160,100 | 6,430 | 48,977 | 12 | 0.0 |
| af94f8098987424d9 | running | opus-5-6 | Project c:\Projects\city_sim. Read docs/handover/f | 24 | 2,451,028 | 36,788 | 151,106 | 50 | 0.0 |

Finished agents this session: 16 (all handed back). Verdicts: see audit report.
