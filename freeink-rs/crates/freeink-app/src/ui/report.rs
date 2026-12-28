//! The dialog that tells the developer about a problem.

use crate::state::{report, FreeInkApp};
use crate::ui::{
    checkbox, field, help::open_page, hint, modals::dialog, muted, primary, secondary,
};
use crate::updater::CURRENT_VERSION;
use egui::{RichText, TextEdit};

pub fn draw_report(app: &mut FreeInkApp, ctx: &egui::Context) {
    if !app.report.open {
        return;
    }
    let log = app.crash_log();
    let mut done = false;
    let close = dialog(ctx, app.t("Contact the developer"), 480., |ui| {
        let sending = app.report.is_sending();
        ui.add_enabled_ui(!sending, |ui| {
            ui.label(app.t("Ask a question, report a bug, or share feedback."));
            let example =
                app.t("If reporting a bug, tell us what you did and what happened. For pen issues, please mention your tablet model.");
            let example = hint(ui, example);
            let message = TextEdit::multiline(&mut app.report.message)
                .hint_text(example)
                .char_limit(5_000)
                .desired_rows(5)
                .desired_width(f32::INFINITY);
            egui::ScrollArea::vertical()
                .max_height(150.)
                .show(ui, |ui| field(ui, message));
            ui.add_space(6.);
            ui.label(app.t(if app.report.needs_email {
                "Your email (to receive the invitation)"
            } else {
                "Your email (optional, if you'd like a reply)"
            }));
            let email = TextEdit::singleline(&mut app.report.email)
                .char_limit(254)
                .desired_width(f32::INFINITY);
            field(ui, email);
            if let Some(log) = &log {
                ui.add_space(4.);
                ui.horizontal(|ui| {
                    let text = app.t("Include recent crash logs");
                    checkbox(ui, &mut app.report.with_log, text)
                        .on_hover_text(app.t("May contain file names or snippets of text from your notes"));
                    if ui.small_button(app.t("Show")).clicked() {
                        let _ = opener::open(log);
                    }
                });
            }
        });
        ui.add_space(4.);
        let computer = format!("FreeInk {CURRENT_VERSION}, {}", report::system());
        let about = app.tf(
            "Also included: {computer}. Your notes are not included.",
            "computer",
            computer,
        );
        ui.label(RichText::new(about).size(12.5).color(muted(ui)));
        let privacy = RichText::new(app.t("Privacy")).size(12.5);
        if ui.link(privacy).clicked() {
            open_page(app, "privacy.html", "#messages");
        }
        if let Some(error) = app.report.error {
            ui.colored_label(ui.visuals().error_fg_color, app.t(error));
        }
        ui.add_space(14.);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let report = &app.report;
            let ready = !sending
                && !report.message.trim().is_empty()
                && !(report.needs_email && report.email.trim().is_empty());
            if ui.add_enabled(ready, primary(app.t("Send"))).clicked() {
                app.send_report(ctx);
            }
            done = ui.add(secondary(app.t("Close"))).clicked();
            if sending {
                ui.spinner();
            }
        });
    });
    if close || done {
        app.report.open = false;
    }
}
