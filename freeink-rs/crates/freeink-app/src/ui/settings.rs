//! The window with all settings: a list of groups on the left, and what is in one on the right.

use crate::canvas::Cursor;
use crate::graphics;
use crate::shortcuts::{pressed_letter, Letters, SHORTCUTS};
use crate::state::{ActiveTool, ButtonAction, Command, FreeInkApp};
use crate::ui::icons::{self, Icon};
use crate::ui::{bold, choices, modals::dialog, motion, muted, secondary, update};
use egui::{vec2, Align, Color32, FontId, Layout, RichText, Sense, Stroke, Ui};
use freeink_core::{tr, Language};
use freeink_ink::SmoothingLevel;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Group {
    General,
    View,
    Writing,
    Buttons,
    Notes,
}

const GROUPS: [(Group, Icon, &str); 5] = [
    (Group::General, Icon::Sliders, "General"),
    (Group::View, Icon::Screen, "Screen"),
    (Group::Writing, Icon::Pencil, "Pen and writing"),
    (Group::Buttons, Icon::Mouse, "Keys and buttons"),
    (Group::Notes, Icon::Cloud, "Backup and cloud"),
];

const HEIGHT: f32 = 410.;

pub fn draw_settings(app: &mut FreeInkApp, ctx: &egui::Context) {
    let Some(mut group) = app.settings else {
        return;
    };
    let screen = ctx.screen_rect().size();
    let height = (screen.y - 215.).clamp(120., HEIGHT);
    let mut done = false;
    let close = dialog(ctx, app.t("Settings"), (screen.x - 90.).min(700.), |ui| {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 22.;
            ui.allocate_ui(vec2(192., height), |ui| groups(app, ui, &mut group));
            ui.vertical(|ui| {
                ui.set_min_height(height);
                let list = egui::ScrollArea::vertical().id_salt(group as u8);
                list.max_height(height).show(ui, |ui| match group {
                    Group::General => general(app, ui),
                    Group::View => view(app, ui),
                    Group::Writing => writing(app, ui),
                    Group::Buttons => buttons(app, ui),
                    Group::Notes => notes(app, ui),
                });
            });
        });
        // In a row, or it would keep the height that it had in a larger window.
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                done = ui.add(secondary(app.t("Close"))).clicked();
            });
        });
    });
    if close || done || group != Group::Buttons {
        app.new_letter = None;
    }
    // One of the entries may have closed it, to open a window of its own.
    if app.settings.is_some() {
        app.settings = (!close && !done).then_some(group);
    }
}

fn groups(app: &FreeInkApp, ui: &mut Ui, current: &mut Group) {
    ui.with_layout(Layout::top_down_justified(Align::LEFT), |ui| {
        ui.spacing_mut().item_spacing.y = 2.;
        ui.visuals_mut().widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
        let below = ui.painter().add(egui::Shape::Noop);
        let start = ui.max_rect();
        for (group, icon, name) in GROUPS {
            let chosen = *current == group;
            let name = app.t(name);
            let (font, color) = match chosen {
                true => (bold(14.), ui.visuals().hyperlink_color),
                false => (FontId::proportional(14.), muted(ui)),
            };
            let text = RichText::new(&name).font(font);
            let button = icons::row(ui, true, (icon, color), text, "");
            button.widget_info(|| {
                let kind = egui::WidgetType::SelectableLabel;
                egui::WidgetInfo::selected(kind, true, chosen, &name)
            });
            if chosen {
                motion::slide_mark(ui, ui.id().with("group"), below, start, button.rect);
            }
            if button.clicked() {
                *current = group;
            }
        }
    });
}

/// A name with what it means, and below or beside it what can be chosen.
pub(super) fn heading(ui: &mut Ui, icon: Icon, name: String, about: Option<String>) {
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 9.;
        let (place, _) = ui.allocate_exact_size(vec2(16., 18.), Sense::hover());
        let line = Stroke::new(icons::THIN, muted(ui));
        icons::draw(ui.painter(), place.center(), icon, line);
        ui.vertical(|ui| {
            ui.label(RichText::new(name).font(bold(14.)));
            if let Some(about) = about {
                ui.add_space(-4.);
                ui.label(RichText::new(about).size(12.5).color(muted(ui)));
            }
        });
    });
}

