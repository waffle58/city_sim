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
