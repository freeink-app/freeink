//! The sign-in, sign-up and account recovery window for FreeInk Cloud.

use crate::cloud::Way;
use crate::state::FreeInkApp;
use crate::ui::help::open_page;
use crate::ui::{
    bold, choices, draw_lines, field, field_with_room, icon_button, motion, muted, primary, BLUE,
};
use egui::{
    vec2, Align, Align2, Color32, CornerRadius, Frame, Id, Layout, Margin, Painter, Pos2, Rect,
    RichText, ScrollArea, Stroke, TextEdit, Ui, UiBuilder,
};

const MODAL_ID: &str = "FreeInk Cloud";
const LEFT: f32 = 272.;
const RIGHT: f32 = 400.;
const PAD: f32 = 28.;

#[derive(Clone, Copy, Default)]
struct WayMotion {
    way: Way,
    dir: f32,
    since: f64,
}

#[derive(Clone, Default)]
struct ErrorMotion {
    text: String,
    since: f64,
}

/// Shows the FreeInk Cloud login/sign-up modal. Returns whether the window should close.
pub(super) fn draw_auth(app: &mut FreeInkApp, ctx: &egui::Context) -> bool {
    let id = Id::new(MODAL_ID);
    let appear = motion::appear(ctx, id);
    let below = 16. * (1. - appear);
    let mut done = false;
    let place = egui::Modal::default_area(id).anchor(Align2::CENTER_CENTER, [0., below]);
    let frame = Frame::window(&ctx.style()).inner_margin(0);
    let backdrop = Color32::from_black_alpha((78. * appear).round() as u8);
    let layer = egui::LayerId::new(egui::Order::Foreground, id);
    let is_new = !ctx.memory(|m| m.areas().visible_last_frame(&layer));
    let response = egui::Modal::new(id)
        .area(place)
        .backdrop_color(backdrop)
        .frame(frame)
        .show(ctx, |ui| {
            ui.set_width(LEFT + RIGHT);
            ui.multiply_opacity(appear);
            // The form comes first, as it makes the window as high as it is.
            let form = ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.;
                ui.add_space(LEFT);
                ui.vertical(|ui| {
                    ui.set_width(RIGHT);
                    done = form_panel(app, ui);
                });
            });
            let mut side = form.response.rect;
            side.set_right(side.left() + LEFT);
            side_panel(app, ui, side);
        });
    if is_new {
        ctx.memory_mut(|m| m.request_focus(field_id("user")));
    }

    done || (response.should_close() && !app.cloud.is_asking())
}

pub(super) fn field_id(name: &str) -> Id {
    Id::new(MODAL_ID).with(name)
}

fn side_panel(app: &mut FreeInkApp, ui: &mut Ui, side: Rect) {
    let fill = if ui.visuals().dark_mode {
        Color32::from_rgb(30, 74, 158)
    } else {
        BLUE
    };
    let corners = CornerRadius {
        ne: 0,
        se: 0,
        ..ui.visuals().window_corner_radius
    };
    ui.painter().rect_filled(side, corners, fill);

    // From the bottom up: the picture gets the room that the text leaves.
    let inside = side.shrink(PAD);
    let upwards = Layout::bottom_up(Align::LEFT);
    let mut panel = ui.new_child(UiBuilder::new().max_rect(inside).layout(upwards));
    let ui = &mut panel;
    ui.spacing_mut().item_spacing.y = 0.;
    ui.visuals_mut().override_text_color = Some(Color32::WHITE);
    ui.visuals_mut().hyperlink_color = Color32::WHITE;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 18.;
        for (text, page) in [
            ("How this works", "guide.html"),
            ("Privacy", "privacy.html"),
        ] {
            let text = RichText::new(app.t(text)).size(13.).underline();
            if ui.link(text).clicked() {
                open_page(app, page, "#cloud");
            }
        }
    });
    ui.add_space(20.);
    let text = app.t(
        "Keep the same notes on all your computers. They are encrypted before they leave this one, so nobody else can read them.",
    );
    ui.label(RichText::new(text).size(13.5).line_height(Some(19.)));
    ui.add_space(8.);
    ui.label(RichText::new("FreeInk Cloud").font(bold(23.)));
    let mut free = inside;
    free.set_bottom(ui.min_rect().top() - 20.);
    super::picture::two_screens(ui, free, fill);
}

