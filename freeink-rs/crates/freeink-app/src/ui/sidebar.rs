use crate::state::{name_key, new_id, now_ms, plain, FreeInkApp, Naming, Order};
use crate::ui::folders::{drop_note, folder_icon, folder_row, move_menu, FolderAction};
use crate::ui::home::{sort_menu, star, SORT_ICON};
use crate::ui::icons::{self, Icon};
use crate::ui::tabs::title_of;
use crate::ui::{
    bar, bold, choices, draw_lines, field, hint, icon_button, muted, paper_preview, primary,
    HEAD_HEIGHT,
};
use egui::{vec2, Align, Color32, Layout, Margin, RichText};
use freeink_core::duplicate_page;

pub fn draw_sidebar(app: &mut FreeInkApp, ctx: &egui::Context) {
    app.thumbs.shown = 0..0; // until the list says which
    let ease = egui::emath::easing::cubic_out;
    let shown =
        ctx.animate_bool_with_easing(egui::Id::new("sidebar_shown"), app.sidebar_open, ease);
    if shown == 0. {
        return;
    }
    let fill = ctx.style().visuals.panel_fill;
    let id = egui::Id::new("freeink_sidebar");
    let mut panel = egui::SidePanel::left(id)
        .default_width(264.)
        .width_range(232.0..=(ctx.screen_rect().width() - 500.).clamp(232., 380.));
    let mut hidden = 0.;
    if shown < 1. {
        // It slides behind the left edge: another panel, so that this one keeps its width.
        let whole = egui::containers::panel::PanelState::load(ctx, id);
        let width = whole.map_or(264., |panel| panel.rect.width());
        hidden = width * (1. - shown);
        let moving = egui::SidePanel::left("sidebar_moving").resizable(false);
        panel = moving.exact_width(width - hidden);
    }
    let panel = panel.frame(egui::Frame::NONE.fill(fill));
    panel.show(ctx, |ui| {
        let mut place = ui.max_rect();
        place.min.x -= hidden;
        // The same id in both panels: the list stays where it was scrolled to.
        let inside = egui::UiBuilder::new()
            .max_rect(place)
            .layer_id(ui.layer_id());
        let mut inside = egui::Ui::new(ctx.clone(), id.with("inside"), inside);
        inside.set_clip_rect(ui.clip_rect().intersect(ui.max_rect()));
        contents(app, ctx, &mut inside);
        ui.expand_to_include_rect(ui.max_rect());
    });
}

fn contents(app: &mut FreeInkApp, ctx: &egui::Context, ui: &mut egui::Ui) {
    crate::ui::tour::mark(ui, "Notes", ui.max_rect());
    egui::TopBottomPanel::top("sidebar_head")
        .exact_height(HEAD_HEIGHT)
        .frame(bar(ctx))
        .show_separator_line(false)
        .show_inside(ui, |ui| {
            ui.horizontal_centered(|ui| {
                crate::ui::topbar::logo(app, ui);
                ui.label(RichText::new("FreeInk").font(bold(20.)));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    crate::ui::topbar::sidebar_button(app, ui);
                });
            });
        });
    egui::TopBottomPanel::bottom("sidebar_foot")
        .exact_height(50.)
        .frame(bar(ctx))
        .show_inside(ui, |ui| foot(app, ui));
    let body = egui::Frame::NONE.inner_margin(Margin {
        left: 16,
        right: 16,
        top: 4,
        bottom: 8,
    });
    egui::CentralPanel::default()
        .frame(body)
        .show_inside(ui, |ui| {
            if app.is_home() {
                return notes(app, ui);
            }
            let names = ["Notes", "Pages"].map(|name| app.t(name));
            let modes = [false, true].into_iter().zip(names);
            let wide = Layout::top_down_justified(Align::Min);
            ui.with_layout(wide, |ui| choices(ui, &mut app.sidebar_pages, modes));
            ui.add_space(4.);
            match app.sidebar_pages {
                true => crate::ui::pages::draw_pages(app, ui),
                false => notes(app, ui),
            }
        });
}

