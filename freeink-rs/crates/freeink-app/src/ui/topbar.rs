use crate::state::{doc_stem, FreeInkApp};
use crate::ui::icons::{self, entry, Icon};
use crate::ui::ribbon::compact_tools;
use crate::ui::settings::Group;
use crate::ui::tour::mark;
use crate::ui::update::{update_button, update_entry};
use crate::ui::{
    bar, divider, icon_button, menu_arrow, menu_title, muted, primary, right_menu, HEAD_HEIGHT,
};
use egui::{vec2, Button, Color32, RichText};
use freeink_core::tr_message;

pub const MOD: &str = if cfg!(target_os = "macos") {
    "Cmd"
} else {
    "Ctrl"
};

pub fn logo(app: &mut FreeInkApp, ui: &mut egui::Ui) {
    let logo = app.logo.get_or_insert_with(|| {
        let img = image::load_from_memory(include_bytes!("../../../../../assets/app.png"))
            .expect("bundled FreeInk logo")
            .thumbnail(96, 96)
            .to_rgba8();
        ui.ctx().load_texture(
            "logo",
            egui::ColorImage::from_rgba_unmultiplied([img.width() as _, img.height() as _], &img),
            Default::default(),
        )
    });
    ui.image((logo.id(), vec2(32., 32.)));
}

pub fn sidebar_button(app: &mut FreeInkApp, ui: &mut egui::Ui) -> egui::Rect {
    let button = icon_button(ui, true, app.t("My notes"), |p, c, stroke| {
        let icon = egui::Rect::from_center_size(c, vec2(18., 16.));
        p.rect_stroke(icon, 3., stroke, egui::StrokeKind::Middle);
        p.vline(icon.left() + 6., icon.y_range(), stroke);
    });
    if button.clicked() {
        app.sidebar_open = !app.sidebar_open;
    }
    button.rect
}

pub fn draw_topbar(app: &mut FreeInkApp, ctx: &egui::Context) {
    egui::TopBottomPanel::top("freeink_topbar")
        .exact_height(HEAD_HEIGHT)
        .frame(bar(ctx))
        .show(ctx, |ui| {
            let wide = ui.available_width() >= 780.;
            // The buttons first: the title gets what is left.
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // In a narrow window the tools are worth more than what can be in the menu.
                let logo = if app.sidebar_open { 0. } else { 110. };
                let full = if app.full_screen.is_some() { 45. } else { 0. };
                let tight = app.is_compact() && ui.available_width() - logo - full < 920.;
                options_menu(app, ui, tight);
                if app.full_screen.is_some() {
                    full_screen_button(app, ui);
                }
                if !app.is_home() && !tight {
                    let export = ui.add_enabled(app.word.is_none(), primary(app.t("Export")));
                    mark(ui, "Export", export.rect);
                    if export.on_hover_text(format!("{MOD}+E")).clicked() {
                        app.open_export_modal();
                    }
                }
                if !tight {
                    let import = ui.button(app.t("Import"));
                    mark(ui, "Import", import.rect);
                    if import.on_hover_text(format!("{MOD}+O")).clicked() {
                        app.open_file_dialog();
                    }
                }
                if !app.is_home() {
                    if !tight {
                        save_menu(app, ui);
                    }
                    divider(ui);
                    redo_button(app, ui);
                    undo_button(app, ui);
                }
                // What the title and what is before it need.
                let title = if app.sidebar_open { 180. } else { 290. };
                if app.is_compact() {
                    divider(ui);
                    let room = ui.available_width() - logo;
                    let (name, short) = match tight {
                        true => (0., 0.),
                        false => (title_width(app, ui, 17.).min(220.) + 90., 180.),
                    };
                    compact_tools(app, ui, room - name, room - short);
                }
                update_button(app, ui, ui.available_width() - title);
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    title_and_status(app, ui, wide);
                });
            });
        });
}

fn title_and_status(app: &mut FreeInkApp, ui: &mut egui::Ui, wide: bool) {
    if !app.sidebar_open {
        logo(app, ui);
        let button = sidebar_button(app, ui);
        mark(ui, "Notes", button);
        if app.is_home() {
            return;
        }
        divider(ui);
    }
    if app.is_home() {
        return;
    }
    // Without room for a name it is only in the sidebar beside it.
    let room = ui.available_width() - if wide { 90. } else { 24. };
    if room >= 88. {
        title(app, ui, room, 17.);
    }
    status(app, ui, wide);
}

pub fn title_width(app: &FreeInkApp, ui: &egui::Ui, size: f32) -> f32 {
    let text = app.library_note().title.clone();
    let font = crate::ui::bold(size);
    let text = ui.painter().layout_no_wrap(text, font, Color32::WHITE);
    (text.size().x.max(88.) + 4.).min(360.)
}