fn form_panel(app: &mut FreeInkApp, ui: &mut Ui) -> bool {
    let mut done = false;
    // On a low screen, the form gets what the other things leave.
    let screen = ui.ctx().screen_rect().height();
    let low = screen < 520.;
    let margin = Margin::symmetric(PAD as i8, if low { 16 } else { 24 });
    Frame::NONE.inner_margin(margin).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.;
        let enabled = !app.cloud.is_asking();
        done = mode_header(app, ui, enabled);
        ui.add_space(if low { 12. } else { 20. });

        let (slide_dx, slide_alpha) = way_transition(ui.ctx(), app.cloud.entry.way);
        let mut others = if low { 190. } else { 230. };
        if app.cloud.error.is_some() {
            others += 60.;
        }
        if app.cloud.entry.way == Way::Recover {
            others += 56.;
        }
        let mut submit = false;
        ScrollArea::vertical()
            .id_salt("cloud_auth_scroll")
            .max_height((screen - others).max(96.))
            .show(ui, |ui| {
                ui.add_enabled_ui(enabled, |ui| {
                    submit = form_fields(app, ui, slide_dx, slide_alpha);
                });
            });

        if let Some(error) = app.cloud.error.clone() {
            ui.add_space(12.);
            error_banner(ui, &error);
        }

        ui.add_space(if low { 12. } else { 20. });
        let text = match app.cloud.entry.way {
            Way::Create => "Create account",
            _ => "Sign in",
        };
        let go = primary(app.t(text)).min_size(vec2(ui.available_width(), 42.));
        let go = ui.vertical_centered_justified(|ui| ui.add_enabled(enabled, go));
        let go = go.inner;
        if !enabled {
            let right = go.rect.right_center() - vec2(22., 0.);
            let place = Rect::from_center_size(right, vec2(16., 16.));
            egui::Spinner::new().paint_at(ui, place);
        } else if go.clicked() || submit {
            // What is still missing comes next.
            match first_gap(app) {
                Some(name) => {
                    app.cloud.form.edit_server |= name == "server";
                    ui.memory_mut(|m| m.request_focus(field_id(name)));
                }
                None => app.enter_cloud(),
            }
        }

        ui.add_space(12.);
        let note = app.t(
            "All notes of this computer go to the cloud, and those of your other devices come here.",
        );
        let note = RichText::new(note).size(12.).color(muted(ui));
        ui.label(note);
    });
    done
}

/// The first field that has to be filled in before anything can be sent.
fn first_gap(app: &FreeInkApp) -> Option<&'static str> {
    let entry = &app.cloud.entry;
    let is_new = entry.way != Way::SignIn;
    let no_code = entry.way == Way::Recover && entry.code.is_empty();
    let no_password = entry.password.is_empty() || is_new && !super::is_long(&entry.password);
    [
        (entry.user.is_empty(), "user"),
        (no_code, "code"),
        (no_password, "password"),
        (entry.server.is_empty(), "server"),
    ]
    .into_iter()
    .find_map(|(is_missing, name)| is_missing.then_some(name))
}

