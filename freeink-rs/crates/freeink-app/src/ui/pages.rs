//! The pages of the open note in the sidebar: a click goes to one, and a drag moves it. Beside the
//! pages, a drag scrolls.

use crate::state::FreeInkApp;
use crate::ui::overview::{draw_dragged, draw_picture, scale_of};
use crate::ui::{bold, icon_button, muted, primary};
use egui::{
    pos2, vec2, Align, Align2, FontId, Id, Layout, Pos2, Rect, RichText, Sense, Stroke, StrokeKind,
    Vec2,
};
use std::collections::BTreeSet;

/// With the number below the page.
const GAP: f32 = 36.;
const TOP: f32 = 8.;
/// A drag this close to the top or the bottom scrolls.
const EDGE: f32 = 40.;

enum Action {
    Open(usize),
    Duplicate(usize),
    Delete(usize),
    /// Before the page that is at the second place now.
    Move(usize, usize),
}

/// The place of the page that is dragged.
struct Dragged(usize);

pub fn draw_pages(app: &mut FreeInkApp, ui: &mut egui::Ui) {
    if app.word.is_none() {
        let new = primary(format!("+   {}", app.t("Add page")));
        if ui.add_sized([ui.available_width(), 40.], new).clicked() {
            app.append_page();
        }
    }
    let count = app.current_note().pages.len();
    ui.horizontal(|ui| {
        let title = RichText::new(crate::ui::sidebar::size(app, app.library_note(), count));
        ui.label(title.font(bold(13.)).color(muted(ui)));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let name = format!("{}   G", app.t("Show all pages"));
            let all = icon_button(ui, true, name, |p, c, stroke| {
                for (x, y) in [(-4.5, -4.5), (4.5, -4.5), (-4.5, 4.5), (4.5, 4.5)] {
                    let square = Rect::from_center_size(c + vec2(x, y), vec2(6., 6.));
                    p.rect_stroke(square, 1.5, stroke, StrokeKind::Middle);
                }
            });
            if all.clicked() {
                app.toggle_overview();
            }
        });
    });
    // Where each page is from the top of the list.
    let mut end = TOP;
    let place = |idx| {
        let (width, height) = app.page_size(idx);
        let size = vec2(width as f32, height as f32) * scale_of((width, height));
        let top = end;
        end += size.y + GAP;
        (top, size)
    };
    let places: Vec<_> = (0..count).map(place).collect();
    let mut action = None;
    let window = ui.available_rect_before_wrap();
    let area = egui::ScrollArea::vertical().auto_shrink([false, false]);
    area.show_viewport(ui, |ui, view| {
        ui.set_height(end);
        let first = places.partition_point(|(top, size)| top + size.y + GAP < view.top());
        let last = places.partition_point(|(top, _)| *top < view.bottom());
        app.thumbs.shown = first.min(last)..last;
        let all = ui.max_rect();
        let sheet = |idx: usize| {
            let (top, size) = places[idx];
            Rect::from_min_size(pos2(all.center().x - size.x / 2., all.top() + top), size)
        };
        for idx in app.thumbs.shown.clone() {
            action = page(app, ui, idx, sheet(idx)).or(action.take());
        }
        // Before which page it lands: above the middle of one, or behind the last.
        let slot = |pos: Pos2| {
            let middle = |(top, size): &(f32, Vec2)| all.top() + top + size.y / 2.;
            let slot = places.partition_point(|place| middle(place) <= pos.y);
            (
                slot,
                all.top() + places.get(slot).map_or(end, |place| place.0) - 7.,
            )
        };
        action = drag(app, ui, window, slot).or(action.take());
        let here = app.current_page_idx;
        if app.thumbs.seen.replace(here) != Some(here) {
            ui.scroll_to_rect(sheet(here).expand(GAP), None);
        }
    });
    match action {
        Some(Action::Open(idx)) => {
            app.overview = None;
            app.turn_to_page(idx);
        }
        Some(Action::Duplicate(idx)) => app.duplicate_page(idx),
        Some(Action::Delete(idx)) => app.delete_page(idx),
        Some(Action::Move(idx, to)) => app.move_pages(&BTreeSet::from([idx]), to),
        None => return,
    }
    if matches!(action, Some(Action::Delete(_) | Action::Move(..))) {
        app.thumbs.seen = Some(app.current_page_idx); // the list stays where it is
    }
}

/// The dragged page follows the pointer, and a line shows where it will be until it is let go.
fn drag(
    app: &FreeInkApp,
    ui: &egui::Ui,
    window: Rect,
    slot: impl Fn(Pos2) -> (usize, f32),
) -> Option<Action> {
    let idx = egui::DragAndDrop::payload::<Dragged>(ui.ctx())?.0;
    let pos = ui.ctx().pointer_latest_pos()?;
    let inside = window.contains(pos);
    let (to, y) = slot(pos);
    if ui.input(|i| i.pointer.any_released()) {
        egui::DragAndDrop::clear_payload(ui.ctx());
        return inside.then_some(Action::Move(idx, to));
    }
    if inside {
        let line = Stroke::new(4_f32, ui.visuals().hyperlink_color);
        ui.painter().hline(window.x_range().shrink(12.), y, line);
        crate::ui::scroll_at_edge(ui, window, pos, EDGE);
    }
    draw_dragged(ui, app.page_size(idx), app.thumbs.views.get(&idx), pos);
    None
}

