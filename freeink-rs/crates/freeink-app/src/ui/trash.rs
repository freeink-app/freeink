//! The window with the deleted notes.

use crate::state::{now_ms, FreeInkApp};
use crate::ui::{cloud::small, modals::dialog, roomy_menu, secondary, RED};
use egui::{Align, Color32, Layout, RichText, Ui};

/// How long ago a note was deleted at this time in milliseconds.
pub fn deleted_ago(app: &FreeInkApp, at: i64) -> String {
    match (now_ms() - at) / (24 * 60 * 60 * 1000) {
        ..=0 => app.t("deleted today"),
        1 => app.t("deleted yesterday"),
        days => app.tf("deleted {days} days ago", "days", days),
    }
}

/// Asks in a menu before something is gone forever.
fn asks(app: &FreeInkApp, ui: &mut Ui, button: String, question: &str) -> bool {
    let mut sure = false;
    ui.menu_button(button, |ui| {
        roomy_menu(ui);
        ui.label(app.t(question));
        let delete = RichText::new(app.t("Delete")).color(Color32::WHITE);
        if ui.add(egui::Button::new(delete).fill(RED)).clicked() {
            sure = true;
            ui.close_menu();
        }
    });
    sure
}

pub fn draw_trash(app: &mut FreeInkApp, ctx: &egui::Context) {
    let Some(notes) = app.trash.clone() else {
        return;
    };
    let (mut done, mut back, mut gone, mut empty) = (false, None, None, false);
    let close = dialog(ctx, app.t("Trash"), 480., |ui| {
        small(
            ui,
            app.t("Deleted notes stay here for 30 days. Each computer has its own trash."),
        );
        ui.add_space(10.);
        if notes.is_empty() {
            ui.label(app.t("The trash is empty."));
        }
        let height = (ctx.screen_rect().height() - 260.).clamp(80., 380.);
        let list = egui::ScrollArea::vertical().max_height(height);
        list.show(ui, |ui| {
            for note in &notes {
                ui.push_id(&note.id, |ui| {
                    ui.horizontal(|ui| {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let question = "Delete this note permanently?";
                            if asks(app, ui, app.t("Delete"), question) {
                                gone = Some(note);
                            }
                            if ui.button(app.t("Restore")).clicked() {
                                back = Some(note);
                            }
                            small(ui, deleted_ago(app, note.at));
                            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                ui.add(egui::Label::new(&note.title).truncate());
                            });
                        });
                    });
                });
            }
        });
        ui.add_space(14.);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            done = ui.add(secondary(app.t("Close"))).clicked();
            if !notes.is_empty() {
                let question = "Delete all notes in the trash permanently?";
                empty = asks(app, ui, app.t("Empty trash"), question);
            }
        });
    });
    if let Some(note) = back {
        app.restore_note(&note.id);
    } else if let Some(note) = gone {
        app.delete_forever(note);
    } else if empty {
        app.empty_trash();
    } else if close || done {
        app.trash = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use freeink_core::Language;
    use freeink_io::Trashed;

    #[test]
    fn the_window_fits_a_small_screen_and_speaks_both_languages() {
        for lang in [Language::En, Language::Vi] {
            let mut app = crate::state::tests::app();
            app.lang = lang;
            let notes = (0..20).map(|n| Trashed {
                id: n.to_string(),
                title: "A long title ".repeat(n as usize),
                at: now_ms() - n * 24 * 60 * 60 * 1000,
            });
            app.trash = Some(notes.collect());
            let ctx = egui::Context::default();
            crate::ui::configure(&ctx, &app.resources);
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(600., 440.));
            for _ in 0..5 {
                let input = egui::RawInput {
                    screen_rect: Some(screen),
                    ..Default::default()
                };
                let _ = ctx.run(input, |ctx| app.frame(ctx));
            }
            assert!(app.is_dialog_open());
            let window = ctx.memory(|m| m.area_rect(egui::Id::new(app.t("Trash"))));
            assert!(
                screen.contains_rect(window.expect("the window")),
                "{window:?}"
            );
        }
    }
}
