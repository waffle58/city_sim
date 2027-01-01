#!/usr/bin/env bash
# Active agent count. Usage: tools/roster.sh in <name> "<task>" | out <name> | list
f="$(dirname "$0")/../.claude/agent_roster.log"
case "$1" in
  in)   echo "$(date +%s)|in|$2|$3" >> "$f" ;;
  out)  echo "$(date +%s)|out|$2|" >> "$f" ;;
  list) ;;
  *)    echo 'usage: roster.sh in <name> "<task>" | out <name> | list' >&2; exit 1 ;;
esac
[ -f "$f" ] || { echo "active: 0"; exit 0; }
awk -F'|' -v now="$(date +%s)" '$2=="in"{t[$3]=$1;d[$3]=$4} $2=="out"{delete t[$3]}
  END{for(a in t){n++; printf "%s  %dm  %s\n",a,(now-t[a])/60,d[a]}; printf "active: %d\n",n+0}' "$f"
