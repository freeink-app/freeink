//! The start page with all notes, which is there when none is open, and the menu that sorts notes.

use crate::state::{FreeInkApp, Home, Order, Sorting};
use crate::ui::icons;
use crate::ui::sidebar::size as size_of;
use crate::ui::tabs::title_of;
use crate::ui::topbar::MOD;
use crate::ui::{
    bold, chevron, draw_lines, icon_button, motion, muted, paper_preview, primary, right_menu,
    secondary,
};
use egui::{
    vec2, Align, Align2, Color32, Id, Layout, Rect, Response, RichText, Sense, Stroke, Ui, Vec2,
};
use freeink_core::Note;

/// The width of the smallest and the largest card, and what is between them. A card gets wider when
/// there is room left in its row.
const CARDS: [f32; Home::LARGEST + 1] = [112., 168., 232., 320.];
const ROWS: [f32; Home::LARGEST + 1] = [34., 48., 68., 100.];
const WIDEST: f32 = 1100.;
const GAP: f32 = 16.;

const ORDERS: [(Order, &str); 6] = [
    (Order::Own, "My own order"),
    (Order::Modified, "Last changed"),
    (Order::Opened, "Last opened"),
    (Order::Created, "Date created"),
    (Order::Name, "Name"),
    (Order::Pages, "Number of pages"),
];

