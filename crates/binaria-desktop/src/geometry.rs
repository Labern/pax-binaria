//! Placement maths for desktop shells, in physical pixels unless noted.
//! Pure functions: they take what the shell reports and say where things go,
//! so every edge, size, DPI and auto-hide case is tested without the machine.

/// A rectangle in physical pixels (the same fields as Win32's `RECT`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Rect { left, top, right, bottom }
    }
    pub fn width(&self) -> i32 {
        self.right - self.left
    }
    pub fn height(&self) -> i32 {
        self.bottom - self.top
    }
}

/// Which screen edge a taskbar (or panel, or dock) is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Edge {
    Left,
    Top,
    Right,
    Bottom,
}

impl Edge {
    pub fn vertical(self) -> bool {
        matches!(self, Edge::Left | Edge::Right)
    }
}

/// The edge a bar is on, from its shape and position, when the shell won't say.
pub fn edge_from_rect(r: &Rect, sw: i32, sh: i32) -> Edge {
    if r.width() >= r.height() {
        if r.top < sh / 2 { Edge::Top } else { Edge::Bottom }
    } else if r.left < sw / 2 {
        Edge::Left
    } else {
        Edge::Right
    }
}

/// An auto-hiding bar leaves a sliver on screen while it's away: it counts as
/// shown once most of it is on the screen (sw × sh).
pub fn on_screen_in(bar: &Rect, edge: Edge, sw: i32, sh: i32) -> bool {
    if edge.vertical() {
        (bar.right.min(sw) - bar.left.max(0)) * 4 >= bar.width() * 3
    } else {
        (bar.bottom.min(sh) - bar.top.max(0)) * 4 >= bar.height() * 3
    }
}

/// Where an auto-hiding bar sits when it's showing.
pub fn shown_rect(rect: &Rect, edge: Edge, sw: i32, sh: i32) -> Rect {
    if on_screen_in(rect, edge, sw, sh) {
        return *rect;
    }
    let (w, h) = (rect.width(), rect.height());
    match edge {
        Edge::Bottom => Rect { top: sh - h, bottom: sh, ..*rect },
        Edge::Top => Rect { top: 0, bottom: h, ..*rect },
        Edge::Left => Rect { left: 0, right: w, ..*rect },
        Edge::Right => Rect { left: sw - w, right: sw, ..*rect },
    }
}

/// The tray has a real size, in the far half of the bar. While Explorer
/// (re)starts, the tray exists before it's laid out: it reads as empty, or at
/// the bar's start. Treat that as "not ready" and wait.
pub fn tray_laid_out(edge: Edge, bar: &Rect, tray: &Rect) -> bool {
    tray.width() > 20
        && tray.height() > 20
        && if edge.vertical() { tray.top > bar.top + bar.height() / 2 } else { tray.left > bar.left + bar.width() / 2 }
}

/// Room (logical px) between the bar's last button and the tray, less a gap
/// each side, rounded down to 4 px so it doesn't re-lay out every pixel.
/// Unknown button positions mean "don't hold back" (10 000).
pub fn room_for(edge: Edge, tray: &Rect, buttons_end: Option<i32>, gap: f64, scale: f64) -> i32 {
    let Some(end) = buttons_end else { return 10_000 };
    let start = if edge.vertical() { tray.top } else { tray.left };
    let room = (((start - end) as f64 - gap * 2.0) / scale).floor().max(0.0) as i32;
    room - room.rem_euclid(4)
}

/// Where menu-bar-style text goes on the bar (physical px: x, y, w, h), for
/// content of cw × ch logical px: across the bar just before the tray, or on a
/// side bar stacked just above it.
pub fn item_frame(edge: Edge, bar: &Rect, tray: &Rect, cw: f64, ch: f64, scale: f64, gap: f64) -> (f64, f64, f64, f64) {
    if edge.vertical() {
        let w = bar.width() as f64;
        let h = (ch * scale).ceil();
        (bar.left as f64, tray.top as f64 - gap - h, w, h)
    } else {
        let w = (cw * scale).ceil();
        let h = bar.height() as f64;
        (tray.left as f64 - gap - w, bar.top as f64, w, h)
    }
}