/// The name of the note, to change it right there. Letters of this `size`.
pub fn title(app: &mut FreeInkApp, ui: &mut egui::Ui, room: f32, size: f32) {
    let title_width = title_width(app, ui, size).min(room);
    let mut title = app.library_note().title.clone();
    let title_resp = ui
        .add(
            egui::TextEdit::singleline(&mut title)
                .char_limit(freeink_core::LIMITS.title)
                .hint_text(app.t("Untitled note"))
                .frame(false)
                .margin(vec2(0., 4.))
                .font(crate::ui::bold(size))
                .desired_width(title_width),
        )
        .on_hover_text(app.t("Rename"));
    if title_resp.hovered() || title_resp.has_focus() {
        ui.painter().hline(
            title_resp.rect.x_range(),
            title_resp.rect.bottom(),
            ui.visuals().selection.stroke,
        );
    }
    if title_resp.changed() {
        // A pasted text may have more than one line.
        app.notes[app.current_note_idx].title = title.lines().collect::<Vec<_>>().join(" ");
        app.touch_current();
        app.export_modal.filename = doc_stem(&app.library_note().title);
    }
    if title_resp.lost_focus() {
        app.save_pending();
    }
}

/// Whether the note is saved, with a color and with more about it.
pub fn saving(app: &FreeInkApp, ui: &egui::Ui) -> (&'static str, Color32, String) {
    let file = app.current_link().map(|l| (&l.path, l.dirty));
    let soon = app.saves_itself() && app.save_due.is_some();
    let (status, color) = if app.save_error.is_some() || app.store.is_err() {
        ("Save failed", ui.visuals().error_fg_color)
    } else if file.is_some_and(|(_, dirty)| dirty && !soon) {
        ("Unsaved", ui.visuals().warn_fg_color)
    } else if soon || !app.unsaved.is_empty() {
        ("Saving…", muted(ui))
    } else {
        ("Saved", crate::ui::saved(ui))
    };
    let tip = app
        .save_error
        .as_ref()
        .or(app.store.as_ref().err())
        .map(|e| tr_message(app.lang, e))
        .or_else(|| file.map(|(path, _)| path.display().to_string()))
        .unwrap_or_else(|| {
            app.t(match app.cloud.is_up_to_date() {
                true => "Saved on this device and in the cloud",
                false => "Saved on this device",
            })
        });
    (status, color, tip)
}

fn status(app: &mut FreeInkApp, ui: &mut egui::Ui, wide: bool) {
    let (status, color, tip) = saving(app, ui);
    let label = if wide || status != "Saved" {
        format!("   {}", app.t(status))
    } else {
        "  ".into()
    };
    let clickable = matches!(status, "Unsaved" | "Save failed");
    let sense = if clickable {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let indicator = ui
        .add(
            egui::Label::new(RichText::new(label).size(13.).color(color))
                .sense(sense)
                .truncate(),
        )
        .on_hover_text(tip);
    ui.painter()
        .circle_filled(indicator.rect.left_center() + vec2(3., 0.), 3.5, color);
    if clickable && indicator.clicked() {
        app.smart_save();
    }
}

pub fn options_menu(app: &mut FreeInkApp, ui: &mut egui::Ui, tight: bool) {
    let options = icon_button(ui, true, app.t("Options"), |p, c, stroke| {
        for x in [-6., 0., 6.] {
            p.circle_filled(c + vec2(x, 0.), 1.8, stroke.color);
        }
    });
    if !app.sidebar_open {
        mark(ui, "Help", options.rect);
    }
    right_menu(ui, &options, |ui| {
        ui.set_width(272.);
        if app.is_simple() {
            ui.horizontal(|ui| {
                ui.add_space(10.);
                ui.label(app.t("Zoom"));
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.add_space(ui.available_width() - 180.);
                    crate::ui::page_bar::zoom_buttons(app, ui);
                });
            });
            ui.separator();
        }
        if app.word.is_none() && !app.is_home() {
            page_actions(app, ui);
        }
        let mut open = None;
        if tight {
            let keys = format!("{MOD}+O");
            if entry(ui, true, Icon::Import, app.t("Import"), &keys).clicked() {
                open = Some(FreeInkApp::open_file_dialog as fn(&mut _));
            }
            let (works, keys) = (app.word.is_none() && !app.is_home(), format!("{MOD}+E"));
            if entry(ui, works, Icon::Export, app.t("Export"), &keys).clicked() {
                open = Some(FreeInkApp::open_export_modal);
            }
            ui.separator();
        }
        if app.library_path().is_some() {
            if !app.is_home() && entry(ui, true, Icon::Globe, app.t("Share…"), "").clicked() {
                open = Some(|app| app.open_share(app.current_note_idx));
            }
            if entry(ui, true, Icon::Import, app.t("Open a shared link…"), "").clicked() {
                open = Some(FreeInkApp::ask_for_link);
            }
            ui.separator();
        }
        let (full, name) = match app.full_screen {
            Some(_) => (Icon::LeaveFullScreen, "Leave full screen"),
            None => (Icon::FullScreen, "Full screen"),
        };
        if entry(ui, true, full, app.t(name), "F11").clicked() {
            app.toggle_full_screen(ui.ctx());
            ui.memory_mut(|m| m.close_popup());
        }
        let keys = format!("{MOD}+,");
        if entry(ui, true, Icon::Sliders, app.t("Settings…"), &keys).clicked() {
            open = Some(|app| app.settings = Some(Group::General));
        }
        if app.library_path().is_some()
            && entry(ui, true, Icon::Cloud, "FreeInk Cloud…", "").clicked()
        {
            open = Some(FreeInkApp::open_cloud_dialog);
        }
        if entry(ui, true, Icon::Help, app.t("Help"), "F1").clicked() {
            open = Some(|app| app.show_help = true);
        }
        if let Some(open) = open {
            open(app);
            ui.memory_mut(|m| m.close_popup());
        }
        update_entry(app, ui);
    });
}

