//! The round button that floats over the page. It can be dragged anywhere, and a click opens and
//! closes the tools somebody writes with. The toolbar stays as it is.

use crate::state::{ActiveTool, FreeInkApp};
use crate::ui::{motion, ribbon, sign_button, topbar};
use egui::{pos2, vec2, Align2, Area, Color32, Frame, Id, Order, Pos2, Rect, Sense, Stroke, Vec2};
use freeink_core::parse_rgba8;
use serde::{Deserialize, Serialize};

const SIZE: f32 = 48.;
/// How close to the edge of the page area it can be.
const MARGIN: f32 = 12.;
const GAP: f32 = 8.;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FloatTools {
    pub shown: bool,
    pub open: bool,
    /// Where it is, from 0 to 1 of the way to the right and down, so it is never outside.
    pub at: (f32, f32),
}

impl Default for FloatTools {
    fn default() -> Self {
        Self {
            shown: true,
            open: false,
            at: (1., 0.5),
        }
    }
}

impl FloatTools {
    /// The places its middle can have.
    fn room(area: Rect) -> Rect {
        let room = area.shrink(MARGIN + SIZE / 2.);
        Rect::from_min_max(room.min, room.max.max(room.min + Vec2::splat(1.)))
    }

    pub(crate) fn center(&self, area: Rect) -> Pos2 {
        let room = Self::room(area);
        let at = vec2(self.at.0.clamp(0., 1.), self.at.1.clamp(0., 1.));
        room.min + room.size() * at
    }

    fn move_to(&mut self, center: Pos2, area: Rect) {
        let room = Self::room(area);
        let at = (room.clamp(center) - room.min) / room.size();
        self.at = (at.x, at.y);
    }
}

pub fn draw_float(app: &mut FreeInkApp, ctx: &egui::Context, area: Rect) {
    if !app.float.shown {
        return;
    }
    // Not in the way of a line that goes below it.
    let writing = app.drawing.is_some();
    let faded = ctx.animate_bool(Id::new("float_faded"), writing);
    let opacity = 1. - 0.7 * faded;
    // Not `Foreground`: nothing can be drawn while a menu is open there.
    let layer = |id: &'static str| {
        Area::new(Id::new(id))
            .order(Order::Middle)
            .interactable(!writing)
    };
    let mut center = app.float.center(area);
    let place = Rect::from_center_size(center, Vec2::splat(SIZE));
    let button = layer("float_button")
        .default_size(place.size())
        .fixed_pos(place.min)
        .show(ctx, |ui| {
            ui.set_opacity(opacity);
            let (rect, button) = ui.allocate_exact_size(place.size(), Sense::click_and_drag());
            round_button(app, ui, rect, button.hovered());
            let name = app.t(match app.float.open {
                true => "Hide the quick tools",
                false => "Quick tools",
            });
            button.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &name));
            let hint = format!("{name}\n{}", app.t("Drag to move"));
            button.on_hover_text(hint)
        });
    let button = button.inner;
    if button.dragged() {
        center += button.drag_delta();
        app.float.move_to(center, area);
        ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
    } else if button.clicked() {
        app.float.open = !app.float.open;
    }
    let ease = egui::emath::easing::cubic_out;
    let time = ctx.style().animation_time;
    let open = ctx.animate_bool_with_time_and_easing(
        Id::new("float_open"),
        app.float.open,
        time.min(motion::TIME),
        ease,
    );
    if open == 0. {
        return;
    }
    // Towards the middle of the page, where there is room.
    let to_left = center.x > area.center().x;
    let (pivot, side) = match to_left {
        true => (Align2::RIGHT_CENTER, -1.),
        false => (Align2::LEFT_CENTER, 1.),
    };
    let away = SIZE / 2. + GAP * open;
    layer("float_tools")
        .interactable(!writing && app.float.open)
        .pivot(pivot)
        .fixed_pos(center + vec2(side * away, 0.))
        .constrain_to(area.shrink(4.))
        .show(ctx, |ui| {
            ui.set_opacity(opacity * open);
            Frame::popup(ui.style())
                .inner_margin(8.)
                .corner_radius(16)
                .show(ui, |ui| quick_tools(app, ui));
        });
}