/// A work area (l, t, r, b) with the bar's band (where it shows) taken out, so
/// windows stop where an auto-hiding bar slides in. A bar on another screen
/// leaves this one alone.
pub fn usable_in(edge: Edge, shown: &Rect, (l, t, r, b): (f64, f64, f64, f64)) -> (f64, f64, f64, f64) {
    let (bl, bt, br, bb) = (shown.left as f64, shown.top as f64, shown.right as f64, shown.bottom as f64);
    if br <= l || bl >= r || bb <= t || bt >= b {
        return (l, t, r, b);
    }
    match edge {
        Edge::Bottom => (l, t, r, b.min(bt)),
        Edge::Top => (l, t.max(bb), r, b),
        Edge::Left => (l.max(br), t, r, b),
        Edge::Right => (l, t, r.min(bl), b),
    }
}

/// A popover's chrome, logical px: the margin round its content, and the
/// depth of the arrow on the side it opens from.
#[derive(Clone, Copy, Debug)]
pub struct PopoverStyle {
    pub margin: f64,
    pub arrow: f64,
}

/// Where a popover goes (physical px), its arrow (logical px along the bar
/// side, from the window's corner) and the tallest its content may be.
#[derive(Clone, Copy, Debug)]
pub struct PopoverFrame {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub arrow: f64,
    pub max_content: f64,
}

/// The Mac's `NSPopover` from a menu bar item, against a bar on any edge: it
/// opens away from the bar, its arrow on the anchor's centre (cx, cy, physical
/// px), sized to its content (logical px) and kept inside the usable area.
pub fn popover_frame(
    edge: Edge,
    (cx, cy): (f64, f64),
    (l, t, r, b): (f64, f64, f64, f64),
    scale: f64,
    (content_width, content_height): (f64, f64),
    style: PopoverStyle,
) -> PopoverFrame {
    let (margin, arrow_depth) = (style.margin, style.arrow);
    let vertical = edge.vertical();
    let max_content = if vertical { (b - t) / scale - margin * 2.0 } else { (b - t) / scale - margin - arrow_depth };
    let content = content_height.min(max_content);
    let (w, h) = if vertical {
        (((content_width + margin + arrow_depth) * scale).round(), ((content + margin * 2.0) * scale).round())
    } else {
        (((content_width + margin * 2.0) * scale).round(), ((content + margin + arrow_depth) * scale).round())
    };
    let clamp_x = |x: f64| x.max(l).min(r - w);
    let clamp_y = |y: f64| y.max(t).min(b - h);
    let (x, y) = match edge {
        Edge::Bottom => (clamp_x(cx - w / 2.0), b - h),
        Edge::Top => (clamp_x(cx - w / 2.0), t),
        Edge::Left => (l, clamp_y(cy - h / 2.0)),
        Edge::Right => (r - w, clamp_y(cy - h / 2.0)),
    };
    let arrow = if vertical { (cy - y) / scale } else { (cx - x) / scale };
    PopoverFrame { x, y, w, h, arrow, max_content }
}

/// Is a window full screen (a video, game or presentation), so overlays should
/// step aside? It must cover the whole screen, and not be an ordinary
/// maximised window: with an auto-hiding taskbar the work area is the whole
/// screen, so a maximised window with a title bar covers it too.
pub fn is_full_screen(window: &Rect, (sw, sh): (i32, i32), maximised_with_title_bar: bool) -> bool {
    !maximised_with_title_bar && window.left <= 0 && window.top <= 0 && window.right >= sw && window.bottom >= sh
}

#[cfg(test)]
mod tests {
    //! Every taskbar edge, at 2880×1800 and 225% (Usage's test machine: a 48 px
    //! taskbar is 108 physical px; a side one 62 px, 140).
    use super::*;

    const SW: i32 = 2880;
    const SH: i32 = 1800;
    const SCALE: f64 = 2.25;
    const GAP: f64 = 6.0 * SCALE;
    const STYLE: PopoverStyle = PopoverStyle { margin: 14.0, arrow: 11.0 };

