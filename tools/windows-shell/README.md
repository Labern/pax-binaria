# Windows shell test tools

Used to check menu-bar-style apps (Usage first) on every taskbar layout. They change the taskbar: note your settings first, and put them back after.

| Script | What it does |
|---|---|
| `Set-TestTaskbar.ps1 -Edge bottom [-AutoHide]` | Writes the taskbar's edge and auto-hide (StuckRects3), then restarts this session's Explorer only. On Windows 11 25H2 only the bottom edge takes effect; the others are kept for other versions and add-ons. |
| `Set-SmallIcons.ps1 -Choice 'Always'` | Sets "Show smaller taskbar buttons" by driving Settings through UI Automation, with no mouse or keys. On 25H2 the registry values no longer apply. |
| `List-UsageWindows.ps1 -ProcId N` | Lists a process's top-level windows with their physical rectangles. |
| `Test-Combo.ps1 -Edge bottom` | Sets a layout, grabs the screen, opens the popover with Ctrl+E and grabs again. **It sends keystrokes, so only run it when nobody is using the PC.** |

To prove a see-through window is drawn, grab the screen with `Graphics.CopyFromScreen` as these scripts do. Some screenshot tools leave transparent windows out.
