//! Reads every pen sample from `WM_POINTER` messages through an `HWND` subclass hook.
//! winit keeps handling the same messages for clicks; it has no tilt or eraser and reports
//! one pressure for a whole batch of samples.

use crate::{Button, InputSource, PenQueue, PointerEvent, PointerPhase};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, OnceLock};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::System::Performance::QueryPerformanceFrequency;
use windows::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime;
use windows::Win32::UI::Input::Pointer::{
    GetPointerDeviceRects, GetPointerPenInfoHistory, POINTER_FLAG_DOWN, POINTER_FLAG_INCONTACT,
    POINTER_FLAG_UP, POINTER_PEN_INFO,
};
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    PEN_FLAG_BARREL, PEN_FLAG_ERASER, PEN_FLAG_INVERTED, PEN_MASK_PRESSURE, PEN_MASK_ROTATION,
    PEN_MASK_TILT_X, PEN_MASK_TILT_Y, SB_LINEDOWN, SB_LINEUP, SB_PAGEDOWN, SB_PAGEUP, WHEEL_DELTA,
    WM_HSCROLL, WM_MOUSEHWHEEL, WM_MOUSEWHEEL, WM_NCDESTROY, WM_POINTERDOWN, WM_POINTERUP,
    WM_POINTERUPDATE, WM_VSCROLL,
};

const SUBCLASS_ID: usize = 0x4649_4E4B; // "FINK"

/// All coalesced samples of the current pointer message, oldest first. Empty for touch.
unsafe fn pen_history(hwnd: HWND, pointer_id: u32) -> Vec<PointerEvent> {
    let mut count = 0;
    let _ = GetPointerPenInfoHistory(pointer_id, &mut count, None);
    let mut infos = vec![POINTER_PEN_INFO::default(); count as usize];
    if count == 0
        || GetPointerPenInfoHistory(pointer_id, &mut count, Some(infos.as_mut_ptr())).is_err()
    {
        return Vec::new();
    }
    infos.truncate(count as usize);
    let mut origin = POINT::default();
    let _ = ClientToScreen(hwnd, &mut origin);
    let (mut device, mut display) = (RECT::default(), RECT::default());
    let rects = GetPointerDeviceRects(infos[0].pointerInfo.sourceDevice, &mut device, &mut display)
        .is_ok()
        .then_some((device, display));
    infos
        .iter()
        .rev()
        .map(|info| pen_event(info, origin, rects))
        .collect()
}

/// Of the clock that stamps the samples, in a second.
fn ticks() -> f64 {
    static TICKS: OnceLock<f64> = OnceLock::new();
    *TICKS.get_or_init(|| {
        let mut ticks = 0;
        // SAFETY: the number lives during the call, which cannot fail since Windows XP.
        let _ = unsafe { QueryPerformanceFrequency(&mut ticks) };
        ticks.max(1) as f64
    })
}

/// Convert one sample to window pixels. `rects` are the tablet (himetric) and display areas.
fn pen_event(info: &POINTER_PEN_INFO, origin: POINT, rects: Option<(RECT, RECT)>) -> PointerEvent {
    let p = &info.pointerInfo;
    let pixel = (
        f64::from(p.ptPixelLocationRaw.x),
        f64::from(p.ptPixelLocationRaw.y),
    );
    // Himetric is finer than a pixel. Some drivers report a tablet area that does not match the
    // screen mapping, so it only tells where within a pixel the pen is. Taking one or the other
    // made steps in lines that cross from where they agree to where they do not.
    let (x, y) = rects
        .map(|(dev, disp)| {
            let scale = |v: i32, d: (i32, i32), s: (i32, i32)| {
                f64::from(s.0) + f64::from(v) * f64::from(s.1 - s.0) / f64::from(d.1 - d.0)
            };
            let h = p.ptHimetricLocationRaw;
            (
                scale(h.x, (dev.left, dev.right), (disp.left, disp.right)),
                scale(h.y, (dev.top, dev.bottom), (disp.top, disp.bottom)),
            )
        })
        .filter(|fine| fine.0.is_finite() && fine.1.is_finite())
        .map_or(pixel, |fine| {
            let near = |fine: f64, pixel: f64| fine.clamp(pixel - 1.0, pixel + 1.0);
            (near(fine.0, pixel.0), near(fine.1, pixel.1))
        });
    let tells = |mask, value: f64| {
        let is_there = info.penMask & mask != 0;
        if is_there {
            value
        } else {
            0.0
        }
    };
    let has = |flag| p.pointerFlags.0 & flag != 0;
    PointerEvent {
        pointer_id: p.pointerId,
        source: InputSource::Pen,
        phase: if has(POINTER_FLAG_DOWN.0) {
            PointerPhase::Down
        } else if has(POINTER_FLAG_UP.0) {
            PointerPhase::Up
        } else if has(POINTER_FLAG_INCONTACT.0) {
            PointerPhase::Move
        } else {
            PointerPhase::Hover
        },
        x: x - f64::from(origin.x),
        y: y - f64::from(origin.y),
        pressure: if info.penMask & PEN_MASK_PRESSURE != 0 {
            f64::from(info.pressure) / 1024.0
        } else {
            0.5
        },
        tilt_x: tells(PEN_MASK_TILT_X, info.tiltX.into()),
        tilt_y: tells(PEN_MASK_TILT_Y, info.tiltY.into()),
        twist: tells(PEN_MASK_ROTATION, info.rotation.into()),
        eraser_tip: info.penFlags & (PEN_FLAG_ERASER | PEN_FLAG_INVERTED) != 0,
        button: match info.penFlags & PEN_FLAG_BARREL {
            0 => Button::Main,
            _ => Button::Right,
        },
        time_ms: 0.0, // the app stamps samples with its own frame clock
        pen_ms: (p.PerformanceCount > 0).then(|| p.PerformanceCount as f64 * 1e3 / ticks()),
    }
}