/// The ways in, and a cross. Returns whether that was clicked.
fn mode_header(app: &mut FreeInkApp, ui: &mut Ui, enabled: bool) -> bool {
    let way = app.cloud.entry.way;
    let mut done = false;
    let mut next = way;
    ui.horizontal(|ui| {
        ui.set_height(34.);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 8.;
            let cross = |p: &Painter, c: Pos2, s: Stroke| {
                let lines: [&[[f32; 2]]; 2] = [&[[-5., -5.], [5., 5.]], &[[5., -5.], [-5., 5.]]];
                draw_lines(p, c, s, &lines);
            };
            done = icon_button(ui, true, app.t("Close"), cross).clicked();
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.add_enabled_ui(enabled, |ui| {
                    if way == Way::Recover {
                        if back_link(ui, &app.t("Back to sign in")) {
                            next = Way::SignIn;
                        }
                        return;
                    }
                    let ways = [(Way::SignIn, "Sign in"), (Way::Create, "New account")];
                    let ways = ways.map(|(way, text)| (way, app.t(text)));
                    choices(ui, &mut next, ways);
                });
            });
        });
    });
    if way == Way::Recover {
        ui.add_space(10.);
        ui.label(RichText::new(app.t("Recover your account")).font(bold(18.)));
        ui.add_space(4.);
        let text = app.t("Use your recovery code and choose a new password.");
        ui.label(RichText::new(text).size(13.).color(muted(ui)));
    }
    if next != way {
        app.cloud.entry.way = next;
        app.cloud.error = None;
    }
    done
}

fn back_link(ui: &mut Ui, text: &str) -> bool {
    let color = ui.visuals().hyperlink_color;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.;
        let (rect, arrow) = ui.allocate_exact_size(vec2(14., 18.), egui::Sense::click());
        let line = [[2.5, -4.], [-2.5, 0.], [2.5, 4.]];
        draw_lines(
            ui.painter(),
            rect.center(),
            Stroke::new(1.6_f32, color),
            &[&line],
        );
        let link = ui.link(RichText::new(text).size(13.));
        arrow
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
            || link.clicked()
    })
    .inner
}

/// Smooth horizontal slide + fade when switching between Sign in, New account and Recover.
fn way_transition(ctx: &egui::Context, way: Way) -> (f32, f32) {
    let now = ctx.input(|i| i.time);
    let id = Id::new("cloud_way_motion");
    let state = ctx.data_mut(|d| {
        let mut state = d.get_temp::<WayMotion>(id).unwrap_or(WayMotion {
            way,
            dir: 0.,
            since: f64::NEG_INFINITY,
        });
        if state.way != way {
            let rank = |w| match w {
                Way::SignIn => 0,
                Way::Create => 1,
                Way::Recover => 2,
            };
            state.dir = if rank(way) > rank(state.way) { 1. } else { -1. };
            state.way = way;
            state.since = now;
        }
        d.insert_temp(id, state);
        state
    });
    let p = motion::progress(ctx, state.since);
    (state.dir * 14. * (1. - p), 0.25 + 0.75 * p)
}