/// The tool in use, with a dot of its color and width.
fn round_button(app: &FreeInkApp, ui: &egui::Ui, rect: Rect, hovered: bool) {
    let visuals = ui.visuals();
    let (center, p) = (rect.center(), ui.painter());
    let shadow = visuals.popup_shadow.as_shape(rect.shrink(2.), SIZE / 2.);
    p.add(shadow);
    let active = hovered || app.float.open;
    let color = match active {
        true => visuals.hyperlink_color,
        false => visuals.text_color(),
    };
    let line = match active {
        true => Stroke::new(1.5_f32, color),
        false => visuals.window_stroke,
    };
    p.circle(center, SIZE / 2. - 1., visuals.window_fill, line);
    ribbon::tool_icon(p, center - vec2(12., 13.), Some(app.tool), color);
    let inks = !matches!(
        app.tool,
        ActiveTool::ObjectEraser | ActiveTool::PixelEraser | ActiveTool::Lasso | ActiveTool::Hand
    );
    if inks {
        let [r, g, b, _] = parse_rgba8(&app.color);
        let radius = 3. + (app.width as f32 / 8.).min(3.);
        let edge = Stroke::new(1_f32, ribbon::ink_edge(visuals));
        let dot = pos2(center.x + 11., center.y + 12.);
        p.circle(dot, radius, Color32::from_rgb(r, g, b), edge);
    }
}

fn quick_tools(app: &mut FreeInkApp, ui: &mut egui::Ui) {
    ui.spacing_mut().item_spacing = vec2(4., 4.);
    ui.horizontal(|ui| {
        ribbon::tools(app, ui, false, true);
        topbar::undo_button(app, ui);
        topbar::redo_button(app, ui);
    });
    // The colors of the text in a Word file are in the toolbar.
    if app.word.is_some() && app.tool == ActiveTool::Text {
        return;
    }
    ui.horizontal(|ui| {
        ui.spacing_mut().interact_size.y = 34.;
        if let Some(hex) = ribbon::palette(app, ui, &app.color) {
            app.set_color(hex);
            app.restyle.color = true;
        }
        if sign_button(ui, false, true, app.t("Thinner")) {
            app.resize_tool(-1.);
        }
        if sign_button(ui, true, true, app.t("Thicker")) {
            app.resize_tool(1.);
        }
    });
}

#[cfg(test)]
mod tests {
    use crate::state::tests::app;
    use crate::state::FreeInkApp;
    use egui::{pos2, vec2, Event, PointerButton, Pos2, RawInput, Rect, Vec2};

    #[test]
    fn the_button_moves_opens_and_never_draws_on_the_page() {
        let mut app = app();
        let ctx = egui::Context::default();
        crate::ui::configure(&ctx, &app.resources);
        let show = |app: &mut FreeInkApp, size: Vec2, events| {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                events,
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| app.draw_workspace(ctx));
        };
        let large = vec2(1420., 920.);
        let button = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        let drag = |app: &mut FreeInkApp, way: &[Pos2]| {
            show(app, large, vec![Event::PointerMoved(way[0])]);
            show(app, large, vec![button(way[0], true)]);
            for &pos in &way[1..] {
                show(app, large, vec![Event::PointerMoved(pos)]);
            }
            show(app, large, vec![button(way[way.len() - 1], false)]);
            (0..15).for_each(|_| show(app, large, vec![]));
        };
        let page = |app: &FreeInkApp, size: Vec2| {
            let min = pos2(size.x - app.view_size.x, size.y - 50. - app.view_size.y);
            Rect::from_min_size(min, app.view_size)
        };
        (0..3).for_each(|_| show(&mut app, large, vec![]));
        let ink = app.current_page().items.len();
        let center = |app: &FreeInkApp| app.float.center(page(app, large));

        let start = center(&app);
        drag(&mut app, &[start]);
        assert!(app.float.open);
        let to = pos2(700., 400.);
        drag(&mut app, &[start, start - vec2(40., 0.), to]);
        assert!(center(&app).distance(to) < 1. && app.float.open);
        drag(&mut app, &[to]);
        assert!(!app.float.open);
        assert_eq!(app.current_page().items.len(), ink);

        // A line that begins beside it goes on below it.
        drag(&mut app, &[to - vec2(0., 80.), to, to + vec2(0., 80.)]);
        assert_eq!(app.current_page().items.len(), ink + 1);
        assert!(center(&app).distance(to) < 1.);

        // It stays inside, also when the window gets small.
        drag(&mut app, &[to, to + vec2(300., 0.), pos2(5000., 5000.)]);
        let small = vec2(760., 440.);
        (0..3).for_each(|_| show(&mut app, small, vec![]));
        let area = page(&app, small);
        assert!(area.contains_rect(Rect::from_center_size(
            app.float.center(area),
            vec2(48., 48.)
        )));
    }
}
