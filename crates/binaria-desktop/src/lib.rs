//! Mac desktop idioms on other platforms, as ready-made code.
//!
//! Each piece was solved once on a real port (Usage, Mac → Windows) and is
//! kept here so the next port links it instead of solving it again.
//!
//! - [`geometry`]: the placement maths, pure and platform-free, tested for every
//!   taskbar edge, size, DPI and auto-hide case. It builds and tests on any OS
//!   (Linux CI included).
//! - [`windows`] (Windows only): the shell itself. Where the taskbar is and
//!   whether it auto-hides, where its buttons end (UI Automation), whether a
//!   full-screen app is in front, overlay window styles, and the taskbar's
//!   light or dark theme.
//!
//! | Mac idiom | On Windows | Here |
//! |---|---|---|
//! | Menu bar text (`NSStatusItem` with a title) | A small always-on-top, no-activate window on the taskbar, just before the tray | [`geometry::item_frame`], [`windows::make_overlay`], [`windows::keep_on_top`] |
//! | Shrinking a menu bar item to fit (notch) | Measure the room between the taskbar's last button and the tray; show the richest form that fits | [`windows::taskbar_buttons_end`], [`geometry::room_for`] |
//! | `NSPopover` from the menu bar | A borderless window opening away from the taskbar's edge, arrow on the item | [`geometry::popover_frame`] |
//! | Menu bar hides for full-screen apps | Step aside when a full-screen app is in front | [`windows::full_screen_app_in_front`] |
//! | Template images (automatic light/dark) | Read the taskbar's theme and draw to match | [`windows::light_taskbar`] |

pub mod geometry;

#[cfg(windows)]
pub mod windows;
