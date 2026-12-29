//! The window of FreeInk Cloud: signing in, and what goes on there.

mod auth;
mod picture;

use crate::state::{now_ms, FreeInkApp, View};
use crate::ui::icons::{self, Icon};
use crate::ui::settings::{gap, heading, row};
use crate::ui::{
    bold, checkbox, draw_lines, field, hint, modals::dialog, muted, primary, saved, secondary,
    BLUE, RED,
};
use egui::{
    vec2, Align, Align2, Color32, Frame, Layout, RichText, ScrollArea, Sense, Stroke, TextEdit, Ui,
};

pub fn draw_cloud(app: &mut FreeInkApp, ctx: &egui::Context) {
    if !app.cloud.dialog_open {
        return;
    }
    if app.cloud.code.is_none() && !app.cloud.is_on() {
        if auth::draw_auth(app, ctx) {
            app.cloud.close();
        }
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
            } else {
                match app.cloud.view {
                    View::Overview => overview(app, ui),
                    View::Password => new_password(app, ui),
                    View::Code => new_code(app, ui),
                    View::Deleted => deleted_notes(app, ui),
                    View::Links => crate::ui::share::all_links(app, ui),
                    View::Delete => delete_account(app, ui),
                }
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
        app.cloud.close();
    }
}

pub fn title(ui: &mut Ui, text: String) {
    ui.label(RichText::new(text).font(bold(14.)));
}

pub fn small(ui: &mut Ui, text: String) {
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
    if ![View::Overview, View::Deleted, View::Links].contains(&app.cloud.view) {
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
    title(ui, app.t("Write down your recovery code"));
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

/// After somebody is signed in.
fn overview(app: &mut FreeInkApp, ui: &mut Ui) {
    account(app, ui);
    ui.add_space(-6.);
    let mut act: Option<fn(&mut FreeInkApp)> = None;
    let mut leaves = None;
    if let Some(details) = &app.cloud.details {
        gap(ui);
        heading(ui, Icon::Screen, app.t("Devices"), None);
        for session in &details.sessions {
            let days = (now_ms() / 1000 - session.used) / (24 * 60 * 60);
            let used = match days {
                _ if session.current => app.t("This computer"),
                ..=0 => app.t("used today"),
                1 => app.t("used yesterday"),
                _ => app.tf("used {days} days ago", "days", days),
            };
            ui.horizontal(|ui| {
                ui.set_min_height(32.);
                ui.add_space(25.); // below the word "Devices"
                ui.label(&session.device);
                small(ui, used);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if !session.current && ui.button(app.t("Sign out")).clicked() {
                        leaves = Some(session.id);
                    }
                });
            });
        }
    }
    gap(ui);
    ui.scope(|ui| {
        plain(ui);
        if opens(ui, Icon::Update, app.t("Deleted notes…")) {
            act = Some(FreeInkApp::find_deleted_notes);
        }
        if opens(ui, Icon::Globe, app.t("Shared links…")) {
            act = Some(FreeInkApp::show_links);
        }
        if opens(ui, Icon::Key, app.t("Change password…")) {
            act = Some(|app| app.cloud.show(View::Password));
        }
        if opens(ui, Icon::Sheet, app.t("New recovery code…")) {
            act = Some(|app| app.cloud.show(View::Code));
        }
    });
    let name = app.t("Stop using it on this computer");
    let about = app.t("Your notes stay here and in the cloud.");
    row(ui, Icon::Leave, name, about, |ui| {
        if ui.button(app.t("Stop using it")).clicked() {
            act = Some(FreeInkApp::turn_cloud_off);
        }
    });
    gap(ui);
    plain(ui);
    let color = ui.visuals().error_fg_color;
    let name = RichText::new(app.t("Delete account…")).color(color);
    if icons::row(ui, true, (Icon::Bin, color), name, "").clicked() {
        act = Some(FreeInkApp::ask_to_delete);
    }
    if let Some(session) = leaves {
        app.sign_out_device(session);
    }
    if let Some(act) = act {
        act(app);
    }
}