/// A thin line between two entries, and none above the first one.
pub(super) fn gap(ui: &mut Ui) {
    if ui.min_rect().height() > 0. {
        ui.add_space(13.);
        let line = ui.visuals().widgets.noninteractive.bg_stroke;
        let y = ui.cursor().top();
        ui.painter().hline(ui.max_rect().x_range(), y, line);
        ui.add_space(14.);
    }
}

/// A name on the left, and something to click on the right.
pub(super) fn row(
    ui: &mut Ui,
    icon: Icon,
    name: String,
    about: String,
    control: impl FnOnce(&mut Ui),
) {
    gap(ui);
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.set_width(ui.available_width() - 100.);
            heading(ui, icon, name, Some(about));
        });
        ui.with_layout(Layout::right_to_left(Align::Center), control);
    });
}

fn switch(ui: &mut Ui, on: &mut bool, name: &str) {
    let (rect, response) = ui.allocate_exact_size(vec2(40., 24.), Sense::click());
    if response.clicked() {
        *on = !*on;
    }
    response
        .widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, *on, name));
    let way = ui.ctx().animate_bool_responsive(response.id, *on);
    let off = ui.visuals().widgets.hovered.weak_bg_fill;
    let track = off.lerp_to_gamma(crate::ui::BLUE, way);
    let p = ui.painter();
    p.rect(
        rect,
        12.,
        track,
        ui.visuals().window_stroke,
        egui::StrokeKind::Inside,
    );
    let x = egui::lerp(rect.left() + 12.0..=rect.right() - 12., way);
    p.circle_filled(egui::pos2(x, rect.center().y), 8.5, Color32::WHITE);
    response.on_hover_cursor(egui::CursorIcon::PointingHand);
}

fn general(app: &mut FreeInkApp, ui: &mut Ui) {
    heading(ui, Icon::Globe, app.t("Language"), None);
    let languages = [
        (Language::Vi, "Tiếng Việt".into()),
        (Language::En, "English".into()),
    ];
    choices(ui, &mut app.lang, languages);
    gap(ui);
    heading(ui, Icon::Theme, app.t("Theme"), None);
    let themes = [
        (None, app.t("System")),
        (Some(false), app.t("Light")),
        (Some(true), app.t("Dark")),
    ];
    choices(ui, &mut app.dark, themes);
    gap(ui);
    heading(ui, Icon::Info, app.t("About FreeInk"), None);
    ui.horizontal(|ui| update::update_entry(app, ui));
}

fn view(app: &mut FreeInkApp, ui: &mut Ui) {
    heading(
        ui,
        Icon::Toolbar,
        app.t("Layout"),
        Some(app.t("Compact puts the tools beside the note title. Simple has one small row, and all the rest is your page.")),
    );
    let was = (app.tools_hidden && !app.simple, app.simple);
    let mut now = was;
    let kinds = [
        ((false, false), app.t("Full")),
        ((true, false), app.t("Compact")),
        ((false, true), app.t("Simple")),
    ];
    choices(ui, &mut now, kinds);
    if now != was {
        (app.tools_hidden, app.simple) = now;
        // The sidebar is there or not as at the start, because the simple layout has none.
        app.laid_out &= was.1 == now.1;
    }
    // The simple layout has all of its tools in one row.
    if !app.simple {
        let name = app.t("Quick tools button");
        let about = app.t("Keep pens and colors within reach. Drag anywhere on screen.");
        row(ui, Icon::Dots, name.clone(), about, |ui| {
            switch(ui, &mut app.float.shown, &name);
        });
    }
    let keys = match cfg!(target_os = "macos") {
        true => "F11, Ctrl+Cmd+F",
        false => "F11",
    };
    let about = app.tf("Hide menus and focus on your page ({keys})", "keys", keys);
    row(ui, Icon::FullScreen, app.t("Full screen"), about, |ui| {
        let mut on = app.full_screen.is_some();
        switch(ui, &mut on, &app.t("Full screen"));
        if on != app.full_screen.is_some() {
            app.toggle_full_screen(ui.ctx());
        }
    });
    let name = app.t("Show advanced info");
    let about = app.t("Show performance stats to include when reporting lag");
    row(ui, Icon::Speed, name.clone(), about, |ui| {
        switch(ui, &mut app.show_hud, &name);
    });
    // Only Windows can draw without a card.
    let library = app.library_path().filter(|_| cfg!(windows));
    if let Some(dir) = library.as_deref().and_then(|file| file.parent()) {
        let name = app.t("Hardware acceleration");
        let about = app.t("The graphics card draws the window. Turn this off if FreeInk flickers or looks wrong. Restart FreeInk to apply.");
        row(ui, Icon::Screen, name.clone(), about, |ui| {
            let was = graphics::uses_card(dir);
            let mut on = was;
            switch(ui, &mut on, &name);
            if on != was && graphics::use_card(dir, on).is_err() {
                app.show_toast(app.t("Save failed"), None, None);
            }
        });
    }
}