/// Older touchpads click the arrows of a scroll bar, though the window has none: those of Alps about
/// 100 times a second to go to the side. winit does not know that, so it becomes a wheel. A line is
/// a third of a notch, as Windows has it: a swipe then goes as far as one with a wheel. Up and to
/// the left have the same code.
fn arrow_as_wheel(msg: u32, wparam: WPARAM) -> Option<(u32, WPARAM)> {
    let notch = WHEEL_DELTA as i16;
    let back = match (wparam.0 & 0xffff) as i32 {
        code if code == SB_LINEUP.0 => notch / 3,
        code if code == SB_LINEDOWN.0 => -notch / 3,
        code if code == SB_PAGEUP.0 => notch * 5,
        code if code == SB_PAGEDOWN.0 => -notch * 5,
        _ => return None,
    };
    let (wheel, way) = match msg {
        WM_VSCROLL => (WM_MOUSEWHEEL, back),
        WM_HSCROLL => (WM_MOUSEHWHEEL, -back), // it counts to the right
        _ => return None,
    };
    Some((wheel, WPARAM(usize::from(way as u16) << 16)))
}

/// How often this computer sent what. A report of a problem tells it, because every driver has its
/// own way, but never where the pen was.
static HEARD: Mutex<BTreeMap<&str, u32>> = Mutex::new(BTreeMap::new());

pub(crate) fn hear(what: &'static str) {
    if let Ok(mut heard) = HEARD.lock() {
        *heard.entry(what).or_default() += 1;
    }
}

/// Such as "arrows to the side 85, pen 1200, touchpad 14".
pub fn heard() -> String {
    let heard = HEARD.lock().map(|heard| heard.clone()).unwrap_or_default();
    let heard: Vec<_> = heard
        .iter()
        .map(|(what, n)| format!("{what} {n}"))
        .collect();
    heard.join(", ")
}

/// A touchpad turns a wheel by parts of a notch.
fn name(msg: u32, wparam: WPARAM) -> Option<&'static str> {
    let whole = (wparam.0 >> 16) as i16 % WHEEL_DELTA as i16 == 0;
    Some(match (msg, whole) {
        (WM_MOUSEWHEEL, true) => "wheel",
        (WM_MOUSEWHEEL, false) => "wheel in parts",
        (WM_MOUSEHWHEEL, true) => "wheel to the side",
        (WM_MOUSEHWHEEL, false) => "wheel to the side in parts",
        (WM_VSCROLL, _) => "arrows",
        (WM_HSCROLL, _) => "arrows to the side",
        _ => return None,
    })
}

unsafe extern "system" fn pointer_subclass_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    subclass_id: usize,
    ref_data: usize,
) -> LRESULT {
    let queue = ref_data as *const Mutex<Vec<PointerEvent>>;
    if matches!(msg, WM_POINTERDOWN | WM_POINTERUPDATE | WM_POINTERUP) {
        let samples = pen_history(hwnd, (wparam.0 & 0xffff) as u32);
        if !samples.is_empty() {
            hear("pen");
        }
        if let Ok(mut guard) = (*queue).lock() {
            guard.extend(samples);
        }
    }
    if msg == WM_NCDESTROY {
        let _ = RemoveWindowSubclass(hwnd, Some(pointer_subclass_proc), subclass_id);
        drop(Arc::from_raw(queue));
    }
    if let Some(what) = name(msg, wparam) {
        hear(what);
    }
    if let Some((wheel, way)) = arrow_as_wheel(msg, wparam) {
        return DefSubclassProc(hwnd, wheel, way, lparam);
    }
    // Always forward so winit's IME (WM_IME_*) and window lifecycle keep working.
    DefSubclassProc(hwnd, msg, wparam, lparam)
}

