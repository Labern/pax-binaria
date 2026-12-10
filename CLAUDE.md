# Pax Binaria

Native performance, universal application: Pax Binaria ports apps between platforms in any direction, and proves each port matches the original. See README.md.

- The tool is Rust: `crates/binaria`. `cargo test` there runs its tests; `cargo build --release` gives the `binaria` binary for this OS.
- `tools/prove/usage.sh <usage checkout on windows/port>` proves the translated tests still pass against Usage's real port (41 today). `tools/parity/parity.sh <app>` compares it with the frozen TypeScript original in `src/` (`node --test 'test/*.test.ts'` runs that one's tests).
- `cargo test` in `crates/binaria-desktop` runs the shell code's tests. Its geometry builds on any OS; `windows` builds on Windows only.
- `binaria scan|design|tests|checks <app>` runs the tool (or `cargo run --release -- …` in `crates/binaria`).
- "Pick up Pax Binaria", or `/pax-binaria`, means: follow `.claude/skills/pax-binaria/SKILL.md`.

The memory (mission, how the ideas came about, logic, decisions, porting lessons):
@docs/MEMORY.md

Where everything stands now:
@docs/STATUS.md

At the end of each piece of work, update `docs/STATUS.md` and add new lessons or ideas to `docs/MEMORY.md`, then push. That's how they reach every machine and session.