/// Who is signed in, whether the notes are in the cloud, and how full it is.
fn account(app: &mut FreeInkApp, ui: &mut Ui) {
    let Some(account) = &app.cloud.account else {
        return;
    };
    let mut check = false;
    let card = Frame::new()
        .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
        .corner_radius(10)
        .inner_margin(16);
    card.show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.;
            let (place, _) = ui.allocate_exact_size(vec2(40., 40.), Sense::hover());
            let p = ui.painter();
            p.circle_filled(place.center(), 20., BLUE);
            let first: String = account.user.chars().take(1).collect();
            let (middle, font) = (Align2::CENTER_CENTER, bold(18.));
            p.text(
                place.center(),
                middle,
                first.to_uppercase(),
                font,
                Color32::WHITE,
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let button = secondary(app.t("Check now"));
                check = ui.add_enabled(!app.cloud.is_working(), button).clicked();
                ui.with_layout(Layout::top_down(Align::LEFT), |ui| {
                    ui.spacing_mut().item_spacing.y = 2.;
                    let name = RichText::new(&account.user).font(bold(16.));
                    ui.add(egui::Label::new(name).truncate());
                    let server = account.server.trim_start_matches("https://");
                    let server = RichText::new(server).size(12.5).color(muted(ui));
                    ui.add(egui::Label::new(server).truncate());
                });
            });
        });
        ui.add_space(8.);
        ui.horizontal(|ui| {
            let (color, state) = if app.cloud.is_working() {
                (BLUE, app.t("Your notes are on their way…"))
            } else if let Some(problem) = app.cloud.problems.first() {
                (ui.visuals().error_fg_color, problem.clone())
            } else if app.cloud.has_failed() {
                let text = "No connection. FreeInk tries again by itself.";
                (ui.visuals().warn_fg_color, app.t(text))
            } else if app.cloud.is_up_to_date() {
                (saved(ui), app.t("All notes are in the cloud."))
            } else {
                (BLUE, app.t("The last changes go to the cloud soon."))
            };
            let (place, _) = ui.allocate_exact_size(vec2(14., 14.), Sense::hover());
            if app.cloud.is_working() {
                egui::Spinner::new().paint_at(ui, place);
            } else {
                ui.painter().circle_filled(place.center(), 4., color);
            }
            ui.add(egui::Label::new(state).wrap());
        });
        if let Some(details) = &app.cloud.details {
            let used = app.tf("{used} of {all}", "used", size(details.bytes));
            let used = used.replace("{all}", &size(details.quota));
            ui.horizontal(|ui| {
                small(ui, app.t("Space"));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| small(ui, used));
            });
            let part = (details.bytes as f32 / details.quota.max(1) as f32).min(1.);
            let color = if part > 0.9 { RED } else { BLUE };
            let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 6.), Sense::hover());
            let p = ui.painter();
            p.rect_filled(bar, 3., ui.visuals().widgets.hovered.weak_bg_fill);
            let full = bar.with_max_x(bar.left() + (bar.width() * part).max(6.));
            p.rect_filled(full, 3., color);
        }
    });
    if check {
        app.cloud.hurry();
    }
}

/// 1 GB is 1024 MB, as the server counts.
fn size(bytes: u64) -> String {
    let mb = (bytes as f64 / f64::from(1 << 20)).ceil();
    if mb < 1024. {
        return format!("{mb} MB");
    }
    format!("{} GB", (mb / 102.4).round() / 10.)
}

/// Rows without a background, their icons below those of the headings.
fn plain(ui: &mut Ui) {
    ui.spacing_mut().item_spacing.y = 2.;
    ui.spacing_mut().button_padding.x = 0.;
    let accent = ui.visuals().hyperlink_color;
    let looks = &mut ui.visuals_mut().widgets;
    for look in [&mut looks.inactive, &mut looks.hovered, &mut looks.active] {
        look.weak_bg_fill = Color32::TRANSPARENT;
    }
    looks.hovered.fg_stroke.color = accent;
}

/// A row that leads to another view, with an arrow at its end.
fn opens(ui: &mut Ui, icon: Icon, name: String) -> bool {
    let color = muted(ui);
    let row = ui.with_layout(Layout::top_down_justified(Align::LEFT), |ui| {
        icons::entry(ui, true, icon, name, "")
    });
    let end = row.inner.rect.right_center() - vec2(6., 0.);
    let line = Stroke::new(1.5_f32, color);
    draw_lines(
        ui.painter(),
        end,
        line,
        &[&[[-2., -4.], [2., 0.], [-2., 4.]]],
    );
    row.inner.clicked()
}