fn writing(app: &mut FreeInkApp, ui: &mut Ui) {
    heading(ui, Icon::Wave, app.t("Ink smoothing"), None);
    let levels = [
        (SmoothingLevel::Off, app.t("Off")),
        (SmoothingLevel::Natural, app.t("Natural")),
        (SmoothingLevel::Smooth, app.t("Smooth")),
    ];
    choices(ui, &mut app.smoothing, levels);
    let name = app.t("Pen pressure");
    let about = app.t("When off, every stroke has the same width");
    row(ui, Icon::Pressure, name.clone(), about, |ui| {
        switch(ui, &mut app.pressure, &name);
    });
    gap(ui);
    heading(ui, Icon::Target, app.t("Cursor on page"), None);
    // Two rows: in a small window, wide letters have no room for one.
    for kinds in [
        [(Cursor::Tool, "Match tool"), (Cursor::Dot, "Dot")],
        [(Cursor::Cross, "Cross"), (Cursor::Arrow, "Arrow")],
    ] {
        let kinds = kinds.map(|(kind, name)| (kind, app.t(name)));
        choices(ui, &mut app.cursor, kinds);
    }
}

fn buttons(app: &mut FreeInkApp, ui: &mut Ui) {
    heading(ui, Icon::Mouse, app.t("While holding a mouse button"), None);
    action(ui, app.lang, "Right button", &mut app.right_button);
    action(
        ui,
        app.lang,
        "Middle button (wheel)",
        &mut app.middle_button,
    );
    gap(ui);
    let about = "Many pens do this with a button. The tool stays until you double-click again. Hold the second click to have it only until you let go.";
    heading(
        ui,
        Icon::Pencil,
        app.t("Double-click on the page"),
        Some(app.t(about)),
    );
    action(ui, app.lang, "Double-click", &mut app.double_click);
    gap(ui);
    // A Mac needs no other way.
    if cfg!(windows) {
        let about =
            "With Direct, the page follows your fingers. If it causes trouble, choose Compatible.";
        let name = app.t("Scrolling with a touchpad");
        heading(ui, Icon::Mouse, name, Some(app.t(about)));
        let ways = [(true, app.t("Direct")), (false, app.t("Compatible"))];
        choices(ui, &mut app.direct_touchpad, ways);
        gap(ui);
    }
    letters(app, ui);
}

/// The letter of each tool. A click on one waits for the next that is pressed.
fn letters(app: &mut FreeInkApp, ui: &mut Ui) {
    let about = "Click a letter, then press another one. If a tool already has it, the two swap.";
    let name = app.t("Letters for tools");
    heading(ui, Icon::Sliders, name, Some(app.t(about)));
    if let Some(shortcut) = app.new_letter {
        if let Some(letter) = ui.input(pressed_letter) {
            app.letters.set(shortcut, letter);
            app.new_letter = None;
        } else if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            app.new_letter = None;
        }
    }
    for (shortcut, name) in SHORTCUTS {
        ui.horizontal(|ui| {
            ui.label(app.t(name));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let waits = app.new_letter == Some(shortcut);
                let text = match waits {
                    true => app.t("Press a letter…"),
                    false => app.letters.get(shortcut).into(),
                };
                let button = egui::Button::new(text).selected(waits);
                if ui.add(button.min_size(vec2(44., 0.))).clicked() {
                    app.new_letter = (!waits).then_some(shortcut);
                }
            });
        });
    }
    let own = app.letters != Letters::default();
    if own && ui.button(app.t("Use the original letters")).clicked() {
        app.letters = Letters::default();
    }
}

