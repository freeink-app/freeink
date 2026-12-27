//! The sign-in, sign-up and account recovery window for FreeInk Cloud.

use crate::cloud::{Way, PUBLIC_SERVER};
use crate::state::FreeInkApp;
use crate::ui::help::open_page;
use crate::ui::{
    bold, choices, draw_lines, field, hint, icon_button, motion, muted, primary, secondary, BLUE,
};
use egui::{
    pos2, vec2, Align, Align2, Color32, CornerRadius, Frame, Id, Layout, Margin, Painter, Pos2,
    Rect, RichText, ScrollArea, Stroke, TextEdit, Ui,
};

const MODAL_ID: &str = "FreeInk Cloud";
const LEFT_WIDTH: f32 = 244.;
const RIGHT_WIDTH: f32 = 396.;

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
    let screen = ctx.screen_rect();
    let wide = screen.width() >= 680.;
    let compact = screen.height() < 520.;
    let total_width = if wide {
        LEFT_WIDTH + RIGHT_WIDTH
    } else {
        (screen.width() - 48.).clamp(320., 420.)
    };

    let mut done = false;
    let place = egui::Modal::default_area(id).anchor(Align2::CENTER_CENTER, [0., below]);
    let frame = Frame::window(&ctx.style()).inner_margin(0);
    let backdrop = Color32::from_black_alpha((78. * appear).round() as u8);
    let response = egui::Modal::new(id)
        .area(place)
        .backdrop_color(backdrop)
        .frame(frame)
        .show(ctx, |ui| {
            ui.set_width(total_width);
            ui.multiply_opacity(appear);
            if wide {
                done = split_layout(app, ui, screen.height(), compact, appear);
            } else {
                done = stacked_layout(app, ui, screen.height(), compact, appear);
            }
        });

    let close = done || (response.should_close() && !app.cloud.is_asking());
    if close {
        clear_temp_state(ctx);
    }
    close
}

fn clear_temp_state(ctx: &egui::Context) {
    ctx.data_mut(|d| {
        d.remove_temp::<bool>(Id::new("cloud_show_password"));
        d.remove_temp::<bool>(Id::new("cloud_server_open"));
        d.remove_temp::<WayMotion>(Id::new("cloud_way_motion"));
        d.remove_temp::<ErrorMotion>(Id::new("cloud_error_motion"));
    });
}

fn split_layout(
    app: &mut FreeInkApp,
    ui: &mut Ui,
    screen_h: f32,
    compact: bool,
    appear: f32,
) -> bool {
    let mut done = false;
    let bg_idx = ui.painter().add(egui::Shape::Noop);
    let line_idx = ui.painter().add(egui::Shape::Noop);
    let full = ui
        .horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.;
            ui.vertical(|ui| {
                ui.set_width(LEFT_WIDTH);
                brand_panel(app, ui, compact, appear);
            });
            ui.vertical(|ui| {
                ui.set_width(RIGHT_WIDTH);
                done = form_panel(app, ui, screen_h, compact, false);
            });
        })
        .response
        .rect;

    let left_rect = Rect::from_min_max(full.min, pos2(full.left() + LEFT_WIDTH, full.bottom()));
    paint_brand_backdrop(ui, left_rect, bg_idx, line_idx);
    done
}

fn stacked_layout(
    app: &mut FreeInkApp,
    ui: &mut Ui,
    screen_h: f32,
    compact: bool,
    appear: f32,
) -> bool {
    let mut done = false;
    let pad = if compact { 16 } else { 22 };
    Frame::NONE
        .inner_margin(Margin::symmetric(24, pad))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                cloud_emblem(ui, 36., appear);
                ui.add_space(6.);
                ui.vertical(|ui| {
                    ui.label(RichText::new("FreeInk Cloud").font(bold(19.)));
                    ui.label(
                        RichText::new(app.t(
                            "Have the same notes on all your computers. FreeInk encrypts them before they leave this one, so nobody else can read them.",
                        ))
                        .size(12.)
                        .color(muted(ui)),
                    );
                });
            });
            ui.add_space(if compact { 8. } else { 14. });
            done = form_panel(app, ui, screen_h - 110., compact, true);
        });
    done
}

