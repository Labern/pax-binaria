# Porting apps between platforms: lessons learned

These notes are for **porting** an existing app to another platform (Mac → Windows first; iOS, iPadOS and others later). They don't change how a new app is designed or built: build each app the way its own project calls for, and use these only to make a port faster and more faithful. Learned porting Usage (Labern/usage, SwiftUI → Tauri) in December 2026; the full write-up is `windows/PORTING.md` on that repo's `windows/port` branch. Add to these notes after each port.

The canonical copy lives in Pax Binaria (github.com/Labern/pax-binaria, `docs/porting-lessons.md`). `tools/claude/install.sh` (Mac, Linux) or `install.ps1` (Windows) puts it into `~/.claude/CLAUDE.md` on any machine; re-run it to update.

## Approach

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

## Swift → Rust / C++ / TypeScript

- Swift `struct`/`enum` → Rust `struct`/`enum` with `#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]`. Swift `enum` with raw `String` values → `#[serde(rename_all = "camelCase")]` so saved JSON stays compatible with the Mac.
- `Codable` with `try? decodeIfPresent(...) ?? default`, meaning a lenient decode that keeps working with newer or older files → a serde field that falls back to its default on unknown values. Keep field names identical so both apps read the same settings.
- Optionals → `Option<T>`; `guard let` → `let Some(x) = … else { return }`; `throws` → `Result`; `DispatchQueue` and timers → threads plus `Mutex` statics, or the framework's async runtime; `@Published` and observation → events emitted to the UI.
- `Date` and `Calendar` maths → `chrono` with `Local`. Port "in 1h 27m" and "just now" formatting exactly, with tests: those strings are what users see.
- Core Graphics icon drawing → `tiny-skia` (a pixmap with the same coordinates and line widths), then PNG. Mirror every inset, stroke width and alpha from the Swift.
- SwiftUI layout → HTML and CSS: `VStack`/`HStack` → flex column/row with `gap`; `.padding` → padding; `.font(.system(size:weight:))` → font-size and weight; `.foregroundStyle(.secondary)` → a secondary colour token; spring animations → the same response and damping in JS. Copy the numbers from the Swift; don't eyeball them.
- Keep the source's explanatory comments when translating. They carry design decisions the port needs.

## How Windows differs from the Mac

- **Menu bar items don't exist.** The tray (notification area) holds icons only, no text. For menu-bar-style text, place a small always-on-top, no-activate tool window on the taskbar just before the tray. Re-assert topmost a few times a second; the taskbar comes forward when clicked.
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
- **Full screen:** `SHQueryUserNotificationState` reports "busy" for invisible full-screen overlays. Check the foreground window's real size (skipping cloaked windows, the desktop and the shell) before hiding for full screen.
- **Explorer restarts** briefly report the tray as empty or at the bar's start. Treat that as "not ready" and wait.
- **High DPI:** typical laptops run at 150–250%. Keep physical and logical pixels separate everywhere; test at the real scale. CSS filter glows get clipped at high scale, so draw glows inside the canvas.
- **Fonts:** Mac system and brand fonts aren't on Windows. Licence the brand fonts for Windows or pick close fallbacks (Inter for SF/Graphik, Georgia for serif display, JetBrains Mono for SF Mono, whose zero differs). Font smoothers like MacType must exclude each app's exe.
- **Unsigned apps** are blocked by Smart App Control where it's on, and warned about by SmartScreen elsewhere. Shipping needs Authenticode signing (for example Microsoft Trusted Signing), the counterpart of Mac notarisation.

## Tauri 2 / WebView2 specifics

- **Create windows from `async` commands.** A window built inside a synchronous command hangs its WebView2 forever, with no error.
- **Build types:** `npx tauri build --debug --no-bundle` embeds the built pages. A plain `cargo build` debug points at the dev server.
- **Icons:** `npx tauri icon <1024px.png>` regenerates them. Crop Mac icon artwork to its plate first, because the macOS grid padding looks small on Windows. Touch `build.rs` so the exe's icon resource is rebuilt.
- **Window styles:** aux windows get `skip_taskbar`. Overlay windows get `WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW` and `transparent(true)`.
- **Screenshots:** see-through windows may not show in some screenshot tools. Check with a real screen grab (`Graphics.CopyFromScreen`) before concluding something isn't drawn.

## Linux, and doing more of the work in the cloud (not yet tried: verify on the first Linux port)

- **What carries over unchanged:** a Tauri port's Rust core, its tests and its web UI build for Linux too. Only the webview changes (WebKitGTK instead of WebView2). So the layers that took most of the porting time can be developed and tested on Linux.
- **The cloud is Linux.** Cloud sessions and CI run Linux, not Windows or macOS. A port whose logic and screens build and pass tests on Linux can have most of its work done from the Mac via the cloud. Only the platform layer, and the final look, need the real Windows PC or Mac.
- **Expected Linux differences** (desktop-dependent):
  - Tray icons need StatusNotifierItem/AppIndicator; GNOME hides them without an extension.
  - There's no taskbar to sit on, so menu-bar-style text needs a panel extension or a different design.
  - Wayland blocks apps from positioning their own windows and from global shortcuts (use the desktop's portals); X11 allows both.
  - WebKitGTK renders some CSS differently from Chromium.
  - Packaging: AppImage, .deb, Flatpak.
- **Cross-building:** Windows binaries can be compiled from Linux (for example cargo-xwin), but WebView2 behaviour and the look still have to be checked on Windows.

## Windows tooling gotchas

- In Windows PowerShell 5.1, `Set-Content` and `ReadAllText` default to ANSI and garble UTF-8 (`—` becomes `â€”`). Write with explicit UTF-8, and use absolute paths with .NET file APIs.
- Only stop processes you started, by PID. Explorer can run in more than one Windows session, so filter by session.
- Python may only be a Store alias; use Node for quick scripts. Edge headless (`--print-to-pdf`) turns HTML into a PDF.
