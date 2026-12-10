#!/bin/sh
# Puts Pax Binaria's porting lessons into ~/.claude/CLAUDE.md, so every Claude
# Code session on this machine has them. Safe to re-run: it replaces only its
# own block (between the markers) and keeps everything else in the file.
set -e
URL="https://raw.githubusercontent.com/Labern/pax-binaria/main/docs/porting-lessons.md"
DIR="$HOME/.claude"; FILE="$DIR/CLAUDE.md"
START="<!-- pax-binaria:porting-lessons:start (managed by pax-binaria/tools/claude/install.sh; edit docs/porting-lessons.md in the repo instead) -->"
END="<!-- pax-binaria:porting-lessons:end -->"
mkdir -p "$DIR"
LESSONS=$(curl -fsSL "$URL")
[ -f "$FILE" ] && cp "$FILE" "$FILE.bak"
OTHER=""
if [ -f "$FILE" ]; then
  OTHER=$(awk -v s="pax-binaria:porting-lessons:start" -v e="pax-binaria:porting-lessons:end" 'index($0,s){skip=1;next} index($0,e){skip=0;next} !skip' "$FILE")
fi
{ [ -n "$OTHER" ] && printf '%s\n\n' "$OTHER"; printf '%s\n%s\n%s\n' "$START" "$LESSONS" "$END"; } > "$FILE"
echo "Updated $FILE (previous copy in CLAUDE.md.bak)"