/// How long two clicks may be apart, in seconds, as the user has set it in the system.
pub fn double_click() -> f64 {
    // SAFETY: this only asks for a number.
    f64::from(unsafe { GetDoubleClickTime() }) / 1e3
}

/// Start filling `queue` with pen samples for the window.
///
/// # Safety
/// `hwnd_raw` must be a live window owned by the calling thread.
pub unsafe fn install_pointer_subclass(hwnd_raw: isize, queue: PenQueue) -> bool {
    let hwnd = HWND(hwnd_raw as *mut core::ffi::c_void);
    let raw = Arc::into_raw(queue);
    let ok =
        SetWindowSubclass(hwnd, Some(pointer_subclass_proc), SUBCLASS_ID, raw as usize).as_bool();
    if !ok {
        drop(Arc::from_raw(raw));
    }
    ok
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_arrows_of_an_older_touchpad_are_a_wheel() {
        let way = |msg, code| {
            let (wheel, way) = arrow_as_wheel(msg, WPARAM(code))?;
            Some((wheel, (way.0 >> 16) as i16))
        };
        // Recorded on a laptop: only these codes come, and positive is to the right for a wheel.
        let side = [0, 1].map(|code| way(WM_HSCROLL, code));
        assert_eq!(side, [-40, 40].map(|way| Some((WM_MOUSEHWHEEL, way))));
        // Upwards it is positive.
        let up = [0, 1, 2, 3].map(|code| way(WM_VSCROLL, code));
        let wheel = [40, -40, 600, -600].map(|way| Some((WM_MOUSEWHEEL, way)));
        assert_eq!(up, wheel);
        // The end of a click is no way, and no other message is touched.
        assert_eq!(way(WM_HSCROLL, 8), None);
        assert_eq!(way(WM_POINTERUPDATE, 1), None);
        // A report names what came.
        let turn = |way: i16| WPARAM(usize::from(way as u16) << 16);
        assert_eq!(name(WM_MOUSEWHEEL, turn(-240)), Some("wheel"));
        assert_eq!(name(WM_MOUSEWHEEL, turn(-7)), Some("wheel in parts"));
        assert_eq!(name(WM_POINTERUPDATE, turn(120)), None);
    }

    #[test]
    fn pen_samples_map_to_window_pixels() {
        let rect = |right, bottom| RECT {
            left: 0,
            top: 0,
            right,
            bottom,
        };
        let mut info = POINTER_PEN_INFO::default();
        info.pointerInfo.pointerFlags = POINTER_FLAG_DOWN | POINTER_FLAG_INCONTACT;
        info.pointerInfo.ptPixelLocationRaw = POINT { x: 500, y: 300 };
        info.pointerInfo.ptHimetricLocationRaw = POINT { x: 5005, y: 3002 };
        info.penMask = PEN_MASK_PRESSURE | PEN_MASK_TILT_X;
        info.pressure = 512;
        (info.tiltX, info.tiltY) = (-30, 70);
        info.penFlags = PEN_FLAG_ERASER | PEN_FLAG_BARREL;
        let origin = POINT { x: 100, y: 50 };

        let e = pen_event(&info, origin, Some((rect(19200, 10800), rect(1920, 1080))));
        assert!((e.x - 400.5).abs() < 1e-6 && (e.y - 250.2).abs() < 1e-6);
        assert_eq!((e.phase, e.pressure), (PointerPhase::Down, 0.5));
        assert!(e.eraser_tip && e.button == Button::Right);
        assert_eq!(
            (e.tilt_x, e.tilt_y),
            (-30.0, 0.0),
            "only what the pen tells"
        );

        // A tablet area that does not match the screen, or none at all: stay at the pixel.
        for rects in [
            Some((rect(9600, 5400), rect(1920, 1080))),
            Some((rect(0, 0), rect(1920, 1080))),
            None,
        ] {
            let e = pen_event(&info, origin, rects);
            assert!((e.x - 400.0).abs() <= 1.0 && (e.y - 250.0).abs() <= 1.0);
        }

        info.pointerInfo.pointerFlags = POINTER_FLAG_UP;
        info.pressure = 0;
        let e = pen_event(&info, origin, None);
        assert_eq!((e.phase, e.pressure), (PointerPhase::Up, 0.0));
        info.pointerInfo.pointerFlags = Default::default();
        assert_eq!(pen_event(&info, origin, None).phase, PointerPhase::Hover);
    }
}
