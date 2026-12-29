//! The row of open notes under the tools, and the start page when none is open.

use crate::state::FreeInkApp;
use crate::ui::topbar::{full_screen_button, MOD};
use crate::ui::{
    bold, chevron, draw_lines, icon_button, motion, muted, paper_preview, primary, right_menu,
    roomy_menu, secondary,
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
        ui.painter().rect_filled(rect, 8., fill);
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
            ui.painter().rect_filled(cross, 6., fill);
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

const CARD: egui::Vec2 = vec2(168., 164.);
const CARD_GAP: f32 = 16.;

/// The start page. It covers the canvas, so nothing can be drawn into the note below it.
pub fn draw_home(app: &mut FreeInkApp, ctx: &egui::Context) {
    // The pen has nothing to draw on.
    let queue = app.pen_queue.lock();
    queue.unwrap_or_else(|queue| queue.into_inner()).clear();
    let mut open = None;
    let frame = egui::Frame::NONE.fill(ctx.style().visuals.faint_bg_color);
    egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
        ui.set_opacity(motion::appear(ctx, Id::new("home")));
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let room = ui.available_size();
                let columns = ((room.x - 48. + CARD_GAP) / (CARD.x + CARD_GAP)).floor();
                let columns = columns.clamp(1., 4.) as usize;
                let width = columns as f32 * (CARD.x + CARD_GAP) - CARD_GAP;
                let side = ((room.x - width) / 2.).max(0.);
                ui.add_space((room.y * 0.12).min(96.));
                ui.horizontal_top(|ui| {
                    ui.add_space(side);
                    ui.vertical(|ui| {
                        ui.set_width(width);
                        open = start_page(app, ui, columns);
                    });
                });
                ui.add_space(24.);
            });
    });
    if let Some(idx) = open {
        app.switch_note(idx);
        ctx.request_repaint();
    }
}

fn start_page(app: &mut FreeInkApp, ui: &mut egui::Ui, columns: usize) -> Option<usize> {
    ui.label(RichText::new(app.t("What are you writing today?")).font(bold(26.)));
    ui.add_space(12.);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 10.;
        let new = ui.add(primary(format!("+   {}", app.t("New note"))));
        if new.on_hover_text(format!("{MOD}+N")).clicked() {
            app.ask_for_new_note();
        }
        // The usual color of a button is that of the page here.
        let visuals = ui.visuals();
        let (fill, line) = (visuals.panel_fill, visuals.window_stroke);
        let file = ui.add(secondary(app.t("Open a file…")).fill(fill).stroke(line));
        let hint = app.t("PDF, Word, pictures and .freeink");
        if file.on_hover_text(format!("{hint}  {MOD}+O")).clicked() {
            app.open_file_dialog();
        }
        let link = secondary(app.t("Open a shared link…"));
        if ui.add(link.fill(fill).stroke(line)).clicked() {
            app.ask_for_link();
        }
    });
    ui.add_space(28.);
    let heading = RichText::new(app.t("Recent notes")).font(bold(13.));
    ui.label(heading.color(muted(ui)));
    ui.add_space(4.);
    let mut recent: Vec<_> = (0..app.notes.len()).collect();
    recent.sort_by_key(|&idx| std::cmp::Reverse(app.notes[idx].modified));
    recent.truncate(columns * 2);
    let mut open = None;
    ui.spacing_mut().item_spacing = egui::Vec2::splat(CARD_GAP);
    for line in recent.chunks(columns) {
        ui.horizontal(|ui| {
            for &idx in line {
                if card(app, ui, &app.notes[idx]) {
                    open = Some(idx);
                }
            }
        });
    }
    let text =
        app.t("Closing a tab doesn't delete your note. You can always find it under \"My notes\".");
    ui.label(RichText::new(text).size(12.5).color(muted(ui)));
    open
}

fn card(app: &FreeInkApp, ui: &mut egui::Ui, note: &Note) -> bool {
    let title = title_of(app, note);
    let (rect, card) = ui.allocate_exact_size(CARD, Sense::click());
    card.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &title));
    let visuals = ui.visuals().clone();
    let line = match card.hovered() {
        true => Stroke::new(1.5_f32, visuals.hyperlink_color),
        false => visuals.window_stroke,
    };
    let inside = egui::StrokeKind::Inside;
    ui.painter()
        .rect(rect, 12., visuals.panel_fill, line, inside);
    let (pages, paper) = note.summary();
    let preview = Rect::from_center_size(rect.center_top() + vec2(0., 58.), vec2(60., 80.));
    paper_preview(ui, preview, paper);
    let text = |text: String, font, color, y| {
        let text = egui::WidgetText::from(RichText::new(text).font(font));
        let truncate = Some(TextWrapMode::Truncate);
        let text = text.into_galley(ui, truncate, CARD.x - 24., egui::TextStyle::Body);
        let place = rect.center_top() + vec2(-text.size().x / 2., y);
        ui.painter().galley(place, text, color);
    };
    text(title.clone(), bold(14.), visuals.text_color(), 112.);
    let small = egui::FontId::proportional(12.);
    text(
        crate::ui::sidebar::size(app, note, pages),
        small,
        muted(ui),
        134.,
    );
    card.on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(title)
        .clicked()
}