fn foot(app: &mut FreeInkApp, ui: &mut egui::Ui) {
    ui.horizontal_centered(|ui| {
        let help = ui.button(format!("?   {}", app.t("Help")));
        crate::ui::tour::mark(ui, "Help", help.rect);
        if help.clicked() {
            app.show_help = true;
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let dark = ui.visuals().dark_mode;
            let name = app.t(if dark { "Light mode" } else { "Dark mode" });
            let theme = icon_button(ui, true, name, |p, c, stroke| {
                if dark {
                    p.circle_stroke(c, 3.8, stroke);
                    for i in 0..8 {
                        let ray = egui::Vec2::angled(i as f32 * std::f32::consts::FRAC_PI_4);
                        p.line_segment([c + ray * 6.6, c + ray * 8.8], stroke);
                    }
                } else {
                    // A crescent: the outer edge of one circle, then back along another.
                    let arc = |x: f32, r: f32, from: f32, to: f32| {
                        (0..=16).map(move |i| {
                            let turn = from + (to - from) * i as f32 / 16.;
                            c + vec2(x, -x) + r * egui::Vec2::angled(turn)
                        })
                    };
                    let mut moon: Vec<_> = arc(0., 7.8, 0.15, 4.56).collect();
                    moon.extend(arc(3.4, 5.6, 3.55, 1.16));
                    p.add(egui::Shape::closed_line(moon, stroke));
                }
            });
            if theme.clicked() {
                app.dark = Some(!dark);
            }
            let trash = icon_button(ui, true, app.t("Trash"), |p, c, stroke| {
                icons::draw(p, c, Icon::Bin, stroke);
            });
            if trash.clicked() {
                app.open_trash();
            }
        });
    });
}

/// How many pages a note has, and whether it is a Word file.
pub fn size(app: &FreeInkApp, note: &freeink_core::Note, pages: usize) -> String {
    let size = match pages {
        0 => app.t("Damaged"),
        1 => format!("1 {}", app.t("page")),
        _ => format!("{pages} {}", app.t("pages")),
    };
    match note.word {
        Some(_) if pages > 0 => format!("Word · {size}"),
        _ => size,
    }
}

/// A line of the list.
enum Entry {
    /// With how many notes it has.
    Folder(usize, usize),
    /// Whether it is shown inside of its folder.
    Note(usize, bool),
}

/// First what is pinned, then the folders with their notes, then the other notes. A search looks through all notes.
fn entries(app: &FreeInkApp, search: &str) -> Vec<Entry> {
    let sorted = app.sorted(app.list_order);
    let notes = || sorted.iter().map(|&i| (i, &app.notes[i]));
    if !search.is_empty() {
        let found = notes().filter(|(_, note)| plain(&note.title).contains(search));
        return found.map(|(i, _)| Entry::Note(i, false)).collect();
    }
    let pinned = notes().filter(|(_, note)| app.is_pinned(note));
    let mut all: Vec<_> = pinned.map(|(i, _)| Entry::Note(i, false)).collect();
    let mut folders: Vec<_> = app.folders.iter().enumerate().collect();
    if app.list_order.by == Order::Name {
        folders.sort_by_cached_key(|(_, folder)| name_key(&folder.name));
        if app.list_order.reversed {
            folders.reverse();
        }
    }
    for (idx, folder) in folders {
        let inside = notes().filter(|(_, note)| note.folder.as_ref() == Some(&folder.name));
        all.push(Entry::Folder(idx, inside.clone().count()));
        if !folder.closed {
            let inside = inside.filter(|(_, note)| !app.is_pinned(note));
            all.extend(inside.map(|(i, _)| Entry::Note(i, true)));
        }
    }
    let others = notes().filter(|(_, note)| note.folder.is_none() && !app.is_pinned(note));
    all.extend(others.map(|(i, _)| Entry::Note(i, false)));
    all
}

