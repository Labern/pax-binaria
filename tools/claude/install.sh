#!/bin/sh
# Puts Pax Binaria's memory (docs/MEMORY.md) into ~/.claude/CLAUDE.md and
# installs the /pax-binaria skill, so every Claude Code session on this machine
# has them and "Pick up Pax Binaria" works. Safe to re-run: it replaces only its
# own block (between the markers) and keeps everything else in the file.
set -e
RAW="https://raw.githubusercontent.com/Labern/pax-binaria/main"
DIR="$HOME/.claude"; FILE="$DIR/CLAUDE.md"
START="<!-- pax-binaria:memory:start (managed by pax-binaria/tools/claude/install.sh; edit docs/MEMORY.md in the repo instead) -->"
END="<!-- pax-binaria:memory:end -->"
mkdir -p "$DIR/skills/pax-binaria"
MEMORY=$(curl -fsSL "$RAW/docs/MEMORY.md")
curl -fsSL "$RAW/.claude/skills/pax-binaria/SKILL.md" -o "$DIR/skills/pax-binaria/SKILL.md"
[ -f "$FILE" ] && cp "$FILE" "$FILE.bak"
OTHER=""
if [ -f "$FILE" ]; then
  # Drops this installer's block, and the older porting-lessons block it replaces.
  OTHER=$(awk '/pax-binaria:(memory|porting-lessons):start/{skip=1;next} /pax-binaria:(memory|porting-lessons):end/{skip=0;next} !skip' "$FILE")
fi
{ [ -n "$OTHER" ] && printf '%s\n\n' "$OTHER"; printf '%s\n%s\n%s\n' "$START" "$MEMORY" "$END"; } > "$FILE"
echo "Updated $FILE (previous copy in CLAUDE.md.bak) and the /pax-binaria skill"