fn page_actions(app: &mut FreeInkApp, ui: &mut egui::Ui) {
    let mut action = None;
    if entry(ui, true, Icon::Copy, app.t("Duplicate page"), "").clicked() {
        action = Some(FreeInkApp::duplicate_page as fn(&mut _, usize));
    }
    if entry(ui, true, Icon::Sheet, app.t("Clear page"), "").clicked() {
        action = Some(|app: &mut FreeInkApp, _| app.clear_page());
    }
    let several = app.current_note().pages.len() > 1;
    if entry(ui, several, Icon::Bin, app.t("Delete page"), "").clicked() {
        action = Some(FreeInkApp::delete_page);
    }
    if let Some(action) = action {
        action(app, app.current_page_idx);
        ui.memory_mut(|m| m.close_popup());
    }
    ui.separator();
}

fn save_menu(app: &mut FreeInkApp, ui: &mut egui::Ui) {
    let button = ui.button(menu_title(app.t("Save")));
    menu_arrow(ui, &button);
    mark(ui, "Save", button.rect);
    save_entries(app, ui, &button);
}

pub fn save_entries(app: &mut FreeInkApp, ui: &mut egui::Ui, button: &egui::Response) {
    right_menu(ui, button, |ui| {
        ui.set_width(290.);
        let entry = |ui: &mut egui::Ui, text: String, keys: &str| {
            let keys = if keys.is_empty() {
                String::new()
            } else {
                format!("{MOD}+{keys}")
            };
            let keys = RichText::new(keys).color(muted(ui));
            ui.add(Button::new(text).shortcut_text(keys)).clicked()
        };
        let link_name = app
            .current_link()
            .and_then(|l| l.path.file_name())
            .and_then(|s| s.to_str())
            .map(String::from);
        let primary_label = match &link_name {
            Some(name) => format!("{} · {name}", app.t("Save")),
            None => app.t("Save now"),
        };
        if entry(ui, primary_label, "S") {
            app.smart_save();
            ui.memory_mut(|m| m.close_popup());
        }
        let is_word = app.word.is_some();
        let copy_label = if link_name.is_some() && !is_word {
            app.t("Save a copy as…")
        } else {
            app.t("Save to .freeink file…")
        };
        if entry(ui, copy_label, "Shift+S") {
            let is_linked = link_name.is_some();
            app.save_as_freeink(!is_linked);
            ui.memory_mut(|m| m.close_popup());
        }
        if is_word && entry(ui, app.t("Save as another Word file…"), "") {
            app.save_as_word();
            ui.memory_mut(|m| m.close_popup());
        }
        if let Some(link) = app.current_link().cloned() {
            if entry(ui, app.t("Show in folder"), "") {
                let _ = opener::reveal(&link.path);
                ui.memory_mut(|m| m.close_popup());
            }
            if entry(ui, app.t("Stop saving to this file"), "") {
                if let Some(id) = app.current_note().id.clone() {
                    app.linked_files.remove(&id);
                    app.persist_current_note();
                }
                app.show_toast(
                    app.t("That file will not change any more. The note stays in FreeInk"),
                    None,
                    None,
                );
                ui.memory_mut(|m| m.close_popup());
            }
        }
        ui.separator();
        if entry(ui, app.t("Open .freeink file…"), "O") {
            app.open_file_dialog();
            ui.memory_mut(|m| m.close_popup());
        }
        if entry(ui, app.t("Back up all notes…"), "") {
            app.backup_all_notes();
            ui.memory_mut(|m| m.close_popup());
        }
        if app.library_path().is_some() && entry(ui, app.t("Automatic backup…"), "") {
            app.open_backup_dialog();
            ui.memory_mut(|m| m.close_popup());
        }
        ui.separator();
        if entry(ui, app.t("Print…"), "P") {
            ui.memory_mut(|m| m.close_popup());
            app.print(ui.ctx());
        }
    });
}

