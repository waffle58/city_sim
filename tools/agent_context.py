#!/usr/bin/env python3
"""Context size of each subagent of the newest Claude Code session for this project, largest first.
usage: python tools/agent_context.py [minutes]   (only agents active in the last N minutes, default 30)"""
import json, re, sys, time
from pathlib import Path

root = Path(__file__).resolve().parent.parent
project = Path.home() / ".claude" / "projects" / re.sub(r"[^A-Za-z0-9]", "-", str(root))
if not project.exists():  # the drive letter's case varies
    project = next(p for p in project.parent.iterdir() if p.name.lower() == project.name.lower())
window = float(sys.argv[1]) if len(sys.argv) > 1 else 30
rows = []
for log in project.glob("*/subagents/agent-*.jsonl"):
    age = (time.time() - log.stat().st_mtime) / 60
    if age > window:
        continue
    used = 0
    for line in log.open(encoding="utf-8", errors="replace"):
        try:
            usage = json.loads(line)["message"]["usage"]
        except (ValueError, KeyError, TypeError):
            continue
        used = sum(usage.get(k) or 0 for k in ("input_tokens", "cache_read_input_tokens", "cache_creation_input_tokens"))
    meta = log.with_suffix(".meta.json")
    name = json.loads(meta.read_text(encoding="utf-8")).get("description", "?") if meta.exists() else "?"
    rows.append((used, age, name, log.stem))
for used, age, name, stem in sorted(rows, reverse=True):
    print(f"{used // 1000:4d}k  {'FLUSH' if used > 100_000 else '     '}  idle {age:4.0f}m  {name}  ({stem})")
print(f"{len(rows)} agent(s) active in the last {window:.0f} minutes")
