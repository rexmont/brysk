//! Window helpers GPUI does not expose, the macOS half of `rf-win::window`.
//!
//! GPUI owns its `NSWindow`s; the interface passes the address of the window's `NSView`
//! (`raw_window_handle::AppKitWindowHandle`), and these functions reach the owning window
//! through `-[NSView window]`. Coordinates are physical pixels with a top-left origin, the
//! convention the rest of the app uses: the AppKit frame (points, bottom-left origin) is
//! converted with the window's backing scale and the primary screen's height.

use std::sync::{Mutex, OnceLock};

use objc2::rc::Retained;
use objc2_app_kit::{NSApplication, NSFloatingWindowLevel, NSNormalWindowLevel, NSScreen, NSView, NSWindow};
use objc2_foundation::{MainThreadMarker, NSPoint, NSRect, NSSize};

use crate::HWND;

fn window(hwnd: HWND) -> Option<Retained<NSWindow>> {
    if hwnd == 0 {
        return None;
    }
    // SAFETY: the application passes the pointer of one of its own NSViews, which outlives
    // this call (GPUI owns it).
    let view = unsafe { &*(hwnd as *const NSView) };
    view.window()
}

fn primary_height() -> Option<f64> {
    let mtm = MainThreadMarker::new()?;
    let screens = NSScreen::screens(mtm);
    screens.iter().next().map(|s| s.frame().size.height)
}

fn scale(window: &NSWindow) -> f64 {
    window.backingScaleFactor()
}

/// The overlay toolbar uses client coordinates even when AppKit owns its mouse events.
pub(crate) fn pointer_in_top_strip(hwnd: HWND, strip: i32) -> bool {
    let Some(window) = window(hwnd) else { return false };
    let Some(view) = window.contentView() else { return false };
    let at = view.convertPoint_fromView(window.mouseLocationOutsideOfEventStream(), None);
    let bounds = view.bounds();
    let x = at.x - bounds.origin.x;
    let y = if view.isFlipped() { at.y - bounds.origin.y } else { bounds.origin.y + bounds.size.height - at.y };
    x >= 0.0 && x < bounds.size.width && y >= 0.0 && y < f64::from(strip) / scale(&window)
}

fn is_maximized(window: &NSWindow) -> bool {
    let (Some(screen), frame) = (window.screen(), window.frame()) else { return false };
    let visible = screen.visibleFrame();
    (frame.origin.x - visible.origin.x).abs() < 2.
        && (frame.origin.y - visible.origin.y).abs() < 2.
        && (frame.size.width - visible.size.width).abs() < 2.
        && (frame.size.height - visible.size.height).abs() < 2.
}

/// The frame as `[left, top, right, bottom]` physical pixels (top-left origin), and whether
/// the window fills the screen's visible frame.
pub fn rect(hwnd: HWND) -> Option<([i32; 4], bool)> {
    let w = window(hwnd)?;
    let frame = w.frame();
    let s = scale(&w);
    let ph = primary_height()?;
    let l = (frame.origin.x * s).round() as i32;
    let t = ((ph - frame.origin.y - frame.size.height) * s).round() as i32;
    let r = ((frame.origin.x + frame.size.width) * s).round() as i32;
    let b = ((ph - frame.origin.y) * s).round() as i32;
    Some(([l, t, r, b], is_maximized(&w)))
}

pub fn place(hwnd: HWND, r: [i32; 4]) {
    let Some(w) = window(hwnd) else { return };
    let s = scale(&w);
    let Some(ph) = primary_height() else { return };
    let width = (r[2] - r[0]) as f64 / s;
    let height = (r[3] - r[1]) as f64 / s;
    let frame = NSRect::new(NSPoint::new(r[0] as f64 / s, ph - r[3] as f64 / s), NSSize::new(width, height));
    w.setFrame_display(frame, true);
}

/// Fills the screen's visible frame (the menu bar and Dock stay clear).
pub fn maximize(hwnd: HWND) {
    let Some(w) = window(hwnd) else { return };
    let Some(screen) = w.screen() else { return };
    w.setFrame_display(screen.visibleFrame(), true);
}

/// Shows or hides the macOS traffic-light buttons (close, minimize, zoom). The Windows 7
/// Aero chrome hides them and draws its own caption buttons on the glass header.
pub fn set_traffic_lights_visible(hwnd: HWND, visible: bool) {
    let Some(w) = window(hwnd) else { return };
    for which in [
        objc2_app_kit::NSWindowButton::CloseButton,
        objc2_app_kit::NSWindowButton::MiniaturizeButton,
        objc2_app_kit::NSWindowButton::ZoomButton,
    ] {
        if let Some(button) = w.standardWindowButton(which) {
            button.setHidden(!visible);
        }
    }
}