fn paint_brand_backdrop(
    ui: &Ui,
    rect: Rect,
    bg_idx: egui::layers::ShapeIdx,
    line_idx: egui::layers::ShapeIdx,
) {
    let dark = ui.visuals().dark_mode;
    let fill = if dark {
        Color32::from_rgb(25, 32, 46)
    } else {
        Color32::from_rgb(241, 246, 255)
    };
    let radius = CornerRadius {
        nw: 14,
        sw: 14,
        ne: 0,
        se: 0,
    };
    let rule = if dark {
        Color32::from_rgba_unmultiplied(137, 185, 255, 11)
    } else {
        Color32::from_rgba_unmultiplied(38, 101, 211, 14)
    };
    let mut shapes = vec![egui::Shape::rect_filled(rect, radius, fill)];
    // Subtle notebook rules echo FreeInk's paper identity without visual noise.
    let mut y = rect.top() + 28.;
    while y < rect.bottom() - 16. {
        shapes.push(egui::Shape::line_segment(
            [pos2(rect.left() + 14., y), pos2(rect.right() - 14., y)],
            Stroke::new(1_f32, rule),
        ));
        y += 24.;
    }
    ui.painter().set(bg_idx, egui::Shape::Vec(shapes));
    let edge = ui.visuals().window_stroke;
    ui.painter().set(
        line_idx,
        egui::Shape::line_segment([rect.right_top(), rect.right_bottom()], edge),
    );
}

fn brand_panel(app: &mut FreeInkApp, ui: &mut Ui, compact: bool, appear: f32) {
    let pad_y = if compact { 16 } else { 24 };
    Frame::NONE
        .inner_margin(Margin::symmetric(22, pad_y))
        .show(ui, |ui| {
            cloud_emblem(ui, if compact { 42. } else { 48. }, appear);
            ui.add_space(if compact { 10. } else { 14. });
            ui.label(RichText::new("FreeInk Cloud").font(bold(20.)));
            ui.add_space(if compact { 6. } else { 8. });
            ui.label(
                RichText::new(app.t(
                    "Have the same notes on all your computers. FreeInk encrypts them before they leave this one, so nobody else can read them.",
                ))
                .size(13.),
            );
            ui.add_space(if compact { 6. } else { 10. });
            ui.label(
                RichText::new(app.t(
                    "The notes go through a server. The one of FreeInk is free, and you need an invitation. You can also use the one of somebody you know.",
                ))
                .size(12.5)
                .color(muted(ui)),
            );
            ui.add_space(if compact { 10. } else { 16. });
            if ui
                .link(RichText::new(app.t("Ask for an invitation")).font(bold(13.)))
                .clicked()
            {
                app.ask_for_invitation();
            }
            ui.add_space(4.);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 12.;
                if ui
                    .link(RichText::new(app.t("How this works")).size(12.5))
                    .clicked()
                {
                    open_page(app, "guide.html", "#cloud");
                }
                if ui
                    .link(RichText::new(app.t("Privacy")).size(12.5))
                    .clicked()
                {
                    open_page(app, "privacy.html", "#cloud");
                }
            });
        });
}

