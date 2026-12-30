//! FreeInk: when the next frame should begin.
//!
//! The screen takes a frame at fixed times. One that is ready early lies there until the next of
//! them, and the pen has moved on meanwhile. So the frame begins later, and is ready after half of
//! the time. The other half is for the graphics card and the system.

/// The app sets this in the data of egui when the next frame may take longer than this one.
pub const HEAVY: &str = "the next frame is heavy";

/// In frames: about a second. A window that just opened is often late.
const REST: u32 = 64;

/// One of so many frames is not held back. If the screen then takes it sooner, it is faster than it
/// seemed: after two slow frames, a screen with 120 Hz looks like one with 60, and would stay so.
const TRY: u32 = 64;

/// All times are in seconds.
#[derive(Debug)]
pub struct Pace {
    /// When the screen last took a frame, and how long after the one before.
    turn: f64,
    period: f64,
    /// How long the last frame was held back.
    held: f64,
    frames: u32,
    /// How many frames came too late because of that. Forgotten one by one.
    late: f64,
    /// So many frames are not held back any more, and so many the next time: twice as many, but
    /// less for every frame that was in time.
    rest: u32,
    next_rest: u32,
}

impl Default for Pace {
    fn default() -> Self {
        Self {
            turn: 0.,
            period: 0.,
            held: 0.,
            frames: 0,
            late: 0.,
            rest: 0,
            next_rest: REST,
        }
    }
}

impl Pace {
    /// The app handed a frame over at `ready`, and the screen can take another one since `now`.
    /// Returns how long to wait before the pen is read for it. A frame that is `heavy` gets all of
    /// the time.
    pub fn hold(&mut self, ready: f64, now: f64, heavy: bool) -> f64 {
        let period = now - self.turn;
        let work = ready - self.turn - self.held;
        self.rest = self.rest.saturating_sub(1);
        if self.held > 0. {
            let late = work < self.period && period > self.period * 1.5;
            if late {
                self.late += 1.;
            } else {
                self.late = (self.late - 1. / 240.).max(0.);
                self.next_rest = (self.next_rest - 1).max(REST);
            }
        }
        // Every system is late now and then. Three times in a few seconds is this computer: it
        // needs the time, or it is busy with something else.
        if self.late > 2.5 {
            self.late = 0.;
            self.rest = self.next_rest;
            self.next_rest = self.next_rest.saturating_mul(2);
        }
        // After a pause nobody knows when it comes again, and a slow computer has no time to spare.
        let steady = (period - self.period).abs() < period * 0.4 && period < 0.025;
        self.frames = (self.frames + 1) % TRY;
        self.held = if steady && self.rest == 0 && self.frames > 0 && !heavy {
            (period.min(self.period) * 0.5 - work).max(0.) // the next frame will take about as long
        } else {
            0.
        };
        (self.turn, self.period) = (now, period);
        self.held
    }
}
