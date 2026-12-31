//! The small bar over the lower right corner of the page area: paper, pages and zoom.

use crate::state::FreeInkApp;
use crate::ui::icons::{draw, Icon};
use crate::ui::{
    arrow_button, chevron, choices, divider, draw_lines, icon_button, papers, right_menu,
    sign_button,
};
use egui::{vec2, Align2, Area, Frame, Id, Order, Rect};

const MARGIN: f32 = 12.;

pub fn draw_page_bar(app: &mut FreeInkApp, ctx: &egui::Context, area: Rect) {
    if app.is_bare() {
        return;
    }
    Area::new(Id::new("page_bar"))
        // A line that comes to it goes on below it. Nothing is drawn while a menu is open.
        .order(Order::Middle)
        .interactable(app.drawing.is_none())
        .pivot(Align2::RIGHT_BOTTOM)
        .fixed_pos(area.right_bottom() - vec2(MARGIN, MARGIN))
        .show(ctx, |ui| {
            let bar = Frame::popup(ui.style())
                .inner_margin(4.)
                .corner_radius(12)
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.x = 2.;
                    ui.horizontal(|ui| contents(app, ui));
                });
            crate::ui::tour::mark(ui, "Pages", bar.response.rect);
        });
}

fn contents(app: &mut FreeInkApp, ui: &mut egui::Ui) {
    let is_word = app.word.is_some(); // it has its own paper, and its text makes the pages
    if !is_word {
        paper_button(app, ui);
        divider(ui);
    }
    let (here, total) = (app.current_page_idx, app.current_note().pages.len());
    if arrow_button(ui, -1., here > 0, app.t("Previous page")) {
        app.turn_to_page(here - 1);
    }
    page_number(app, ui);
    if arrow_button(ui, 1., here + 1 < total, app.t("Next page")) {
        app.turn_to_page(here + 1);
    }
    if !is_word {
        add_button(app, ui);
    }
    divider(ui);
    zoom_buttons(app, ui);
}

/// Opens all pages.
pub fn page_number(app: &mut FreeInkApp, ui: &mut egui::Ui) {
    let (here, total) = (app.current_page_idx, app.current_note().pages.len());
    let number = egui::Button::new(format!("{} / {total}", here + 1)).frame(false);
    let hint = format!("{}   G", app.t("Show all pages"));
    if ui.add(number).on_hover_text(hint).clicked() {
        app.toggle_overview();
    }
}

pub fn add_button(app: &mut FreeInkApp, ui: &mut egui::Ui) {
    let add = icon_button(ui, true, app.t("Add page"), |p, c, stroke| {
        draw(p, c - vec2(2., 0.), Icon::Sheet, stroke);
        let c = c + vec2(6., 5.);
        p.circle_filled(c, 5.5, ui_fill(p));
        let plus: &[&[[f32; 2]]] = &[&[[-3.5, 0.], [3.5, 0.]], &[[0., -3.5], [0., 3.5]]];
        draw_lines(p, c, stroke, plus);
    });
    if add.clicked() {
        app.append_page();
    }
}

pub fn zoom_buttons(app: &mut FreeInkApp, ui: &mut egui::Ui) {
    if sign_button(ui, false, true, app.t("Zoom out")) {
        app.set_zoom(app.zoom - 0.15);
    }
    let zoom = egui::Button::new(format!("{:.0}%", app.zoom * 100.)).frame(false);
    let zoom = ui.add_sized([44., 34.], zoom);
    if zoom.on_hover_text("100%").clicked() {
        app.set_zoom(1.);
        app.pan.x = 0.;
    }
    if sign_button(ui, true, true, app.t("Zoom in")) {
        app.set_zoom(app.zoom + 0.15);
    }
    let fit = icon_button(ui, true, app.t("Fit"), |p, c, stroke| {
        draw(p, c, Icon::FullScreen, stroke);
        let sheet = Rect::from_center_size(c, vec2(6., 8.));
        p.rect_stroke(sheet, 1., stroke, egui::StrokeKind::Middle);
    });
    if fit.clicked() {
        app.fit_page();
    }
}

fn ui_fill(p: &egui::Painter) -> egui::Color32 {
    p.ctx().style().visuals.window_fill
}

/// All kinds of paper, upright or on its side, for this page or for all. The menu stays open, so
/// that somebody can try a few.
pub fn paper_button(app: &mut FreeInkApp, ui: &mut egui::Ui) {
    let page = app.current_page();
    let has_paper = page.pdf.is_none();
    let (paper, landscape) = (page.template, page.landscape);
    let name = app.t(match has_paper {
        true => "Paper",
        false => "PDF pages keep their original background",
    });
    let button = icon_button(ui, has_paper, name, |p, c, stroke| {
        let size = match landscape && has_paper {
            true => vec2(15., 11.),
            false => vec2(12., 15.),
        };
        let sheet = Rect::from_center_size(c - vec2(4., 0.), size);
        p.rect_stroke(sheet, 1.5, stroke, egui::StrokeKind::Middle);
        for y in [-3., 0., 3.] {
            let line = sheet.shrink(3.).x_range();
            p.hline(line, c.y + y, egui::Stroke::new(1_f32, stroke.color));
        }
        chevron(p, c + vec2(11., 0.), stroke.color);
    });
    let id = Id::new("paper_for_all");
    if button.clicked() {
        ui.data_mut(|d| d.insert_temp(id, false));
    }
    right_menu(ui, &button, |ui| {
        ui.set_width(PAPERS_WIDTH);
        let mut all = ui.data(|d| d.get_temp(id)).unwrap_or(false);
        let mut side = landscape;
        let names = ["This page", "All pages"].map(|name| app.t(name));
        choices(ui, &mut all, [false, true].into_iter().zip(names));
        ui.add_space(4.);
        orientation(app, ui, &mut side);
        ui.add_space(4.);
        let chosen = papers(ui, app.lang, Some(paper));
        ui.data_mut(|d| d.insert_temp(id, all));
        let pages: Vec<_> = match all {
            true => (0..app.current_note().pages.len()).collect(),
            false => vec![app.current_page_idx],
        };
        if chosen.is_some() || side != landscape {
            let side = Some(side).filter(|side| *side != landscape);
            app.set_paper(&pages, chosen, side);
        }
    });
}

/// Of the menu with the papers, four in a row.
const PAPERS_WIDTH: f32 = 434.;

pub fn orientation(app: &FreeInkApp, ui: &mut egui::Ui, landscape: &mut bool) {
    let names = ["Portrait", "Landscape"].map(|name| app.t(name));
    choices(ui, landscape, [false, true].into_iter().zip(names));
}