    fn r(left: i32, top: i32, right: i32, bottom: i32) -> Rect {
        Rect::new(left, top, right, bottom)
    }

    /// (edge, bar, tray, where the buttons end along the bar)
    fn bars() -> Vec<(Edge, Rect, Rect, i32)> {
        vec![
            (Edge::Bottom, r(0, 1692, SW, SH), r(2266, 1692, SW, SH), 2040),
            (Edge::Top, r(0, 0, SW, 108), r(2266, 0, SW, 108), 2040),
            (Edge::Left, r(0, 0, 140, SH), r(0, 1250, 140, SH), 900),
            (Edge::Right, r(SW - 140, 0, SW, SH), r(SW - 140, 1250, SW, SH), 900),
        ]
    }

    fn inside(outer: &Rect, (x, y, w, h): (f64, f64, f64, f64)) -> bool {
        x >= outer.left as f64 && y >= outer.top as f64 && x + w <= outer.right as f64 && y + h <= outer.bottom as f64
    }

    #[test]
    fn the_item_sits_on_the_bar_just_before_the_tray() {
        for (edge, bar, tray, _) in bars() {
            let (cw, ch) = if edge.vertical() { (34.0, 46.0) } else { (65.0, 40.0) };
            let f = item_frame(edge, &bar, &tray, cw, ch, SCALE, GAP);
            assert!(inside(&bar, f), "{edge:?}: {f:?} not on {bar:?}");
            if edge.vertical() {
                assert_eq!(f.1 + f.3 + GAP, tray.top as f64, "{edge:?}");
                assert_eq!(f.2, 140.0, "{edge:?} spans the bar");
            } else {
                assert_eq!(f.0 + f.2 + GAP, tray.left as f64, "{edge:?}");
                assert_eq!(f.3, 108.0, "{edge:?} spans the bar");
            }
        }
    }

    #[test]
    fn room_is_measured_along_the_bar() {
        for (edge, _, tray, end) in bars() {
            let room = room_for(edge, &tray, Some(end), GAP, SCALE);
            let along = if edge.vertical() { tray.top - end } else { tray.left - end };
            assert!(room > 0 && (room as f64) * SCALE <= along as f64, "{edge:?}: {room}");
            assert_eq!(room % 4, 0);
        }
        assert_eq!(room_for(Edge::Bottom, &r(2266, 1692, SW, SH), Some(2040), GAP, SCALE), 88);
        assert_eq!(room_for(Edge::Bottom, &r(2266, 1692, SW, SH), Some(2266), GAP, SCALE), 0);
        assert_eq!(room_for(Edge::Left, &r(0, 1250, 140, SH), None, GAP, SCALE), 10_000);
    }

    #[test]
    fn a_tray_still_being_laid_out_is_ignored() {
        for (edge, bar, tray, _) in bars() {
            assert!(tray_laid_out(edge, &bar, &tray), "{edge:?}");
            assert!(!tray_laid_out(edge, &bar, &r(bar.left, bar.top, bar.left, bar.top)), "{edge:?} empty");
            assert!(!tray_laid_out(edge, &bar, &r(bar.left, bar.top, bar.left + 120, bar.top + 108)), "{edge:?} at the start");
        }
    }

    #[test]
    fn an_auto_hiding_bar_is_shown_where_it_slides_in() {
        for (edge, bar, _, _) in bars() {
            let away = match edge {
                Edge::Bottom => r(bar.left, SH - 2, bar.right, SH - 2 + 108),
                Edge::Top => r(bar.left, -106, bar.right, 2),
                Edge::Left => r(-138, bar.top, 2, bar.bottom),
                Edge::Right => r(SW - 2, bar.top, SW + 138, bar.bottom),
            };
            assert!(!on_screen_in(&away, edge, SW, SH), "{edge:?}");
            assert_eq!(shown_rect(&away, edge, SW, SH), bar, "{edge:?}");
            assert!(on_screen_in(&bar, edge, SW, SH), "{edge:?}");
        }
    }