/// Drawn rounded blue badge with a vector cloud and nib stroke.
fn cloud_emblem(ui: &mut Ui, size: f32, appear: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), egui::Sense::hover());
    let lift = (1. - appear) * 4.;
    let rect = rect.translate(vec2(0., lift));
    let p = ui.painter();
    let r = size * 0.28;
    p.rect_filled(rect, r, BLUE);
    p.rect_stroke(
        rect.shrink(0.5),
        r,
        Stroke::new(1_f32, Color32::from_white_alpha(48)),
        egui::StrokeKind::Inside,
    );
    let c = rect.center();
    let s = size / 48.;
    // Crisp cloud silhouette built from three puffs and a flat rounded base.
    p.circle_filled(c + vec2(-8. * s, 2. * s), 6.5 * s, Color32::WHITE);
    p.circle_filled(c + vec2(-1. * s, -3. * s), 8.2 * s, Color32::WHITE);
    p.circle_filled(c + vec2(8. * s, 1.5 * s), 6.8 * s, Color32::WHITE);
    let base = Rect::from_min_max(c + vec2(-8. * s, 0.5 * s), c + vec2(8. * s, 8.5 * s));
    p.rect_filled(base, 2. * s, Color32::WHITE);
    // Small blue check/ink stroke inside the cloud.
    let mark: [&[[f32; 2]]; 1] = [&[[-3.8 * s, 2.2 * s], [-0.8 * s, 5. * s], [4.5 * s, -0.6 * s]]];
    draw_lines(p, c, Stroke::new(2.1 * s, BLUE), &mark);
}

fn form_panel(
    app: &mut FreeInkApp,
    ui: &mut Ui,
    screen_h: f32,
    compact: bool,
    embedded: bool,
) -> bool {
    let mut done = false;
    let margin = if embedded {
        Margin::ZERO
    } else {
        Margin::symmetric(24, if compact { 16 } else { 22 })
    };
    Frame::NONE.inner_margin(margin).show(ui, |ui| {
        let enabled = !app.cloud.is_asking();
        mode_header(app, ui, enabled);
        ui.add_space(if compact { 8. } else { 12. });

        let (slide_dx, slide_alpha) = way_transition(ui.ctx(), app.cloud.entry.way);
        let error_h = if app.cloud.error.is_some() { 56. } else { 0. };
        let header_extra = if app.cloud.entry.way == Way::Recover {
            48.
        } else {
            0.
        };
        let chrome = if compact { 224. } else { 232. } + header_extra;
        let scroll_max = (screen_h - chrome - error_h).max(96.);
        let mut submit = false;

        ScrollArea::vertical()
            .id_salt("cloud_auth_scroll")
            .max_height(scroll_max)
            .show(ui, |ui| {
                ui.add_enabled_ui(enabled, |ui| {
                    submit = form_fields(app, ui, slide_dx, slide_alpha, compact);
                });
            });

        if let Some(error) = app.cloud.error.clone() {
            ui.add_space(if compact { 6. } else { 8. });
            error_banner(ui, &error);
        }

        ui.add_space(if compact { 10. } else { 14. });
        let (cta_text, ready) = cta_state(app);
        let cta = primary(app.t(cta_text)).min_size(vec2(ui.available_width(), 38.));
        if (ui.add_enabled(ready, cta).clicked() || (submit && ready)) && ready {
            app.enter_cloud();
        }

        ui.add_space(if compact { 8. } else { 10. });
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                done = ui.add(secondary(app.t("Close"))).clicked();
                if app.cloud.is_asking() {
                    ui.spinner();
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new(app.t(
                                "All notes of this computer go to the cloud, and those of your other devices come here.",
                            ))
                            .size(11.5)
                            .color(muted(ui)),
                        )
                        .wrap(),
                    );
                });
            });
        });
    });
    done
}