/// It covers the canvas, so nothing can be drawn into the note below it.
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
                let width = (room.x - 48.).clamp(CARDS[0], WIDEST);
                let side = ((room.x - width) / 2.).max(0.);
                ui.add_space((room.y * 0.08).min(64.));
                ui.horizontal_top(|ui| {
                    ui.add_space(side);
                    ui.vertical(|ui| {
                        ui.set_width(width);
                        open = start_page(app, ui);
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

fn start_page(app: &mut FreeInkApp, ui: &mut Ui) -> Option<usize> {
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
    ui.add_space(24.);
    choices(app, ui);
    ui.add_space(4.);
    let notes = app.sorted(app.home.sorting);
    let width = ui.available_width();
    let size = app.home.size.min(Home::LARGEST);
    let (mut open, mut starred) = (None, None);
    if app.home.is_list {
        ui.spacing_mut().item_spacing.y = 4.;
        for idx in notes {
            if row(
                app,
                ui,
                &app.notes[idx],
                vec2(width, ROWS[size]),
                &mut starred,
            ) {
                open = Some(idx);
            }
        }
        star_clicked(app, starred);
        return open;
    }
    let columns = ((width + GAP) / (CARDS[size] + GAP)).floor().max(1.);
    let wide = (width + GAP) / columns - GAP;
    ui.spacing_mut().item_spacing = Vec2::splat(GAP);
    for line in notes.chunks(columns as usize) {
        ui.horizontal(|ui| {
            for &idx in line {
                if card(app, ui, &app.notes[idx], wide, &mut starred) {
                    open = Some(idx);
                }
            }
        });
    }
    star_clicked(app, starred);
    open
}

fn star_clicked(app: &mut FreeInkApp, note: Option<String>) {
    if let Some(note) = note {
        let on = app.pinned.contains(&note);
        app.pin_notes(&[note], !on);
    }
}

/// How the notes are shown.
fn choices(app: &mut FreeInkApp, ui: &mut Ui) {
    ui.horizontal(|ui| {
        let heading = RichText::new(app.t("My notes")).font(bold(13.));
        ui.label(heading.color(muted(ui)));
        let count = RichText::new(app.notes.len().to_string()).size(13.);
        ui.label(count.color(muted(ui)));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().slider_width = 72.;
            let size = egui::Slider::new(&mut app.home.size, 0..=Home::LARGEST).show_value(false);
            let hint = "Size: smaller shows more notes at once";
            ui.add(size).on_hover_text(app.t(hint));
            let (name, icon): (_, &[&[[f32; 2]]]) = match app.home.is_list {
                true => ("Show as cards", &CARDS_ICON),
                false => ("Show as a list", &LIST_ICON),
            };
            let name = app.t(name);
            if icon_button(ui, true, name, |p, c, s| draw_lines(p, c, s, icon)).clicked() {
                app.home.is_list ^= true;
            }
            let mut sorting = app.home.sorting;
            let by = ORDERS.iter().find(|(by, _)| *by == sorting.by);
            let by = app.t(by.map_or("", |(_, name)| name));
            let visuals = ui.visuals();
            let (fill, line) = (visuals.panel_fill, visuals.window_stroke);
            // With room for the arrow.
            let button = ui.add(secondary(by + "       ").fill(fill).stroke(line));
            let arrow = button.rect.right_center() - vec2(15., 0.);
            chevron(ui.painter(), arrow, muted(ui));
            let button = button.on_hover_text(app.t("Sort by"));
            sort_menu(app, ui, &button, &mut sorting);
            app.home.sorting = sorting;
        });
    });
}

const CARDS_ICON: [&[[f32; 2]]; 4] = [
    &[
        [-6., -6.],
        [-1.5, -6.],
        [-1.5, -1.5],
        [-6., -1.5],
        [-6., -6.],
    ],
    &[[1.5, -6.], [6., -6.], [6., -1.5], [1.5, -1.5], [1.5, -6.]],
    &[[-6., 1.5], [-1.5, 1.5], [-1.5, 6.], [-6., 6.], [-6., 1.5]],
    &[[1.5, 1.5], [6., 1.5], [6., 6.], [1.5, 6.], [1.5, 1.5]],
];
const LIST_ICON: [&[[f32; 2]]; 3] = [
    &[[-6.5, -5.], [6.5, -5.]],
    &[[-6.5, 0.], [6.5, 0.]],
    &[[-6.5, 5.], [6.5, 5.]],
];
/// Lines that get shorter, with an arrow down.
pub const SORT_ICON: [&[[f32; 2]]; 5] = [
    &[[-7., -5.], [1., -5.]],
    &[[-7., 0.], [-1., 0.]],
    &[[-7., 5.], [-3., 5.]],
    &[[5., -6.], [5., 6.]],
    &[[2., 3.], [5., 6.], [8., 3.]],
];

/// The menu of a button that sorts notes.
pub fn sort_menu(app: &FreeInkApp, ui: &Ui, button: &Response, sorting: &mut Sorting) {
    right_menu(ui, button, |ui| {
        ui.set_width(210.);
        ui.label(RichText::new(app.t("Sort by")).size(12.5).color(muted(ui)));
        for (by, name) in ORDERS {
            if ui.selectable_label(sorting.by == by, app.t(name)).clicked() {
                *sorting = Sorting::by(by);
                ui.memory_mut(|m| m.close_popup());
            }
        }
        ui.separator();
        // An own order has nothing that comes first.
        ui.add_enabled_ui(sorting.by != Order::Own, |ui| {
            ui.checkbox(&mut sorting.reversed, app.t("Reverse the order"));
        });
    });
}

/// Room for a note that opens with a click, and whether it was clicked.
fn place(ui: &mut Ui, size: Vec2, title: &str, rounding: f32) -> (Rect, bool) {
    let (rect, note) = ui.allocate_exact_size(size, Sense::click());
    note.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, title));
    if note.gained_focus() {
        note.scroll_to_me(None);
    }
    let visuals = ui.visuals();
    let line = match note.hovered() || note.has_focus() {
        true => Stroke::new(1.5_f32, visuals.hyperlink_color),
        false => visuals.window_stroke,
    };
    let inside = egui::StrokeKind::Inside;
    ui.painter().rect(
        rect,
        crate::ui::corner(visuals, rounding),
        visuals.panel_fill,
        line,
        inside,
    );
    let note = note.on_hover_cursor(egui::CursorIcon::PointingHand);
    (rect, note.on_hover_text(title).clicked())
}

/// One line of text that ends with … when it is wider than `width`.
fn text(ui: &Ui, text: RichText, at: egui::Pos2, align: Align2, width: f32) {
    let text = egui::WidgetText::from(text);
    let truncate = Some(egui::TextWrapMode::Truncate);
    let text = text.into_galley(ui, truncate, width.max(0.), egui::TextStyle::Body);
    let place = align.anchor_size(at, text.size());
    let color = ui.visuals().text_color();
    ui.painter().galley(place.min, text, color);
}

