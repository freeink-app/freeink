//! Reads the pen of a tablet from the mouse events of macOS, which carry its pressure and tilt.
//! winit keeps handling the same events, as those of a mouse.

use crate::{Button, InputSource, PenQueue, PointerEvent, PointerPhase};
use block2::RcBlock;
use objc2_app_kit::{
    NSEvent, NSEventMask, NSEventSubtype, NSEventType, NSPointingDeviceType, NSView,
};
use objc2_foundation::NSPoint;
use std::cell::Cell;
use std::ptr::NonNull;

/// What the pen does in this event, at a place in window pixels. Nothing for a mouse.
fn pen_event(event: &NSEvent, at: NSPoint, eraser_tip: bool) -> Option<PointerEvent> {
    let phase = match event.r#type() {
        NSEventType::LeftMouseDown | NSEventType::RightMouseDown => PointerPhase::Down,
        NSEventType::LeftMouseDragged | NSEventType::RightMouseDragged => PointerPhase::Move,
        NSEventType::LeftMouseUp | NSEventType::RightMouseUp => PointerPhase::Up,
        NSEventType::MouseMoved => PointerPhase::Hover,
        _ => return None,
    };
    if event.subtype() != NSEventSubtype::TabletPoint {
        return None;
    }
    let tilt = event.tilt();
    Some(PointerEvent {
        pointer_id: 1,
        source: InputSource::Pen,
        phase,
        x: at.x,
        y: at.y,
        pressure: event.pressure().into(),
        tilt_x: tilt.x * 90.0,
        tilt_y: tilt.y * -90.0, // it counts upwards here
        twist: event.rotation().into(),
        eraser_tip,
        button: match event.r#type() {
            NSEventType::RightMouseDown => Button::Right,
            _ => Button::Main,
        },
        time_ms: 0.0, // the app stamps samples with its own frame clock
        pen_ms: Some(event.timestamp() * 1e3),
    })
}

/// Whether the end that comes near the tablet is the eraser, in an event that tells this.
fn nears_with_eraser(event: &NSEvent) -> Option<bool> {
    let tells = match event.r#type() {
        NSEventType::TabletProximity => true,
        NSEventType::LeftMouseDown
        | NSEventType::LeftMouseDragged
        | NSEventType::LeftMouseUp
        | NSEventType::MouseMoved => event.subtype() == NSEventSubtype::TabletProximity,
        _ => false,
    };
    tells.then(|| event.pointingDeviceType() == NSPointingDeviceType::Eraser)
}

/// How long two clicks may be apart, in seconds, as the user has set it in the system.
pub fn double_click() -> f64 {
    NSEvent::doubleClickInterval()
}

/// Start filling `queue` with pen samples for the window that this view fills.
///
/// # Safety
/// `view` must be a live `NSView`, and this the main thread.
pub unsafe fn install_pen_monitor(view: NonNull<std::ffi::c_void>, queue: PenQueue) {
    let Some(view) = objc2::rc::Retained::retain(view.as_ptr().cast::<NSView>()) else {
        return;
    };
    let eraser = Cell::new(false);
    let watch = RcBlock::new(move |event: NonNull<NSEvent>| {
        // SAFETY: the system hands over a live event.
        let seen = unsafe { event.as_ref() };
        if let Some(is_eraser) = nears_with_eraser(seen) {
            eraser.set(is_eraser);
        }
        // Open windows of the system have events of their own.
        let window = view.window();
        if let Some(window) = window.filter(|w| w.windowNumber() == seen.windowNumber()) {
            let at = view.convertPoint_fromView(seen.locationInWindow(), None);
            let dots = window.backingScaleFactor();
            let at = NSPoint::new(at.x * dots, at.y * dots);
            if let Some(sample) = pen_event(seen, at, eraser.get()) {
                if let Ok(mut queue) = queue.lock() {
                    queue.push(sample);
                }
            }
        }
        event.as_ptr()
    });
    // Otherwise macOS leaves out samples between two frames.
    NSEvent::setMouseCoalescingEnabled(false);
    let kinds = NSEventMask::LeftMouseDown
        | NSEventMask::LeftMouseDragged
        | NSEventMask::LeftMouseUp
        | NSEventMask::RightMouseDown
        | NSEventMask::RightMouseDragged
        | NSEventMask::RightMouseUp
        | NSEventMask::MouseMoved
        | NSEventMask::TabletProximity;
    // It watches for as long as the app runs.
    std::mem::forget(NSEvent::addLocalMonitorForEventsMatchingMask_handler(
        kinds, &watch,
    ));
}

#[cfg(test)]
mod tests {
    use super::*;
    use objc2::rc::Retained;
    use objc2_core_graphics::{CGEvent, CGEventField, CGEventType, CGMouseButton};

    fn event(kind: CGEventType, subtype: i64, pressure: f64) -> Retained<NSEvent> {
        let place = NSPoint::new(10.0, 20.0);
        let event = CGEvent::new_mouse_event(None, kind, place, CGMouseButton::Left);
        let event = event.unwrap();
        let some = Some(&*event);
        CGEvent::set_integer_value_field(some, CGEventField::MouseEventSubtype, subtype);
        for (field, value) in [
            (CGEventField::MouseEventPressure, pressure),
            (CGEventField::TabletEventTiltX, 0.5),
            (CGEventField::TabletEventTiltY, 0.25),
        ] {
            CGEvent::set_double_value_field(some, field, value);
        }
        NSEvent::eventWithCGEvent(&event).unwrap()
    }

    #[test]
    fn a_pen_has_pressure_and_a_mouse_stays_a_mouse() {
        let at = NSPoint::new(400.5, 250.25);
        for (kind, phase) in [
            (CGEventType::LeftMouseDown, PointerPhase::Down),
            (CGEventType::LeftMouseDragged, PointerPhase::Move),
            (CGEventType::LeftMouseUp, PointerPhase::Up),
            (CGEventType::MouseMoved, PointerPhase::Hover),
        ] {
            let pen = pen_event(&event(kind, 1, 0.3), at, true).unwrap();
            assert_eq!((pen.phase, pen.source), (phase, InputSource::Pen));
            assert_eq!((pen.x, pen.y, pen.eraser_tip), (400.5, 250.25, true));
            assert!((pen.pressure - 0.3).abs() < 0.01, "{pen:?}");
            assert!((pen.tilt_x - 45.0).abs() < 0.1 && (pen.tilt_y + 22.5).abs() < 0.1);
            assert_eq!(pen_event(&event(kind, 0, 1.0), at, false), None, "a mouse");
        }
    }
}
