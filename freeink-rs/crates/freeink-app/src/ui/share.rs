//! The windows that make a link to a note, and that open the link of somebody else.

use crate::cloud::share::Opened;
use crate::state::{now_ms, FreeInkApp};
use crate::ui::cloud::{small, title};
use crate::ui::{choices, field, hint, modals::dialog, primary, secondary};
use egui::{Align, Label, Layout, RichText, TextEdit, Ui};
use freeink_core::tr_fmt;

pub fn draw_share(app: &mut FreeInkApp, ctx: &egui::Context) {
    let Some(window) = &app.cloud.share else {
        return;
    };
    let name = window.title.clone();
    let mut act: Option<fn(&mut FreeInkApp)> = None;
    let close = dialog(ctx, app.t("Share a note"), 440., |ui| {
        ui.add(Label::new(RichText::new(name).font(crate::ui::bold(14.))).truncate());
        ui.add_space(4.);
        ui.label(app.t("Whoever has the link can open a copy of this note in FreeInk, without an account. Nobody sees what you write later."));
        ui.add_space(12.);
        if app.cloud.is_on() {
            contents(app, ui, &mut act);
        } else {
            ui.label(app.t("Links go through FreeInk Cloud. Sign in there first."));
        }
        if let Some(error) = &app.cloud.error {
            ui.add_space(8.);
            ui.colored_label(ui.visuals().error_fg_color, error);
        }
        ui.add_space(16.);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if !app.cloud.is_on() {
                if ui.add(primary("FreeInk Cloud…".into())).clicked() {
                    act = Some(|app| {
                        app.cloud.close_share();
                        app.open_cloud_dialog();
                    });
                }
            } else if let Some((_, address)) = app.cloud.link() {
                if ui.add(primary(app.t("Copy link"))).clicked() {
                    ui.ctx().copy_text(address.clone());
                    act = Some(|app| app.show_toast(app.t("Link copied."), None, None));
                }
            } else {
                let is_ready = app.cloud.links.is_some() && !app.cloud.is_asking();
                let button = primary(app.t("Create link"));
                if ui.add_enabled(is_ready, button).clicked() {
                    act = Some(FreeInkApp::share_note);
                }
            }
            if ui.add(secondary(app.t("Close"))).clicked() {
                act = Some(|app| app.cloud.close_share());
            }
            if app.cloud.is_asking() {
                ui.spinner();
                let progress = app
                    .cloud
                    .share
                    .as_ref()
                    .map(|window| window.progress.lock());
                if let Some(Ok(progress)) = progress {
                    if progress.1 > 0 {
                        small(ui, format!("{} / {}", progress.0, progress.1));
                    }
                }
            }
        });
    });
    if close {
        app.cloud.close_share();
    } else if let Some(act) = act {
        act(app);
    }
}

