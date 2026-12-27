//! The window of FreeInk Cloud: signing in, and what goes on there.

use crate::cloud::Way;
use crate::state::{now_ms, FreeInkApp, View};
use crate::ui::help::open_page;
use crate::ui::{
    bold, checkbox, choices, field, hint, modals::dialog, muted, primary, secondary, RED,
};
use egui::{Align, Layout, RichText, ScrollArea, TextEdit, Ui};

pub fn draw_cloud(app: &mut FreeInkApp, ctx: &egui::Context) {
    if !app.cloud.dialog_open {
        return;
    }
    let mut done = false;
    let close = dialog(ctx, "FreeInk Cloud".into(), 480., |ui| {
        let error = if app.cloud.error.is_some() { 45. } else { 0. };
        let height = (ctx.screen_rect().height() - 190. - error).max(120.);
        let list = ScrollArea::vertical().max_height(height);
        list.show(ui, |ui| {
            if app.cloud.code.is_some() {
                recovery_code(app, ui);
            } else if app.cloud.is_on() {
                match app.cloud.view {
                    View::Overview => overview(app, ui),
                    View::Password => new_password(app, ui),
                    View::Code => new_code(app, ui),
                    View::Deleted => deleted_notes(app, ui),
                    View::Delete => delete_account(app, ui),
                }
            } else {
                entrance(app, ui);
            }
        });
        if let Some(error) = &app.cloud.error {
            ui.add_space(6.);
            ui.colored_label(ui.visuals().error_fg_color, error);
        }
        ui.add_space(14.);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            done = buttons(app, ui);
            if app.cloud.is_asking() || app.cloud.is_bringing {
                ui.spinner();
            }
        });
    });
    // The code is shown only once: a click beside the window must not take it away.
    let may_close = app.cloud.code.is_none() && !app.cloud.is_changing();
    if done || close && may_close {
        app.cloud.dialog_open = false;
        app.cloud.code = None;
        app.cloud.entry.password.clear();
        app.cloud.show(View::Overview);
    }
}

fn heading(ui: &mut Ui, text: String) {
    ui.label(RichText::new(text).font(bold(14.)));
}

fn small(ui: &mut Ui, text: String) {
    ui.label(RichText::new(text).size(12.5).color(muted(ui)));
}

fn line(ui: &mut Ui, name: String, text: &mut String, example: &str, secret: bool) {
    ui.add_space(6.);
    let label = ui.label(name);
    let example = hint(ui, example.into());
    let edit = TextEdit::singleline(text)
        .hint_text(example)
        .password(secret);
    field(ui, edit.char_limit(256).desired_width(f32::INFINITY)).labelled_by(label.id);
}

/// Returns whether the window is to be closed.
fn buttons(app: &mut FreeInkApp, ui: &mut Ui) -> bool {
    if app.cloud.code.is_some() {
        return ui.add(primary(app.t("I have written it down"))).clicked();
    }
    if !app.cloud.is_on() {
        let entry = &app.cloud.entry;
        let (text, ready) = match entry.way {
            Way::SignIn => ("Sign in", true),
            Way::Create => ("Create account", is_long(&entry.password)),
            Way::Recover => (
                "Sign in",
                is_long(&entry.password) && !entry.code.is_empty(),
            ),
        };
        let typed = ![&entry.server, &entry.user, &entry.password].contains(&&String::new());
        let ready = ready && typed && !app.cloud.is_asking();
        if ui.add_enabled(ready, primary(app.t(text))).clicked() {
            app.enter_cloud();
        }
    } else if ![View::Overview, View::Deleted].contains(&app.cloud.view) {
        let form = &app.cloud.form;
        let ready = !form.password.is_empty() && !app.cloud.is_asking();
        let same = is_long(&form.new) && form.new == form.again;
        let (text, ready, act): (_, _, fn(&mut FreeInkApp)) = match app.cloud.view {
            View::Delete => (
                "Delete account",
                ready && app.cloud.is_checked(),
                FreeInkApp::delete_account,
            ),
            View::Code => ("New recovery code", ready, FreeInkApp::renew_code),
            _ => (
                "Change password",
                ready && same,
                FreeInkApp::change_password,
            ),
        };
        let mut button = primary(app.t(text));
        if app.cloud.view == View::Delete {
            button = button.fill(RED);
        }
        if ui.add_enabled(ready, button).clicked() {
            act(app);
        }
        let cancel = secondary(app.t("Cancel"));
        if ui.add_enabled(!app.cloud.is_changing(), cancel).clicked() {
            app.cloud.show(View::Overview);
        }
        return false;
    }
    ui.add(secondary(app.t("Close"))).clicked()
}

