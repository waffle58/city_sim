# Working efficiently with agents

For whoever plans or runs agent work on this project. Quality comes first; these rules cut waste, not checks.

## Team

Three agent types in `.claude/agents/`, which set model and effort. Use as few as the work needs, one at a time by default. The main session is the delegator: sonnet at low effort. It hands out one step at a time with the files and done-condition named, reads only reports and filtered logs, checks results, and makes only trivial fixes; anything bigger goes to an agent. It does not start workflows unless asked.

| Agent | Owns | Model and effort |
|---|---|---|
| world-builder | terrain, water, sky, lighting, vegetation and LOD shaders, frame time, Rust geometry and threading | opus, high |
| game-builder | tools, UI, road types, simulation, tests, importing and packing, materials, icons, overlays | sonnet, medium |
| researcher | fetching resources, research, catalogues, documents | haiku, high |

Choosing a level:

* **Low:** the steps are already written down (convert, rename, catalogue, fill a table, apply a listed fix).
* **Medium:** the goal and contract are clear, the code is not (a UI panel, a tool, a test).
* **High:** a wrong choice is expensive or hard to see (shaders, streaming, threading, file formats, final review).
* If a cheaper agent fails a check twice, move that one step up a model. Do not keep retrying.

Running:

* Full team, when the user asks for it: 1-2 opus (world-builder), 2 sonnet (game-builder, one on UI, one on tools and mechanics), 1 sonnet delegator at low or medium effort (the main session) and 1 haiku (researcher, on demand only). Running in parallel, each owns its own folders. Each takes one finishable step and leaves a written hand-over.
* **Never cut an agent mid-task.** Let it reach a clean point: files valid, build passing, hand-over written. Give each agent one finishable step, so clean points come often. Stop early only if it is causing harm.
* Phases end at a clean point as well, so work can wait there when the daily allowance runs low.
* One reviewer per phase checks all lanes in one pass. Findings go back to the lane that owns the file.

Questions: when an agent asks for information, the delegator passes it to the researcher (haiku, high). Research comes
before token audits. The researcher looks it up, infers the best choice and says why, marking anything unverified.
If it cannot be answered, the delegator takes it to the user.

Keeping busy: with fewer than 4 agents running (delegator not counted), start a queued task or split a big one,
if it will not collide over files and is worth its tokens.

Blocks: terrain or water problems too big to fix in passing (found by a critique, or blocking a sonnet or opus
agent) go back to the delegator, which calls a world-builder back. Agents do not start agents themselves.

Critiques: the researcher also reviews key captures (few, on one small contact sheet, since images are costly) and
its findings go to the delegator, who passes them to the agent owning the files. Keep it busy between research tasks.

The delegator keeps [COVERAGE.md](COVERAGE.md) current, so every aspect is active, queued or planned, and continues
to the next queued step on its own.

## Timers, token checks and flushing

* Strict timer: with every spawn the delegator starts a background `sleep 1200`, and restarts it after each check for as
  long as any agent runs.
* At expiry: `python tools/agent_context.py`. Any agent over 100k (Haiku: 90k) is told to flush: finish the current
  step, write what is done and next, report.
* Pre-refresh: before sending the flush, draft the replacement's brief, so a fresh agent starts as soon as the report
  lands. Never resume a flushed agent. Start a new timer with it.
* Every agent type follows this, including chores and audits. One task per brief.

## Models (balance)

Haiku on high effort is nearly free: use it for research gathering, audits, records and chores (agents `researcher`,
`auditor`, `clerk`). Sonnet: single-system building and planning (`game-builder`, `planner`). Opus: rendering,
multi-system work and hard design (`world-builder`). Never run Haiku on low effort. If Haiku findings come back thin, rerun
that question on Sonnet.

## End protocol

When the user calls the end of a session:

1. The delegator sets a time, documents team, rules, git and state in [HANDOVER.md](HANDOVER.md).
2. Every running agent finishes only its important current step, leaves the build passing, and writes
   `docs/handover/<role>.md`: done, not done, next step, files, contracts with other agents, pitfalls, how to check.
   Detailed but concise, enough that a fresh agent needs no project-wide reread. Then it reports and clocks out.
3. About 5 minutes after the notice, the delegator stops any agent still running, checks the build, updates
   HANDOVER.md and COVERAGE.md, and commits.

## Progress log

`python tools/progress.py --watch 5` rewrites [PROGRESS.md](PROGRESS.md) from the agents' transcripts. It costs nothing, so agents are never asked for status updates. An agent's final report stays under 150 words.

For any other agent, name the model: without one it inherits the project default (sonnet).

## Habits

**Planning**
* Do small or connected work directly instead of starting an agent: each new agent has to read everything again.
* Point agents at [ARCHITECTURE.md](ARCHITECTURE.md), [VISUAL_TARGETS.md](VISUAL_TARGETS.md) and [UI_DESIGN.md](UI_DESIGN.md), naming the sections they need. Do not repeat research that is already in `research/`.
* Check findings in one batch per area, not one agent per finding.
* Use a skill when it fits the step: `run` to drive the game, `code-review` once per finished phase, `simplify` after that. Do not load skills that do not apply.

**Inside a task**
* Search first, then read only the lines needed. Never print whole generated files, asset files or build logs; filter to errors and results.
* Look at pictures as one contact sheet about 1000 px wide. Open a full-size capture only to settle a specific question.
* Group independent steps into one command. Write long results to a file and read the summary.
* Benchmark only the views a change affects; run the full set once at the end of a phase.
* Report results, file paths and problems. Leave out the story of how it went.
