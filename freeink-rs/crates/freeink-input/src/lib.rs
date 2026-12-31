//! Unified low-latency pointer input pipeline for FreeInk.
//!
//! Provides mouse/touch velocity-pressure simulation, transient wet-layer
//! stroke prediction, palm rejection, and all samples of the pen on Windows and macOS.

use freeink_ink::{append_sample, clamp, fountain, steady, InkTool, RawSample};
use std::sync::{Arc, Mutex};

#[cfg(target_os = "macos")]
pub mod mac;
#[cfg(windows)]
pub mod touchpad_windows;
#[cfg(windows)]
pub mod win32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputSource {
    Pen,
    Mouse,
    Touch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointerPhase {
    /// In range of the tablet but not touching.
    Hover,
    Down,
    Move,
    Up,
    Cancel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    /// The left one, or the tip of the pen.
    Main,
    Right,
    Middle,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PointerEvent {
    pub pointer_id: u32,
    pub source: InputSource,
    pub phase: PointerPhase,
    pub x: f64,
    pub y: f64,
    pub pressure: f64,
    pub tilt_x: f64,
    pub tilt_y: f64,
    pub twist: f64,
    pub eraser_tip: bool,
    /// Of the mouse, or the button of the pen that stands for it. Only `Down` tells it.
    pub button: Button,
    pub time_ms: f64,
    /// When the pen was there, by the clock of the system, which began at some time. The app only
    /// knows the frame in which it heard of it.
    pub pen_ms: Option<f64>,
}

/// Pen samples in physical window pixels, filled by the hook for Windows or macOS.
pub type PenQueue = Arc<Mutex<Vec<PointerEvent>>>;

/// EMA velocity-to-pressure curve for mouse/touch so strokes feel organic
/// instead of uniform plastic tubes.
/// `ms` is the time since `last`. The width follows it and not the number of samples: some mice send
/// 60 in a second, others 1000.
fn pressure_from_speed(last: Option<&RawSample>, x: f64, y: f64, ms: f64) -> f64 {
    let Some(prev) = last else {
        return 0.48;
    };
    let dt = ms.max(0.5);
    let (dx, dy) = (x - prev.x, y - prev.y);
    let dist = (dx * dx + dy * dy).sqrt();
    let speed = dist / dt;
    let target = clamp(0.60 - speed * 0.14, 0.30, 0.62);
    let keep = 0.72_f64.powf(dt / 8.0);
    prev.p * keep + target * (1.0 - keep)
}

/// How far the wet ink is ahead of the last sample.
const AHEAD_MS: f64 = 10.;

/// Adds a short predicted sample for the wet ink, which never gets into the finished stroke.
fn write_predicted_wet_points(points: &[RawSample], times: &[f64], out: &mut Vec<RawSample>) {
    let ([.., a, b], [.., before, now]) = (points, times) else {
        return;
    };
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let step = dx.hypot(dy);
    if step < 0.25 || now - before > 32. || (points.len() == 2 && step > 24.) {
        return;
    }
    // The last step alone is rough: samples are rounded, the hand shakes, and some drivers give all
    // samples that they send together the same time.
    let first = times.iter().rposition(|t| now - t >= 10.).unwrap_or(0);
    let (from, ms) = (&points[first], now - times[first]);
    if ms <= 0. {
        return;
    }
    let (x, y) = (b.x - from.x, b.y - from.y);
    let way = x.hypot(y);
    // Don't guess through corners.
    if x * dx + y * dy <= 0.8 * way * step {
        return;
    }
    let ahead = (AHEAD_MS / ms).min(2.).min(16. / way);
    out.push(RawSample {
        x: b.x + x * ahead,
        y: b.y + y * ahead,
        ..*b
    });
}

/// Rejects incidental palm touch while a stylus is actively touching or within
/// the recent grace window.
#[derive(Debug, Default)]
pub struct PalmRejector {
    pen_down: bool,
    last_pen_ms: f64,
    /// When it was on the tablet, not only near it.
    last_contact_ms: f64,
    grace_ms: f64,
}

impl PalmRejector {
    pub fn new(grace_ms: f64) -> Self {
        Self {
            pen_down: false,
            last_pen_ms: f64::NEG_INFINITY,
            last_contact_ms: f64::NEG_INFINITY,
            grace_ms,
        }
    }

    pub fn should_accept(&mut self, ev: &PointerEvent) -> bool {
        match ev.source {
            InputSource::Pen => {
                self.last_pen_ms = ev.time_ms;
                self.pen_down = matches!(ev.phase, PointerPhase::Down | PointerPhase::Move);
                if self.pen_down || ev.phase == PointerPhase::Up {
                    self.last_contact_ms = ev.time_ms;
                }
                true
            }
            InputSource::Touch => self.accepts_touch(ev.time_ms),
            // Some tablet drivers send mouse clicks along with the pen. The middle button is none of
            // those: drivers use it for a button on the pen.
            InputSource::Mouse => {
                ev.button == Button::Middle || ev.time_ms - self.last_pen_ms >= self.grace_ms
            }
        }
    }

    /// Whether a click that was not accepted comes from a button of the pen, which is in the air,
    /// and does not repeat its tip.
    pub fn is_pen_button(&self, ev: &PointerEvent) -> bool {
        ev.source == InputSource::Mouse && ev.time_ms - self.last_contact_ms >= self.grace_ms
    }

    /// Whether a touch that began then is a finger. A pen that came later makes it a palm.
    pub fn accepts_touch(&self, began_ms: f64) -> bool {
        !self.pen_down && began_ms - self.last_pen_ms >= self.grace_ms
    }
}

/// Collects real samples at full input rate and tracks transient predicted tips.
#[derive(Debug, Default)]
pub struct LiveStrokeBuffer {
    pub points: Vec<RawSample>,
    pub predicted: Vec<RawSample>,
    /// How far the line may go away from the samples to be smooth, see `steady`.
    pub reach: f64,
    /// It is written with a fountain pen.
    pub fountain: bool,
    /// When each of `points` was there.
    times: Vec<f64>,
    simulate_velocity: bool,
    /// Off draws every stroke at one width, whatever the pen reports.
    use_pressure: bool,
    /// Draw one straight line from the first sample to the newest one.
    ruler: bool,
}

impl LiveStrokeBuffer {
    pub fn start(tool: InkTool, use_pressure: bool, ruler: bool) -> Self {
        Self {
            points: Vec::new(),
            predicted: Vec::new(),
            reach: 0.0,
            fountain: false,
            times: Vec::new(),
            simulate_velocity: tool != InkTool::Highlighter,
            use_pressure,
            ruler,
        }
    }

    pub fn push(&mut self, ev: &PointerEvent) -> bool {
        // The speed of a mouse says nothing about a ruled line, and a highlighter has one width.
        let even = self.ruler && (ev.source != InputSource::Pen || !self.simulate_velocity);
        let use_pressure = self.use_pressure && !even;
        let last_ms = self.times.last().copied().unwrap_or(f64::NEG_INFINITY);
        let time_ms = ev.pen_ms.unwrap_or(ev.time_ms);
        let since = time_ms - last_ms;
        let mut p = if !use_pressure {
            0.5
        } else if ev.source == InputSource::Pen {
            clamp(
                if ev.pressure.is_finite() {
                    ev.pressure
                } else {
                    0.5
                },
                0.03,
                1.0,
            )
        } else if self.simulate_velocity {
            pressure_from_speed(self.points.last(), ev.x, ev.y, since)
        } else {
            0.5
        };

        let tilt = use_pressure && ev.source == InputSource::Pen;
        let mut tx = if tilt {
            clamp(ev.tilt_x, -90.0, 90.0) as f32
        } else {
            0.0
        };
        let mut ty = if tilt {
            clamp(ev.tilt_y, -90.0, 90.0) as f32
        } else {
            0.0
        };
        let mut twist = if ev.source == InputSource::Pen {
            clamp(ev.twist, 0.0, 360.0) as f32
        } else {
            0.0
        };

        if let Some(last) = self.points.last() {
            // The end of a stroke in the same place says nothing new, nor does a mouse, which macOS
            // also reports there when its button goes up. As a sample, it would be a sudden stop at
            // the end of a fast line.
            let says_more = ev.phase != PointerPhase::Up && ev.source == InputSource::Pen;
            if !says_more && (ev.x, ev.y) == (last.x, last.y) {
                self.predicted.clear();
                return false;
            }
            // Pen-lift reports 0 pressure after contact ends; preserve last width.
            if ev.phase == PointerPhase::Up && ev.source == InputSource::Pen && ev.pressure == 0.0 {
                p = last.p;
                tx = last.tx;
                ty = last.ty;
                twist = last.twist;
            }
        }

        let added = append_sample(
            &mut self.points,
            RawSample {
                x: ev.x,
                y: ev.y,
                p,
                tx,
                ty,
                twist,
            },
        );
        self.predicted.clear();
        if added {
            self.times.push(last_ms.max(time_ms));
            if ev.phase == PointerPhase::Move && !self.ruler {
                write_predicted_wet_points(&self.points, &self.times, &mut self.predicted);
            }
        }
        added
    }

    /// One straight line to the newest sample, exactly level or upright when it nearly is. Each
    /// place on it keeps the pressure with which the pen last passed there.
    fn ruled(&self) -> Vec<RawSample> {
        let (Some(from), Some(to)) = (self.points.first(), self.points.last()) else {
            return Vec::new();
        };
        let (mut dx, mut dy) = (to.x - from.x, to.y - from.y);
        if dx.abs() < dy.abs() * 0.05 {
            dx = 0.0;
        } else if dy.abs() < dx.abs() * 0.05 {
            dy = 0.0;
        }
        let length = dx.hypot(dy);
        let at = |way: f64, sample: &RawSample| RawSample {
            x: from.x + dx * way / length.max(1e-9),
            y: from.y + dy * way / length.max(1e-9),
            ..*sample
        };
        let mut line = vec![at(length, to)];
        let mut last = length;
        for sample in self.points.iter().rev() {
            let way = ((sample.x - from.x) * dx + (sample.y - from.y) * dy) / length.max(1e-9);
            if way <= 0.0 {
                if length > 0.0 {
                    line.push(at(0.0, sample));
                }
                break;
            }
            // Closer ones would make steps in the width.
            if way < last - 1.0 {
                line.push(at(way, sample));
                last = way;
            }
        }
        line.reverse();
        let force = |s: &RawSample| (s.p, s.tx, s.ty);
        if line.iter().all(|s| force(s) == force(to)) {
            let ends = 1..line.len().max(2) - 1;
            line.drain(ends);
        }
        line
    }

    /// Samples to draw while the pen is down.
    pub fn wet_points(&self) -> Vec<RawSample> {
        self.line(&self.predicted)
    }

    fn line(&self, predicted: &[RawSample]) -> Vec<RawSample> {
        let line = if self.ruler {
            self.ruled()
        } else {
            let mut times = self.times.clone();
            if !predicted.is_empty() {
                times.extend(self.times.last().map(|last| last + AHEAD_MS));
            }
            steady(&[&self.points, predicted].concat(), &times, self.reach)
        };
        match self.fountain {
            true => fountain(&line),
            false => line,
        }
    }

    /// The stroke to keep.
    pub fn finalize(self) -> Vec<RawSample> {
        self.line(&[]).iter().map(|s| s.rounded()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the ruler makes of samples with a place and a pressure.
    fn ruled(source: InputSource, tool: InkTool, samples: &[(f64, f64, f64)]) -> Vec<RawSample> {
        let mut buf = LiveStrokeBuffer::start(tool, true, true);
        for (i, &(x, y, pressure)) in samples.iter().enumerate() {
            buf.push(&PointerEvent {
                pointer_id: 1,
                source,
                phase: PointerPhase::Move,
                x,
                y,
                pressure,
                tilt_x: 0.0,
                tilt_y: 0.0,
                twist: 0.0,
                eraser_tip: false,
                button: Button::Main,
                time_ms: i as f64 * 5.0,
                pen_ms: None,
            });
        }
        let wet = buf.wet_points();
        let kept = buf.finalize();
        assert_eq!(
            wet.len(),
            kept.len(),
            "the line changes when the pen is lifted"
        );
        kept
    }

    #[test]
    fn the_ruler_makes_one_straight_line_and_keeps_the_pressure() {
        let line = |points: &[(f64, f64, f64)]| -> Vec<RawSample> {
            let points = points.iter().map(|&(x, y, p)| RawSample::new(x, y, p));
            points.collect()
        };
        // Too far, back again, and nearly level.
        let way = [
            (10., 10., 0.2),
            (60., 14., 0.8),
            (110., 5., 0.4),
            (300., 9., 1.0),
            (210., 14., 0.6),
        ];
        let wanted = [
            (10., 10., 0.2),
            (60., 10., 0.8),
            (110., 10., 0.4),
            (210., 10., 0.6),
        ];
        assert_eq!(ruled(InputSource::Pen, InkTool::Pen, &way), line(&wanted));
        // A mouse has no pressure, and a highlighter does not show it.
        let even = line(&[(10., 10., 0.5), (210., 10., 0.5)]);
        assert_eq!(ruled(InputSource::Mouse, InkTool::Pen, &way), even);
        assert_eq!(ruled(InputSource::Pen, InkTool::Highlighter, &way), even);
        // The line turns to the other side: what is behind its start is gone.
        let turned = [
            (100., 50., 0.3),
            (200., 50., 0.9),
            (100., 50., 0.5),
            (0., 50., 0.7),
        ];
        let wanted = [(100., 50., 0.5), (0., 50., 0.7)];
        assert_eq!(
            ruled(InputSource::Pen, InkTool::Pen, &turned),
            line(&wanted)
        );
        // Slanted, and a dot.
        let slanted = ruled(
            InputSource::Pen,
            InkTool::Pen,
            &[(0., 0., 0.2), (40., 20., 0.9), (60., 80., 0.4)],
        );
        assert_eq!(
            slanted,
            line(&[(0., 0., 0.2), (24., 32., 0.9), (60., 80., 0.4)])
        );
        let dot = ruled(
            InputSource::Pen,
            InkTool::Pen,
            &[(5., 5., 0.2), (5., 5., 0.8)],
        );
        assert_eq!(dot, line(&[(5., 5., 0.8)]));
    }

    #[test]
    fn palm_rejector_blocks_touch_during_and_after_pen() {
        let mut pr = PalmRejector::new(250.0);
        let pen_down = PointerEvent {
            pointer_id: 1,
            source: InputSource::Pen,
            phase: PointerPhase::Down,
            x: 10.0,
            y: 10.0,
            pressure: 0.6,
            tilt_x: 0.0,
            tilt_y: 0.0,
            twist: 0.0,
            eraser_tip: false,
            button: Button::Main,
            time_ms: 100.0,
            pen_ms: None,
        };
        let touch = PointerEvent {
            source: InputSource::Touch,
            pointer_id: 2,
            time_ms: 110.0,
            ..pen_down
        };
        let pen_up = PointerEvent {
            phase: PointerPhase::Up,
            time_ms: 120.0,
            ..pen_down
        };
        let late_touch = PointerEvent {
            source: InputSource::Touch,
            pointer_id: 2,
            time_ms: 500.0,
            ..pen_down
        };
        assert!(pr.should_accept(&pen_down));
        assert!(!pr.should_accept(&touch));
        assert!(pr.should_accept(&pen_up));
        assert!(!pr.should_accept(&PointerEvent {
            time_ms: 200.0,
            ..touch
        }));
        let mouse = |time_ms| PointerEvent {
            source: InputSource::Mouse,
            time_ms,
            ..pen_down
        };
        assert!(
            !pr.should_accept(&mouse(130.0)),
            "click repeated by the driver"
        );
        assert!(pr.should_accept(&PointerEvent {
            button: Button::Middle,
            ..mouse(130.0)
        }));
        assert!(pr.should_accept(&mouse(500.0)));
        assert!(pr.should_accept(&late_touch));
        assert!(!pr.is_pen_button(&mouse(130.0)));
        // A hovering pen keeps the palm out, but not for ever after it leaves.
        assert!(pr.should_accept(&PointerEvent {
            phase: PointerPhase::Hover,
            time_ms: 600.0,
            ..pen_down
        }));
        assert!(!pr.should_accept(&mouse(610.0)) && pr.is_pen_button(&mouse(610.0)));
        assert!(!pr.should_accept(&PointerEvent {
            time_ms: 700.0,
            ..touch
        }));
        assert!(pr.should_accept(&PointerEvent {
            time_ms: 900.0,
            ..touch
        }));
    }

    #[test]
    fn live_buffer_preserves_pen_lift_pressure_and_strips_time() {
        let mut buf = LiveStrokeBuffer::start(InkTool::Pen, true, false);
        buf.push(&PointerEvent {
            pointer_id: 1,
            source: InputSource::Pen,
            phase: PointerPhase::Down,
            x: 10.0,
            y: 10.0,
            pressure: 0.8,
            tilt_x: 10.0,
            tilt_y: 20.0,
            twist: 3600.0, // from an odd driver
            eraser_tip: false,
            button: Button::Main,
            time_ms: 10.0,
            pen_ms: None,
        });
        buf.push(&PointerEvent {
            pointer_id: 1,
            source: InputSource::Pen,
            phase: PointerPhase::Up,
            x: 14.0,
            y: 10.0,
            pressure: 0.0,
            tilt_x: 0.0,
            tilt_y: 0.0,
            twist: 0.0,
            eraser_tip: false,
            button: Button::Main,
            time_ms: 20.0,
            pen_ms: None,
        });
        let saved = buf.finalize();
        assert_eq!(saved.len(), 2);
        assert_eq!(saved[1].p, 0.8);
        assert_eq!(saved[0].twist, 360.0, "a note with more does not open");
    }

    #[test]
    fn drawn_ink_stays_still_while_the_stroke_grows() {
        use freeink_ink::{outline, SmoothingLevel, SplinePoint, StrokeStyle};
        // As the app draws it.
        let style = StrokeStyle {
            smoothing: SmoothingLevel::Off,
            ..StrokeStyle::default()
        };
        fn offset(p: &SplinePoint, line: &[SplinePoint]) -> f64 {
            line.windows(2)
                .map(|w| {
                    let (dx, dy) = (w[1].x - w[0].x, w[1].y - w[0].y);
                    let len = (dx * dx + dy * dy).max(1e-12);
                    let u = clamp(((p.x - w[0].x) * dx + (p.y - w[0].y) * dy) / len, 0.0, 1.0);
                    (p.x - w[0].x - u * dx).hypot(p.y - w[0].y - u * dy)
                })
                .fold(f64::INFINITY, f64::min)
        }
        let mut buf = LiveStrokeBuffer::start(InkTool::Pen, true, false);
        buf.reach = SmoothingLevel::Natural.reach();
        let mut previous: Vec<SplinePoint> = Vec::new();
        for i in 0..400 {
            let s = i as f64;
            buf.push(&PointerEvent {
                pointer_id: 1,
                source: InputSource::Mouse,
                phase: PointerPhase::Move,
                x: (60.0 + s * 0.9 + 18.0 * (s * 0.11).sin()).round(),
                y: (300.0 + 30.0 * (s * 0.17).sin()).round(),
                pressure: 0.5,
                tilt_x: 0.0,
                tilt_y: 0.0,
                twist: 0.0,
                eraser_tip: false,
                button: Button::Main,
                time_ms: s * 8.3,
                pen_ms: None,
            });
            let now = outline(&buf.wet_points(), &style).points;
            let tip = *buf.points.last().unwrap();
            for p in &previous {
                if (p.x - tip.x).hypot(p.y - tip.y) > 90.0 {
                    let moved = offset(p, &now);
                    assert!(moved < 0.05, "sample {i}: drawn ink moved {moved:.2}px");
                }
            }
            previous = now;
        }
    }

    #[test]
    fn pressure_off_ignores_force_tilt_and_speed() {
        for source in [InputSource::Pen, InputSource::Mouse] {
            let mut buf = LiveStrokeBuffer::start(InkTool::Pen, false, false);
            for i in 0..5 {
                buf.push(&PointerEvent {
                    pointer_id: 1,
                    source,
                    phase: PointerPhase::Move,
                    x: (i * i) as f64,
                    y: 0.0,
                    pressure: i as f64 * 0.2,
                    tilt_x: 40.0,
                    tilt_y: 10.0,
                    twist: 0.0,
                    eraser_tip: false,
                    button: Button::Main,
                    time_ms: i as f64 * 8.0,
                    pen_ms: None,
                });
            }
            assert_eq!(buf.points.len(), 5);
            assert!(buf
                .points
                .iter()
                .all(|s| (s.p, s.tx, s.ty) == (0.5, 0.0, 0.0)));
        }
    }

    #[test]
    fn mouse_velocity_pressure_thins_fast_strokes() {
        let mut buf = LiveStrokeBuffer::start(InkTool::Pen, true, false);
        let mut mouse = |phase, x, time_ms| {
            let added = buf.push(&PointerEvent {
                pointer_id: 1,
                source: InputSource::Mouse,
                phase,
                x,
                y: 0.0,
                pressure: 0.5,
                tilt_x: 0.0,
                tilt_y: 0.0,
                twist: 0.0,
                eraser_tip: false,
                button: Button::Main,
                time_ms,
                pen_ms: None,
            });
            (added, buf.predicted.len())
        };
        assert_eq!(mouse(PointerPhase::Down, 0.0, 0.0), (true, 0));
        assert_eq!(mouse(PointerPhase::Move, 20.0, 8.0), (true, 1));
        // macOS reports the place once more when the button goes up.
        assert_eq!(mouse(PointerPhase::Move, 20.0, 16.0), (false, 0));
        assert_eq!(mouse(PointerPhase::Up, 20.0, 16.0), (false, 0));
        assert!(buf.points.len() == 2 && buf.points[1].p < buf.points[0].p);
    }

    #[test]
    fn the_tip_follows_the_clock_of_the_pen() {
        // Three samples in one frame and one in the next. The screen says nothing about their speed.
        let tip = |pen: bool| {
            let mut buf = LiveStrokeBuffer::start(InkTool::Pen, true, false);
            for (i, frame) in [0.0, 5.3, 10.6, 32.0].into_iter().enumerate() {
                let i = i as f64;
                buf.push(&PointerEvent {
                    pointer_id: 1,
                    source: InputSource::Pen,
                    phase: PointerPhase::Move,
                    x: i * 2.0,
                    y: 0.0,
                    pressure: 0.5,
                    tilt_x: 0.0,
                    tilt_y: 0.0,
                    twist: 0.0,
                    eraser_tip: false,
                    button: Button::Main,
                    time_ms: frame,
                    pen_ms: pen.then_some(7e8 + i * 5.0),
                });
            }
            buf.predicted[0].x
        };
        assert!((tip(true) - 10.0).abs() < 1e-6, "10 ms at 2 units in 5 ms");
        assert!(tip(false) < 7.5);
    }

    #[test]
    fn a_line_looks_the_same_from_every_mouse_and_pen() {
        // Waves at a usual speed. A sample every `step` ms, and some drivers give 8 ms of them one
        // time. Returns the pressure soon after the start and how far the tip is ahead.
        let draw = |source, step: f64, together: bool| {
            let mut buf = LiveStrokeBuffer::start(InkTool::Pen, true, false);
            let place = |ms: f64| (0.3 * ms, 9.0 * (ms / 60.0).sin());
            for i in 0..=(400.0 / step) as usize {
                let ms = i as f64 * step;
                let (x, y) = place(ms);
                let clock = if together {
                    (ms / 8.0).ceil() * 8.0
                } else {
                    ms
                };
                buf.push(&PointerEvent {
                    pointer_id: 1,
                    source,
                    phase: PointerPhase::Move,
                    x,
                    y,
                    pressure: 0.5,
                    tilt_x: 0.0,
                    tilt_y: 0.0,
                    twist: 0.0,
                    eraser_tip: false,
                    button: Button::Main,
                    time_ms: clock,
                    pen_ms: (source == InputSource::Pen).then_some(7e8 + clock),
                });
            }
            let last = buf.points.last().unwrap().x;
            let tip = buf.predicted.last().map_or(0.0, |tip| tip.x - last);
            (buf.points[(16.0 / step) as usize].p, tip)
        };
        let (usual, _) = draw(InputSource::Mouse, 8.0, false);
        for step in [16.0, 4.0, 2.0, 1.0] {
            let (pressure, _) = draw(InputSource::Mouse, step, false);
            assert!((pressure - usual).abs() < 0.01, "{step}: {pressure}");
        }
        // 10 ms ahead, whatever the clock of the pen is like.
        for (step, together) in [(8.0, false), (5.0, false), (1.0, false), (2.0, true)] {
            let (_, tip) = draw(InputSource::Pen, step, together);
            assert!((2.0..4.0).contains(&tip), "{step}: {tip}");
        }
    }
}