/// The ••• button at the right end of a row.
pub fn row_menu(
    app: &FreeInkApp,
    ui: &mut egui::Ui,
    row: egui::Rect,
    contents: impl FnOnce(&mut egui::Ui),
) {
    let place = row.right_center() - vec2(18., 0.);
    let place = egui::Rect::from_center_size(place, vec2(32., 32.));
    let inside = egui::UiBuilder::new().max_rect(place);
    let inside = inside.layout(Layout::centered_and_justified(egui::Direction::TopDown));
    ui.scope_builder(inside, |ui| {
        ui.spacing_mut().button_padding.x = 4.;
        let button = egui::Button::new(RichText::new("•••").color(muted(ui)))
            .fill(Color32::TRANSPARENT)
            .stroke(egui::Stroke::NONE)
            .min_size(place.size());
        let menu = egui::menu::menu_custom_button(ui, button, contents);
        menu.response.on_hover_text(app.t("Options"));
    });
}

/// A finger scrolls a list, everything else drags what is in it. egui takes a pen for a finger.
pub fn drag_sense(app: &FreeInkApp, ui: &egui::Ui) -> egui::Sense {
    let now = ui.input(|i| i.time) * 1000.;
    match ui.input(|i| i.any_touches()) && app.palm.accepts_touch(now) {
        true => egui::Sense::click(),
        false => egui::Sense::click_and_drag(),
    }
}

