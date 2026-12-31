//! The window with the old versions of a note: a page on the left, the versions on the right.

use crate::print::picture;
use crate::state::{FreeInkApp, HistoryWindow};
use crate::ui::{modals::dialog, muted, page_arrows, paper, primary, secondary};
use egui::text::{LayoutJob, TextFormat};
use egui::{pos2, vec2, Align, Color32, ColorImage, Layout, Rect, RichText, ScrollArea, Sense, Ui};
use freeink_core::{tr_fmt, PAGE_W};
use freeink_sync::client::history::Version;

const LIST_WIDTH: f32 = 230.;
const ROW: f32 = 46.;

pub fn draw_history(app: &mut FreeInkApp, ctx: &egui::Context) {
    let Some(mut window) = app.cloud.history.take() else {
        return;
    };
    let screen = ctx.screen_rect().size();
    let size = vec2((screen.x - 90.).min(840.), (screen.y - 200.).min(500.));
    let (mut done, mut back) = (false, false);
    let close = dialog(ctx, app.t("Earlier versions"), size.x, |ui| {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 24.;
            let column = Layout::top_down(Align::Min);
            if window.version().is_none() {
                let centered = Layout::centered_and_justified(egui::Direction::TopDown);
                ui.allocate_ui_with_layout(size, centered, |ui| nothing_yet(app, &window, ui));
                return;
            }
            let page = size - vec2(LIST_WIDTH + 24., 0.);
            ui.allocate_ui_with_layout(page, column, |ui| {
                ui.set_min_size(page);
                ui.spacing_mut().item_spacing.x = 6.;
                old_page(app, &mut window, ui);
            });
            let list = vec2(LIST_WIDTH, size.y);
            ui.allocate_ui_with_layout(list, column, |ui| versions(app, &mut window, ui));
        });
        ui.add_space(12.);
        let missing = window.shown.as_ref().map(|shown| shown.missing);
        let missing = missing.filter(|missing| *missing > 0);
        if let Some(error) = &window.error {
            ui.colored_label(ui.visuals().error_fg_color, error);
        } else if let Some(gone) = missing {
            let text = app.tf("Removed pages in this version: {count}", "count", gone);
            ui.colored_label(ui.visuals().error_fg_color, text);
        } else if window.version().is_some() {
            let text =
                "This will be restored as a separate note. Your current note won't be changed.";
            ui.label(RichText::new(app.t(text)).size(12.5).color(muted(ui)));
        }
        ui.add_space(6.);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if window.version().is_some() {
                let button = primary(app.t("Restore this version"));
                back = ui.add_enabled(!app.cloud.is_bringing, button).clicked();
            }
            done = ui.add(secondary(app.t("Close"))).clicked();
            if app.cloud.is_bringing {
                ui.spinner();
            }
        });
    });
    if !(close || done) {
        app.cloud.history = Some(window);
    }
    if back {
        app.bring_back();
    }
}

fn nothing_yet(app: &FreeInkApp, window: &HistoryWindow, ui: &mut Ui) {
    if window.error.is_some() {
        return;
    }
    let text = if window.versions.is_some() {
        app.t("There are no earlier versions yet. Every time a change goes to the cloud, the server keeps the version before it.")
    } else {
        let (page, count) = (window.progress.0 + 1, window.progress.1.max(1));
        let vars = [("page", &*page.to_string()), ("count", &count.to_string())];
        tr_fmt(
            app.lang,
            "Loading earlier versions… {page} / {count}",
            &vars,
        )
    };
    ui.label(RichText::new(text).color(muted(ui)));
}

fn versions(app: &FreeInkApp, window: &mut HistoryWindow, ui: &mut Ui) {
    let all = window.versions.as_deref().unwrap_or_default();
    let mut chosen = window.chosen;
    ui.spacing_mut().item_spacing.y = 2.;
    let list = ScrollArea::vertical().auto_shrink(false);
    list.show_rows(ui, ROW, all.len(), |ui, rows| {
        ui.set_width(LIST_WIDTH - 12.); // room for the scroll bar
        ui.spacing_mut().interact_size.y = ROW;
        ui.with_layout(Layout::top_down_justified(Align::Min), |ui| {
            for n in rows {
                if row(app, ui, &all[n], n == window.chosen) {
                    chosen = n;
                }
            }
        });
    });
    if chosen != window.chosen {
        window.chosen = chosen;
        window.show(None);
    }
}