pub fn undo_button(app: &mut FreeInkApp, ui: &mut egui::Ui) {
    if history_button(ui, app.can_undo(), app.t("Undo"), 1.) {
        app.undo();
    }
}

pub fn redo_button(app: &mut FreeInkApp, ui: &mut egui::Ui) {
    if history_button(ui, app.can_redo(), app.t("Redo"), -1.) {
        app.redo();
    }
}

/// Four corners: they point outwards, or inwards to leave it.
pub fn full_screen_button(app: &mut FreeInkApp, ui: &mut egui::Ui) {
    let (name, icon) = match app.full_screen {
        Some(_) => ("Leave full screen", Icon::LeaveFullScreen),
        None => ("Full screen", Icon::FullScreen),
    };
    let name = format!("{}   F11", app.t(name));
    let button = icon_button(ui, true, name, |p, c, stroke| {
        icons::draw(p, c, icon, stroke)
    });
    if button.clicked() {
        app.toggle_full_screen(ui.ctx());
    }
}

/// An arrow that turns back to the left (1) or to the right (-1).
fn history_button(ui: &mut egui::Ui, enabled: bool, name: String, sign: f32) -> bool {
    icon_button(ui, enabled, name, |p, c, stroke| {
        let at = |[x, y]: [f32; 2]| c + vec2(sign * x, y);
        let head = [[-3., -9.], [-8., -4.], [-3., 1.]];
        let tail = [
            [-8., -4.],
            [2., -4.],
            [6., -3.],
            [8., 0.],
            [8., 4.],
            [6., 7.],
            [3., 8.],
            [-3., 8.],
        ];
        p.add(egui::Shape::line(head.map(at).to_vec(), stroke));
        p.add(egui::Shape::line(tail.map(at).to_vec(), stroke));
    })
    .clicked()
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_tools_fit_beside_the_title_at_every_width() {
        for (lang, sidebar, full) in [
            (freeink_core::Language::En, true, false),
            (freeink_core::Language::Vi, true, false),
            (freeink_core::Language::Vi, false, true),
        ] {
            let mut app = crate::state::tests::app();
            (app.lang, app.tools_hidden) = (lang, true);
            app.notes[0].title = "A long name for a note about mathematics".into();
            let ctx = egui::Context::default();
            crate::ui::configure(&ctx, &app.resources);
            if full {
                app.toggle_full_screen(&ctx);
            }
            for width in (760..1800).step_by(20) {
                let size = egui::vec2(width as f32, 600.);
                let id = egui::Id::new(("tour", "Colors"));
                ctx.data_mut(|d| d.remove::<egui::Rect>(id));
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                    ..Default::default()
                };
                let _ = ctx.run(input, |ctx| {
                    app.sidebar_open = sidebar;
                    app.draw_workspace(ctx);
                });
                let ink = ctx.data(|d| d.get_temp::<egui::Rect>(id));
                let bar = egui::containers::panel::PanelState::load(&ctx, "freeink_topbar".into());
                let bar = bar.unwrap().rect;
                assert!(
                    ink.is_some_and(|ink| bar.contains_rect(ink)),
                    "{width} {lang:?}"
                );
            }
        }
    }

    use crate::state::tests::app;
    use egui::{pos2, vec2, Event, PointerButton, Pos2, RawInput, Rect};

    #[test]
    fn a_pasted_title_stays_on_one_line_and_is_not_endless() {
        let mut app = app();
        let ctx = egui::Context::default();
        crate::ui::configure(&ctx, &app.resources);
        let title = pos2(300., 30.);
        let button = |pressed| Event::PointerButton {
            pos: title,
            button: PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        let paste = Event::Paste("\r\nmore words".repeat(100));
        for event in [
            Event::PointerMoved(title),
            button(true),
            button(false),
            paste,
        ] {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1420., 920.))),
                events: vec![event],
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| app.draw_workspace(ctx));
        }
        let title = &app.library_note().title;
        assert!(title.contains(" more words more"), "{title}");
        assert!(title.chars().count() <= freeink_core::LIMITS.title);
    }
}