fn notes(app: &mut FreeInkApp, ui: &mut egui::Ui) {
    let new = primary(format!("+   {}", app.t("New note")));
    if ui.add_sized([ui.available_width(), 40.], new).clicked() {
        app.ask_for_new_note();
    }
    let hint = hint(ui, app.t("Search notes…"));
    let search = field(
        ui,
        egui::TextEdit::singleline(&mut app.search_query)
            .hint_text(hint)
            .desired_width(f32::INFINITY),
    );
    if std::mem::take(&mut app.to_search) {
        search.request_focus();
    }
    let enter = search.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    search.on_hover_text(format!("{}+F", crate::ui::topbar::MOD));
    ui.add_space(8.);
    app.marked
        .retain(|id| app.notes.iter().any(|n| n.id.as_ref() == Some(id)));
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.marked.clear();
    }
    ui.horizontal(|ui| {
        let title = match app.marked.len() {
            0 => app.t("My notes"),
            n => app.tf("{n} selected", "n", n),
        };
        ui.label(RichText::new(title).font(bold(13.)).color(muted(ui)));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let new = icon_button(ui, true, app.t("New folder"), |p, c, stroke| {
                folder_icon(p, c, stroke.color);
                for way in [vec2(3., 0.), vec2(0., 3.)] {
                    p.line_segment([c + vec2(0., 2.) - way, c + vec2(0., 2.) + way], stroke);
                }
            });
            if new.clicked() {
                app.ask_for_name(Naming::NewFolder(vec![]), String::new());
            }
            let sort = icon_button(ui, true, app.t("Sort by"), |p, c, stroke| {
                draw_lines(p, c, stroke, &SORT_ICON);
            });
            let mut order = app.list_order;
            sort_menu(app, ui, &sort, &mut order);
            app.list_order = order;
            ui.label(
                RichText::new(app.notes.len().to_string())
                    .size(13.)
                    .color(muted(ui)),
            );
        });
    });
    app.find_folders();
    let query = app.search_query.trim();
    let q = if query.is_empty() {
        String::new()
    } else {
        plain(query)
    };
    let mut action = None;
    let mut folder_action = None;
    let mut mark = None;
    if enter && !q.is_empty() {
        // The first one that was found, and then all notes are in the list again.
        if let Some(Entry::Note(i, _)) = entries(app, &q).first() {
            action = Some(SidebarAction::Switch(*i));
        }
    }
    let sense = drag_sense(app, ui);
    let list = ui.available_rect_before_wrap();
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.;
            let mut places = Vec::new();
            let entries = entries(app, &q);
            if entries.is_empty() {
                ui.colored_label(muted(ui), app.t("No matching notes"));
            }
            for entry in entries {
                let (i, inside) = match entry {
                    Entry::Folder(idx, count) => {
                        let row = folder_row(app, ui, idx, count, &mut folder_action);
                        places.push((row, Some(app.folders[idx].name.as_str()), None));
                        continue;
                    }
                    Entry::Note(i, inside) => (i, inside),
                };
                let note = &app.notes[i];
                let selected = i == app.current_note_idx && !app.is_home();
                let pinned = app.is_pinned(note);
                let marked = note.id.as_ref().is_some_and(|id| app.marked.contains(id));
                let (count, paper) = note.summary();
                ui.push_id(&note.id, |ui| {
                    let (mut row, response) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 58.), sense);
                    let folder = note.folder.as_deref().filter(|_| inside);
                    if !pinned {
                        places.push((row, folder, note.id.as_deref()));
                    }
                    if inside {
                        row.min.x += 14.;
                    }
                    if let Some(id) = &note.id {
                        response.dnd_set_drag_payload(id.clone());
                    }
                    if response.gained_focus() {
                        response.scroll_to_me(None);
                    }
                    if !ui.is_rect_visible(row) {
                        return;
                    }
                    let title = title_of(app, note);
                    response.widget_info(|| {
                        egui::WidgetInfo::selected(
                            egui::WidgetType::SelectableLabel,
                            true,
                            selected || marked,
                            &title,
                        )
                    });
                    if selected || marked || response.hovered() {
                        ui.painter().rect_filled(
                            row,
                            crate::ui::corner(ui.visuals(), 9.),
                            if selected || marked {
                                ui.visuals().selection.bg_fill
                            } else {
                                ui.visuals().widgets.inactive.weak_bg_fill
                            },
                        );
                    }
                    let preview = egui::Rect::from_center_size(
                        row.left_center() + vec2(23., 0.),
                        vec2(25., 34.),
                    );
                    paper_preview(ui, preview, paper);
                    if marked {
                        let at = preview.right_bottom() - vec2(2., 4.);
                        let accent = ui.visuals().hyperlink_color;
                        ui.painter().circle_filled(at, 8., accent);
                        let tick = egui::Stroke::new(1.8_f32, ui.visuals().panel_fill);
                        let lines: &[&[[f32; 2]]] = &[&[[-3.5, 0.], [-1., 2.8], [3.5, -2.6]]];
                        draw_lines(ui.painter(), at, tick, lines);
                    }
                    let seen = pinned || ui.rect_contains_pointer(row);
                    let right = if seen { 62. } else { 36. };
                    let at = row.right_center() - vec2(48., 0.);
                    if star(app, ui, at, row, note) {
                        let id = note.id.clone().into_iter().collect();
                        folder_action = Some(FolderAction::Pin(id, !pinned));
                    }
                    let text_rect = egui::Rect::from_min_max(
                        row.min + vec2(48., 11.),
                        row.max - vec2(right, 6.),
                    );
                    let color = if selected {
                        ui.visuals().hyperlink_color
                    } else {
                        ui.visuals().text_color()
                    };
                    ui.scope_builder(egui::UiBuilder::new().max_rect(text_rect), |ui| {
                        ui.spacing_mut().item_spacing.y = 4.;
                        ui.add(
                            egui::Label::new(RichText::new(&title).color(color).font(bold(14.)))
                                .truncate()
                                .selectable(false)
                                .sense(egui::Sense::hover()),
                        );
                        let pages = size(app, note, count);
                        ui.add(
                            egui::Label::new(RichText::new(pages).size(12.).color(muted(ui)))
                                .selectable(false),
                        );
                    });
                    let mut actions = |ui: &mut egui::Ui| {
                        crate::ui::roomy_menu(ui);
                        let ids = note.id.as_ref().map(|id| app.marked_with(id));
                        let ids = ids.unwrap_or_default();
                        let single = ids.len() < 2;
                        if !single {
                            ui.label(app.tf("{n} notes selected", "n", ids.len()));
                        }
                        let pin = match pinned {
                            true => "Unpin",
                            false => "Pin to top",
                        };
                        if ui.button(app.t(pin)).clicked() {
                            folder_action = Some(FolderAction::Pin(ids.clone(), !pinned));
                            ui.close_menu();
                        }
                        for (name, act) in [
                            ("Rename", SidebarAction::Rename(i)),
                            ("Duplicate", SidebarAction::Duplicate(i)),
                            ("Export", SidebarAction::Export(i)),
                            ("Share…", SidebarAction::Share(i)),
                        ] {
                            if single && ui.button(app.t(name)).clicked() {
                                action = Some(act);
                                ui.close_menu();
                            }
                        }
                        move_menu(app, ui, &ids, &mut folder_action);
                        let history = single && app.cloud.is_on();
                        if history && ui.button(app.t("Earlier versions…")).clicked() {
                            action = Some(SidebarAction::History(i));
                            ui.close_menu();
                        }
                        ui.separator();
                        let delete = app.t("Move to trash");
                        if ui.button(delete).clicked() {
                            folder_action = Some(FolderAction::Delete(ids));
                            ui.close_menu();
                        }
                    };
                    response.context_menu(&mut actions);
                    row_menu(app, ui, row, actions);
                    let clicked = response
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text(&title)
                        .clicked();
                    if clicked && ui.input(|i| i.modifiers.command) {
                        mark = note.id.clone();
                    } else if clicked {
                        action = Some(SidebarAction::Switch(i));
                    }
                });
            }
            if q.is_empty() {
                drop_note(app, ui, list, &places, &mut folder_action);
            }
        });
    if let Some(id) = mark {
        if !app.marked.remove(&id) {
            app.marked.insert(id);
        }
    }
    match folder_action {
        Some(FolderAction::Toggle(idx)) => app.folders[idx].closed ^= true,
        Some(FolderAction::Name(naming, name)) => app.ask_for_name(naming, name),
        Some(FolderAction::Remove(name, with_notes)) => app.remove_folder(&name, with_notes),
        Some(FolderAction::Pin(notes, pin)) => app.pin_notes(&notes, pin),
        Some(FolderAction::Delete(notes)) => app.delete_notes(&notes),
        Some(FolderAction::NewNote(folder)) => {
            app.ask_for_new_note();
            app.new_note_modal.folder = Some(folder);
        }
        Some(FolderAction::Move(notes, folder)) => app.move_to_folder(&notes, folder.as_deref()),
        Some(FolderAction::Place(notes, other, behind)) => app.place_notes(&notes, &other, behind),
        None => {}
    }
    if let Some(act) = action {
        match act {
            SidebarAction::Switch(i) => {
                app.marked.clear();
                if app.switch_note(i) && enter {
                    app.search_query.clear();
                }
            }
            SidebarAction::Export(i) => {
                if app.switch_note(i) {
                    app.open_export_modal();
                }
            }
            SidebarAction::Duplicate(i) => {
                if !app.leave_word() {
                    return;
                }
                app.commit_text_edit();
                let mut clone = match app.complete_note(i) {
                    Ok(note) => note,
                    Err(e) => return app.show_toast(e.to_string(), None, None),
                };
                clone.id = Some(new_id());
                clone.title = format!("{} ({})", clone.title, app.t("copy"));
                clone.created = now_ms();
                clone.modified = now_ms();
                clone.pages = clone
                    .pages
                    .iter()
                    .map(|p| duplicate_page(p, new_id))
                    .collect();
                app.add_note(clone);
                app.show_toast(app.t("Note duplicated"), None, None);
            }
            SidebarAction::Rename(i) => {
                if let Some(id) = app.notes[i].id.clone() {
                    app.ask_for_name(Naming::Note(id), app.notes[i].title.clone());
                }
            }
            SidebarAction::Share(i) => app.open_share(i),
            SidebarAction::History(i) => app.open_history(i),
        }
    }
}