fn contents(app: &mut FreeInkApp, ui: &mut Ui, act: &mut Option<fn(&mut FreeInkApp)>) {
    let Some(links) = &app.cloud.links else {
        return;
    };
    if let Some((info, address)) = app.cloud.link() {
        let mut text = address.as_str();
        let edit = TextEdit::singleline(&mut text);
        field(ui, edit.desired_width(f32::INFINITY));
        ui.add_space(4.);
        small(ui, time_left(app, info.until));
        ui.add_space(10.);
        ui.add_enabled_ui(!app.cloud.is_asking(), |ui| {
            ui.horizontal(|ui| {
                if ui.button(app.t("Update the copy")).clicked() {
                    *act = Some(FreeInkApp::share_note);
                }
                let end = RichText::new(app.t("End link")).color(ui.visuals().error_fg_color);
                if ui.button(end).clicked() {
                    *act = Some(|app| {
                        if let Some(link) = app.cloud.link().map(|(info, _)| info.link) {
                            app.end_link(link);
                        }
                    });
                }
            });
        });
        ui.add_space(4.);
        small(
            ui,
            app.tf(
                "After an update, the same link shows the note as it is now, for another {days} days.",
                "days",
                app.cloud.share.as_ref().map_or(30, |window| window.days),
            ),
        );
    } else {
        let days = links.days.iter();
        let days: Vec<_> = days
            .map(|days| (*days, app.tf("{days} days", "days", days)))
            .collect();
        ui.horizontal(|ui| {
            ui.label(app.t("The link works for"));
            if let Some(window) = &mut app.cloud.share {
                choices(ui, &mut window.days, days);
            }
        });
    }
    let pages = &app.current_note().pages;
    let has_pdf = pages.iter().any(|page| page.pdf.is_some());
    let mut items = pages.iter().flat_map(|page| &page.items);
    let has_hidden = items.any(|item| !item.erasures().is_empty());
    for (is_so, text) in [
        (has_pdf, "The whole PDF goes along, also pages that you deleted from the note."),
        (has_hidden, "Ink that you erased in part is hidden, but still in the copy. Somebody who knows how can see it."),
    ] {
        if is_so {
            ui.add_space(8.);
            ui.colored_label(ui.visuals().warn_fg_color, app.t(text));
        }
    }
}

fn time_left(app: &FreeInkApp, until: i64) -> String {
    match (until - now_ms() / 1000) / (24 * 60 * 60) {
        ..=1 => app.t("Ends soon"),
        days => app.tf("Works for {days} more days", "days", days),
    }
}

/// All links of the account, in the window of FreeInk Cloud.
pub fn all_links(app: &mut FreeInkApp, ui: &mut Ui) {
    title(ui, app.t("Shared links"));
    small(ui, app.t("Whoever opened one before keeps their copy."));
    ui.add_space(8.);
    let Some(links) = &app.cloud.links else {
        return;
    };
    if links.all.is_empty() {
        ui.label(app.t("You do not share any notes."));
    }
    let (mut ends, mut copied) = (None, false);
    for (info, address) in &links.all {
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let button = egui::Button::new(app.t("End link"));
                if ui.add_enabled(!app.cloud.is_asking(), button).clicked() {
                    ends = Some(info.link);
                }
                if ui.button(app.t("Copy link")).clicked() {
                    ui.ctx().copy_text(address.clone());
                    copied = true;
                }
                small(ui, time_left(app, info.until));
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    let id = info.note.to_string();
                    let note = app.notes.iter().find(|n| n.id.as_ref() == Some(&id));
                    let name =
                        note.map_or_else(|| app.t("Not on this computer"), |n| n.title.clone());
                    ui.add(Label::new(name).truncate());
                });
            });
        });
    }
    if copied {
        app.show_toast(app.t("Link copied."), None, None);
    }
    if let Some(link) = ends {
        app.end_link(link);
    }
}

