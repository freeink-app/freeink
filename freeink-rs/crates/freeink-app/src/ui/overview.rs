//! All pages of the note at once, instead of the page: a click opens one, a drag moves it, and
//! what is chosen can be changed together.

use crate::state::{FreeInkApp, PageView};
use crate::ui::{
    bar, bold, draw_lines, menu_arrow, menu_title, muted, papers, primary, roomy_menu, BLUE,
};
use egui::{
    pos2, vec2, Align, Align2, Button, Color32, CursorIcon, Id, Layout, Pos2, Rect, RichText,
    Sense, Stroke, StrokeKind, Vec2, WidgetInfo, WidgetType,
};
use std::collections::BTreeSet;
use std::time::{Duration, Instant};

/// The place of a page, which is as wide or as high.
const PAGE: Vec2 = vec2(168., 238.);
/// Between the pages, with room for the button that adds one there.
const GAP: f32 = 30.;
/// With the number below the page.
const ROW: f32 = PAGE.y + 42.;
const TOP: f32 = 24.;
/// A drag this close to the top or the bottom scrolls.
const EDGE: f32 = 56.;

/// How large a page is shown here.
pub fn scale_of((width, height): (f64, f64)) -> f32 {
    (PAGE.x / width as f32).min(PAGE.y / height as f32)
}

/// Instead of the tools, which have nothing to draw on.
pub fn draw_bar(app: &mut FreeInkApp, ctx: &egui::Context) {
    let Some(overview) = &app.overview else {
        return;
    };
    let count = overview.chosen.len();
    let is_word = app.word.is_some();
    egui::TopBottomPanel::top("overview_bar")
        .exact_height(60.)
        .frame(bar(ctx))
        .show(ctx, |ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.add(primary(app.t("Done"))).clicked() {
                    app.toggle_overview();
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    if count > 0 {
                        actions(app, ui, count);
                        return;
                    }
                    ui.label(RichText::new(app.t("All pages")).font(bold(16.)));
                    ui.add_space(8.);
                    let hint = match is_word {
                        true => "Click a page to open it.",
                        false => "Click a page to open it, drag to reorder, or click the circle to select.",
                    };
                    let hint = RichText::new(app.t(hint)).color(muted(ui));
                    ui.add(egui::Label::new(hint).truncate());
                });
            });
        });
}

/// What can be done with the pages that are chosen.
fn actions(app: &mut FreeInkApp, ui: &mut egui::Ui, count: usize) {
    let chosen = RichText::new(format!("{count} {}", app.t("chosen"))).font(bold(14.));
    ui.label(chosen);
    ui.add_space(4.);
    let paper = Button::new(menu_title(app.t("Paper"))).stroke(Stroke::NONE);
    let menu = egui::menu::menu_custom_button(ui, paper, |ui| {
        roomy_menu(ui);
        let chosen = app.overview.as_ref().map(|o| o.chosen.clone());
        let pages: Vec<_> = chosen.unwrap_or_default().into_iter().collect();
        let Some(first) = pages.first().map(|&i| &app.current_note().pages[i]) else {
            return ui.close_menu();
        };
        let (paper, landscape) = (first.template, first.landscape);
        let mut side = landscape;
        crate::ui::page_bar::orientation(app, ui, &mut side);
        ui.add_space(4.);
        let kind = papers(ui, app.lang, Some(paper));
        if kind.is_some() || side != landscape {
            app.set_paper(&pages, kind, Some(side).filter(|side| *side != landscape));
        }
    });
    menu_arrow(ui, &menu.response);
    if ui.button(app.t("Duplicate")).clicked() {
        app.duplicate_chosen();
    }
    let delete = Button::new(app.t("Delete")).stroke(Stroke::NONE);
    if ui.add_enabled(app.can_delete_chosen(), delete).clicked() {
        app.delete_chosen();
    }
}

enum Action {
    Open(usize),
    Choose(BTreeSet<usize>, usize),
    Move(usize, usize),
    Insert(usize),
}

/// Where everything is, in window points.
struct Grid {
    origin: Pos2,
    columns: usize,
    count: usize,
}

impl Grid {
    fn new(ui: &egui::Ui, count: usize) -> Self {
        let room = ui.available_width();
        let columns = ((room - GAP) / (PAGE.x + GAP)).floor().max(1.) as usize;
        let width = columns as f32 * (PAGE.x + GAP) - GAP;
        let side = ((room - width) / 2.).max(0.);
        Self {
            origin: ui.max_rect().min + vec2(side, TOP),
            columns,
            count,
        }
    }

