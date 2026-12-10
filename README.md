# porting-kit (working name)

A tool that ports apps between platforms, in either direction: Mac ↔ Windows first, then Linux, iOS and iPadOS. It doesn't guess a whole app in one go. It does the mechanical parts for you, and it proves the port matches the original with the original's own tests, numbers and bugs.

Prototype, December 2026. It was built while porting Usage (SwiftUI → Tauri) and checked against that hand-made port.

## What it does today

```
node src/cli.ts scan   <app> [--target windows|linux|ios|all]       # what the app uses, and each platform's answer
node src/cli.ts design <app>                                         # every colour, font, spacing, radius and timing, as CSS
node src/cli.ts tests  <app> --to rust [--rust port.rs] [--use crate::x::*]   # the app's tests, as Rust tests
node src/cli.ts checks <app> --target windows [--rust port.rs] [--port dir]   # everything the port must prove
```

Node 23.6 or later runs it directly. It has no dependencies. Run its own tests with `node --test test/`.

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
6. Name and logo, then a page on the company site. One-page overview: [docs/how-it-works.pdf](docs/how-it-works.pdf).
