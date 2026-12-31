//! The row of open notes under the tools.

use crate::state::FreeInkApp;
use crate::ui::topbar::{full_screen_button, MOD};
use crate::ui::{
    bold, chevron, corner, draw_lines, icon_button, motion, muted, right_menu, roomy_menu,
};
use egui::{vec2, Align, Button, Id, Layout, Margin, Rect, RichText, Sense, Stroke, TextWrapMode};
use freeink_core::Note;

const HEIGHT: f32 = 36.;
const GAP: f32 = 4.;

enum Action {
    Show(usize),
    Close(usize),
    CloseOthers(usize),
    CloseAll,
}

/// The title of a note, or what to show without one.
pub fn title_of(app: &FreeInkApp, note: &Note) -> String {
    match note.title.trim() {
        "" => app.t("Untitled note"),
        title => title.into(),
    }
}

pub fn draw_tabs(app: &mut FreeInkApp, ctx: &egui::Context) {
    let title = |id: &str| {
        let note = app.notes.iter().find(|n| n.id.as_deref() == Some(id));
        note.map(|note| title_of(app, note)).unwrap_or_default()
    };
    let titles: Vec<_> = app.tabs.iter().map(|tab| title(&tab.note)).collect();
    let mut action = None;
    let frame = egui::Frame::NONE.fill(ctx.style().visuals.panel_fill);
    egui::TopBottomPanel::top("freeink_tabs")
        .exact_height(HEIGHT)
        .frame(frame.inner_margin(Margin::symmetric(8, 0)))
        .show(ctx, |ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if app.overview.is_none() {
                    tools_button(app, ui);
                    full_screen_button(app, ui);
                }
                if titles.len() > 1 {
                    list(app, ui, &titles, &mut action);
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    row(app, ui, &titles, &mut action);
                    let plus: &[&[[f32; 2]]] = &[&[[-5., 0.], [5., 0.]], &[[0., -5.], [0., 5.]]];
                    let new = format!("{}  {MOD}+N", app.t("New note"));
                    if icon_button(ui, true, new, |p, c, s| draw_lines(p, c, s, plus)).clicked() {
                        app.ask_for_new_note();
                    }
                });
            });
        });
    match action {
        Some(Action::Show(at)) => app.go_to_tab(at),
        Some(Action::Close(at)) => app.close_tab(at),
        Some(Action::CloseOthers(at)) => app.close_other_tabs(at),
        Some(Action::CloseAll) => app.close_all_tabs(),
        None => return,
    }
    ctx.request_repaint();
}

/// Hides the bar with the tools above, or shows it again.
fn tools_button(app: &mut FreeInkApp, ui: &mut egui::Ui) {
    let (name, side) = match app.tools_hidden {
        true => ("Show toolbar", 1.),
        false => ("Hide toolbar", -1.),
    };
    let button = icon_button(ui, true, app.t(name), |p, c, stroke| {
        let icon = Rect::from_center_size(c, vec2(18., 16.));
        p.rect_stroke(icon, 3., stroke, egui::StrokeKind::Middle);
        p.hline(icon.x_range(), icon.top() + 5., stroke);
        let arrow = [[-3., -1.5 * side], [0., 1.5 * side], [3., -1.5 * side]];
        draw_lines(p, c + vec2(0., 2.5), stroke, &[&arrow]);
    });
    if button.clicked() {
        app.tools_hidden = !app.tools_hidden;
    }
}

/// The tabs share the width. Many of them scroll, also with the wheel.
fn row(app: &FreeInkApp, ui: &mut egui::Ui, titles: &[String], action: &mut Option<Action>) {
    let count = titles.len() as f32;
    let room = ui.available_width() - 34. - GAP;
    let width = ((room - GAP * (count - 1.)) / count).clamp(112., 200.);
    // Only when something changed: otherwise nobody could scroll away from the one in front.
    let id = Id::new("tab_in_front");
    let now = (app.tab, titles.len());
    let changed = ui.data_mut(|d| d.get_temp(id).replace(now) != Some(now));
    ui.data_mut(|d| d.insert_temp(id, now));
    ui.style_mut().always_scroll_the_only_direction = true;
    egui::ScrollArea::horizontal()
        .max_width(room)
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
        .show(ui, |ui| {
            let below = ui.painter().add(egui::Shape::Noop);
            let start = ui.max_rect();
            for (at, title) in titles.iter().enumerate() {
                let front = app.tab == Some(at);
                ui.push_id(&app.tabs[at].note, |ui| {
                    let rect = tab(app, ui, (at, title), width, action);
                    if front {
                        motion::slide_mark(ui, Id::new("front_tab"), below, start, rect);
                        if changed {
                            ui.scroll_to_rect(rect, None);
                        }
                    } else if at + 1 < titles.len() && app.tab != Some(at + 1) {
                        let line = ui.visuals().window_stroke;
                        let x = rect.right() + GAP / 2.;
                        ui.painter().vline(x, rect.shrink(7.).y_range(), line);
                    }
                });
            }
        });
}

