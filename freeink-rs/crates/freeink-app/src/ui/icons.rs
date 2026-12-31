//! The small icons beside the entries of a menu and the groups of the settings: thin lines in one
//! quiet color, so that the words stay what one reads.

use crate::ui::{draw_lines, muted};
use egui::{vec2, Align2, Button, Color32, FontId, Painter, Pos2, Response, RichText, Stroke, Ui};
use std::f32::consts::PI;

#[derive(Clone, Copy)]
pub enum Icon {
    Copy,
    Sheet,
    Bin,
    FullScreen,
    LeaveFullScreen,
    Sliders,
    Cloud,
    Help,
    Update,
    Import,
    Export,
    Globe,
    Screen,
    Pencil,
    Info,
    Theme,
    Toolbar,
    Dots,
    Speed,
    Wave,
    Pressure,
    Mouse,
    Target,
    Disk,
    Save,
    Key,
    Leave,
}

/// Where the words begin that have an icon before them.
const ROOM: f32 = 26.;
pub const THIN: f32 = 1.4;

/// A star around `c`: only its outline, or filled.
pub fn star(p: &Painter, c: Pos2, color: Color32, filled: bool) {
    let points = (0..10).map(|i| {
        let turn = (i as f32 * 36. - 90.).to_radians();
        c + [7.5, 3.4][i % 2] * egui::Vec2::angled(turn)
    });
    let points: Vec<_> = points.collect();
    if filled {
        // Triangles around the middle, because its corners go inwards, too.
        let mut fill = egui::Mesh::default();
        fill.colored_vertex(c, color);
        for (i, point) in points.iter().enumerate() {
            fill.colored_vertex(*point, color);
            fill.add_triangle(0, i as u32 + 1, (i as u32 + 1) % 10 + 1);
        }
        p.add(fill);
    }
    p.add(egui::Shape::closed_line(points, Stroke::new(THIN, color)));
}