fn card(
    app: &FreeInkApp,
    ui: &mut Ui,
    note: &Note,
    width: f32,
    starred: &mut Option<String>,
) -> bool {
    let title = title_of(app, note);
    // The upper part of the page, as wide as the card allows.
    let picture = vec2(width * 0.4, width * 0.52).max(vec2(48., 62.));
    let (rect, clicked) = place(ui, vec2(width, picture.y + 76.), &title, 12.);
    if !ui.is_rect_visible(rect) {
        return clicked;
    }
    let (pages, paper) = note.summary();
    let top = rect.center_top() + vec2(0., 16.);
    paper_preview(ui, Align2::CENTER_TOP.anchor_size(top, picture), paper);
    if star(app, ui, rect.right_top() + vec2(-18., 18.), rect, note) {
        *starred = note.id.clone();
    }
    let line = |y: f32| top + vec2(0., picture.y + y);
    let middle = Align2::CENTER_TOP;
    let name = RichText::new(title).font(bold(14.));
    text(ui, name, line(10.), middle, width - 24.);
    let about = RichText::new(about(app, note, pages)).size(12.);
    text(ui, about.color(muted(ui)), line(32.), middle, width - 24.);
    clicked
}

/// The button that keeps a note at the top. Without the pointer on the note, only a star that is on
/// is seen. Returns whether it was clicked.
pub fn star(app: &FreeInkApp, ui: &Ui, at: egui::Pos2, place: Rect, note: &Note) -> bool {
    let on = app.is_pinned(note);
    let id = ui.id().with(("star", &note.id));
    let button = ui.interact(
        Rect::from_center_size(at, Vec2::splat(28.)),
        id,
        Sense::click(),
    );
    let name = app.t(if on { "Unpin" } else { "Pin to top" });
    button.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, on, &name));
    if on || ui.rect_contains_pointer(place) || button.has_focus() {
        let color = match on || button.hovered() {
            true => Color32::from_rgb(232, 163, 23),
            false => muted(ui),
        };
        icons::star(ui.painter(), at, color, on);
    }
    let button = button.on_hover_cursor(egui::CursorIcon::PointingHand);
    button.on_hover_text(name).clicked()
}

fn about(app: &FreeInkApp, note: &Note, pages: usize) -> String {
    let size = size_of(app, note, pages);
    match &note.folder {
        Some(folder) => format!("{size} · {folder}"),
        None => size,
    }
}

fn row(
    app: &FreeInkApp,
    ui: &mut Ui,
    note: &Note,
    size: Vec2,
    starred: &mut Option<String>,
) -> bool {
    /// Room for the day at the right end.
    const DAY: f32 = 84.;
    let title = title_of(app, note);
    let (rect, clicked) = place(ui, size, &title, 9.);
    if !ui.is_rect_visible(rect) {
        return clicked;
    }
    let (pages, paper) = note.summary();
    let mut left = rect.left_center() + vec2(14., 0.);
    if size.y > ROWS[0] {
        let picture = vec2(size.y * 0.55, size.y * 0.72);
        paper_preview(ui, Align2::LEFT_CENTER.anchor_size(left, picture), paper);
        left.x += picture.x + 12.;
    }
    if star(app, ui, left + vec2(6., 0.), rect, note) {
        *starred = note.id.clone();
    }
    left.x += 24.;
    let small = |text: String| RichText::new(text).size(12.).color(muted(ui));
    let right = rect.right_center() - vec2(14., 0.);
    let time = match app.home.sorting.by {
        Order::Created => note.created,
        Order::Opened => app.opened_at(note.id.as_ref()),
        _ => note.modified,
    };
    let day = app.store.as_ref().ok().filter(|_| time > 0);
    let day = day.and_then(|store| store.local_day(time).ok());
    let end = Align2::RIGHT_CENTER;
    text(ui, small(day.unwrap_or_default()), right, end, DAY);
    // The name gets most of the rest.
    let room = right.x - DAY - left.x;
    let about = small(about(app, note, pages));
    text(ui, about, right - vec2(DAY, 0.), end, room * 0.35);
    let name = RichText::new(title).font(bold(14.));
    text(ui, name, left, Align2::LEFT_CENTER, room * 0.62);
    clicked
}