    fn place(&self, idx: usize) -> Rect {
        let (row, column) = (idx / self.columns, idx % self.columns);
        let step = vec2(column as f32 * (PAGE.x + GAP), row as f32 * ROW);
        Rect::from_min_size(self.origin + step, PAGE)
    }

    /// Before which page something lands that is let go here, and the line that shows it.
    fn slot(&self, pos: Pos2) -> (usize, Rect) {
        let at = pos - self.origin;
        let rows = self.count.div_ceil(self.columns);
        let row = ((at.y / ROW).floor().max(0.) as usize).min(rows - 1);
        let column = (at.x / (PAGE.x + GAP)).round().max(0.) as usize;
        let first = row * self.columns;
        let slot = (first + column.min(self.columns)).min(self.count);
        let x = self.origin.x + (slot - first) as f32 * (PAGE.x + GAP) - GAP / 2.;
        let top = self.origin.y + row as f32 * ROW;
        let line = Rect::from_min_size(pos2(x - 2., top), vec2(4., PAGE.y));
        (slot, line)
    }
}

pub fn draw_overview(app: &mut FreeInkApp, ctx: &egui::Context) {
    let time = ctx.input(|i| i.time);
    // Only whether there is a pen: it has nothing to draw on.
    let queue = app.pen_queue.lock();
    let mut queue = queue.unwrap_or_else(|queue| queue.into_inner());
    let is_pen = !queue.is_empty();
    queue.clear();
    drop(queue);
    app.receive_pdf_pages();
    app.receive_word_pages(ctx);
    let count = app.current_note().pages.len();
    let Some(overview) = &mut app.overview else {
        return;
    };
    if is_pen {
        overview.pen_at = Some(time);
    }
    if overview.seen.is_none() {
        // The caret of a Word file would take the keys.
        ctx.memory_mut(|m| m.focused().inspect(|&id| m.surrender_focus(id)));
    }
    let pen = overview.pen_at.is_some_and(|at| time - at < 0.5);
    let finger = ctx.input(|i| i.any_touches()) && !pen;
    let mut action = None;
    let fill = ctx.style().visuals.faint_bg_color;
    let frame = egui::Frame::NONE.fill(fill);
    egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
        let window = ui.max_rect();
        let mut area = egui::ScrollArea::vertical().auto_shrink([false, false]);
        if finger {
            area = area.drag_to_scroll(true);
        }
        area.show_viewport(ui, |ui, view| {
            let grid = Grid::new(ui, count);
            // Behind the last page is the place for a new one.
            let places = count + usize::from(app.word.is_none());
            let rows = places.div_ceil(grid.columns);
            ui.set_height(TOP + rows as f32 * ROW);
            let row = |y: f32| ((y - TOP).max(0.) / ROW) as usize;
            let first = (row(view.top()) * grid.columns).min(count - 1);
            let end = ((row(view.bottom()) + 1) * grid.columns).min(count);
            prepare(app, ctx, first..end);
            for idx in first..end {
                page(app, ui, &grid, idx, finger, &mut action);
            }
            if app.word.is_none() {
                new_page(app, ui, grid.place(count), &mut action, count);
                drag(app, ui, &grid, window, &mut action);
            }
            let here = app.current_page_idx;
            if let Some(overview) = &mut app.overview {
                if overview.seen.replace(here) != Some(here) {
                    ui.scroll_to_rect(grid.place(here).expand(TOP), None);
                }
            }
        });
    });
    match action {
        Some(Action::Open(idx)) => app.open_from_overview(idx),
        Some(Action::Insert(at)) => app.insert_page(at),
        Some(Action::Move(idx, to)) => {
            let chosen = app.overview.as_ref().map(|o| o.chosen.clone());
            let chosen = chosen.filter(|chosen| chosen.contains(&idx));
            app.move_pages(&chosen.unwrap_or_else(|| BTreeSet::from([idx])), to);
        }
        Some(Action::Choose(chosen, last)) => {
            if let Some(overview) = &mut app.overview {
                (overview.chosen, overview.last) = (chosen, last);
            }
        }
        None => return,
    }
    ctx.request_repaint();
}

/// Draws the pages in view, a few in each frame so that scrolling never waits for them.
fn prepare(app: &mut FreeInkApp, ctx: &egui::Context, pages: std::ops::Range<usize>) {
    app.show_word_pages(pages.clone());
    app.views.retain(|idx, _| pages.contains(idx));
    let until = Instant::now() + Duration::from_millis(8);
    // The pages of a PDF come in the opposite order: the last one that was asked for is first.
    for idx in pages.rev() {
        let by = until.min(Instant::now() + Duration::from_millis(4));
        if app.prepare_spare_page(ctx, idx, by) {
            ctx.request_repaint();
        }
        if Instant::now() > until {
            ctx.request_repaint();
            return;
        }
    }
}