/// What a button does, to choose from a list.
fn action(ui: &mut Ui, lang: Language, name: &str, chosen: &mut ButtonAction) {
    use ActiveTool::{Hand, Lasso, ObjectEraser, PixelEraser, SquareLasso};
    let tools = [PixelEraser, ObjectEraser, Lasso, SquareLasso, Hand].map(ButtonAction::Tool);
    let commands = [Command::Undo, Command::Redo, Command::Nothing].map(ButtonAction::Command);
    ui.horizontal(|ui| {
        ui.label(tr(lang, name));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            egui::ComboBox::from_id_salt(name)
                .width(170.)
                .height(330.)
                .selected_text(tr(lang, chosen.name()))
                .show_ui(ui, |ui| {
                    for kind in tools.into_iter().chain(commands) {
                        ui.selectable_value(chosen, kind, tr(lang, kind.name()));
                    }
                });
        });
    });
}

fn notes(app: &mut FreeInkApp, ui: &mut Ui) {
    if app.library_path().is_none() {
        ui.label(app.t("Save failed"));
        return;
    }
    let about = app.t("Keep your notes up to date across all your computers");
    let mut open = None;
    row(ui, Icon::Cloud, "FreeInk Cloud".into(), about, |ui| {
        if ui.button(app.t("Open…")).clicked() {
            open = Some(FreeInkApp::open_cloud_dialog as fn(&mut _));
        }
    });
    let about = app.t("Daily backup of all notes, optionally to a USB drive or cloud folder");
    row(ui, Icon::Disk, app.t("Automatic backup"), about, |ui| {
        if ui.button(app.t("Open…")).clicked() {
            open = Some(FreeInkApp::open_backup_dialog);
        }
    });
    if let Some(open) = open {
        app.settings = None;
        open(app);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_letter_is_changed_with_a_click_and_a_key() {
        use crate::shortcuts::Shortcut;
        let mut app = crate::state::tests::app();
        let ctx = egui::Context::default();
        crate::ui::configure(&ctx, &app.resources);
        app.settings = Some(Group::Buttons);
        let press = |app: &mut FreeInkApp, key| {
            let event = egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Default::default(),
            };
            let input = egui::RawInput {
                events: vec![event],
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| app.frame(ctx));
        };
        press(&mut app, egui::Key::X);
        assert_eq!(app.letters, Letters::default(), "nothing was clicked");
        let tool = app.tool;
        app.new_letter = Some(Shortcut::Eraser);
        press(&mut app, egui::Key::Num3);
        press(&mut app, egui::Key::V);
        let now = [Shortcut::Eraser, Shortcut::Pan].map(|s| app.letters.get(s));
        assert_eq!((now, app.new_letter, app.tool), (['V', 'E'], None, tool));
        // Escape only ends the waiting, then closes the window.
        app.new_letter = Some(Shortcut::Pen);
        press(&mut app, egui::Key::Escape);
        assert!(app.new_letter.is_none() && app.settings.is_some());
        press(&mut app, egui::Key::Escape);
        assert!(app.settings.is_none() && app.letters.get(Shortcut::Pen) == 'P');
    }

    #[test]
    fn settings_fit_a_small_window_in_both_languages() {
        for lang in [Language::En, Language::Vi] {
            let mut app = crate::state::tests::app();
            app.lang = lang;
            let ctx = egui::Context::default();
            crate::ui::configure(&ctx, &app.resources);
            for (group, _, name) in GROUPS {
                app.settings = Some(group);
                // From a larger window to a small one.
                for size in [vec2(1420., 920.), vec2(600., 440.)] {
                    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
                    let input = egui::RawInput {
                        screen_rect: Some(screen),
                        ..Default::default()
                    };
                    for _ in 0..15 {
                        let _ = ctx.run(input.clone(), |ctx| app.frame(ctx));
                    }
                    let id = egui::Id::new(app.t("Settings"));
                    let window = egui::AreaState::load(&ctx, id).unwrap().rect();
                    assert!(screen.contains_rect(window), "{name} {window:?}");
                }
                assert_eq!((app.settings, app.is_dialog_open()), (Some(group), true));
                assert_eq!(tr(lang, name) == name, lang == Language::En, "{name}");
            }
        }
    }
}