/// Returns whether Enter was pressed in one of the fields.
fn form_fields(app: &mut FreeInkApp, ui: &mut Ui, slide_dx: f32, slide_alpha: f32) -> bool {
    let mut submit = false;
    let mut ask = false;
    let shift = slide_dx.round().clamp(-24., 24.) as i8;
    let mut slide = Margin::ZERO;
    (slide.left, slide.right) = (shift, -shift);
    let lang = app.lang;
    let t = |text| freeink_core::tr(lang, text);
    ui.multiply_opacity(slide_alpha);
    Frame::NONE.outer_margin(slide).show(ui, |ui| {
        const GAP: f32 = 16.;
        let (entry, form) = (&mut app.cloud.entry, &mut app.cloud.form);
        let way = entry.way;
        submit |= text_field(ui, "user", &t("User name"), None, &mut entry.user).0;
        if way == Way::Recover {
            ui.add_space(GAP);
            submit |= text_field(ui, "code", &t("Recovery code"), None, &mut entry.code).0;
        }

        ui.add_space(GAP);
        let is_new = way != Way::SignIn;
        let label = if is_new {
            "New password (at least 10 characters)"
        } else {
            "Password"
        };
        let forgotten = (!is_new).then(|| t("I forgot my password"));
        let (label, forgot) = field_label(ui, &t(label), forgotten);
        let edit = TextEdit::singleline(&mut entry.password)
            .id(field_id("password"))
            .password(!form.show_password)
            .char_limit(256)
            .desired_width(f32::INFINITY);
        let password = field_with_room(ui, edit, 34).labelled_by(label);
        submit |= is_entered(ui, &password);
        // The text ends where the room for the button begins.
        let end = password.rect.right_center() + vec2(24., 0.);
        let end = Rect::from_center_size(end, vec2(34., 34.));
        let shown = form.show_password;
        let tip = t(if shown {
            "Hide password"
        } else {
            "Show password"
        });
        let mut end = ui.new_child(UiBuilder::new().max_rect(end));
        if icon_button(&mut end, true, tip, |p, c, s| eye_icon(p, c, s, shown)).clicked() {
            form.show_password = !shown;
        }
        if is_new {
            password_meter(ui, &entry.password, &t);
        }

        if way == Way::Create {
            ui.add_space(GAP);
            let label = t("Invitation, if you have one");
            let link = Some(t("Ask for an invitation"));
            let (entered, asked) = text_field(ui, "invite", &label, link, &mut entry.invite);
            submit |= entered;
            ask = asked;
        }

        ui.add_space(GAP);
        submit |= server_section(ui, &mut entry.server, &mut form.edit_server, &t);
        if forgot {
            entry.way = Way::Recover;
            app.cloud.error = None;
        }
    });
    if ask {
        app.ask_for_invitation();
    }
    submit
}

fn is_entered(ui: &Ui, field: &egui::Response) -> bool {
    field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))
}

/// The name of a field, and a link at the end of its line. Returns whether that was clicked.
fn field_label(ui: &mut Ui, text: &str, link: Option<String>) -> (Id, bool) {
    let mut clicked = false;
    let label = ui.horizontal(|ui| {
        ui.spacing_mut().interact_size.y = 18.;
        let label = ui.label(RichText::new(text).size(13.)).id;
        if let Some(link) = link {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                clicked = ui.link(RichText::new(link).size(13.)).clicked();
            });
        }
        label
    });
    ui.add_space(6.);
    (label.inner, clicked)
}

/// Returns whether Enter was pressed, and whether the link was clicked.
fn text_field(
    ui: &mut Ui,
    name: &str,
    label: &str,
    link: Option<String>,
    text: &mut String,
) -> (bool, bool) {
    let (label, clicked) = field_label(ui, label, link);
    let edit = TextEdit::singleline(text)
        .id(field_id(name))
        .char_limit(256)
        .desired_width(f32::INFINITY);
    let field = field(ui, edit).labelled_by(label);
    (is_entered(ui, &field), clicked)
}

/// Smoothly animated password length bar for account creation and recovery.
fn password_meter(ui: &mut Ui, password: &str, t: &impl Fn(&'static str) -> String) {
    let len = password.chars().count();
    let target = (len as f32 / 10.).clamp(0., 1.);
    let green = if ui.visuals().dark_mode {
        Color32::from_rgb(92, 206, 138)
    } else {
        Color32::from_rgb(30, 130, 72)
    };
    let time = ui.ctx().style().animation_time;
    let fill_ratio = ui
        .ctx()
        .animate_value_with_time(Id::new("cloud_pass_meter"), target, time);
    ui.add_space(8.);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 4.), egui::Sense::hover());
    let track = ui.visuals().faint_bg_color;
    ui.painter().rect_filled(rect, 2., track);
    if fill_ratio > 0.01 {
        let color = if len >= 10 {
            green
        } else {
            ui.visuals().hyperlink_color
        };
        let filled = Rect::from_min_size(rect.min, vec2(rect.width() * fill_ratio, rect.height()));
        ui.painter().rect_filled(filled, 2., color);
    }
    if len > 0 {
        let note = if len >= 10 {
            t("Password is long enough")
        } else {
            t("{count} of 10 characters").replace("{count}", &len.to_string())
        };
        let color = if len >= 10 { green } else { muted(ui) };
        ui.add_space(4.);
        ui.label(RichText::new(note).size(12.).color(color));
    }
}