fn page(
    app: &FreeInkApp,
    ui: &mut egui::Ui,
    grid: &Grid,
    idx: usize,
    finger: bool,
    action: &mut Option<Action>,
) {
    let Some(overview) = &app.overview else {
        return;
    };
    let place = grid.place(idx);
    let is_word = app.word.is_some();
    let chosen = overview.chosen.contains(&idx);
    let visuals = ui.visuals().clone();
    let accent = visuals.hyperlink_color;
    let id = Id::new(("overview", idx));
    let sense = if is_word {
        Sense::click()
    } else {
        Sense::click_and_drag()
    };
    let resp = ui.interact(place, id, sense);
    let name = format!("{} {}", app.t("Page"), idx + 1);
    let kind = WidgetType::SelectableLabel;
    resp.widget_info(|| WidgetInfo::selected(kind, true, chosen, &name));

    // The page
    let (width, height) = app.page_size(idx);
    let size = vec2(width as f32, height as f32) * scale_of((width, height));
    let sheet = Rect::from_center_size(place.center(), size);
    let is_away = overview
        .dragged
        .is_some_and(|dragged| dragged == idx || (chosen && overview.chosen.contains(&dragged)));
    let shade = if is_away { 0.35 } else { 1. };
    crate::ui::paper(ui, sheet);
    draw_picture(app.views.get(&idx), ui.painter(), sheet, shade);
    let edge = if chosen {
        Some(3_f32)
    } else if app.current_page_idx == idx || resp.hovered() {
        Some(1.5)
    } else {
        None
    };
    if let Some(edge) = edge {
        let line = Stroke::new(edge, accent);
        let round = crate::ui::corner(ui.visuals(), 4.);
        ui.painter()
            .rect_stroke(sheet.expand(3.), round, line, StrokeKind::Outside);
    }
    let (font, color) = match app.current_page_idx == idx {
        true => (bold(13.), accent),
        false => (egui::FontId::proportional(13.), muted(ui)),
    };
    let below = pos2(place.center().x, place.bottom() + 18.);
    ui.painter()
        .text(below, Align2::CENTER_CENTER, idx + 1, font, color);

    if finger && resp.dragged() {
        ui.scroll_with_delta(vec2(0., resp.drag_delta().y));
    }
    if is_word {
        if resp.clicked() {
            *action = Some(Action::Open(idx));
        }
        return;
    }

    // The circle to choose it
    let circle = Rect::from_center_size(sheet.right_top() + vec2(-17., 17.), Vec2::splat(32.));
    let mark = ui.interact(circle, id.with("choose"), Sense::click());
    let title = app.t("Choose this page");
    mark.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, true, chosen, &title));
    let (fill, line) = match chosen {
        true => (BLUE, Color32::WHITE),
        false if mark.hovered() => (Color32::WHITE, BLUE),
        false => (
            Color32::from_white_alpha(200),
            Color32::from_rgb(140, 155, 178),
        ),
    };
    let center = circle.center();
    ui.painter()
        .circle(center, 10.5, fill, Stroke::new(1.5_f32, line));
    if chosen {
        let check: &[&[[f32; 2]]] = &[&[[-4.5, 0.], [-1.5, 3.5], [4.5, -3.5]]];
        draw_lines(ui.painter(), center, Stroke::new(2_f32, line), check);
    }

    let keys = ui.input(|i| i.modifiers);
    // Once some are chosen, a click on another one chooses it, too.
    let choose = keys.command || keys.shift || !overview.chosen.is_empty();
    if mark.on_hover_text(title).clicked() || (resp.clicked() && choose) {
        let mut pages = overview.chosen.clone();
        if keys.shift {
            pages.extend(idx.min(overview.last)..=idx.max(overview.last));
        } else if !pages.remove(&idx) {
            pages.insert(idx);
        }
        *action = Some(Action::Choose(pages, idx));
    } else if resp.clicked() {
        *action = Some(Action::Open(idx));
    }

    // Between this page and the one before it
    let gap = Rect::from_center_size(place.left_center() - vec2(GAP / 2., 0.), vec2(GAP, PAGE.y));
    let button = Rect::from_center_size(gap.center(), Vec2::splat(26.));
    let plus = ui.interact(button, id.with("insert"), Sense::click());
    if overview.dragged.is_none() && ui.rect_contains_pointer(gap) {
        let fill = if plus.hovered() { BLUE } else { accent };
        ui.painter().circle_filled(button.center(), 11., fill);
        let white = Stroke::new(1.8_f32, visuals.panel_fill);
        draw_plus(ui.painter(), button.center(), white, 5.);
    }
    let title = app.t("Add a page here");
    plus.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, &title));
    if plus.on_hover_text(title).clicked() {
        *action = Some(Action::Insert(idx));
    }
}

