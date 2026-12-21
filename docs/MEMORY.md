# Pax Binaria: memory

*The bit is the lingua franca of computing.* Pax Binaria: the peace of the bit.

This is the one place for what this project knows: the mission, how the ideas came about, the logic behind the design, the decisions, and every porting lesson. It's read by every Claude session on any machine (installed into `~/.claude/CLAUDE.md` by `tools/claude/install.sh` or `install.ps1`), and by any session opened in this repo. Where things stand right now is in `docs/STATUS.md`.

**To pick the work up anywhere,** say **"Pick up Pax Binaria"** (or type `/pax-binaria`) in any session.

## Mission

**Native performance, universal application.** Pax Binaria is the ultimate goal and tool for every app: it should work on as many platforms as possible and give up none of its native performance.

- **No platform is out of scope.** It starts with Mac, Windows and Linux/UNIX, then iPhone, iPad and Android. The company does everything, so its apps should too.
- **Free to all.** It was built to port the company's own apps first, starting with Usage, then given to everyone so nobody is locked out of a helpful app by the computer they own.
- **The two problems it solves:**
  1. Moving our own apps between platforms with the most functionality in the least time.
  2. Doing it in every direction, for everyone.

This doesn't change how any one app is designed or built. It's about getting each app everywhere, natively.

## How the ideas came about (December 2026)

1. **A Windows PC was set up for porting:** "SAL", Windows 11 25H2, with a Dev Drive and the toolchain (`tools/windows-setup`). The rule: Claude ports, the owner does the user testing.
2. **Usage was ported first,** from SwiftUI on the Mac to Tauri 2 on Windows. The requirement was "identical to the Mac as far as humanly possible", opened with Ctrl+E or from the tray. The logic took little time. The time went into the platform:
   - menu bar text that Windows doesn't have (solved with a window on the taskbar, measured to fit)
   - auto-hide, and full-screen false alarms
   - Explorer restarts
   - the Windows 11 25H2 taskbar rules
   - high DPI, and the icon
3. **The lessons were written down** (`windows/PORTING.md` in Usage, and the lessons below), to make the next port faster without changing how apps are built.
4. **The owner's next asks:**
   - port every app
   - a download page with every platform side by side
   - work from any machine
   - a porting tool, perhaps as a product
   - iOS and iPad later
   - and to see whether Linux, being close to Windows for a Tauri port, lets more work happen in the cloud.
5. **A prototype was built and tested against the hand-made Usage port.**
   - It scans an app's platform features and extracts its design values.
   - It translates its tests from Swift to Rust: 41 of 58 compiled and passed against the real port.