/// Draws it around `c`, 15 points wide.
pub fn draw(p: &Painter, c: Pos2, icon: Icon, stroke: Stroke) {
    let lines = |lines: &[&[[f32; 2]]]| draw_lines(p, c, stroke, lines);
    let corners = |tip: f32| {
        let bend = 11. - tip;
        for (x, y) in [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)] {
            lines(&[&[[bend * x, tip * y], [tip * x, tip * y], [tip * x, bend * y]]]);
        }
    };
    const TRAY: &[[f32; 2]] = &[[-7., 3.], [-7., 7.], [7., 7.], [7., 3.]];
    match icon {
        Icon::Copy => lines(&[
            &[[-3., -3.], [7., -3.], [7., 7.], [-3., 7.], [-3., -3.]],
            &[[3., -3.], [3., -7.], [-7., -7.], [-7., 3.], [-3., 3.]],
        ]),
        Icon::Sheet => lines(&[
            &[
                [1., -7.],
                [-5., -7.],
                [-5., 7.],
                [5., 7.],
                [5., -3.],
                [1., -7.],
            ],
            &[[1., -7.], [1., -3.], [5., -3.]],
        ]),
        Icon::Bin => lines(&[
            &[[-7., -5.], [7., -5.]],
            &[[-2.5, -5.], [-2.5, -7.5], [2.5, -7.5], [2.5, -5.]],
            &[[-5.5, -5.], [-4.5, 7.5], [4.5, 7.5], [5.5, -5.]],
        ]),
        Icon::Target => {
            p.circle_stroke(c, 7., stroke);
            p.circle_filled(c, 2.2, stroke.color);
        }
        Icon::FullScreen => corners(8.),
        Icon::LeaveFullScreen => corners(3.),
        Icon::Sliders => {
            for (y, knob) in [(-5., 3.), (0., -3.), (5., 1.5)] {
                lines(&[&[[-7., y], [knob - 2., y]], &[[knob + 2., y], [7., y]]]);
                p.circle_stroke(c + vec2(knob, y), 2., stroke);
            }
        }
        Icon::Cloud => lines(&[&[
            [-4.5, 5.],
            [-7., 3.8],
            [-7.8, 1.2],
            [-6.5, -1.2],
            [-4.2, -2.],
            [-3., -4.6],
            [-0.3, -6.],
            [2.6, -5.],
            [4., -2.2],
            [6.4, -1.2],
            [7.8, 1.4],
            [6.8, 4.],
            [4.6, 5.],
            [-4.5, 5.],
        ]]),
        Icon::Help | Icon::Info => {
            p.circle_stroke(c, 7.5, stroke);
            let font = FontId::proportional(11.);
            let sign = if matches!(icon, Icon::Help) { "?" } else { "i" };
            p.text(c, Align2::CENTER_CENTER, sign, font, stroke.color);
        }
        Icon::Update => {
            // Most of a circle, with a head where it ends.
            let at = |turn: f32| 6.5 * egui::Vec2::angled(turn);
            let round = (0..=20).map(|i| c + at(-0.4 - i as f32 * 0.26)).collect();
            p.add(egui::Shape::line(round, stroke));
            lines(&[&[[7., -7.], [6.3, -2.4], [1.8, -3.2]]]);
        }
        Icon::Import => lines(&[
            &[[0., -7.], [0., 3.]],
            &[[-4., -1.], [0., 3.], [4., -1.]],
            TRAY,
        ]),
        Icon::Export => lines(&[
            &[[0., 3.], [0., -7.]],
            &[[-4., -3.], [0., -7.], [4., -3.]],
            TRAY,
        ]),
        Icon::Globe => {
            p.circle_stroke(c, 7.5, stroke);
            p.add(egui::Shape::ellipse_stroke(c, vec2(3.2, 7.5), stroke));
            lines(&[&[[-7.5, 0.], [7.5, 0.]]]);
        }
        Icon::Screen => lines(&[
            &[[-7.5, -6.], [7.5, -6.], [7.5, 4.], [-7.5, 4.], [-7.5, -6.]],
            &[[0., 4.], [0., 7.]],
            &[[-3.5, 7.], [3.5, 7.]],
        ]),
        Icon::Pencil => lines(&[
            &[
                [-6.5, 6.5],
                [-5.5, 2.5],
                [3.5, -6.5],
                [6.5, -3.5],
                [-2.5, 5.5],
                [-6.5, 6.5],
            ],
            &[[1.5, -4.5], [4.5, -1.5]],
        ]),
        // A circle, half of it dark.
        Icon::Theme => {
            p.circle_stroke(c, 7., stroke);
            let half = (-6..=6).map(|i| c + 7. * egui::Vec2::angled(i as f32 * PI / 12.));
            p.add(egui::Shape::convex_polygon(
                half.collect(),
                stroke.color,
                Stroke::NONE,
            ));
        }
        Icon::Toolbar => lines(&[
            &[[-7.5, -6.], [7.5, -6.], [7.5, 6.], [-7.5, 6.], [-7.5, -6.]],
            &[[-7.5, -1.5], [7.5, -1.5]],
        ]),
        Icon::Dots => {
            p.circle_stroke(c, 7.5, stroke);
            for x in [-3.5, 0., 3.5] {
                p.circle_filled(c + vec2(x, 0.), 1., stroke.color);
            }
        }
        Icon::Speed => {
            let dial = (0..=12)
                .map(|i| c + vec2(0., 3.) + 7.5 * egui::Vec2::angled(PI + i as f32 * PI / 12.));
            p.add(egui::Shape::line(dial.collect(), stroke));
            lines(&[&[[0., 3.], [3.5, -1.5]]]);
        }
        Icon::Wave => {
            let wave = (-15..=15).map(|i| c + vec2(i as f32 / 2., -4. * (i as f32 * 0.21).sin()));
            p.add(egui::Shape::line(wave.collect(), stroke));
        }
        // A stroke that gets wider.
        Icon::Pressure => {
            let wedge = [[-7.5, 6.], [4.5, -7.], [7.5, -4.]].map(|[x, y]| c + vec2(x, y));
            p.add(egui::Shape::convex_polygon(
                wedge.to_vec(),
                stroke.color,
                Stroke::NONE,
            ));
        }
        Icon::Mouse => {
            let body = egui::Rect::from_center_size(c, vec2(11., 15.));
            p.rect_stroke(body, 5.5, stroke, egui::StrokeKind::Middle);
            lines(&[&[[0., -7.5], [0., -1.5], [5.5, -1.5]]]);
        }
        Icon::Key => {
            p.circle_stroke(c + vec2(-3.5, 3.5), 3.5, stroke);
            lines(&[&[[-1., 1.], [6.5, -6.5]], &[[3., -3.], [6., 0.]]]);
        }
        // Out of a door.
        Icon::Leave => lines(&[
            &[[1., -7.], [-6.5, -7.], [-6.5, 7.], [1., 7.]],
            &[[-2., 0.], [7.5, 0.]],
            &[[4., -3.5], [7.5, 0.], [4., 3.5]],
        ]),
        Icon::Disk => {
            lines(&[&[
                [-7.5, 0.],
                [-5., -6.],
                [5., -6.],
                [7.5, 0.],
                [7.5, 6.],
                [-7.5, 6.],
                [-7.5, 0.],
                [7.5, 0.],
            ]]);
            p.circle_filled(c + vec2(4.5, 3.), 1., stroke.color);
        }
        // A floppy disk: what everybody knows from other programs.
        Icon::Save => lines(&[
            &[
                [-7., -7.],
                [4., -7.],
                [7., -4.],
                [7., 7.],
                [-7., 7.],
                [-7., -7.],
            ],
            &[[-3.5, -7.], [-3.5, -2.5], [3., -2.5], [3., -7.]],
            &[[-4., 7.], [-4., 1.5], [4., 1.5], [4., 7.]],
        ]),
    }
}

/// A row of a menu: an icon, a name, and its keys at the right end.
pub fn entry(
    ui: &mut Ui,
    enabled: bool,
    icon: Icon,
    name: impl Into<RichText>,
    keys: &str,
) -> Response {
    let color = muted(ui).gamma_multiply(if enabled { 1. } else { 0.5 });
    row(ui, enabled, (icon, color), name.into(), keys)
}

pub fn row(
    ui: &mut Ui,
    enabled: bool,
    (icon, color): (Icon, Color32),
    name: RichText,
    keys: &str,
) -> Response {
    let mut text = egui::text::LayoutJob::default();
    let (style, align) = (ui.style().clone(), egui::Align::Center);
    let font = egui::FontSelection::Default;
    name.append_to(&mut text, &style, font, align);
    text.sections[0].leading_space = ROOM;
    let keys = RichText::new(keys).color(muted(ui));
    let button = Button::new(text).stroke(Stroke::NONE).shortcut_text(keys);
    let row = ui.add_enabled(enabled, button);
    let left = row.rect.left() + ui.spacing().button_padding.x + 8.;
    let place = Pos2::new(left, row.rect.center().y);
    draw(ui.painter(), place, icon, Stroke::new(THIN, color));
    row
}