fn deleted_notes(app: &mut FreeInkApp, ui: &mut Ui) {
    title(ui, app.t("Deleted notes"));
    small(
        ui,
        app.t("The server keeps them for a while, usually for 30 days."),
    );
    ui.add_space(8.);
    let Some(deleted) = &app.cloud.deleted else {
        return;
    };
    if deleted.is_empty() {
        ui.label(app.t("No deleted notes."));
    }
    let mut back = None;
    for note in deleted {
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let button = egui::Button::new(app.t("Restore"));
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
    title(ui, app.t("New recovery code"));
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
    title(ui, app.t("Delete account"));
    ui.add_space(4.);
    ui.strong(app.t("The notes on this computer stay, and so do those on your other computers."));
    ui.add_space(4.);
    ui.label(app.t("Everything in the cloud will be permanently deleted: your notes, earlier versions, and account. This cannot be undone."));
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
    title(ui, app.t("Change password"));
    let texts = [
        "Current password",
        "New password (at least 10 characters)",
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
    use crate::cloud::Way;
    use crate::state::tests::app;
    use egui::{Pos2, Rect, Shape, Vec2};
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

    pub fn account() -> crate::cloud::Account {
        let account = serde_json::json!({
            "server": "https://notes.example.org", "user": "an", "key": "", "token": "a"
        });
        serde_json::from_value(account).unwrap()
    }

    fn open(app: &mut FreeInkApp, state: usize) {
        let lang = app.lang;
        let cloud = &mut app.cloud;
        cloud.dialog_open = true;
        let error = "The server cannot be reached. Check the address and the internet connection.";
        cloud.error = Some(freeink_core::tr(lang, error));
        cloud.entry.way = [Way::SignIn, Way::Create, Way::Recover][state % 3];
        if state > 2 {
            cloud.account = Some(account());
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
                    0 | 2 => "Sign in",
                    1 => "Create account",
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
                    "A",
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

    #[test]
    fn the_way_in_shows_what_each_way_needs() {
        use egui::{Event, PointerButton, RawInput};

        let mut app = app();
        app.cloud.dialog_open = true;
        let ctx = egui::Context::default();
        crate::ui::configure(&ctx, &app.resources);
        ctx.all_styles_mut(|s| s.animation_time = 0.);

        let run = |app: &mut FreeInkApp, size: Vec2, events: Vec<Event>| {
            ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                    events,
                    ..Default::default()
                },
                |ctx| app.frame(ctx),
            )
        };
        let click_text = |app: &mut FreeInkApp, size: Vec2, label: &str| {
            let output = run(app, size, vec![]);
            let pos = output
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    Shape::Text(t) if t.galley.text() == label => {
                        Some(t.visual_bounding_rect().center())
                    }
                    _ => None,
                })
                .unwrap_or_else(|| {
                    let all: Vec<_> = output
                        .shapes
                        .iter()
                        .filter_map(|s| match &s.shape {
                            Shape::Text(t) => Some(t.galley.text().to_string()),
                            _ => None,
                        })
                        .collect();
                    panic!("missing {label} in {all:?}")
                });
            for pressed in [true, false] {
                run(
                    app,
                    size,
                    vec![
                        Event::PointerMoved(pos),
                        Event::PointerButton {
                            pos,
                            button: PointerButton::Primary,
                            pressed,
                            modifiers: Default::default(),
                        },
                    ],
                );
            }
        };
        let visible_texts = |app: &mut FreeInkApp, size: Vec2| -> HashSet<String> {
            run(app, size, vec![])
                .shapes
                .iter()
                .filter_map(|s| match &s.shape {
                    Shape::Text(t) => Some(t.galley.text().to_string()),
                    _ => None,
                })
                .collect()
        };

        let desktop = vec2(1280., 800.);
        for _ in 0..3 {
            run(&mut app, desktop, vec![]);
        }
        // Server input starts collapsed for the default server, then expands on Change.
        let initial = visible_texts(&mut app, desktop);
        assert!(!initial.contains("Server address"), "{initial:?}");
        click_text(&mut app, desktop, "Change");
        let expanded = visible_texts(&mut app, desktop);
        assert!(expanded.contains("Server address"), "{expanded:?}");
        click_text(&mut app, desktop, "Done");
        assert!(!visible_texts(&mut app, desktop).contains("Server address"));

        // Switching to New account shows invitation and password length progress.
        click_text(&mut app, desktop, "New account");
        assert!(app.cloud.entry.way == Way::Create);
        app.cloud.entry.password = "abcd".into();
        // The button leads to what is still missing.
        let focus = || ctx.memory(|m| m.focused());
        click_text(&mut app, desktop, "Create account");
        assert_eq!(focus(), Some(auth::field_id("user")));
        app.cloud.entry.user = "an".into();
        click_text(&mut app, desktop, "Create account");
        assert_eq!(focus(), Some(auth::field_id("password")));
        assert!(!app.cloud.is_asking());
        let shown = visible_texts(&mut app, desktop);
        assert!(shown.contains("Invitation, if you have one"));
        assert!(shown.contains("4 of 10 characters"));
        app.cloud.entry.password = "abcdefghij".into();
        assert!(visible_texts(&mut app, desktop).contains("Password is long enough"));

        // Switching back to Sign in, then into Recover and back again.
        click_text(&mut app, desktop, "Sign in");
        assert!(app.cloud.entry.way == Way::SignIn);
        click_text(&mut app, desktop, "I forgot my password");
        assert!(app.cloud.entry.way == Way::Recover);
        assert!(visible_texts(&mut app, desktop).contains("Recover your account"));
        click_text(&mut app, desktop, "Back to sign in");
        assert!(app.cloud.entry.way == Way::SignIn);

        // The password is hidden again when the window comes back.
        app.cloud.form.show_password = true;
        app.ask_for_invitation();
        assert!(!app.cloud.form.show_password && app.cloud.entry.password.is_empty());
    }
}