/// When, and below it on which device. Returns whether it was clicked.
fn row(app: &FreeInkApp, ui: &mut Ui, (version, time): &(Version, String), chosen: bool) -> bool {
    let format = |size, color| TextFormat {
        font_id: egui::FontId::proportional(size),
        color,
        line_height: Some(size + 6.),
        ..Default::default()
    };
    let mut device = version.device.clone();
    if version.copy {
        device = app.tf("{device}, not in the note", "device", device);
    }
    let mut text = LayoutJob::default();
    text.append(time, 0., format(14., ui.visuals().text_color()));
    text.append(&format!("\n{device}"), 0., format(12.5, muted(ui)));
    let mut row = ui.selectable_label(chosen, text);
    if version.copy {
        row = row.on_hover_text(app.t("Two devices edited the same spot. Your note kept the other device's version; this is the version that was replaced."));
    }
    row.clicked()
}

/// The page as it was, and arrows to the others.
fn old_page(app: &mut FreeInkApp, window: &mut HistoryWindow, ui: &mut Ui) {
    let size = ui.available_size() - vec2(0., 42.);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let desk = ui.visuals().extreme_bg_color.lerp_to_gamma(muted(ui), 0.14);
    ui.painter()
        .rect_filled(rect, crate::ui::corner(ui.visuals(), 12.), desk);
    let is_waiting = window.asked.is_some();
    if let Some(shown) = &window.shown {
        if let Some(page) = &shown.page {
            let room = rect.shrink(18.).size();
            let page_size = vec2(PAGE_W as f32, page.height() as f32);
            let zoom = (room / page_size).min_elem();
            let place = Rect::from_center_size(rect.center(), page_size * zoom);
            paper(ui, place);
            let scale = zoom * ui.ctx().pixels_per_point();
            if (window.picture.as_ref()).is_none_or(|(old, _)| *old != scale) {
                let drawn = picture(page, scale, false, false, &mut app.resources);
                window.picture = drawn.ok().map(|(size, dots)| {
                    let image = ColorImage::from_rgba_unmultiplied(size, &dots);
                    let options = egui::TextureOptions::LINEAR;
                    (scale, ui.ctx().load_texture("old page", image, options))
                });
            }
            if let Some((_, picture)) = &window.picture {
                let whole = Rect::from_min_max(pos2(0., 0.), pos2(1., 1.));
                let tint = Color32::WHITE.gamma_multiply(if is_waiting { 0.4 } else { 1. });
                ui.painter().image(picture.id(), place, whole, tint);
            }
        } else {
            let text = app.t("This version is a Word file. Restore it to read it.");
            let text = egui::Label::new(RichText::new(text).color(muted(ui))).wrap();
            ui.put(rect.shrink(24.), text);
        }
    }
    if is_waiting {
        let place = Rect::from_center_size(rect.center(), vec2(28., 28.));
        ui.put(place, egui::Spinner::new());
    }
    ui.add_space(8.);
    let Some(shown) = window.shown.as_ref().filter(|s| s.page.is_some()) else {
        return;
    };
    let next = page_arrows(ui, app.lang, size.x, shown.index, shown.count);
    if next.is_some() && !is_waiting {
        window.show(next);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cloud::history::{Looking, Shown};
    use crate::ui::cloud::tests::texts;
    use freeink_core::Language;

    fn open(app: &mut FreeInkApp, state: usize) {
        let mut window = HistoryWindow::new(Looking::nowhere());
        window.progress = (2, 12);
        // It would tell that nobody answers.
        window.error = (state > 2).then(|| app.t("The password or the code is wrong"));
        let count = [0, 0, 40, 40, 0][state];
        let versions = (0..count).map(|n| {
            let copy = n % 3 == 1;
            let device = "Mac".into();
            let version = Version {
                at: 0,
                device,
                copy,
                seq: 100 - n,
            };
            (version, format!("2026-12-27 14:{:02}", 59 - n))
        });
        window.versions = (state > 0).then(|| versions.collect());
        window.shown = (count > 0).then(|| Shown {
            page: (state == 2).then(|| app.current_page().clone()),
            index: 1,
            count: 3,
            missing: state,
        });
        app.cloud.history = Some(window);
    }

    #[test]
    fn the_window_fits_a_small_screen_and_speaks_both_languages() {
        for state in 0..5 {
            let title = "Earlier versions";
            let texts = |lang, size| texts(lang, size, title, |app| open(app, state));
            for size in [vec2(745., 440.), vec2(1420., 920.)] {
                let all = [Language::En, Language::Vi].map(|lang| texts(lang, size));
                let same = &all[0] & &all[1];
                let own = |text: &&String| {
                    let own = ["Mac", "2026", " / "];
                    !own.iter().any(|own| text.contains(own))
                };
                assert_eq!(same.iter().filter(own).count(), 0, "{same:?}");
                let can_bring = all[0].contains("Restore this version");
                assert_eq!(can_bring, state == 2 || state == 3, "{all:?}");
            }
        }
    }
}
