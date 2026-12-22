# Where everything stands

The hand-over for every port and for Pax Binaria itself, kept in the repo so any machine or session (Mac, Windows PC, cloud) can pick up the work. Update it at the end of each piece of work. Last updated 2026-12-10 (late), from a cloud session.

## Machines and places

- **The Mac:** where the apps are written. It's the origin and the specification for every port.
- **The Windows PC:** "SAL", Windows 11 Home 25H2, 2880×1800 at 225%. Used to build and test the ports.
  - Code is in `D:\src\Labern\<repo>` on a Dev Drive.
  - It's set up by the scripts in [`tools/windows-setup`](../tools/windows-setup).
- **Cloud sessions:** these run Linux. Pax Binaria's CLI, its tests and `binaria-desktop`'s maths all run there. Windows-only code and on-screen checks need the PC.
- **On a new machine,** run `tools/claude/install.sh` (Mac, Linux) or `tools/claude/install.ps1` (Windows) once. That puts the [memory](MEMORY.md) into `~/.claude/CLAUDE.md` and installs the `/pax-binaria` skill, so any session there can be started with **"Pick up Pax Binaria"**. Cloud sessions opened on this repo get both from its `CLAUDE.md`.

## Working agreements

- **The original is the specification.** Each port matches its behaviour, look and wording "as far as humanly possible". It differs only where the platform can't do what the original does, and every such difference is written down.
- **Claude ports; the owner does the user testing.** Claude works without check-ins on routine steps. It asks only for real decisions, or for things only the owner can do: sign-ins, passwords and UAC prompts.
- **Hands off a PC that's in use.** Never send keystrokes or clicks while someone is using it. Verify through logs, screen grabs (`Graphics.CopyFromScreen`), UI Automation reads and tests instead.
- **Only stop processes you started,** by their ID.
- **One branch per port.** Each app's repo gets a short-lived `windows/port` branch, with Windows-only code in a `windows/` folder. It merges back by pull request once it builds and passes user testing. No long-lived forks.
- **Never commit `.claude/`** (local settings).

## Usage: Mac → Windows (Tauri 2)

Repo `Labern/usage`, branch `windows/port`, folder `windows/`. The full write-up is `windows/PORTING.md` on that branch, with a PDF in `windows/docs/`.

**Working, and checked on the PC:**
- the taskbar text before the tray, measured to fit
- the popover from the tray and with Ctrl+E
- live figures, and the black-and-white icon
- the Minimalist style in its Classic and Centred layouts, with the style switcher off

**Since then (2026-12-10):**
- The taskbar, popover placement, full-screen and theme code now comes from `binaria-desktop`. Usage pins it to a commit in `windows/src-tauri/Cargo.toml`, so bump that pin when the crate changes.
- All of Usage's tests pass, and the app compiles.
- This build hasn't been run on screen yet.

**2026-12-11:**
- The taskbar text kept disappearing behind ordinary maximised windows: with the taskbar on auto-hide they fill the screen and were taken for full-screen apps. Fixed in `binaria-desktop` (`is_full_screen`).
- New setting: Menu bar › "Show on taskbar", on by default (`showOnTaskbar`, Windows only). The tray icon stays when it's off.
- The PC now runs the **release build** (`windows/src-tauri/target/release/usage.exe`), which registers itself to open at login (HKCU Run → "Usage"). Rebuild with `npx tauri build --no-bundle` in `windows/`, with Usage quit first.

**For the owner to check:**
- [ ] The taskbar text stays up over maximised windows, and steps aside for a full-screen video or game.
- [ ] Usage opens by itself after signing in to Windows.
- [ ] The taskbar item on the real taskbar: with centred buttons (about 128 px free) it should read "◔ 37%" over "New session 23:29"; left-aligned, the whole line.
- [ ] The taskbar text with an auto-hiding taskbar as it slides in.
- [ ] Ctrl+E on the real keyboard.

**Open:**
- [ ] A sign-out was reported soon after the first sign-in. Likely cause found: the copy signed into on 2026-12-10 was started from the Claude app, whose packaging kept its files in a private copy of AppData, so copies the owner started couldn't see the sign-in. Watch for it recurring now that Usage runs from its own login entry.
- [ ] An installer, Authenticode signing (for example Microsoft Trusted Signing) and the download page, with the visitor's platform highlighted.
- [ ] Fonts: licence Graphik and Canela for Windows, or keep the Inter and Georgia fallbacks.
- [ ] Merge `windows/port` into `master` once the user testing passes.

## Pax Binaria (this repo)

**Name:** Pax Binaria, or Binaria for short. The command is `binaria`. Tagline: *the bit is the lingua franca of computing.* Branding and logo are for later; the owner will lead them.