fn is_long(password: &str) -> bool {
    password.chars().count() >= 10
}

fn recovery_code(app: &mut FreeInkApp, ui: &mut Ui) {
    let code = app.cloud.code.clone().unwrap_or_default();
    heading(ui, app.t("Write down your recovery code"));
    ui.add_space(4.);
    ui.label(app.t("If you forget your password, only this code opens your notes in the cloud again. Nobody can send you a new one. Keep it on paper or in a password manager."));
    ui.add_space(12.);
    // Two lines are easier to copy by hand.
    let (first, second) = code.split_at(code.len() / 2);
    for line in [first.trim_end_matches('-'), second.trim_start_matches('-')] {
        ui.label(RichText::new(line).monospace().size(19.));
    }
    ui.add_space(10.);
    if ui.button(app.t("Copy")).clicked() {
        ui.ctx().copy_text(code);
    }
}

/// Before somebody is signed in.
fn entrance(app: &mut FreeInkApp, ui: &mut Ui) {
    ui.label(app.t("Have the same notes on all your computers. FreeInk encrypts them before they leave this one, so nobody else can read them."));
    ui.add_space(6.);
    ui.label(app.t("The notes go through a server. The one of FreeInk is free, and you need an invitation. You can also use the one of somebody you know."));
    ui.horizontal(|ui| {
        if ui.link(app.t("How this works")).clicked() {
            open_page(app, "guide.html", "#cloud");
        }
        ui.add_space(8.);
        if ui.link(app.t("Privacy")).clicked() {
            open_page(app, "privacy.html", "#cloud");
        }
        ui.add_space(8.);
        if ui.link(app.t("Ask for an invitation")).clicked() {
            app.ask_for_invitation();
        }
    });
    ui.add_space(10.);
    let (sign_in, create) = (app.t("Sign in"), app.t("New account"));
    let enabled = !app.cloud.is_asking();
    let texts = [
        "Address of the server",
        "User name",
        "Password",
        "New password, at least 10 letters",
        "Invitation, if you have one",
        "Recovery code",
    ];
    let [server, user, password, new_password, invite, code] = texts.map(|text| app.t(text));
    let forgotten = app.t("I forgot my password");
    let entry = &mut app.cloud.entry;
    ui.add_enabled_ui(enabled, |ui| {
        let mut tab = match entry.way {
            Way::Create => Way::Create,
            _ => Way::SignIn,
        };
        let before = tab;
        choices(
            ui,
            &mut tab,
            [(Way::SignIn, sign_in), (Way::Create, create)],
        );
        if tab != before {
            entry.way = tab;
        }
        let example = "notes.example.org";
        // Side by side, all of them are in view on a small screen.
        if entry.way == Way::Create {
            ui.columns(2, |ui| {
                line(&mut ui[0], server, &mut entry.server, example, false);
                line(&mut ui[1], invite, &mut entry.invite, "", false);
            });
        } else {
            line(ui, server, &mut entry.server, example, false);
        }
        let password = match entry.way {
            Way::SignIn => password,
            _ => new_password,
        };
        ui.columns(2, |ui| {
            line(&mut ui[0], user, &mut entry.user, "", false);
            line(&mut ui[1], password, &mut entry.password, "", true);
        });
        match entry.way {
            Way::SignIn => {
                ui.add_space(4.);
                if ui.link(forgotten).clicked() {
                    entry.way = Way::Recover;
                }
            }
            Way::Create => {}
            Way::Recover => line(ui, code, &mut entry.code, "", false),
        }
    });
    ui.add_space(8.);
    small(ui, app.t("All notes of this computer go to the cloud, and those of your other devices come here."));
}

