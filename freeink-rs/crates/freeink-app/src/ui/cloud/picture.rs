//! The picture beside the sign-in form: the same line, written on two screens at once.

use crate::ui::{motion, BLUE};
use egui::{pos2, vec2, Color32, Id, Painter, Rect, Stroke, StrokeKind, Ui};
use std::f32::consts::TAU;

/// How long the writing takes, in seconds.
const TIME: f32 = 1.6;

/// Draws a laptop with a tablet in front of it. `behind` is the color around them.
pub fn two_screens(ui: &Ui, room: Rect, behind: Color32) {
    let ctx = ui.ctx();
    let since = motion::seen_since(ctx, Id::new("two_screens"));
    let mut written = 1.;
    if ctx.style().animation_time > 0. {
        written = ((ctx.input(|i| i.time) - since) as f32 / TIME).clamp(0., 1.);
        if written < 1. {
            ctx.request_repaint();
        }
    }
    let p = ui.painter();
    // For a picture that is 216 wide and 150 high.
    let size = vec2(216., 150.);
    let scale = (room.width() / size.x).min(room.height() / size.y);
    let rect = Rect::from_center_size(room.center(), size * scale);
    let at = |x: f32, y: f32| rect.left_top() + vec2(x, y) * scale;
    let case = Color32::from_rgb(20, 38, 78);

    let laptop = Rect::from_min_max(at(10., 4.), at(184., 116.));
    p.rect_filled(laptop, 9. * scale, case);
    paper(p, laptop.shrink(6. * scale), scale, written);
    let foot = Rect::from_min_max(at(0., 116.), at(194., 125.));
    let mut round = egui::CornerRadius::same((6. * scale) as u8);
    (round.nw, round.ne) = (0, 0);
    p.rect_filled(foot, round, Color32::from_rgb(196, 214, 246));

    let tablet = Rect::from_min_max(at(140., 48.), at(214., 148.));
    let edge = Stroke::new(4. * scale, behind);
    p.rect_stroke(tablet, 10. * scale, edge, StrokeKind::Outside);
    p.rect_filled(tablet, 10. * scale, case);
    paper(p, tablet.shrink(5. * scale), 0.56 * scale, written);
}

/// A ruled page with two lines of handwriting, of which this part is there.
fn paper(p: &Painter, rect: Rect, scale: f32, written: f32) {
    p.rect_filled(rect, 4. * scale, Color32::WHITE);
    let rule = Stroke::new(1_f32, Color32::from_rgb(217, 229, 247));
    let step = 19. * scale;
    let mut y = rect.top() + 1.5 * step;
    while y < rect.bottom() - 4. * scale {
        p.hline(rect.x_range(), y, rule);
        y += step;
    }
    let margin = Stroke::new(1_f32, Color32::from_rgb(245, 178, 182));
    p.vline(rect.left() + 16. * scale, rect.y_range(), margin);

    let ink = Stroke::new((2.4 * scale).max(1.2), BLUE);
    let left = rect.left() + 24. * scale;
    // How high each letter is; the second line is shorter.
    let lines: [&[f32]; 2] = [&[1., 0.5, 0.5, 0.9, 0.5, 0.5], &[0.5, 0.9, 0.5, 0.5]];
    let share = [0.64, 0.36];
    let mut before = 0.;
    for (i, letters) in lines.into_iter().enumerate() {
        let part = ((written - before) / share[i]).clamp(0., 1.);
        before += share[i];
        let base = rect.top() + (2.5 + 2. * i as f32) * step;
        let letter = 13. * scale;
        let steps = (letters.len() * 24) as f32 * part;
        let points = (0..=steps as usize).map(|k| {
            let u = k as f32 / 24.;
            let high = letters[(u as usize).min(letters.len() - 1)] * 1.35 * step;
            let turn = u.fract() * TAU;
            let slant = high * 0.16 * (1. - turn.cos());
            let x = left + letter * u + 0.36 * letter * turn.sin() + slant;
            pos2(x, base - high * 0.5 * (1. - turn.cos()))
        });
        if part > 0. {
            p.add(egui::Shape::line(points.collect(), ink));
        }
    }
}
