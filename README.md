<img src="docs/logo/pax-binaria-logo.svg" width="140" alt="Pax Binaria logo: a dove, half of it ones and zeros">

# Pax Binaria

*The bit is the lingua franca of computing.* Pax Binaria: the peace of the bit.

**Native performance, universal application.** The goal for every app: run on as many platforms as possible and give up none of its native performance. Free to all.

Pax Binaria (Binaria for short) ports apps between platforms in any direction. It starts with Mac, Windows and Linux/UNIX, then covers iPhone, iPad and Android. The name is the point: underneath every platform is the same universal bit. The command is `binaria`. It doesn't guess a whole app in one go. It does the mechanical parts for you, and it proves the port matches the original with the original's own tests, numbers and bugs.

Prototype, December 2026. It was built while porting Usage (SwiftUI → Tauri) and checked against that hand-made port.

## The two problems it exists to solve

1. **Move our own apps from Mac to Windows with the most functionality in the least time.**
2. **Do the reverse, and every other direction (Linux/UNIX included), and help others do the same,** so nobody is locked out of a genuinely helpful app because of the computer they own.

### 1. Our apps, Mac → Windows: where the time actually goes

On Usage, translating the logic was the small part. The time went into the platform layer: menu bar text, the popover, the taskbar, sign-in and DPI. Then it went into making the screens match. So the plan attacks those parts in that order:

- **Ready-made platform modules, not just knowledge.** Every Mac idiom we solve once becomes reusable code for the target, so the next port links that code instead of re-solving the problem. The first set is in [`crates/binaria-desktop`](crates/binaria-desktop), taken from Usage's Windows port, which now uses it:
  - menu bar text as a taskbar window, with the room measured
  - popovers that open from the taskbar on any edge
  - stepping aside for full-screen apps
  - the taskbar's light or dark theme

  `binaria scan` names the ready-made code for each feature it finds. Next to add: global shortcuts, open at login, and the keychain as Windows Credential Manager.
- **Screens from numbers.** Write SwiftUI layouts out as HTML and CSS, using the extracted design values. Then compare each screen with the original by screenshot, so "looks identical" becomes a check, not a feeling.
- **Logic, translated and proven.** Translate function by function. The original's tests, translated, show that the port computes the same results.
- **One check list per port** covering logic, screens, platform and bugs. A bug fixed on one platform is re-checked on all of them.
- **Measure it.** Record hours per port. Focus is next. Its time against Usage's is the honest test of whether this works.

### 2. The reverse, and everyone else

- **Linux/UNIX is a full platform, not an afterthought.** macOS is itself a UNIX, so Mac and Linux share more underneath than Mac and Windows do. A Tauri port's Rust core, its tests and its web screens build on Linux unchanged. Linux also runs in the cloud, so much of a port's work can be done and checked there.
- **Two-way by design.** Code is read into a shared middle: behaviour (test cases), look (design tokens), capabilities (platform features) and history (bugs). It's written out from there for the target. Windows → Mac means a Rust, C# or C++ reader plus a Swift writer, on the same middle and the same knowledge base.
- **Native, not a virtual machine.** Today the usual answer to "this app is Mac-only" is a VM or an emulation layer: a whole second operating system, its licence and memory, to run one program, and an app that never feels at home. A port is a native app: it starts in a moment, sits in the taskbar or menu bar like everything else, and uses the platform's own sign-in, notifications and look.
- **What it can and can't unlock.** Porting needs the source code. Pax Binaria lets anyone with the source ship to every platform cheaply: makers, and the communities around open-source apps. It can't port a closed app without its maker. The way to reach those apps is to make porting cheap enough that their makers do it themselves.
- **Built to be shared.** One native binary for Windows, macOS and Linux, written in Rust, with readable output. The knowledge base is a JSON file anyone can extend, and every answer in it is marked as either *learned* on a real port or *known*.

## Why not just a web app?

Most teams that want to be on every platform build one web app and wrap it, because a separate native app for each platform costs too much. The wrapper gives up what makes an app feel at home: menu bar and tray items, popovers, global shortcuts, the platform's own sign-in, notifications and look, and the speed of native drawing.

Pax Binaria makes the native route cheap instead. It also doesn't insist on purity. Usage's Windows port keeps web-drawn screens, inside a native Rust shell that does the platform's parts natively. Pax Binaria lets each app choose where to be native and where to share, and the checks prove it still matches the original either way.

It works **with or without AI**. The `binaria` commands are plain, repeatable tools: scan, extract, translate and check. Whatever they can't do yet is listed with the reason (an ignored test, an unanswered feature), and a person or an AI assistant finishes it from that list.

## What it does today