fn mode_header(app: &mut FreeInkApp, ui: &mut Ui, enabled: bool) {
    let way = app.cloud.entry.way;
    if way == Way::Recover {
        ui.add_enabled_ui(enabled, |ui| {
            let back_text = app.t("Back to sign in");
            if back_link(ui, &back_text) {
                app.cloud.entry.way = Way::SignIn;
                app.cloud.error = None;
            }
        });
        ui.add_space(4.);
        ui.label(RichText::new(app.t("Recover your account")).font(bold(16.)));
        ui.label(
            RichText::new(app.t("Use your recovery code and choose a new password."))
                .size(12.5)
                .color(muted(ui)),
        );
        return;
    }

    let (sign_in, create) = (app.t("Sign in"), app.t("New account"));
    let mut tab = way;
    ui.add_enabled_ui(enabled, |ui| {
        ui.with_layout(Layout::top_down_justified(Align::LEFT), |ui| {
            choices(
                ui,
                &mut tab,
                [(Way::SignIn, sign_in), (Way::Create, create)],
            );
        });
    });
    if tab != way {
        app.cloud.entry.way = tab;
        app.cloud.error = None;
    }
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

fn form_fields(
    app: &mut FreeInkApp,
    ui: &mut Ui,
    slide_dx: f32,
    slide_alpha: f32,
    compact: bool,
) -> bool {
    let texts = [
        "Address of the server",
        "User name",
        "Password",
        "New password, at least 10 letters",
        "Invitation, if you have one",
        "Recovery code",
        "I forgot my password",
        "Show password",
        "Hide password",
        "Server",
        "Change",
        "Done",
        "Password is long enough",
    ];
    let [server_lbl, user_lbl, pass_lbl, new_pass_lbl, invite_lbl, code_lbl, forgotten_lbl, show_lbl, hide_lbl, server_short, change_lbl, done_lbl, strong_lbl] =
        texts.map(|t| app.t(t));

    let lang = app.lang;
    let pass_count_text = |len: usize| {
        freeink_core::tr(lang, "{count} of 10 letters").replace("{count}", &len.to_string())
    };
    let mut submit = false;
    let gap = if compact { 6. } else { 10. };

    ui.scope(|ui| {
        ui.multiply_opacity(slide_alpha);
        let shift = slide_dx.round().clamp(-24., 24.) as i8;
        Frame::NONE
            .outer_margin(Margin {
                left: shift,
                right: -shift,
                top: 0,
                bottom: 0,
            })
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let entry = &mut app.cloud.entry;

                // 1. User name
                submit |= text_field(ui, user_lbl, &mut entry.user, "", false);

                // 2. Recovery code (Recover mode only)
                if entry.way == Way::Recover {
                    ui.add_space(gap);
                    submit |= text_field(ui, code_lbl, &mut entry.code, "", false);
                }

                // 3. Password (with visibility toggle + forgot link or strength bar)
                ui.add_space(gap);
                let label_text = match entry.way {
                    Way::SignIn => pass_lbl,
                    _ => new_pass_lbl,
                };
                let mut forgot_clicked = false;
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&label_text).size(13.));
                    if entry.way == Way::SignIn {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.link(RichText::new(forgotten_lbl).size(12.5)).clicked() {
                                forgot_clicked = true;
                            }
                        });
                    }
                });
                let show_id = Id::new("cloud_show_password");
                let mut show = ui
                    .ctx()
                    .data(|d| d.get_temp::<bool>(show_id).unwrap_or(false));
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.;
                    let input_w = (ui.available_width() - 40.).max(100.);
                    let edit = TextEdit::singleline(&mut entry.password)
                        .password(!show)
                        .char_limit(256)
                        .desired_width(input_w);
                    let resp = field(ui, edit);
                    if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        submit = true;
                    }
                    let tip = if show { hide_lbl } else { show_lbl };
                    if icon_button(ui, true, tip, |p, c, s| eye_icon(p, c, s, show)).clicked() {
                        show = !show;
                        ui.ctx().data_mut(|d| d.insert_temp(show_id, show));
                    }
                });
                if matches!(entry.way, Way::Create | Way::Recover) {
                    password_meter(ui, &entry.password, &strong_lbl, &pass_count_text);
                }

                // 4. Invitation (Create mode only)
                if entry.way == Way::Create {
                    ui.add_space(gap);
                    submit |= text_field(ui, invite_lbl, &mut entry.invite, "", false);
                }

                // 5. Server selector (compact by default when using PUBLIC_SERVER)
                ui.add_space(gap);
                submit |= server_section(
                    ui,
                    &mut entry.server,
                    &server_short,
                    &server_lbl,
                    &change_lbl,
                    &done_lbl,
                );

                if forgot_clicked {
                    entry.way = Way::Recover;
                    app.cloud.error = None;
                }
            });
    });
    submit
}