pub fn draw_picture(view: Option<&PageView>, p: &egui::Painter, sheet: Rect, opacity: f32) {
    if let Some(picture) = view.and_then(|view| view.texture.as_ref()) {
        let all = Rect::from_min_max(Pos2::ZERO, pos2(1., 1.));
        let color = Color32::WHITE.gamma_multiply(opacity);
        p.image(picture.id(), sheet, all, color);
    }
}

fn draw_plus(p: &egui::Painter, center: Pos2, line: Stroke, r: f32) {
    draw_lines(
        p,
        center,
        line,
        &[&[[-r, 0.], [r, 0.]], &[[0., -r], [0., r]]],
    );
}

/// A page that is dragged: above everything, smaller, and beside the pointer, so that the line can be
/// seen. Returns where it is.
pub fn draw_dragged(
    ui: &egui::Ui,
    page: (f64, f64),
    view: Option<&PageView>,
    pos: Pos2,
) -> (egui::Painter, Rect) {
    let layer = egui::LayerId::new(egui::Order::Tooltip, Id::new("dragged_page"));
    let p = ui.ctx().layer_painter(layer);
    let size = vec2(page.0 as f32, page.1 as f32) * scale_of(page) * 0.6;
    let sheet = Rect::from_min_size(pos + vec2(10., 10.), size);
    let edge = Stroke::new(1.5_f32, ui.visuals().hyperlink_color);
    p.rect(sheet, 2., Color32::WHITE, edge, StrokeKind::Outside);
    draw_picture(view, &p, sheet, 1.);
    (p, sheet)
}

/// The empty place behind the last page.
fn new_page(
    app: &FreeInkApp,
    ui: &mut egui::Ui,
    place: Rect,
    action: &mut Option<Action>,
    count: usize,
) {
    if !ui.is_rect_visible(place) {
        return;
    }
    let resp = ui.interact(place, Id::new("overview_new"), Sense::click());
    let color = match resp.hovered() {
        true => ui.visuals().hyperlink_color,
        false => muted(ui),
    };
    let line = Stroke::new(1.5_f32, color.gamma_multiply(0.6));
    let p = ui.painter();
    let round = crate::ui::corner(ui.visuals(), 8.);
    p.rect_stroke(place, round, line, StrokeKind::Inside);
    let center = place.center() - vec2(0., 10.);
    draw_plus(p, center, Stroke::new(2_f32, color), 9.);
    let name = app.t("Add page");
    let font = egui::FontId::proportional(13.);
    let below = center + vec2(0., 28.);
    p.text(below, Align2::CENTER_CENTER, &name, font, color);
    resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, &name));
    if resp.clicked() {
        *action = Some(Action::Insert(count));
    }
}

