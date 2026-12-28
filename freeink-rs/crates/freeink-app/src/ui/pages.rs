//! The pages of the open note in the sidebar: a click goes to one.

use crate::state::FreeInkApp;
use crate::ui::overview::{draw_picture, scale_of};
use crate::ui::{bold, icon_button, muted, primary};
use egui::{pos2, vec2, Align, Align2, FontId, Layout, Rect, RichText, Sense, Stroke, StrokeKind};

/// With the number below the page.
const GAP: f32 = 36.;
const TOP: f32 = 8.;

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
    let mut open = None;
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
            if page(app, ui, idx, sheet(idx)) {
                open = Some(idx);
            }
        }
        let here = app.current_page_idx;
        if app.thumbs.seen.replace(here) != Some(here) {
            ui.scroll_to_rect(sheet(here).expand(GAP), None);
        }
    });
    if let Some(idx) = open {
        app.overview = None;
        app.turn_to_page(idx);
    }
}

/// Returns whether it was clicked.
fn page(app: &FreeInkApp, ui: &mut egui::Ui, idx: usize, sheet: Rect) -> bool {
    let place = sheet.with_max_y(sheet.bottom() + GAP - 8.);
    let resp = ui.interact(place, ui.id().with(("page", idx)), Sense::click());
    let is_here = app.current_page_idx == idx;
    let name = format!("{} {}", app.t("Page"), idx + 1);
    let kind = egui::WidgetType::SelectableLabel;
    resp.widget_info(|| egui::WidgetInfo::selected(kind, true, is_here, &name));
    if resp.gained_focus() {
        resp.scroll_to_me(None);
    }
    crate::ui::paper(ui, sheet);
    draw_picture(app.thumbs.views.get(&idx), ui.painter(), sheet, 1.);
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
    resp.clicked()
}