    #[test]
    fn windows_stop_where_the_bar_shows() {
        let screen = (0.0, 0.0, SW as f64, SH as f64);
        for (edge, bar, _, _) in bars() {
            let expect = match edge {
                Edge::Bottom => (0.0, 0.0, SW as f64, 1692.0),
                Edge::Top => (0.0, 108.0, SW as f64, SH as f64),
                Edge::Left => (140.0, 0.0, SW as f64, SH as f64),
                Edge::Right => (0.0, 0.0, SW as f64 - 140.0, SH as f64),
            };
            assert_eq!(usable_in(edge, &bar, screen), expect, "{edge:?}");
        }
        assert_eq!(usable_in(Edge::Bottom, &r(SW, 1692, SW * 2, SH), screen), screen);
    }

    #[test]
    fn the_edge_is_found_from_the_bar_shape() {
        for (edge, bar, _, _) in bars() {
            assert_eq!(edge_from_rect(&bar, SW, SH), edge);
        }
    }

    /// Usable areas with the taskbar taken out, and the item's centre on it.
    fn popover_cases() -> Vec<(Edge, (f64, f64, f64, f64), (f64, f64))> {
        vec![
            (Edge::Bottom, (0.0, 0.0, 2880.0, 1692.0), (2180.0, 1746.0)),
            (Edge::Top, (0.0, 108.0, 2880.0, 1800.0), (2180.0, 54.0)),
            (Edge::Left, (140.0, 0.0, 2880.0, 1800.0), (70.0, 1150.0)),
            (Edge::Right, (0.0, 0.0, 2740.0, 1800.0), (2810.0, 1150.0)),
        ]
    }

    #[test]
    fn a_popover_opens_against_the_bar_inside_the_usable_area() {
        for (edge, (l, t, r, b), c) in popover_cases() {
            let f = popover_frame(edge, c, (l, t, r, b), SCALE, (400.0, 600.0), STYLE);
            assert!(f.x >= l && f.y >= t && f.x + f.w <= r && f.y + f.h <= b, "{edge:?}: {f:?}");
            match edge {
                Edge::Bottom => assert_eq!(f.y + f.h, b),
                Edge::Top => assert_eq!(f.y, t),
                Edge::Left => assert_eq!(f.x, l),
                Edge::Right => assert_eq!(f.x + f.w, r),
            }
        }
    }

    #[test]
    fn the_popover_arrow_points_at_the_item() {
        for (edge, area, (cx, cy)) in popover_cases() {
            let f = popover_frame(edge, (cx, cy), area, SCALE, (400.0, 600.0), STYLE);
            let at = if edge.vertical() { f.y + f.arrow * SCALE } else { f.x + f.arrow * SCALE };
            let want = if edge.vertical() { cy } else { cx };
            assert!((at - want).abs() < 0.5, "{edge:?}: arrow at {at}, item at {want}");
            let along = if edge.vertical() { f.h } else { f.w } / SCALE;
            assert!(f.arrow > 0.0 && f.arrow < along, "{edge:?}: {} of {along}", f.arrow);
        }
    }

    #[test]
    fn a_tall_popover_is_capped_to_the_screen() {
        for (edge, (l, t, r, b), c) in popover_cases() {
            let f = popover_frame(edge, c, (l, t, r, b), SCALE, (400.0, 5000.0), STYLE);
            assert!(f.h <= b - t + 1.0, "{edge:?}: {} > {}", f.h, b - t);
            assert!(f.max_content < 5000.0);
        }
    }

    #[test]
    fn maximised_windows_are_not_full_screen() {
        let screen = (2880, 1800);
        // A maximised window's frame hangs a few pixels off each edge.
        let maximised = Rect::new(-11, -11, 2891, 1811);
        assert!(!is_full_screen(&maximised, screen, true), "auto-hide taskbar: a maximised window fills the screen");
        assert!(is_full_screen(&Rect::new(0, 0, 2880, 1800), screen, false), "borderless full screen");
        assert!(!is_full_screen(&Rect::new(0, 0, 2880, 1700), screen, false), "short of the bottom");
    }
}
