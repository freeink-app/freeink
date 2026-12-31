//! Movement that shows where things come from and where they go. Everything takes
//! `Style::animation_time`, which is 0 on a computer that is set to show no animations.

use egui::{Context, Id, Rect, Ui};

/// How long a movement takes, in seconds: long enough to be seen, too short to wait for.
pub const TIME: f32 = 0.18;

/// How long the screen shows a frame, in seconds. The app begins one a little sooner and the next one
/// later, but the screen takes them evenly: a page that moves by the measured time jerks.
pub struct Beat(f32);

impl Default for Beat {
    fn default() -> Self {
        Self(1. / 60.)
    }
}

impl Beat {
    /// The time between this frame and the last one on the screen, when they began with this `gap`.
    pub fn even(&mut self, gap: f32) -> f32 {
        if gap <= 0. {
            return 0.; // egui lays out the same frame again
        }
        if gap > 0.2 {
            return self.0; // nothing moved for a while
        }
        let turns = (gap / self.0).round().max(1.);
        if turns > 3. {
            // A slow frame says little about the screen, but all of its time went by. Otherwise the
            // page falls behind the fingers and goes on after they stop.
            return gap;
        }
        self.0 += (gap / turns - self.0) * 0.1;
        turns * self.0
    }
}

/// How far a movement that began at `since` has come, from 0 to 1: fast at first, then slower.
pub fn progress(ctx: &Context, since: f64) -> f32 {
    progress_at(ctx, ctx.input(|i| (i.time - since) as f32))
}

/// The same for one that began `age` seconds ago.
pub fn progress_at(ctx: &Context, age: f32) -> f32 {
    let time = ctx.style().animation_time;
    let age = age + ctx.input(|i| i.predicted_dt) / 2.;
    if time <= 0. || age >= time {
        return 1.;
    }
    ctx.request_repaint();
    egui::emath::easing::cubic_out(age / time)
}

/// `progress` since `id` came into view.
pub fn appear(ctx: &Context, id: Id) -> f32 {
    progress(ctx, seen_since(ctx, id))
}

/// The part of `seconds` that is over since `id` came into view, for something that is drawn slowly.
pub fn part_of(ctx: &Context, id: Id, seconds: f32) -> f32 {
    let age = ctx.input(|i| i.time) - seen_since(ctx, id);
    if ctx.style().animation_time <= 0. || age as f32 >= seconds {
        return 1.;
    }
    ctx.request_repaint();
    age as f32 / seconds
}

/// When `id` came into view. It has to be asked for in every frame.
fn seen_since(ctx: &Context, id: Id) -> f64 {
    let (now, pass) = (ctx.input(|i| i.time), ctx.cumulative_pass_nr());
    let id = id.with("appear");
    ctx.data_mut(|d| {
        let seen = d.get_temp::<(f64, u64)>(id);
        let since = seen.filter(|(_, last)| last + 1 >= pass);
        let since = since.map_or(now, |(since, _)| since);
        d.insert_temp(id, (since, pass));
        since
    })
}

/// Where to paint something that has its place at `to`: on the way there after the place changed.
pub fn glide(ctx: &Context, id: Id, to: Rect) -> Rect {
    #[derive(Clone, Copy)]
    struct Way {
        from: Rect,
        to: Rect,
        since: f64,
        pass: u64,
    }
    let (now, pass) = (ctx.input(|i| i.time), ctx.cumulative_pass_nr());
    let id = id.with("glide");
    let last = ctx.data(|d| d.get_temp::<Way>(id));
    let still = Way {
        from: to,
        to,
        since: f64::NEG_INFINITY,
        pass,
    };
    let mut way = last.filter(|way| way.pass + 1 >= pass).unwrap_or(still);
    if way.to != to {
        way.from = way.from.lerp_towards(&way.to, progress(ctx, way.since));
        (way.to, way.since) = (to, now);
    }
    way.pass = pass;
    ctx.data_mut(|d| d.insert_temp(id, way));
    way.from.lerp_towards(&to, progress(ctx, way.since))
}

/// The mark behind the chosen one of a row of buttons slides from the last one to this one.
/// `below` was added to the painter before the buttons, and `start` is where the row begins.
pub fn slide_mark(ui: &Ui, id: Id, below: egui::layers::ShapeIdx, start: Rect, chosen: Rect) {
    // From the start of the row: the mark stays with the buttons when the whole row moves.
    let start = start.min.to_vec2();
    let place = glide(ui.ctx(), id, chosen.translate(-start)).translate(start);
    let fill = ui.visuals().selection.bg_fill;
    let round = crate::ui::corner(ui.visuals(), 8.);
    let mark = egui::Shape::rect_filled(place, round, fill);
    ui.painter().set(below, mark);
}

/// Whether the computer is set to show no animations.
pub fn unwanted() -> bool {
    #[cfg(windows)]
    {
        use windows::Win32::UI::WindowsAndMessaging::*;
        let mut shown = windows::Win32::Foundation::TRUE;
        let place = Some((&raw mut shown).cast());
        let flags = SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0);
        // SAFETY: this question writes one BOOL.
        let asked = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, place, flags) };
        asked.is_ok() && !shown.as_bool()
    }
    #[cfg(target_os = "macos")]
    {
        use objc2::{class, msg_send, runtime::AnyObject};
        // SAFETY: the messages and their types are those of the AppKit headers.
        unsafe {
            let workspace: *mut AnyObject = msg_send![class!(NSWorkspace), sharedWorkspace];
            msg_send![workspace, accessibilityDisplayShouldReduceMotion]
        }
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    false
}

#[cfg(test)]
mod tests {
    use super::Beat;

    #[test]
    fn the_beat_of_the_screen_is_learned_and_kept() {
        let mut beat = Beat::default();
        // Now and then a screen with 120 Hz gets no new picture for one turn.
        for i in 0..200 {
            beat.even(if i % 20 == 0 { 2. } else { 1. } / 120.);
        }
        // The gap and the time to move by, in turns of the screen. The last one is a pause.
        for (gap, turns) in [
            (1.3, 1.),
            (0.7, 1.),
            (2.2, 2.),
            (0., 0.),
            (6., 6.),
            (999., 1.),
        ] {
            let time = beat.even(gap / 120.) * 120.;
            assert!((time - turns).abs() < 0.1, "{gap} became {time}");
        }
    }
}
