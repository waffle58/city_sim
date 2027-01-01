"""Write docs/PROGRESS.md from the agents' own transcripts. Uses no model and no tokens.

  python tools/progress.py            write once
  python tools/progress.py --watch 5  rewrite every 5 minutes until the agents finish (4 h at most)
"""
import json
import re
import sys
import time
from pathlib import Path

PROJECT = Path.home() / ".claude/projects/c--Projects-city-sim"
LOG = Path(__file__).resolve().parents[1] / "docs/PROGRESS.md"


def lines(path):
    with path.open(encoding="utf-8", errors="replace") as f:
        for line in f:
            try:
                yield json.loads(line)
            except ValueError:
                pass


def agent(path, finished):
    name, doing, out = "agent", "", {}
    for entry in lines(path):
        message = entry.get("message") or {}
        content = message.get("content")
        if entry.get("type") == "user" and name == "agent":
            prompt = content if isinstance(content, str) else json.dumps(content)
            found = re.search(r"YOUR (?:AREA|FOLDER AND TOPIC):(?:\\n|\s)+([^.\n\\]+)|TOPIC:(?:\\n|\s)+([^.\n\\]{3,40})", prompt)
            if found:
                name = (found.group(1) or found.group(2)).strip()
        if entry.get("type") != "assistant":
            continue
        out[message.get("id")] = (message.get("usage") or {}).get("output_tokens") or 0
        for part in content if isinstance(content, list) else []:
            if part.get("type") == "tool_use":
                given = part.get("input", {})
                doing = given.get("description") or given.get("query") or Path(given.get("file_path", "")).name or part["name"]
    done = path.stem.removeprefix("agent-") in finished
    idle = int((time.time() - path.stat().st_mtime) / 60)
    state = "done" if done else f"working, last step {idle} min ago" if idle < 30 else f"quiet for {idle} min"
    return not done and idle < 30, f"| {name[:40]} | {state} | {'' if done else doing[:90]} | {sum(out.values()) // 1000}k |"


def write():
    runs = sorted(PROJECT.glob("*/subagents/workflows/*/journal.jsonl"), key=lambda p: p.stat().st_mtime)
    text, busy = [f"# Agent progress, {time.strftime('%Y-%m-%d %H:%M')}", ""], 0
    for journal in reversed(runs[-3:]):
        finished = {e.get("agentId") for e in lines(journal) if e.get("type") == "result"}
        rows = [agent(p, finished) for p in sorted(journal.parent.glob("agent-*.jsonl"))]
        busy += sum(active for active, _ in rows)
        text += [f"## {journal.parent.name}: {sum('| done |' in r for _, r in rows)}/{len(rows)} done", "",
                 "| Agent | State | Latest step | Written |", "|---|---|---|---|", *[r for _, r in rows], ""]
    LOG.write_text("\n".join(text), encoding="utf-8")
    return busy


if __name__ == "__main__":
    minutes = float(sys.argv[2]) if sys.argv[1:2] == ["--watch"] else 0
    end = time.time() + 4 * 3600
    while write() and minutes and time.time() < end:
        time.sleep(minutes * 60)