/// Rounds the window's content (a clear glass window); `0.0` takes the mask off again.
pub fn set_content_corner_radius(hwnd: HWND, radius: f64) {
    let Some(w) = window(hwnd) else { return };
    let Some(view) = w.contentView() else { return };
    use objc2::runtime::AnyObject;
    unsafe {
        let view: &AnyObject = &view;
        let _: () = objc2::msg_send![view, setWantsLayer: true];
        let layer: *mut AnyObject = objc2::msg_send![view, layer];
        if !layer.is_null() {
            let _: () = objc2::msg_send![layer, setCornerRadius: radius];
            let _: () = objc2::msg_send![layer, setMasksToBounds: radius > 0.0];
        }
    }
    w.invalidateShadow();
}

/// The window's titlebar separator (macOS 11+): `0` is none, for a custom glass header.
pub fn set_titlebar_separator(hwnd: HWND, separator: bool) {
    let Some(w) = window(hwnd) else { return };
    use objc2::runtime::AnyObject;
    unsafe {
        let w: &AnyObject = &w;
        // NSWindowTitlebarSeparatorStyle: 0 = automatic, 1 = none, 2 = line, 3 = shadow
        let style: isize = if separator { 0 } else { 1 };
        let _: () = objc2::msg_send![w, setTitlebarSeparatorStyle: style];
    }
}

/// Sets how strongly the window's behind-window material is blurred (the Aero glass): the
/// radius of the backdrop layer's Gaussian blur, which the system material sets (30) and does
/// not expose. `0` leaves no blur at all. The view GPUI adds for a blurred background is found
/// under the content view.
///
/// Says whether a filter was found and set: the backdrop layer appears only once the window has
/// drawn, so an early call tunes nothing and the caller tries again.
pub fn set_backdrop_blur(hwnd: HWND, radius: f64) -> bool {
    use objc2::runtime::AnyObject;
    let Some(w) = window(hwnd) else { return false };
    let Some(view) = w.contentView() else { return false };

    unsafe fn find_effect_view(view: *mut AnyObject, depth: usize) -> Option<*mut AnyObject> {
        if depth > 8 {
            return None;
        }
        let is_effect: bool = objc2::msg_send![view, isKindOfClass: objc2::class!(NSVisualEffectView)];
        if is_effect {
            return Some(view);
        }
        let subviews: *mut AnyObject = objc2::msg_send![view, subviews];
        if subviews.is_null() {
            return None;
        }
        let count: usize = objc2::msg_send![subviews, count];
        for i in 0..count {
            let sub: *mut AnyObject = objc2::msg_send![subviews, objectAtIndex: i];
            if let Some(found) = find_effect_view(sub, depth + 1) {
                return Some(found);
            }
        }
        None
    }

    unsafe fn tune_filters(layer: *mut AnyObject, radius: f64, key_path: &objc2_foundation::NSString) -> usize {
        let mut tuned = 0;
        if layer.is_null() {
            return tuned;
        }
        let filters: *mut AnyObject = objc2::msg_send![layer, filters];
        if !filters.is_null() {
            let count: usize = objc2::msg_send![filters, count];
            for i in 0..count {
                let filter: *mut AnyObject = objc2::msg_send![filters, objectAtIndex: i];
                let description: *mut AnyObject = objc2::msg_send![filter, description];
                let blur = objc2_foundation::NSString::from_str("gaussianBlur");
                let hit: bool = objc2::msg_send![description, containsString: &*blur];
                if hit {
                    // through the layer's key path (not the filter alone): that is what marks
                    // the backdrop dirty, and KVC takes an object, so the radius is an NSNumber
                    let number: *mut AnyObject = objc2::msg_send![objc2::class!(NSNumber), numberWithDouble: radius];
                    let _: () = objc2::msg_send![layer, setValue: number forKeyPath: &*key_path];
                    let _: () = objc2::msg_send![layer, setNeedsDisplay];
                    tuned += 1;
                }
            }
        }
        let sublayers: *mut AnyObject = objc2::msg_send![layer, sublayers];
        if !sublayers.is_null() {
            let count: usize = objc2::msg_send![sublayers, count];
            for i in 0..count {
                tuned += tune_filters(objc2::msg_send![sublayers, objectAtIndex: i], radius, key_path);
            }
        }
        tuned
    }

    let key = objc2_foundation::NSString::from_str("filters.gaussianBlur.inputRadius");
    unsafe {
        let view: &AnyObject = &view;
        let view = std::ptr::from_ref(view).cast_mut();
        let Some(effect) = find_effect_view(view, 0) else {
            log::debug!("backdrop blur: no effect view under the content view");
            return false;
        };
        let layer: *mut AnyObject = objc2::msg_send![effect, layer];
        let tuned = tune_filters(layer, radius, &key);
        log::debug!("backdrop blur: radius {radius}, {tuned} filter(s) tuned");
        tuned > 0
    }
}