fn text_field(ui: &mut Ui, label: String, text: &mut String, example: &str, secret: bool) -> bool {
    let lbl = ui.label(RichText::new(label).size(13.));
    let edit = TextEdit::singleline(text)
        .hint_text(hint(ui, example.into()))
        .password(secret)
        .char_limit(256)
        .desired_width(f32::INFINITY);
    let resp = field(ui, edit).labelled_by(lbl.id);
    resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))
}

/// Smoothly animated password length bar for account creation and recovery.
fn password_meter(
    ui: &mut Ui,
    password: &str,
    strong_lbl: &str,
    count_text: &impl Fn(usize) -> String,
) {
    let len = password.chars().count();
    let target = (len as f32 / 10.).clamp(0., 1.);
    let time = ui.ctx().style().animation_time;
    let fill_ratio = ui
        .ctx()
        .animate_value_with_time(Id::new("cloud_pass_meter"), target, time);
    ui.add_space(4.);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 4.), egui::Sense::hover());
    let track = ui.visuals().faint_bg_color;
    ui.painter().rect_filled(rect, 2., track);
    if fill_ratio > 0.01 {
        let color = if len >= 10 {
            if ui.visuals().dark_mode {
                Color32::from_rgb(92, 206, 138)
            } else {
                Color32::from_rgb(38, 153, 86)
            }
        } else {
            ui.visuals().hyperlink_color
        };
        let filled = Rect::from_min_size(rect.min, vec2(rect.width() * fill_ratio, rect.height()));
        ui.painter().rect_filled(filled, 2., color);
    }
    if len > 0 {
        let note = if len >= 10 {
            strong_lbl.to_string()
        } else {
            count_text(len)
        };
        let color = if len >= 10 {
            if ui.visuals().dark_mode {
                Color32::from_rgb(92, 206, 138)
            } else {
                Color32::from_rgb(30, 130, 72)
            }
        } else {
            muted(ui)
        };
        ui.label(RichText::new(note).size(11.5).color(color));
    }
}

fn server_section(
    ui: &mut Ui,
    server: &mut String,
    server_short: &str,
    server_lbl: &str,
    change_lbl: &str,
    done_lbl: &str,
) -> bool {
    let open_id = Id::new("cloud_server_open");
    let is_custom = server.trim() != PUBLIC_SERVER;
    let mut open = ui
        .ctx()
        .data(|d| d.get_temp::<bool>(open_id).unwrap_or(is_custom));

    let mut submit = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.;
        ui.label(RichText::new(server_short).size(12.5).color(muted(ui)));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let toggle = if open { done_lbl } else { change_lbl };
            if ui.link(RichText::new(toggle).size(12.5)).clicked() {
                open = !open;
                ui.ctx().data_mut(|d| d.insert_temp(open_id, open));
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                let shown = server.trim().trim_start_matches("https://");
                ui.add(
                    egui::Label::new(
                        RichText::new(shown)
                            .size(12.5)
                            .color(ui.visuals().text_color()),
                    )
                    .truncate(),
                );
            });
        });
    });

    let time = ui.ctx().style().animation_time;
    let expand = ui
        .ctx()
        .animate_bool_with_time(open_id.with("anim"), open, time);
    if expand > 0.02 {
        ui.add_space(4. * expand);
        ui.scope(|ui| {
            ui.multiply_opacity(expand);
            submit = text_field(ui, server_lbl.into(), server, "notes.example.org", false);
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
            .corner_radius(8)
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

fn cta_state(app: &FreeInkApp) -> (&'static str, bool) {
    let entry = &app.cloud.entry;
    let (text, ready) = match entry.way {
        Way::SignIn => ("Sign in", true),
        Way::Create => ("Create account", super::is_long(&entry.password)),
        Way::Recover => (
            "Sign in",
            super::is_long(&entry.password) && !entry.code.is_empty(),
        ),
    };
    let typed = ![&entry.server, &entry.user, &entry.password].contains(&&String::new());
    (text, ready && typed && !app.cloud.is_asking())
}
