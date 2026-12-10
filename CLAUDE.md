# Pax Binaria

Native performance, universal application: Pax Binaria ports apps between platforms in any direction, and proves each port matches the original. See README.md.

- `node --test test/` runs the CLI's tests. It needs Node 23.6 or later, with no dependencies.
- `cargo test` in `crates/binaria-desktop` runs the shell code's tests. Its geometry builds on any OS; `windows` builds on Windows only.
- `node src/cli.ts scan|design|tests|checks <app>` runs the tool. Installed, it's the `binaria` command.
- "Pick up Pax Binaria", or `/pax-binaria`, means: follow `.claude/skills/pax-binaria/SKILL.md`.

The memory (mission, how the ideas came about, logic, decisions, porting lessons):
@docs/MEMORY.md

Where everything stands now:
@docs/STATUS.md

At the end of each piece of work, update `docs/STATUS.md` and add new lessons or ideas to `docs/MEMORY.md`, then push. That's how they reach every machine and session.