fn tab(
    app: &FreeInkApp,
    ui: &mut egui::Ui,
    (at, title): (usize, &str),
    width: f32,
    action: &mut Option<Action>,
) -> Rect {
    let front = app.tab == Some(at);
    let (rect, tab) = ui.allocate_exact_size(vec2(width, 28.), Sense::click());
    let kind = egui::WidgetType::SelectableLabel;
    tab.widget_info(|| egui::WidgetInfo::selected(kind, true, front, title));
    let cross = Rect::from_center_size(rect.right_center() - vec2(15., 0.), vec2(22., 22.));
    let hovered = tab.contains_pointer();
    let close =
        (front || hovered).then(|| ui.interact(cross, tab.id.with("close"), Sense::click()));
    let visuals = ui.visuals().clone();
    if hovered && !front {
        let fill = visuals.widgets.inactive.weak_bg_fill;
        ui.painter().rect_filled(rect, corner(&visuals, 8.), fill);
    }
    let color = match front {
        true => visuals.hyperlink_color,
        false => muted(ui),
    };
    let room = if close.is_some() { 38. } else { 20. };
    let text = egui::WidgetText::from(RichText::new(title).font(bold(12.5)));
    let truncate = Some(TextWrapMode::Truncate);
    let text = text.into_galley(ui, truncate, width - room, egui::TextStyle::Body);
    let place = rect.left_center() + vec2(10., -text.size().y / 2.);
    ui.painter().galley(place, text, color);
    if let Some(close) = close {
        let name = app.t("Close tab");
        let kind = egui::WidgetType::Button;
        close.widget_info(|| egui::WidgetInfo::labeled(kind, true, &name));
        if close.hovered() {
            let fill = visuals.widgets.hovered.weak_bg_fill;
            ui.painter().rect_filled(cross, corner(&visuals, 6.), fill);
        }
        let lines: &[&[[f32; 2]]] = &[&[[-3.5, -3.5], [3.5, 3.5]], &[[-3.5, 3.5], [3.5, -3.5]]];
        draw_lines(
            ui.painter(),
            cross.center(),
            Stroke::new(1.5_f32, color),
            lines,
        );
        let hint = format!("{name}  {MOD}+W");
        if close.on_hover_text(hint).clicked() {
            *action = Some(Action::Close(at));
        }
    }
    if tab.middle_clicked() {
        *action = Some(Action::Close(at));
    } else if tab.clicked() && !front {
        *action = Some(Action::Show(at));
    }
    tab.context_menu(|ui| {
        roomy_menu(ui);
        for (name, act) in [
            ("Close tab", Action::Close(at)),
            ("Close other tabs", Action::CloseOthers(at)),
            ("Close all tabs", Action::CloseAll),
        ] {
            if ui.button(app.t(name)).clicked() {
                *action = Some(act);
                ui.close_menu();
            }
        }
    });
    tab.on_hover_text(title);
    rect
}

/// All tabs in a menu, for when they do not fit.
fn list(app: &FreeInkApp, ui: &mut egui::Ui, titles: &[String], action: &mut Option<Action>) {
    let button = icon_button(ui, true, app.t("Open tabs"), |p, c, s| {
        chevron(p, c, s.color)
    });
    right_menu(ui, &button, |ui| {
        ui.set_width(280.);
        for (at, title) in titles.iter().enumerate() {
            let entry = Button::new(title).truncate().selected(app.tab == Some(at));
            if ui.add(entry).clicked() {
                *action = Some(Action::Show(at));
                ui.memory_mut(|m| m.close_popup());
            }
        }
        ui.separator();
        let keys = RichText::new(format!("{MOD}+Shift+W")).color(muted(ui));
        let all = Button::new(app.t("Close all tabs")).shortcut_text(keys);
        if ui.add(all).clicked() {
            *action = Some(Action::CloseAll);
            ui.memory_mut(|m| m.close_popup());
        }
    });
}