pub fn draw_open_link(app: &mut FreeInkApp, ctx: &egui::Context) {
    let Some(mut window) = app.cloud.opening.take() else {
        return;
    };
    let (mut open, mut done) = (false, false);
    let close = dialog(ctx, app.t("Open a shared link"), 440., |ui| {
        ui.label(app.t("Paste the link that somebody sent you. You get a copy of the note, and nobody sees what you write in it."));
        ui.add_space(10.);
        let id = ui.id().with("link");
        let is_first = ui.ctx().read_response(id).is_none();
        let example = hint(ui, "https://…/s#…".into());
        let is_free = !window.is_working();
        let edit = TextEdit::singleline(&mut window.text).id(id);
        let edit = edit.hint_text(example).desired_width(f32::INFINITY);
        let line = ui.add_enabled_ui(is_free, |ui| field(ui, edit));
        let line = line.inner;
        if is_first {
            line.request_focus();
        }
        if line.changed() {
            window.error = None;
        }
        ui.add_space(4.);
        let address = window.address();
        if let Some(error) = &window.error {
            ui.colored_label(ui.visuals().error_fg_color, error);
        } else if let Some(address) = &address {
            let server = address.server.trim_start_matches("https://");
            small(ui, app.tf("From {server}", "server", server));
        } else if !window.text.trim().is_empty() {
            let text = "This is not a whole link. Copy it again, up to the last letter.";
            ui.colored_label(ui.visuals().warn_fg_color, app.t(text));
        } else {
            small(ui, String::new());
        }
        ui.add_space(14.);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let is_ready = address.is_some() && !window.is_working();
            let button = ui.add_enabled(is_ready, primary(app.t("Open note")));
            let enter = line.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            open = button.clicked() || enter && is_ready;
            done = ui.add(secondary(app.t("Cancel"))).clicked();
            if window.is_working() {
                ui.spinner();
            }
            let count = |text, done: String, all: String| {
                tr_fmt(app.lang, text, &[("done", &done), ("all", &all)])
            };
            match window.progress {
                Some(Opened::Pages(done, all)) => {
                    let text = count("Page {done} / {all}", done.to_string(), all.to_string());
                    small(ui, text);
                }
                Some(Opened::File(done, all)) => {
                    small(
                        ui,
                        count("{done} / {all} MB", done.to_string(), all.to_string()),
                    );
                }
                _ => {}
            }
        });
    });
    if close || done {
        return;
    }
    app.cloud.opening = Some(window);
    if open {
        app.open_link();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cloud::share::Links;
    use crate::ui::cloud::tests::texts;
    use egui::vec2;
    use freeink_core::Language;
    use freeink_sync::wire::LinkInfo;

    /// A note without a link, one with its link, the list of links, and somebody else's link.
    fn open(app: &mut FreeInkApp, state: usize) {
        app.current_note_mut().title = "Physics".into();
        app.open_share(app.current_note_idx);
        // Not before, or it would look for a server.
        app.cloud.account = Some(crate::ui::cloud::tests::account());
        let note = app.cloud.share.as_ref().unwrap().note;
        let info = |days: i64| LinkInfo {
            link: uuid::Uuid::from_u128(days as u128),
            note,
            at: 0,
            until: now_ms() / 1000 + days * 24 * 60 * 60 + 60,
        };
        let address = "https://notes.example.org/s#".to_string() + &"a".repeat(76);
        let all = match state {
            0 => Vec::new(),
            1 => vec![(info(7), address)],
            _ => (1..=12).map(|n| (info(n), address.clone())).collect(),
        };
        let days = vec![7, 30, 90];
        app.cloud.links = Some(Links { days, all });
        if state == 2 {
            app.cloud.share = None;
            app.cloud.dialog_open = true;
            app.cloud.view = crate::state::View::Links;
        }
        if state == 3 {
            app.cloud.close_share();
            app.ask_for_link();
            app.cloud.opening.as_mut().unwrap().text = "https://notes.example.org/s#a".into();
        }
    }

    #[test]
    fn the_windows_fit_a_small_screen_and_speak_both_languages() {
        let windows = [
            "Share a note",
            "Share a note",
            "FreeInk Cloud",
            "Open a shared link",
        ];
        for (state, title) in windows.into_iter().enumerate() {
            let both = [Language::En, Language::Vi].map(|lang| {
                let shown = texts(lang, vec2(745., 440.), title, |app| open(app, state));
                let button = ["Create link", "Copy link", "Close", "Cancel"][state];
                assert!(shown.contains(&freeink_core::tr(lang, button)), "{shown:?}");
                shown
            });
            let same: Vec<_> = both[0].intersection(&both[1]).collect();
            let own = ["Physics", "https://", "FreeInk Cloud"];
            let is_own = |text: &&&String| !own.iter().any(|own| text.starts_with(own));
            assert_eq!(same.iter().filter(is_own).count(), 0, "{same:?}");
            assert!(both[0].len() > 4, "{both:?}");
        }
    }
}