/// Pages that are dragged follow the pointer, and a line shows where they will be.
fn drag(
    app: &mut FreeInkApp,
    ui: &mut egui::Ui,
    grid: &Grid,
    window: Rect,
    action: &mut Option<Action>,
) {
    let ctx = ui.ctx().clone();
    let is_page = |id: Id| (0..grid.count).find(|&idx| id == Id::new(("overview", idx)));
    let finger = ctx.input(|i| i.any_touches());
    let Some(overview) = &mut app.overview else {
        return;
    };
    let pen = overview
        .pen_at
        .is_some_and(|at| ctx.input(|i| i.time) - at < 0.5);
    if overview.dragged.is_none() {
        let started = ctx.drag_started_id().filter(|_| !finger || pen);
        overview.dragged = started.and_then(is_page);
    }
    let (Some(idx), Some(pos)) = (overview.dragged, ctx.pointer_latest_pos()) else {
        return;
    };
    let count = match overview.chosen.contains(&idx) {
        true => overview.chosen.len(),
        false => 1,
    };
    let (slot, line) = grid.slot(pos);
    if !ctx.input(|i| i.pointer.any_down()) {
        overview.dragged = None;
        if ctx.input(|i| i.pointer.any_released()) && window.contains(pos) {
            *action = Some(Action::Move(idx, slot));
        }
        ctx.request_repaint();
        return;
    }
    ctx.set_cursor_icon(CursorIcon::Grabbing);
    let accent = ui.visuals().hyperlink_color;
    ui.painter().rect_filled(line, 2., accent);
    crate::ui::scroll_at_edge(ui, window, pos, EDGE);
    let (p, sheet) = draw_dragged(ui, app.page_size(idx), app.views.get(&idx), pos);
    if count > 1 {
        p.circle_filled(sheet.right_top(), 12., BLUE);
        let white = Color32::WHITE;
        p.text(
            sheet.right_top(),
            Align2::CENTER_CENTER,
            count,
            bold(12.),
            white,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::tests::app;
    use egui::{Event, Key, Modifiers, PointerButton, RawInput};

    #[test]
    fn pages_open_with_a_click_and_move_with_a_drag() {
        let mut app = app();
        (0..11).for_each(|_| app.add_page());
        let ids = |app: &FreeInkApp| -> Vec<_> {
            let pages = app.current_note().pages.iter();
            pages.map(|p| p.id.clone()).collect()
        };
        let old = ids(&app);
        let ctx = egui::Context::default();
        crate::ui::configure(&ctx, &app.resources);
        let show = |app: &mut FreeInkApp, events| {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1420., 920.))),
                events,
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| app.draw_workspace(ctx));
        };
        let button = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        let drag = |app: &mut FreeInkApp, way: &[Pos2]| {
            show(app, vec![Event::PointerMoved(way[0])]);
            show(app, vec![button(way[0], true)]);
            for &pos in &way[1..] {
                show(app, vec![Event::PointerMoved(pos)]);
            }
            show(app, vec![button(way[way.len() - 1], false)]);
            show(app, vec![]);
        };
        show(&mut app, vec![]);
        app.set_zoom(1.5);
        app.zoomed_at -= Duration::from_secs(1); // no need to wait for more of it
        app.toggle_overview();
        // Small pictures, a few in each frame.
        let is_small = |v: &&crate::state::PageView| v.surface.scale < 0.4;
        let ready = (0..200).any(|_| {
            show(&mut app, vec![]);
            app.views.values().filter(is_small).count() == 12
        });
        assert!(ready && app.views.len() == 12);
        (0..20).for_each(|_| show(&mut app, vec![])); // the buttons have faded in
        assert!(!ctx.has_requested_repaint(), "it rests once all is drawn");
        let place = |idx: usize| {
            let place = ctx.read_response(Id::new(("overview", idx)));
            place.unwrap().rect
        };
        // Behind the third page, and back in one step.
        let (first, third) = (place(0).center(), place(2).center());
        let to = third + vec2(PAGE.x / 2., 0.);
        drag(&mut app, &[first, first + vec2(30., 0.), to]);
        let moved = [1, 2, 0].map(|i| old[i].clone());
        assert_eq!(ids(&app)[..3], moved);
        assert_eq!(app.current_page_idx, 2, "still the one that was open");
        app.undo();
        assert_eq!(ids(&app), old);

        // The circle chooses, then a click does, too. The gap adds a page.
        let circle = |idx: usize| place(idx).right_top() + vec2(-17., 17.);
        drag(&mut app, &[circle(1)]);
        drag(&mut app, &[place(3).center()]);
        let chosen = |app: &FreeInkApp| app.overview.as_ref().unwrap().chosen.clone();
        assert_eq!(chosen(&app), BTreeSet::from([1, 3]));
        let key = |key| Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        app.shortcuts(&press(&ctx, key(Key::Delete)), false);
        assert_eq!(app.current_note().pages.len(), 10);
        show(&mut app, vec![]);
        let gap = place(1).left_center() - vec2(GAP / 2., 0.);
        drag(&mut app, &[gap]);
        assert_eq!(ids(&app)[2], old[2]);
        assert_eq!(app.current_note().pages.len(), 11);

        // A click opens a page at the zoom from before.
        drag(&mut app, &[place(2).center()]);
        assert!(app.overview.is_none() && app.zoom == 1.5);
        assert_eq!((app.current_page_idx, app.page_at(100.)), (2, 2));
        assert_eq!(app.views[&2].surface.scale, 1.5);
    }

    /// The input with only this event.
    fn press(ctx: &egui::Context, event: Event) -> egui::InputState {
        let mut input = ctx.input(|i| i.clone());
        input.events = vec![event];
        input
    }
}