/// After somebody is signed in.
fn overview(app: &mut FreeInkApp, ui: &mut Ui) {
    let Some(account) = &app.cloud.account else {
        return;
    };
    heading(ui, account.user.clone());
    let server = account.server.trim_start_matches("https://").to_string();
    small(ui, server);
    ui.add_space(8.);
    ui.horizontal(|ui| {
        let state = if app.cloud.is_working() {
            ui.spinner();
            app.t("Your notes are on their way…")
        } else if let Some(problem) = app.cloud.problems.first() {
            problem.clone()
        } else if app.cloud.has_failed() {
            app.t("No connection. FreeInk tries again by itself.")
        } else if app.cloud.is_up_to_date() {
            app.t("All notes are in the cloud.")
        } else {
            app.t("The last changes go to the cloud soon.")
        };
        ui.add(egui::Label::new(state).wrap());
    });
    if !app.cloud.is_working() && ui.button(app.t("Check now")).clicked() {
        app.cloud.hurry();
    }
    ui.add_space(12.);
    let mut leaves = None;
    if let Some(details) = &app.cloud.details {
        heading(ui, app.t("Space"));
        let mb = |bytes: u64| (bytes as f64 / 1e6).ceil();
        let used = app.tf("{used} MB of {all} MB", "used", mb(details.bytes));
        ui.label(used.replace("{all}", &mb(details.quota).to_string()));
        ui.add_space(12.);
        heading(ui, app.t("Devices"));
        for session in &details.sessions {
            ui.horizontal(|ui| {
                ui.label(&session.device);
                let days = (now_ms() / 1000 - session.used) / (24 * 60 * 60);
                small(
                    ui,
                    match days {
                        _ if session.current => app.t("This computer"),
                        ..=0 => app.t("used today"),
                        1 => app.t("used yesterday"),
                        _ => app.tf("used {days} days ago", "days", days),
                    },
                );
                if !session.current && ui.button(app.t("Sign out")).clicked() {
                    leaves = Some(session.id);
                }
            });
        }
        ui.add_space(4.);
    }
    ui.horizontal_wrapped(|ui| {
        if ui.button(app.t("Deleted notes…")).clicked() {
            app.find_deleted_notes();
        }
        if ui.button(app.t("Change password…")).clicked() {
            app.cloud.show(View::Password);
        }
        if ui.button(app.t("New recovery code…")).clicked() {
            app.cloud.show(View::Code);
        }
    });
    ui.add_space(12.);
    if let Some(session) = leaves {
        app.sign_out_device(session);
    }
    if ui.button(app.t("Stop using it on this computer")).clicked() {
        app.turn_cloud_off();
    }
    small(ui, app.t("Your notes stay here and in the cloud."));
    ui.add_space(12.);
    let color = ui.visuals().error_fg_color;
    if (ui.button(RichText::new(app.t("Delete account…")).color(color))).clicked() {
        app.ask_to_delete();
    }
}

fn deleted_notes(app: &mut FreeInkApp, ui: &mut Ui) {
    heading(ui, app.t("Deleted notes"));
    small(
        ui,
        app.t("The server keeps them for a while, usually for 30 days."),
    );
    ui.add_space(8.);
    let Some(deleted) = &app.cloud.deleted else {
        return;
    };
    if deleted.is_empty() {
        ui.label(app.t("There are none."));
    }
    let mut back = None;
    for note in deleted {
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let button = egui::Button::new(app.t("Bring back"));
                if ui.add_enabled(!app.cloud.is_bringing, button).clicked() {
                    back = Some(note.note);
                }
                let days = (now_ms() / 1000 - note.at) / (24 * 60 * 60);
                let when = match days {
                    ..=0 => app.t("deleted today"),
                    1 => app.t("deleted yesterday"),
                    _ => app.tf("deleted {days} days ago", "days", days),
                };
                small(ui, when);
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.add(egui::Label::new(&note.title).truncate());
                });
            });
        });
    }
    if let Some(note) = back {
        app.bring_deleted_back(note);
    }
}