```
binaria scan   <app> [--target windows|linux|ios|all]       # what the app uses, and each platform's answer
binaria design <app>                                         # every colour, font, spacing, radius and timing, as CSS
binaria tests  <app> --to rust [--rust port.rs] [--use crate::x::*]   # the app's tests, as Rust tests
binaria checks <app> --target windows [--rust port.rs] [--port dir]   # everything the port must prove
```

`binaria` is one native Rust binary, the same on Windows, macOS and Linux. Build it with `cargo build --release` in `crates/binaria` (or `cargo install --path crates/binaria`). `tools/check.sh` builds and tests it on the machine you are on; there are no GitHub Actions. Its knowledge base is built in; `--knowledge <file>` uses another copy.

The first version was TypeScript (`src/`, run with Node 23.6 or later). The Rust tool is a port of it, and was proven the way Pax Binaria proves any port: on Usage, Combray and Focus it writes the same reports, JSON and Rust, byte for byte (`tools/parity/parity.sh`). Rust is now the one to change; the TypeScript stays only until the first change that makes them differ.

- **scan** classifies each source file as plain logic, screens, platform code or tests. It then finds every platform feature the app uses (menu bar items, popovers, global shortcuts, keychain, audio and 23 more) and gives each one an answer for Windows, Linux and iOS. The answers come from `knowledge/platforms.json`: what we learned on real ports, plus what is known. Frameworks the knowledge base doesn't cover yet are listed so they get an answer.
- **design** pulls the literal design values out of SwiftUI and AppKit code, with each value's uses and name (`static let accentTeal = Color(...)` becomes `--accent-teal`). The port takes its numbers from here instead of from eyeballing.
- **tests** translates XCTest and Swift Testing suites into Rust tests, case for case.
  - Given the port's Rust file, it fits each call to the port's real signatures: argument order, `Option`, `&str`, parameters the port added, `NSRect` → the port's `Rect`, and `[String: Any]` → `serde_json::Value`.
  - A test it can't translate is still written out, ignored, with the reason, so the output always compiles and shows what's left.
- **checks** builds one list of everything the port must prove, in four parts:
  - **Logic:** the translated tests.
  - **Screens:** every view, to compare side by side at real size.
  - **Platform:** every feature, checked on the real machine.
  - **Bugs:** every bug found on any platform, re-checked on every platform.

  Differences made on purpose (a tray instead of a menu bar) go in `differences.json`, so each one is expected rather than reported again as a fault. Results are kept in `results.json`. `examples/usage/` holds Usage's.

## Results so far

| App | Source | Tests translated | Against |
|---|---|---|---|
| Usage | SwiftUI, 28 files | **41 of 58 compile and pass, 0 fail** | the hand-made Rust port (`windows/src-tauri/src/core.rs`) |
| Combray | SwiftUI + GRDB, 47 files | 53 of 122 written | no port yet: these are written to the Swift API |
| Focus (Clean) | SwiftUI, 29 files | 0 of 9 | the repo holds several apps; point it at one |
| Visualiser (afterglow) | C++ | not yet | the scanner reads Swift only so far |

Left for hand-porting in Usage:

| Reason | Tests |
|---|---|
| Closures (`map { }`) | 5 |
| Dictionary and tuple literals | 4 |
| `Calendar`, `FileManager`, `Data`, `ISO8601DateFormatter` | 4 |
| Other | 4 |

All of these are teachable patterns.

## The design: a neutral middle

To port in either direction, nothing translates Swift to Rust directly. Each language has a reader into a shared middle, and a writer out of it:

- **Tests** become language-neutral cases (`tests.json`): calls, values and expectations.
- **Design** becomes tokens: colours, fonts, spacing and timings.
- **Platform features** become entries with an answer per platform.

A Mac → Windows port reads Swift and writes Rust, TypeScript and CSS. A Windows → Mac port would read Rust or C# and write Swift and SwiftUI. Adding a platform means adding one reader and one writer, not a translator for every pair.

## Next

1. **Closures and collections.** Teach `map`, `filter`, `first(where:)`, dictionary and tuple literals. That covers most of what's left in Usage and Combray.
2. **Readers for the other direction.** Rust (the Tauri ports) and C++ (Visualiser) into the same middle, then a Swift writer, so Windows → Mac works.
3. **Logic translation.** The same expression translator, applied to plain-logic files function by function. The translated tests check it.
4. **Make the knowledge base two-way.** Today each feature starts from the Mac. Each should instead name every platform's way of doing it.
5. **Screens.** SwiftUI view trees to HTML and CSS with the extracted numbers, plus a side-by-side screenshot comparison for the screens checks.
6. Logo, then a page on the company site. One-page overview: [docs/how-it-works.pdf](docs/how-it-works.pdf).