fn page(app: &FreeInkApp, ui: &mut egui::Ui, idx: usize, sheet: Rect) -> Option<Action> {
    let place = sheet.with_max_y(sheet.bottom() + GAP - 8.);
    let sense = match app.word {
        Some(_) => Sense::click(),
        None => crate::ui::sidebar::drag_sense(app, ui),
    };
    let resp = ui.interact(place, Id::new(("sidebar_page", idx)), sense);
    resp.dnd_set_drag_payload(Dragged(idx));
    let is_here = app.current_page_idx == idx;
    let name = format!("{} {}", app.t("Page"), idx + 1);
    let kind = egui::WidgetType::SelectableLabel;
    resp.widget_info(|| egui::WidgetInfo::selected(kind, true, is_here, &name));
    if resp.gained_focus() {
        resp.scroll_to_me(None);
    }
    let shade = if resp.dragged() { 0.35 } else { 1. };
    crate::ui::paper(ui, sheet);
    draw_picture(app.thumbs.views.get(&idx), ui.painter(), sheet, shade);
    let accent = ui.visuals().hyperlink_color;
    if is_here || resp.hovered() {
        let line = Stroke::new(if is_here { 2.5_f32 } else { 1.5 }, accent);
        let edge = sheet.expand(3.);
        ui.painter()
            .rect_stroke(edge, 4., line, StrokeKind::Outside);
    }
    let (font, color) = match is_here {
        true => (bold(13.), accent),
        false => (FontId::proportional(13.), muted(ui)),
    };
    let below = pos2(sheet.center().x, sheet.bottom() + 16.);
    ui.painter()
        .text(below, Align2::CENTER_CENTER, idx + 1, font, color);
    let mut action = resp.clicked().then_some(Action::Open(idx));
    if app.word.is_none() {
        let mut menu = |ui: &mut egui::Ui| {
            crate::ui::roomy_menu(ui);
            let several = app.current_note().pages.len() > 1;
            for (name, enabled, act) in [
                ("Duplicate page", true, Action::Duplicate(idx)),
                ("Delete page", several, Action::Delete(idx)),
            ] {
                if ui
                    .add_enabled(enabled, egui::Button::new(app.t(name)))
                    .clicked()
                {
                    action = Some(act);
                    ui.close_menu();
                }
            }
        };
        resp.context_menu(&mut menu);
        let below = place.with_min_y(sheet.bottom());
        ui.push_id(idx, |ui| crate::ui::sidebar::row_menu(app, ui, below, menu));
    }
    action
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, PointerButton, RawInput};

    #[test]
    fn a_page_is_dragged_and_beside_it_the_list_scrolls() {
        let mut app = crate::state::tests::app();
        (0..9).for_each(|_| app.add_page());
        app.go_to_page(0);
        (app.sidebar_open, app.sidebar_pages) = (true, true);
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
        let drag = |app: &mut FreeInkApp, from: Pos2, to: Pos2| {
            let press = |pos, pressed| Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            };
            show(app, vec![Event::PointerMoved(from)]);
            show(app, vec![press(from, true)]);
            for i in 1..=4 {
                let pos = from + (to - from) * (i as f32 / 4.);
                show(app, vec![Event::PointerMoved(pos)]);
            }
            show(app, vec![press(to, false)]);
            (0..60).for_each(|_| show(app, vec![]));
        };
        (0..20).for_each(|_| show(&mut app, vec![]));
        let place = |idx: usize| {
            let page = ctx.read_response(Id::new(("sidebar_page", idx)));
            page.unwrap().rect
        };
        // Behind the second page, and back in one step.
        let top = place(0).top();
        drag(
            &mut app,
            place(0).center(),
            place(1).center() + vec2(0., 40.),
        );
        assert_eq!(ids(&app)[..3], [1, 0, 2].map(|i| old[i].clone()));
        assert_eq!((app.current_page_idx, place(0).top()), (1, top));
        app.undo();
        assert_eq!(ids(&app), old);

        // The menu on the right button deletes the page under it, and not the open one.
        let click = |app: &mut FreeInkApp, pos: Pos2, button| {
            for pressed in [true, false] {
                let modifiers = Default::default();
                let event = Event::PointerButton {
                    pos,
                    button,
                    pressed,
                    modifiers,
                };
                show(app, vec![Event::PointerMoved(pos), event]);
            }
            show(app, vec![]);
        };
        let at = place(0).center();
        click(&mut app, at, PointerButton::Secondary);
        click(&mut app, at + vec2(30., 65.), PointerButton::Primary);
        assert_eq!(ids(&app), old[1..]);
        assert_eq!(app.current_page_idx, 0, "it was the second one");
        app.undo();
        assert_eq!(ids(&app), old);

        // Out of the list nothing moves, and beside a page the list does.
        drag(&mut app, place(0).center(), pos2(900., 500.));
        (0..20).for_each(|_| show(&mut app, vec![]));
        let from = pos2(place(1).left() - 12., 500.);
        drag(&mut app, from, from - vec2(0., 100.));
        assert_eq!(ids(&app), old);
        assert!(app.thumbs.shown.start > 0, "it goes on for a while");
    }
}