fn new_code(app: &mut FreeInkApp, ui: &mut Ui) {
    heading(ui, app.t("New recovery code"));
    ui.add_space(4.);
    ui.label(app.t("You get a new code, and the old one stops working. Do that if you lost it, or if somebody else saw it."));
    password(app, ui);
}

fn password(app: &mut FreeInkApp, ui: &mut Ui) {
    let (name, enabled) = (app.t("Password"), !app.cloud.is_asking());
    ui.add_enabled_ui(enabled, |ui| {
        line(ui, name, &mut app.cloud.form.password, "", true);
    });
    ui.add_space(8.);
}

fn delete_account(app: &mut FreeInkApp, ui: &mut Ui) {
    heading(ui, app.t("Delete account"));
    ui.add_space(4.);
    ui.strong(app.t("The notes on this computer stay, and so do those on your other computers."));
    ui.add_space(4.);
    ui.label(app.t("Everything in the cloud goes: the notes, their earlier versions and the account. Nobody can bring that back."));
    password(app, ui);
    if app.cloud.is_leaving() {
        return;
    }
    if !app.cloud.is_checked() {
        ui.horizontal(|ui| {
            ui.spinner();
            small(ui, app.t("First, the newest notes come here…"));
        });
    } else if app.cloud.has_failed() || !app.cloud.problems.is_empty() {
        let color = ui.visuals().error_fg_color;
        let text = "Perhaps not all notes of the cloud are on this computer.";
        ui.colored_label(color, app.t(text));
        for problem in &app.cloud.problems {
            ui.colored_label(color, problem);
        }
    }
}