pub fn set_min_size(hwnd: HWND, size: Option<(u16, u16)>) {
    static SAVED: OnceLock<Mutex<Vec<(HWND, NSSize)>>> = OnceLock::new();
    let saved = SAVED.get_or_init(|| Mutex::new(Vec::new()));
    let Some(w) = window(hwnd) else { return };
    let s = scale(&w);
    match size {
        Some((width, height)) => {
            let mut saved = saved.lock().unwrap();
            if !saved.iter().any(|(h, _)| *h == hwnd) {
                saved.push((hwnd, w.minSize()));
            }
            w.setMinSize(NSSize::new(width as f64 / s, height as f64 / s));
        }
        None => {
            let old = {
                let mut saved = saved.lock().unwrap();
                saved.iter().position(|(h, _)| *h == hwnd).map(|i| saved.remove(i).1)
            };
            w.setMinSize(old.unwrap_or(NSSize::new(0., 0.)));
        }
    }
}

pub fn set_topmost(hwnd: HWND, on: bool) -> anyhow::Result<()> {
    let Some(w) = window(hwnd) else { return Ok(()) };
    w.setLevel(if on { NSFloatingWindowLevel } else { NSNormalWindowLevel });
    Ok(())
}

pub fn is_topmost(hwnd: HWND) -> bool {
    window(hwnd).map(|w| w.level() >= NSFloatingWindowLevel).unwrap_or(false)
}

/// macOS always activates an app whose window was clicked; the shell helpers that ask are
/// only used to decide whether a popup may take focus, and taking it is harmless here.
pub fn app_in_front() -> bool {
    MainThreadMarker::new().map(|mtm| NSApplication::sharedApplication(mtm).isActive()).unwrap_or(false)
}

pub fn set_app_id(_id: &str) {}

pub fn set_dark_mode(_hwnd: HWND, _dark: bool) {}

pub fn set_small_corners(_hwnd: HWND) {}

pub fn set_round_corners(_hwnd: HWND) {}

pub fn set_owner(_hwnd: HWND, _owner: HWND) {}

pub fn raise_above_owner(_hwnd: HWND) {}

pub fn enable(_hwnd: HWND) {}

pub fn hand_foreground(_owner: HWND) {}

pub fn bring_to_front(hwnd: HWND) {
    if let Some(w) = window(hwnd) {
        w.makeKeyAndOrderFront(None);
    }
}

pub fn bring_to_front_quietly(hwnd: HWND) {
    // `orderFrontRegardless` is the one ordering that also works for a window of an app that
    // is not active (DirectLook's preview over Çanta): it comes forward without taking the
    // keyboard, which stays in the file list so the arrow keys keep stepping the selection.
    if let Some(w) = window(hwnd) {
        w.orderFrontRegardless();
    }
}

pub fn is_foreground(_hwnd: HWND) -> bool {
    app_in_front()
}

pub fn screen_color(_hwnd: HWND, _x: i32, _y0: i32, _y1: i32) -> Option<[u8; 3]> {
    None
}

pub fn describe(hwnd: HWND) -> String {
    window(hwnd).map(|w| w.title().to_string()).unwrap_or_default()
}

pub fn owner_of(_hwnd: HWND) -> HWND {
    0
}

pub fn is_above(_a: HWND, _b: HWND) -> Option<bool> {
    None
}

pub fn exists(hwnd: HWND) -> bool {
    window(hwnd).is_some()
}

pub fn foreground() -> HWND {
    0
}
/// Developer aid: prints every NSWindow (frame, visibility, alpha, class) to stderr.
pub fn dump_windows() {
    dispatch2::DispatchQueue::main().exec_async(|| {
        use objc2::runtime::AnyObject;
        let Some(mtm) = objc2_foundation::MainThreadMarker::new() else { return };
        let app = objc2_app_kit::NSApplication::sharedApplication(mtm);
        let windows = app.windows();
        eprintln!("windows: {}", windows.len());
        for w in windows.iter() {
            let frame = w.frame();
            let lights = [("close", objc2_app_kit::NSWindowButton::CloseButton), ("min", objc2_app_kit::NSWindowButton::MiniaturizeButton), ("zoom", objc2_app_kit::NSWindowButton::ZoomButton)]
                .into_iter()
                .filter_map(|(name, which)| w.standardWindowButton(which).map(|b| (name, b.frame())))
                .map(|(name, f)| format!("{name}=({:.1},{:.1},{:.1},{:.1})", f.origin.x, f.origin.y, f.size.width, f.size.height))
                .collect::<Vec<_>>()
                .join(" ");
            eprintln!(
                "  title={:?} py={:.0} frame=({:.0},{:.0},{:.0},{:.0}) visible={} alpha={:.2} level={} {lights}",
                w.title().to_string(),
                frame.size.height,
                frame.origin.x,
                frame.origin.y,
                frame.size.width,
                frame.size.height,
                w.isVisible(),
                w.alphaValue(),
                w.level(),
            );
            let _: &AnyObject = &w;
        }
    });
}