6. **"A test suite just for the ports",** covering functionality, UI and bugs, while expecting some platform differences. This became `binaria checks`, with expected differences recorded so they aren't reported again as faults.
7. **"Port in EITHER direction":** the thing other cross-platform tools haven't done. That led to the shared-middle design: one reader per language and one writer per target, not a translator for every pair of platforms.
8. **The name.** It came from peace between nations (Pax) and a lingua franca. Pax Lacus, Pax Malum and Lingua Binaria were considered, and then **Pax Binaria** was chosen: the bit is what every platform has in common. The command is `binaria`, because `pax` is taken.
9. **The real question:** maximum functionality in minimum time for our apps, plus the reverse direction for everyone. Since the platform layer was where the time went, solved platform problems became **ready-made code** (`crates/binaria-desktop`). Usage now uses it.
10. **Native, not a virtual machine.** A port is a real app on each platform, not a second operating system running one program.
11. **"I don't want to be locked behind any computer, ever."** All state, lessons and tools moved into this repo. An installer puts the memory into any machine's Claude, and a phrase picks the work up anywhere.
12. **Most people make web apps, not native ones,** because native per platform costs too much. So Pax Binaria makes native cheap, allows a mix (Usage on Windows is a native shell with web-drawn screens), and works with or without AI.
13. **"Truly the Universal Bit":** iPhone, iPad, Android and Linux in general. The mission became *native performance, universal application*.
14. **"It must work on Windows as well as Mac as well as Linux."** The tool itself went native: the TypeScript prototype was ported to Rust and proven byte for byte against the original on Usage, Combray and Focus. The owner weighed C++ seriously (they're learning it and reserve the right to use any or all of C++, Rust and Swift), then chose Rust as the best option, with Rust → C++ transpiling left for later.
15. **"A test of the app could be building itself in the other … I mean the site."** The site gets a tutorial where the visitor builds the app *on the site itself*, and the proof shown there is an app building itself on the other platform. Pax Binaria has already done this once, porting its own TypeScript to Rust and proving the port by matching its own output byte for byte: that's the tutorial's first worked example. (For later. The site is the owner's to lead; see `docs/site-copy.md`.)

## The logic

- **The original is the specification.** A port matches its behaviour, look and wording. It differs only where the platform can't do what the original does, and each difference is recorded.
- **A shared middle, not a translator for each pair.** Code is read into four things:
  - behaviour: test cases
  - look: design tokens
  - capabilities: platform features, with each platform's answer
  - history: bugs, and differences made on purpose

  Each target's code is written out from there. A new platform means one reader and one writer, and that's how any direction works.
- **Three layers, in order:**
  1. the logic, proven by the original's own tests
  2. the screens, from their numbers, compared at real size
  3. the platform parts, checked on the real machine
- **Proof, not resemblance.** Each port has one check list: logic, screens, platform and bugs. A bug found on one platform is re-checked on all of them.
- **Where the time really goes is the platform layer.** Every Mac idiom solved once becomes ready-made code for the target, so no port solves it twice.
- **Honest output.** Whatever can't be translated yet is still written out, switched off, with the reason. The reasons show what to teach the tool next, and what a person or an AI should finish.
- **Knowledge compounds.** The knowledge base marks each answer as *learned* on a real port or *known*. Every port adds to it.
- **Porting needs the source.** Pax Binaria lets anyone with the source reach every platform cheaply. It reaches closed apps by making porting cheap enough that their makers do it themselves.

## Decisions

- **The name:** Pax Binaria, or Binaria for short. The command is `binaria`. The tagline is "the bit is the lingua franca of computing". The owner also liked Pax Binaria Universalis and Omni. Run a trademark search before using ™.
- **The repo:** public, github.com/Labern/pax-binaria. It has no licence yet: choose one before calling it open source.
- **Logo, site and product page:** for the owner to lead, on the Mac. The logo comes first, then the company site, with Pax Binaria added as a product.
- **Ports:** each app gets a short-lived `windows/port` branch, with Windows code in `windows/`, merged back by pull request after user testing.
- **Platform code:** ready-made code lives in `crates/binaria-desktop`. Apps pin it to a commit.
- **Languages:** the tool is Rust (`crates/binaria`): one native binary per platform, no runtime, the same language as the ports' cores. C++ is never ruled out just because: it gets a writer (and a reader, for Visualiser), and Rust → C++ may be transpiled later. Swift is a source today and a target for Windows → Mac. The owner reserves the right to use any or all of them.

## Porting lessons

For porting an existing app to another platform. They don't change how a new app is designed or built; they make a port faster and more faithful. They were learned porting Usage (Labern/usage, SwiftUI → Tauri) in December 2026; the full write-up is `windows/PORTING.md` on that repo's `windows/port` branch. Add to them after each port.

### Approach

- **Start with Pax Binaria.** `binaria scan <app>` lists every platform feature the app uses, each with its answer and any ready-made code. `binaria tests` translates the source's tests. `binaria checks` builds the port's check list. Ready-made Windows shell code (taskbar text, popovers, full screen, theme) is in the `binaria-desktop` crate: link it instead of re-solving those problems.

- **The source app is the origin and the specification.** The port matches it as closely as is humanly possible: behaviour, look, wording. Don't redesign while porting. Platform conventions win only where the source's behaviour can't exist on the target (say so).
- **Port from the newest source branch.** Confirm the branch and commit before starting and record it in the port's notes. A stale base cost a full redo once.
- **Inventory platform features before writing code:** menu bar or status items, Dock, windows and popovers, global shortcuts, notifications, login items, file access and sandboxing, sign-ins and web views, keychain, audio, video, GPU drawing, background work. Give each a target-platform answer up front.
- **Work in three layers, in order:**
  1. Pure logic: translate function by function, with the source's tests translated case for case. Green tests mean the port computes what the original does.
  2. Screens: build them, compare with the original at real size, side by side.
  3. Platform plumbing: check it on the real screen.
- **Pick the stack per app, at the start.**
  - Panels, forms and text: Tauri 2 (Rust core, WebView2 UI) gives a small native exe.
  - GPU-heavy drawing or real-time media: native code (C++ with clang, CMake and Ninja, Direct3D 12 or Vulkan on Windows; Metal on Apple) with the logic shared.
  - Don't switch halfway.
- **Make UI checkable without building:** stub the back end (a mock of the native bridge with sample data) so every screen opens in a plain browser, with query switches for states (layouts, edges, errors).
- **Verify on the real machine without taking it over:** use logs, pixel grabs of the screen, UI Automation (Windows' accessibility tree) and unit tests. Don't send keystrokes or clicks while the user is using the computer.
- **Pull placement and layout maths out as pure functions** and test every case: screen edges, sizes, DPI, auto-hide. That proves cases the test machine can't show.

### Swift → Rust / C++ / TypeScript

- Swift `struct`/`enum` → Rust `struct`/`enum` with `#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]`. Swift `enum` with raw `String` values → `#[serde(rename_all = "camelCase")]` so saved JSON stays compatible with the Mac.
- `Codable` with `try? decodeIfPresent(...) ?? default`, meaning a lenient decode that keeps working with newer or older files → a serde field that falls back to its default on unknown values. Keep field names identical so both apps read the same settings.
- Optionals → `Option<T>`; `guard let` → `let Some(x) = … else { return }`; `throws` → `Result`; `DispatchQueue` and timers → threads plus `Mutex` statics, or the framework's async runtime; `@Published` and observation → events emitted to the UI.
- `Date` and `Calendar` maths → `chrono` with `Local`. Port "in 1h 27m" and "just now" formatting exactly, with tests: those strings are what users see.
- Core Graphics icon drawing → `tiny-skia` (a pixmap with the same coordinates and line widths), then PNG. Mirror every inset, stroke width and alpha from the Swift.
- SwiftUI layout → HTML and CSS: `VStack`/`HStack` → flex column/row with `gap`; `.padding` → padding; `.font(.system(size:weight:))` → font-size and weight; `.foregroundStyle(.secondary)` → a secondary colour token; spring animations → the same response and damping in JS. Copy the numbers from the Swift; don't eyeball them.
- Keep the source's explanatory comments when translating. They carry design decisions the port needs.

### How Windows differs from the Mac

- **Menu bar items don't exist.** The tray (notification area) holds icons only, no text. For menu-bar-style text, place a small always-on-top, no-activate tool window on the taskbar just before the tray. Re-assert topmost a few times a second; the taskbar comes forward when clicked.
- **Show the user's choice on any taskbar.** When the chosen line doesn't fit, don't drop items: put them on two lines like the Windows clock, then the icon on the top line, then the app's own shorter wordings. The icon and percentage always show, whatever the room. The owner's rule: "the user's selection should be shown".
- **Measure the room instead of guessing.** Read where the taskbar's buttons end through UI Automation, and show the richest form that fits (full text, short, icon, nothing). It's the same idea as the Mac shrinking a menu bar item for the notch. Button count and alignment change the room all the time.
- **Taskbar facts on Windows 11 25H2:**
  - It can only sit at the bottom.
  - "Smaller taskbar buttons" shrinks the icons, not the bar.
  - Registry tweaks for both no longer apply; Settings does. UI Automation can drive Settings without the mouse.
  - Still, write placement for every edge (`SHAppBarMessage` `ABM_GETTASKBARPOS` `uEdge`): add-ons and other Windows versions move the taskbar.
- **Auto-hide makes the work area the whole screen.** Compute the taskbar's shown rectangle and keep windows out of it. Poll quickly (~60 ms) while it auto-hides so overlays follow it in.
- **Popovers become borderless always-on-top windows** that open away from the taskbar's edge, with the arrow drawn on that side. Size them from the content and clamp them to the usable area.
- **Template images (automatic light/dark) don't exist.** Read whether the taskbar is light or dark and draw to match.
- **Global shortcuts:** ⌘ becomes Ctrl, and check for clashes. Login items become a Run entry (autostart). Single instance needs a plugin or mutex. Settings and data go in `%APPDATA%\<App>` as JSON.
- **Full screen:** `SHQueryUserNotificationState` reports "busy" for invisible full-screen overlays. Check the foreground window's real size (skipping cloaked windows, the desktop and the shell) before hiding for full screen. And with an auto-hiding taskbar, a maximised window covers the whole screen too: a window that's maximised with a title bar is never full screen (`binaria_desktop::geometry::is_full_screen`).
- **Explorer restarts** briefly report the tray as empty or at the bar's start. Treat that as "not ready" and wait.
- **High DPI:** typical laptops run at 150–250%. Keep physical and logical pixels separate everywhere; test at the real scale. CSS filter glows get clipped at high scale, so draw glows inside the canvas.
- **Fonts:** Mac system and brand fonts aren't on Windows. Licence the brand fonts for Windows or pick close fallbacks (Inter for SF/Graphik, Georgia for serif display, JetBrains Mono for SF Mono, whose zero differs). Font smoothers like MacType must exclude each app's exe.
- **Unsigned apps** are blocked by Smart App Control where it's on, and warned about by SmartScreen elsewhere. Shipping needs Authenticode signing (for example Microsoft Trusted Signing), the counterpart of Mac notarisation.

### Tauri 2 / WebView2 specifics

- **Create windows from `async` commands.** A window built inside a synchronous command hangs its WebView2 forever, with no error.
- **Build types:** `npx tauri build --debug --no-bundle` embeds the built pages. A plain `cargo build` debug points at the dev server.
- **Icons:** `npx tauri icon <1024px.png>` regenerates them. Crop Mac icon artwork to its plate first, because the macOS grid padding looks small on Windows. Touch `build.rs` so the exe's icon resource is rebuilt.
- **Window styles:** aux windows get `skip_taskbar`. Overlay windows get `WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW` and `transparent(true)`.
- **Screenshots:** see-through windows may not show in some screenshot tools. Check with a real screen grab (`Graphics.CopyFromScreen`) before concluding something isn't drawn.

### Linux, and doing more of the work in the cloud (not yet tried: verify on the first Linux port)

- **What carries over unchanged:** a Tauri port's Rust core, its tests and its web UI build for Linux too. Only the webview changes (WebKitGTK instead of WebView2). So the layers that took most of the porting time can be developed and tested on Linux.
- **The cloud is Linux.** Cloud sessions and CI run Linux, not Windows or macOS. A port whose logic and screens build and pass tests on Linux can have most of its work done from the Mac via the cloud. Only the platform layer, and the final look, need the real Windows PC or Mac.
- **Expected Linux differences** (desktop-dependent):
  - Tray icons need StatusNotifierItem/AppIndicator; GNOME hides them without an extension.
  - There's no taskbar to sit on, so menu-bar-style text needs a panel extension or a different design.
  - Wayland blocks apps from positioning their own windows and from global shortcuts (use the desktop's portals); X11 allows both.
  - WebKitGTK renders some CSS differently from Chromium.
  - Packaging: AppImage, .deb, Flatpak.
- **Cross-building:** Windows binaries can be compiled from Linux (for example cargo-xwin), but WebView2 behaviour and the look still have to be checked on Windows.

### Porting a tool, or anything with exact output

- **The original's output is the oracle.** Run both versions on real inputs and diff every file they write, byte for byte (`tools/parity/parity.sh`). The TypeScript → Rust port of `binaria` matched on five codebases on its first run this way, and the diff, not reading, is what says so.
- **Port the host language's quirks, not just the logic.** Output from JavaScript depends on `String(number)` (no `.0`, exponents past 1e21), `JSON.stringify` (key order, escapes), `localeCompare` (case-insensitive, punctuation first), `\w` being ASCII, and `slice` counting UTF-16 units. Each needs a small function in the port (`crates/binaria/src/js.rs`).
- **Check that a test run ran something.** `node --test test/` (a folder) quietly runs zero tests on Node 22 and fails on Node 24; give it a pattern, `node --test "test/*.test.ts"`. A green run with no tests in it proves nothing.
- **Freeze the original once parity holds,** and retire it at the first intended difference. Keeping two copies in step costs more than the proof is worth after that.

### Windows tooling gotchas

- **The Claude desktop app is a packaged (MSIX) app.** Programs it starts can get private copies of `%APPDATA%`, `%LOCALAPPDATA%` and HKCU, under `%LOCALAPPDATA%\Packages\Claude_*\LocalCache`. So an app under test, started from Claude, may save its sign-in or its open-at-login entry where the user's own launches never see them. Start apps the user will keep using from the Terminal panel (`run_in_terminal`) or let the user start them. This caused Usage's "signed out" report.
- **Open at login needs a release build** in Tauri ports that skip it in debug. Build one (`npx tauri build --no-bundle`) for daily use; it's at `src-tauri/target/release/`.

- In Windows PowerShell 5.1, `Set-Content` and `ReadAllText` default to ANSI and garble UTF-8 (`—` becomes `â€”`). Write with explicit UTF-8, and use absolute paths with .NET file APIs.
- Only stop processes you started, by PID. Explorer can run in more than one Windows session, so filter by session.
- Python may only be a Store alias; use Node for quick scripts. Edge headless (`--print-to-pdf`) turns HTML into a PDF.

## Other PARADOX rules every session needs

These aren't about porting, but this file reaches every machine's Claude, so they live here too.

- **Courses: ask first (owner, 15 Dec 2026).** Before starting any new course, ask him what kind he wants: a PDF for himself, an online course on a website, or something else. His words: "make sure to ask me what kind of thing I want before any new course." A PDF for his own use is styled with OrderBook() (OrderBook v2's short PDF is the template). An online course on a website uses the Learn method (the `/learn` style), which he'll later add to Recursive(). This replaces the 11 Dec 2026 rule that every course is made in The Descent's style. Courses already built that way, such as Shell(); and the Learning:: games, stay as they are. The full rule is at the top of `Labern/paradoxica-hub` `CLAUDE.md`.