fn new_password(app: &mut FreeInkApp, ui: &mut Ui) {
    heading(ui, app.t("Change password"));
    let texts = [
        "Current password",
        "New password, at least 10 letters",
        "New password again",
        "Sign out all other devices",
    ];
    let [now, new, again, alone] = texts.map(|text| app.t(text));
    let enabled = !app.cloud.is_asking();
    let form = &mut app.cloud.form;
    ui.add_enabled_ui(enabled, |ui| {
        line(ui, now, &mut form.password, "", true);
        // Side by side, all of them are in view on a small screen.
        ui.columns(2, |ui| {
            line(&mut ui[0], new, &mut form.new, "", true);
            line(&mut ui[1], again, &mut form.again, "", true);
        });
        ui.add_space(8.);
        checkbox(ui, &mut form.alone, alone);
    });
    let differ = !form.again.is_empty() && !form.new.starts_with(&form.again);
    ui.add_space(4.);
    if differ {
        let text = app.t("The new passwords are not the same.");
        ui.colored_label(ui.visuals().error_fg_color, text);
    } else {
        small(ui, app.t("They need the new password then. Do that if somebody else knows the old one. The recovery code stays the same."));
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::state::tests::app;
    use egui::{vec2, Pos2, Rect, Shape, Vec2};
    use freeink_core::Language;
    use freeink_sync::client::history::Deleted;
    use std::collections::HashSet;

    /// What a window shows that fits this screen, without what is behind it. `open` opens it.
    pub fn texts(
        lang: Language,
        size: Vec2,
        title: &str,
        open: impl FnOnce(&mut FreeInkApp),
    ) -> HashSet<String> {
        let mut app = app();
        app.lang = lang;
        let ctx = egui::Context::default();
        crate::ui::configure(&ctx, &app.resources);
        let screen = Rect::from_min_size(Pos2::ZERO, size);
        let show = |app: &mut FreeInkApp| {
            let mut shown = HashSet::new();
            for _ in 0..15 {
                let screen_rect = Some(screen);
                let input = egui::RawInput {
                    screen_rect,
                    ..Default::default()
                };
                let shapes = ctx.run(input, |ctx| app.frame(ctx)).shapes;
                let text = shapes.iter().filter_map(|s| match &s.shape {
                    Shape::Text(t) => Some(t.galley.text().to_string()),
                    _ => None,
                });
                shown = text.collect();
            }
            shown
        };
        let behind = show(&mut app);
        open(&mut app);
        let shown = show(&mut app);
        let title = freeink_core::tr(lang, title);
        let window = egui::AreaState::load(&ctx, egui::Id::new(title)).unwrap();
        assert!(screen.contains_rect(window.rect()), "{:?}", window.rect());
        assert!(app.is_dialog_open());
        &shown - &behind
    }

    fn open(app: &mut FreeInkApp, state: usize) {
        let lang = app.lang;
        let cloud = &mut app.cloud;
        cloud.dialog_open = true;
        let error = "The server cannot be reached. Check the address and the internet connection.";
        cloud.error = Some(freeink_core::tr(lang, error));
        cloud.entry.way = [Way::SignIn, Way::Create, Way::Recover][state % 3];
        if state > 2 {
            let account = serde_json::json!({
                "server": "https://notes.example.org", "user": "an", "key": "", "token": "a"
            });
            cloud.account = Some(serde_json::from_value(account).unwrap());
        }
        if state == 3 {
            cloud.code = Some(["AB2D"; 8].join("-"));
        }
        if state > 3 {
            let session = |id: i64, days: i64| {
                let used = now_ms() / 1000 - days * 24 * 60 * 60;
                serde_json::json!({
                    "id": id, "device": "Mac", "created": used, "used": used, "current": id == 0
                })
            };
            let details = serde_json::json!({
                "user": "an", "bytes": 3_100_000, "quota": 2_000_000_000,
                "sessions": [session(0, 0), session(1, 0), session(2, 9)]
            });
            cloud.details = Some(serde_json::from_value(details).unwrap());
        }
        if state == 5 {
            cloud.view = View::Password;
            cloud.form.again = "a".into();
        }
        if state == 7 {
            cloud.view = View::Code;
        }
        if state == 8 {
            cloud.view = View::Deleted;
            let deleted = |n: i64| Deleted {
                note: uuid::Uuid::nil(),
                title: "Physics ".repeat(n as usize),
                at: now_ms() / 1000 - (n - 1) * 24 * 60 * 60,
            };
            cloud.deleted = Some((1..20).map(deleted).collect());
        }
        if state == 6 {
            cloud.view = View::Delete;
            cloud.problems = cloud.error.clone().into_iter().collect();
            cloud.fail();
        }
    }

    #[test]
    fn the_window_fits_a_small_screen_and_speaks_both_languages() {
        for state in 0..9 {
            let texts = |lang, size| texts(lang, size, "FreeInk Cloud", |app| open(app, state));
            for lang in [Language::En, Language::Vi] {
                let button = match state {
                    3 => "I have written it down",
                    5..=7 => "Cancel",
                    _ => "Close",
                };
                let button = freeink_core::tr(lang, button);
                assert!(texts(lang, vec2(745., 440.)).contains(&button));
            }
            let all = [Language::En, Language::Vi].map(|lang| texts(lang, vec2(1420., 920.)));
            let same = &all[0] & &all[1];
            let own = |text: &&String| {
                let server = crate::cloud::PUBLIC_SERVER;
                let names = [
                    "FreeInk Cloud",
                    "an",
                    "notes.example.org",
                    server,
                    "Mac",
                    "•",
                ];
                let own = ["AB2D", "Physics"].iter().any(|own| text.starts_with(own));
                !names.contains(&text.as_str()) && !own
            };
            assert_eq!(same.iter().filter(own).count(), 0, "{same:?}");
            assert!(all[0].len() > 4, "{all:?}");
        }
    }
}