**Repo:** public at github.com/Labern/pax-binaria. It has **no licence yet**: choose one before calling it open source. Run a trademark search for "Binaria" (UK, EU, US) before using ™ in public.

**What works:**
- `binaria` is now **one native Rust binary** (`crates/binaria`) for Windows, macOS and Linux, with the knowledge base built in. It is built and tested on each machine with `tools/check.sh`. There are no GitHub Actions (owner, Dec 2026: "We build things on each machine"); don't add a workflow.
- It's a proven port of the TypeScript original: the same reports, JSON and Rust, byte for byte, on Usage (`master` and `windows/port`), Combray, Focus and all of Clean (`tools/parity/parity.sh`). The TypeScript in `src/` is frozen and stays only until the first change that makes them differ; then delete `src/`, `test/*.ts`, `package.json` and the parity step in `tools/check.sh`.
- Swift string literals with Windows (CRLF) line endings now read as Swift reads them. Before, `binaria tests` on a Windows checkout wrote Rust that didn't compile; a build on Windows found it. Fixed in both the Rust and the frozen TypeScript, so they still match.
- `tools/prove/usage.sh` turns the Usage proof into one command, run by `tools/check.sh --apps`: translate, compile against the real `core.rs`, run. 41 pass, 0 fail.
- `binaria scan`, `design`, `tests` (Swift → Rust) and `checks`.
- 41 of Usage's 58 tests translate, compile against the real port and pass.
- 53 of Combray's 122 tests translate (no port yet to run them against).
- `crates/binaria-desktop`: the Windows shell code, used by Usage.

**Next, in order:**
1. More ready-made modules in `binaria-desktop`: global shortcuts, open at login, and the keychain as Windows Credential Manager.
2. Closures and collections in the test translator, in the Rust tool. This retires the TypeScript (see above). Measure it with `tools/prove/usage.sh`: trailing closures alone hold back 8 of Usage's 17 ignored tests; Combray's biggest blockers are `Archive.save(…)` methods (18) and `=` assignments (15).
3. Rust and C++ readers plus a Swift writer, for Windows → Mac. A C++ writer too (the owner wants C++ available everywhere; Rust → C++ can be transpiled later).
4. Generating screens from SwiftUI, checked by screenshot.
5. Linux/UNIX as a full target.

**Later (owner's idea, 2026-12-10), for the site:** a tutorial on the site where the visitor builds the app on the site itself, shown proving itself by building itself on the other platform. Pax Binaria's own TypeScript → Rust port, proven by `tools/parity/parity.sh`, is the first worked example. Noted in `docs/site-copy.md`.

**Platforms, in the owner's words "truly the Universal Bit, the peace of the bit":**
- now: Mac, Windows and Linux/UNIX
- then: iPhone, iPad and Android, and Linux more generally

The knowledge base has a Windows, Linux and iOS answer per feature. Android (and iPadOS where it differs from iOS) needs adding.

**Worked example (owner's idea, 2026-12-10):** Usage shown on both platforms, side by side, with how its Swift became Rust, layer by layer:
1. the logic, with its tests
2. the screens, from their numbers
3. the platform parts, from `binaria-desktop`

Keep it simple: one way to run it, with or without AI, that gets your app onto another platform. It needs Mac screenshots of Usage from the owner; the Windows ones can be grabbed on the PC.

**Positioning:** most people make web apps rather than separate native apps, because native per platform costs too much. Pax Binaria makes native affordable, and allows a mix: Usage on Windows has a native shell with web-drawn screens.

**Next, on the Mac, led by the owner:** the logo, then the company site, with Pax Binaria added as a product. The drafts are in `docs/site-copy.md`.

## The next ports

| App | Repo | Notes |
|---|---|---|
| Focus | `Labern/Clean`, branch `focus/feat-desktop-app`, folder `focus/` | The repo holds several apps, so point `binaria scan` at `focus/`. It uses Carbon (hot keys), WebKit and UserNotifications. |
| Combray | `Labern/Combray` | SwiftUI with SQLite (GRDB), audio, the keychain and a local server. |
| Visualiser | `Labern/afterglow` | Already C++ with CMake. On Windows: clang, Ninja and Direct3D 12 or Vulkan. Pax Binaria's scanner doesn't read C++ yet. |

## Logo (22 Dec 2026)

Chosen by the owner: the dove whose tail and back wing are ones and zeros and whose head and front wing are solid, in a rounded square. Files in `docs/logo/`: `pax-binaria-logo.svg` is the logo, `-small` (fewer, bigger digits) is for footers and icons under about 40 pixels, `-clear` has no ground, `pax-binaria-dove.svg` is the dove alone. Do not redraw it.