/// Which server it is, and its field after a click on Change. Returns whether Enter was pressed.
fn server_section(
    ui: &mut Ui,
    server: &mut String,
    edit: &mut bool,
    t: &impl Fn(&'static str) -> String,
) -> bool {
    // Without an address nothing can be sent, so the field stays.
    let open = *edit || server.trim().is_empty();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.;
        ui.spacing_mut().interact_size.y = 18.;
        ui.label(RichText::new(t("Server")).size(13.).color(muted(ui)));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let toggle = t(if open { "Done" } else { "Change" });
            if ui.link(RichText::new(toggle).size(13.)).clicked() {
                *edit = !open;
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                let shown = server.trim().trim_start_matches("https://");
                ui.add(egui::Label::new(RichText::new(shown).size(13.)).truncate());
            });
        });
    });

    let time = ui.style().animation_time;
    let expand = ui
        .ctx()
        .animate_bool_with_time(field_id("server_open"), open, time);
    let mut submit = false;
    if expand > 0.02 {
        ui.add_space(12. * expand);
        ui.scope(|ui| {
            ui.multiply_opacity(expand);
            submit = text_field(ui, "server", &t("Server address"), None, server).0;
            ui.add_space(6.);
            let note = t("Your notes pass through a server. FreeInk’s server is free (invite only), or you can use a server run by someone you trust.");
            ui.label(RichText::new(note).size(12.).color(muted(ui)));
        });
    }
    submit
}

fn eye_icon(p: &Painter, c: Pos2, s: Stroke, shown: bool) {
    // Simple almond eye outline built from two gentle arcs.
    let top = [[-7., 0.], [-3.5, -3.5], [0., -4.5], [3.5, -3.5], [7., 0.]];
    let bottom = [[-7., 0.], [-3.5, 3.5], [0., 4.5], [3.5, 3.5], [7., 0.]];
    draw_lines(p, c, s, &[&top, &bottom]);
    p.circle_stroke(c, 2.2, s);
    if !shown {
        draw_lines(p, c, s, &[&[[-6., 5.5], [6., -5.5]]]);
    }
}

/// Soft-tinted error banner with a brief damped horizontal shake when a new error appears.
fn error_banner(ui: &mut Ui, error: &str) {
    let now = ui.ctx().input(|i| i.time);
    let id = Id::new("cloud_error_motion");
    let since = ui.ctx().data_mut(|d| {
        let mut state = d.get_temp::<ErrorMotion>(id).unwrap_or(ErrorMotion {
            text: String::new(),
            since: f64::NEG_INFINITY,
        });
        if state.text != error {
            state.text = error.into();
            state.since = now;
        }
        d.insert_temp(id, state.clone());
        state.since
    });
    let t = motion::progress(ui.ctx(), since);
    let shake = if t < 1. {
        (t * std::f32::consts::TAU * 2.5).sin() * 5. * (1. - t)
    } else {
        0.
    };
    let fg = ui.visuals().error_fg_color;
    let fill = Color32::from_rgba_unmultiplied(fg.r(), fg.g(), fg.b(), 24);
    let stroke = Stroke::new(
        1_f32,
        Color32::from_rgba_unmultiplied(fg.r(), fg.g(), fg.b(), 85),
    );
    let shift = shake.round().clamp(-12., 12.) as i8;
    ui.scope(|ui| {
        ui.multiply_opacity(t.min(1.));
        Frame::NONE
            .fill(fill)
            .stroke(stroke)
            .corner_radius(crate::ui::corner(ui.visuals(), 8.))
            .outer_margin(Margin {
                left: shift,
                right: -shift,
                top: 0,
                bottom: 0,
            })
            .inner_margin(Margin::symmetric(10, 7))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.add(egui::Label::new(RichText::new(error).size(12.5).color(fg)).wrap());
            });
    });
}