enum SidebarAction {
    Switch(usize),
    Export(usize),
    Share(usize),
    Duplicate(usize),
    Rename(usize),
    History(usize),
}

#[cfg(test)]
mod tests {
    #[test]
    fn no_button_covers_another() {
        use crate::{state::FreeInkApp, updater::UpdateStage};
        for lang in [freeink_core::Language::En, freeink_core::Language::Vi] {
            for size in [
                egui::vec2(1420., 920.),
                egui::vec2(760., 440.),
                egui::vec2(745., 440.),
            ] {
                let mut app = crate::state::tests::app();
                app.lang = lang;
                let ctx = egui::Context::default();
                crate::ui::configure(&ctx, &app.resources);
                let frame = |app: &mut FreeInkApp, size| {
                    let input = egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                        ..Default::default()
                    };
                    let mut output = ctx.run(input, |ctx| app.frame(ctx));
                    let window = output.viewport_output.remove(&egui::ViewportId::ROOT);
                    window.unwrap().repaint_delay.is_zero()
                };
                frame(&mut app, size);
                app.sidebar_open = true;
                // The window without room leaves the sidebar as narrow as it can be dragged.
                for _ in 0..15 {
                    frame(&mut app, egui::vec2(600., 440.));
                }
                // The button for updates is there from the first look to the end.
                app.updater.shown = true;
                let offer = crate::updater::UpdateOffer {
                    version: "9.9.9".into(),
                    asset_name: String::new(),
                    download_url: String::new(),
                    size: 12_000_000,
                    digest: String::new(),
                };
                let half = UpdateStage::Downloading {
                    offer: offer.clone(),
                    percent: 50,
                };
                let ready = UpdateStage::ReadyToInstall {
                    offer,
                    new: Default::default(),
                };
                let failed = UpdateStage::Error("x".into());
                for stage in [
                    UpdateStage::Checking,
                    half,
                    ready,
                    UpdateStage::InStore,
                    failed,
                    UpdateStage::Idle,
                ] {
                    app.updater.stage = stage;
                    let moving = (0..30).map(|_| frame(&mut app, size)).last().unwrap();
                    // Nothing draws the window again and again when all is in its place.
                    let checking = matches!(app.updater.stage, UpdateStage::Checking);
                    assert_eq!(moving, checking, "{:?}", app.updater.stage);
                    let update = egui::Id::new("update_button");
                    let shown = ctx
                        .read_response(update)
                        .is_some_and(|b| b.rect.width() >= 34.);
                    let idle = matches!(app.updater.stage, UpdateStage::Idle);
                    assert_eq!(shown, !idle, "{:?}", app.updater.stage);
                    let layer = egui::LayerId::background();
                    let buttons: Vec<_> = ctx.viewport(|v| {
                        let widgets = v.prev_pass.widgets.get_layer(layer);
                        let small = widgets.filter(|w| {
                            (w.sense.senses_click() || w.id == update) && w.rect.height() < 50.
                        });
                        small.map(|w| w.rect).collect()
                    });
                    assert!(buttons.len() > 20);
                    for (i, a) in buttons.iter().enumerate() {
                        for b in &buttons[i + 1..] {
                            let both = a.intersect(*b);
                            let apart = both.width() < 1. || both.height() < 1.;
                            let inside = a.contains_rect(*b) || b.contains_rect(*a);
                            assert!(apart || inside, "{lang:?} {size:?}: {a} and {b}");
                        }
                    }
                }
            }
        }
    }
}
