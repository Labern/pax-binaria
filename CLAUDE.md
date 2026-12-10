# Pax Binaria

Ports apps between Mac, Windows and Linux/UNIX in any direction, and proves each port matches the original. See README.md for the idea and the two problems it exists to solve.

- `node --test test/` runs the CLI's tests. It needs Node 23.6 or later, with no dependencies.
- `cargo test` in `crates/binaria-desktop` runs the shell code's tests. Its geometry builds on any OS; `windows` builds on Windows only.
- `node src/cli.ts scan|design|tests|checks <app>` runs the tool. Installed, it's the `binaria` command.

Where every port and this tool stand, and the working agreements:
@docs/STATUS.md

What earlier ports taught (read this before any port):
@docs/porting-lessons.md

Keep `docs/STATUS.md` current at the end of each piece of work, and add new lessons to `docs/porting-lessons.md`. That way they reach every machine and session.
