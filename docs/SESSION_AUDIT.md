# Session audit, 2027-01-01

Method: scratch script over the delegator and 61 subagent transcripts, deduped by message id. Cost is an estimate at assumed prices: Haiku 0.10/0.50 per million in/out (5x above 100k context), Sonnet 2/10, Opus 4/20, cache read 0.1x, cache write 1.25x input. The "3-4 windows" figure is the delegator's estimate, not checked here.

## Numbers

* Total about $60.7: delegator $12.39 (cache reads $9.24); subagents $48.34 (cache reads $19.2, writes $15.6, output $13.4).
* Requests: delegator 350, subagents 965. Cache reads 122M. Delegator span 277 min; subagent wall median 26 min, max 127. (An overlap count of 19 was dropped: it does not match the roster and was not verified.)
* By model: opus 11 agents $27.58; sonnet 38 agents $20.46; haiku 12 agents $0.29.

| Work type | Agents | Peak max | Over 100k | Cost |
|---|---|---|---|---|
| World | 6 | 208k | 5 | $14.11 |
| Mechanics | 7 | 302k | 3 | $9.11 |
| Testing, fixing and UI | 15 | 187k | 4 | $12.30 |
| Research | 9 | 206k | 4 | $5.19 |
| Planning and design | 5 | 171k | 4 | $4.77 |
| Audit | 13 | 119k | 2 | $2.22 |
| Records | 6 | 87k | 0 | $0.64 |

## Went well

* Haiku chores were nearly free (12 agents, $0.29); one-step sonnet fixes were cheap (overlay paths $0.20, lake bugs $0.26); roster check-ins kept lanes apart.

## What cost most

1. Opus on routine work: 57% of subagent spend. Seven runs ($23.1) were mostly world tweaks and fixes sonnet can do. Costliest: af7b9f56, a tree brush plus UI size check ($5.20, 302k peak).
2. Context growth: 22 of 61 agents peaked over 100k, 3 over 200k. Cache reads and writes are 72% of subagent cost. Bundled briefs drove it.
3. Delegator: 254 of 350 requests over 100k. Spend: replies $4.12, spawns $2.24, git 70 requests $2.73, SendMessage $0.73, build and test $0.64, other shell $0.63, reads $0.52, roster $0.32, disk moves $0.18.
4. Steering: 29 SendMessage steers to 15 agents, including token-refresh wrap-ups at 18:00. Resumes after finishing are not reliably measurable.
5. 27 of 61 agents (17 catch-all claude, 10 general-purpose) ran outside .claude/agents with model overrides, so no scope or hand-back rule. Haiku research was cheap but its findings were rejected.

## Checks on the delegator's observations

* Builders 170-300k: partly; 11 of 28 peaked over 100k, 2 over 200k. Research, planning, audit 75-210k: partly; research 4 of 9 over 100k, planning 4 of 5, audit 2 of 13.
* Haiku audit and records: one haiku audit passed 100k (118k), records peaked 87k. Delegator git and disk work: confirmed. The rerun is not visible here, so unverified.

## Recommendations by work type

Rules for all: one step per brief; hand back at 100k context or 40 requests (hard stop 150k); at most 4 running, 5 max; opus only for design or after sonnet fails twice; keep haiku under 100k.

* Delegator (main): sonnet medium (user setting); compact at 100k; spawn in batches of up to 3; commits, cleanup and logs go to clerk. No new definition.
* World: world-builder, sonnet medium; opus high only for one design step. Change its frontmatter to sonnet, medium.
* Mechanics: game-builder, sonnet medium for systems, low for single tools. No change.
* Testing, fixing and UI: game-builder, sonnet low; brief gives repro and file, or one panel; full test runs and release builds go to clerk. No change.
* Research: researcher, sonnet low; one question per agent; never haiku. No change.
* Planning and design study: new planner; sonnet medium for plans, opus high for design studies only; cap output near 30k tokens (afd65a87 wrote 127k).
* Audit: new auditor; haiku medium for usage and token checks every 20 minutes; sonnet low for code and visual review.
* Records: new clerk; haiku medium (never low, user rule); logs, handover, roster, commits, cleanup; hand back at 50k.

Draft definitions (not created; .claude/ untouched):

    ---
    name: planner
    description: One planning doc or design study per brief, from named docs only.
    model: sonnet
    effort: medium
    ---
    Write one file under docs/planning; no code edits. Read only docs named in the brief. Hand back at 100k context or 40 requests. Report in under 150 words.

    ---
    name: auditor
    description: Usage, token, code and visual audits; read-only.
    model: haiku
    effort: medium
    ---
    Read-only. Usage and token checks stay on haiku; sonnet low for code or visual review. Pictures as one contact sheet; findings as file and line. Hand back at 100k context.

    ---
    name: clerk
    description: Logs, handover, roster, git commits and disk cleanup.
    model: haiku
    effort: medium
    ---
    Do only the chore given. Commit once per finished batch, never per agent; delete only named paths. Hand back at 50k context.

## Cutting the next update's usage (estimates)

* Routine opus to sonnet (about $10), builders handed back at 100k (about $8), delegator compacting and clerk chores (about $4 to $6): about $40 of $60.7 with batching and at most 4 running.

## Delegator's notes (read with the recommendations)

* **Open conflict:** moving world work to sonnet saves money, but the user asked for **less sonnet** and heavier use of
  opus and haiku. "Routine opus" is the audit's judgement; quality was not compared. Ask the user. Until then: opus for
  multi-system or rendering work, sonnet for one-file fixes.
* The new agent definitions are drafts. Creating them needs the user's yes.
* The largest safe saving is smaller briefs: one step each. Several briefs this session bundled many (beta fixes, tree
  tool plus UI sizes), and the delegator wrote them that way.
