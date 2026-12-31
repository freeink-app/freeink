//! The folders in the sidebar: their rows and menus, and notes that are dragged into them.

use crate::state::{FreeInkApp, Naming, Order};
use crate::ui::{bold, chevron, muted, roomy_menu, tabs::title_of};
use egui::{vec2, Color32, Id, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Ui};

/// What was chosen in the menu of a folder, or by dragging.
pub enum FolderAction {
    Toggle(usize),
    /// Asks for a name.
    Name(Naming, String),
    /// Whether its notes go to the trash.
    Remove(String, bool),
    /// Notes are pinned to the top, or not any more.
    Pin(Vec<String>, bool),
    /// Notes go to the trash.
    Delete(Vec<String>),
    NewNote(String),
    /// Notes, and where they go.
    Move(Vec<String>, Option<String>),
    /// Notes go before another one, or behind it.
    Place(Vec<String>, String, bool),
}

/// The outline of a folder in a box of 18 x 14.
pub fn folder_icon(p: &egui::Painter, center: Pos2, color: Color32) {
    let corners = [(0, 14), (0, 0), (7, 0), (9, 3), (18, 3), (18, 14)];
    let place = |(x, y): (i32, i32)| center + vec2(x as f32 - 9., y as f32 - 7.);
    let line = corners.map(place).to_vec();
    p.add(egui::Shape::closed_line(line, Stroke::new(1.6_f32, color)));
}

/// The row of a folder with `count` notes. Returns where it is.
pub fn folder_row(
    app: &FreeInkApp,
    ui: &mut Ui,
    idx: usize,
    count: usize,
    action: &mut Option<FolderAction>,
) -> Rect {
    let folder = &app.folders[idx];
    let size = vec2(ui.available_width(), 40.);
    let (row, response) = ui.allocate_exact_size(size, Sense::click());
    if !ui.is_rect_visible(row) {
        return row;
    }
    response.widget_info(|| {
        let kind = egui::WidgetType::CollapsingHeader;
        egui::WidgetInfo::selected(kind, true, !folder.closed, &folder.name)
    });
    if response.hovered() {
        let fill = ui.visuals().widgets.inactive.weak_bg_fill;
        ui.painter()
            .rect_filled(row, crate::ui::corner(ui.visuals(), 9.), fill);
    }
    let arrow = row.left_center() + vec2(11., 0.);
    if folder.closed {
        let points = [[-1.5, -3.5], [2., 0.], [-1.5, 3.5]];
        let points = points.map(|[x, y]| arrow + vec2(x, y)).to_vec();
        let line = Stroke::new(1.5_f32, muted(ui));
        ui.painter().add(egui::Shape::line(points, line));
    } else {
        chevron(ui.painter(), arrow, muted(ui));
    }
    folder_icon(ui.painter(), row.left_center() + vec2(32., 0.), muted(ui));
    let place = Rect::from_min_max(row.min + vec2(50., 0.), row.max - vec2(70., 0.));
    let inside = egui::UiBuilder::new().max_rect(place);
    let inside = inside.layout(egui::Layout::right_to_left(egui::Align::Center));
    ui.scope_builder(inside, |ui| {
        let count = RichText::new(count.to_string()).size(12.).color(muted(ui));
        ui.add(egui::Label::new(count).selectable(false));
        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
            let name = RichText::new(&folder.name).font(bold(14.));
            ui.add(egui::Label::new(name).truncate().selectable(false));
        });
    });
    let place = Rect::from_center_size(row.right_center() - vec2(52., 0.), vec2(34., 34.));
    ui.scope_builder(egui::UiBuilder::new().max_rect(place), |ui| {
        let name = app.t("New note in this folder");
        let line = Stroke::new(1.7_f32, muted(ui));
        let new = crate::ui::icon_button(ui, true, name, |p, c, _| {
            for way in [vec2(5., 0.), vec2(0., 5.)] {
                p.line_segment([c - way, c + way], line);
            }
        });
        if new.clicked() {
            *action = Some(FolderAction::NewNote(folder.name.clone()));
        }
    });
    let mut menu = |ui: &mut Ui| {
        roomy_menu(ui);
        if ui.button(app.t("Rename")).clicked() {
            let naming = Naming::Folder(folder.name.clone());
            *action = Some(FolderAction::Name(naming, folder.name.clone()));
            ui.close_menu();
        }
        for (with_notes, name) in [
            (false, "Delete folder (keep notes)"),
            (true, "Delete folder and its notes"),
        ] {
            if (count > 0 || !with_notes) && ui.button(app.t(name)).clicked() {
                *action = Some(FolderAction::Remove(folder.name.clone(), with_notes));
                ui.close_menu();
            }
        }
    };
    response.context_menu(&mut menu);
    crate::ui::sidebar::row_menu(app, ui, row, menu);
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    if response.on_hover_text(&folder.name).clicked() {
        *action = Some(FolderAction::Toggle(idx));
    }
    row
}

/// The entry of the menu of a note, or of all that are marked.
pub fn move_menu(app: &FreeInkApp, ui: &mut Ui, ids: &[String], action: &mut Option<FolderAction>) {
    let notes = (app.notes.iter()).filter(|n| n.id.as_ref().is_some_and(|id| ids.contains(id)));
    let folders: Vec<_> = notes.map(|note| note.folder.as_ref()).collect();
    ui.menu_button(app.t("Move to folder"), |ui| {
        roomy_menu(ui);
        let mut to = |ui: &mut Ui, folder: Option<String>| {
            *action = Some(FolderAction::Move(ids.to_vec(), folder));
            ui.close_menu();
        };
        let list = egui::ScrollArea::vertical().max_height(260.);
        list.show(ui, |ui| {
            for folder in &app.folders {
                let here = folders.iter().all(|name| *name == Some(&folder.name));
                if ui.selectable_label(here, &folder.name).clicked() && !here {
                    to(ui, Some(folder.name.clone()));
                }
            }
        });
        let inside = folders.iter().any(Option::is_some);
        if inside && ui.button(app.t("Remove from folder")).clicked() {
            to(ui, None);
        }
        if ui.button(app.t("New folder…")).clicked() {
            let naming = Naming::NewFolder(ids.to_vec());
            *action = Some(FolderAction::Name(naming, String::new()));
            ui.close_menu();
        }
    });
}

/// Shows where the dragged notes would go, and moves them there when they are let go. `rows` are the
/// places in the list with their folders and notes. Anywhere else in `list` is outside of all folders.
pub fn drop_note(
    app: &FreeInkApp,
    ui: &mut Ui,
    list: Rect,
    rows: &[(Rect, Option<&str>, Option<&str>)],
    action: &mut Option<FolderAction>,
) {
    /// This close to the top or the bottom the list scrolls.
    const EDGE: f32 = 36.;
    let Some(id) = egui::DragAndDrop::payload::<String>(ui.ctx()) else {
        return;
    };
    let note = app.notes.iter().find(|n| n.id.as_ref() == Some(&*id));
    let (Some(note), Some(pos)) = (note, ui.ctx().pointer_latest_pos()) else {
        return;
    };
    let ids = app.marked_with(&id);
    let dragged = |id: Option<&str>| id.is_some_and(|id| ids.iter().any(|i| i == id));
    let inside = list.contains(pos);
    let row = rows.iter().find(|(row, ..)| row.expand(2.).contains(pos));
    let below = rows
        .last()
        .filter(|(row, folder, _)| pos.y > row.bottom() && folder.is_none());
    let to = row.and_then(|(_, folder, _)| *folder);
    let mut others = (app.notes.iter()).filter(|n| dragged(n.id.as_deref()));
    let moves = inside && others.any(|n| to != n.folder.as_deref());
    // The upper half of a note is the place before it, and the lower one the place behind it.
    let beside = row
        .or(below)
        // Another order has no places to choose.
        .filter(|_| inside && app.list_order.by == Order::Own)
        .and_then(|(row, _, other)| {
            let other = other.filter(|other| !dragged(Some(other)))?;
            Some((row, other, pos.y > row.center().y))
        });
    if ui.input(|i| i.pointer.any_released()) {
        egui::DragAndDrop::clear_payload(ui.ctx());
        if let Some((_, other, behind)) = beside {
            *action = Some(FolderAction::Place(ids, other.into(), behind));
        } else if moves {
            *action = Some(FolderAction::Move(ids, to.map(Into::into)));
        }
        return;
    }
    let accent = ui.visuals().hyperlink_color;
    let line = Stroke::new(1.5_f32, accent);
    let p = ui.painter().with_clip_rect(list);
    if moves {
        let places = rows.iter().filter(|(_, folder, _)| *folder == to);
        let place = places.fold(Rect::NOTHING, |all, (row, ..)| all.union(*row));
        // Out of all folders: the whole list, if there is nothing outside yet.
        let place = if place.is_positive() { place } else { list };
        let round = crate::ui::corner(ui.visuals(), 9.);
        p.rect_stroke(place.shrink(1.), round, line, StrokeKind::Inside);
    }
    if let Some((row, _, behind)) = beside {
        let y = if behind {
            row.bottom() + 2.
        } else {
            row.top() - 2.
        };
        p.hline(row.x_range(), y, Stroke::new(4_f32, accent));
    }
    if inside {
        crate::ui::scroll_at_edge(ui, list, pos, EDGE);
    }
    // The name of the note goes along with the pointer.
    let layer = egui::LayerId::new(egui::Order::Tooltip, Id::new("dragged_note"));
    let p = ui.ctx().layer_painter(layer);
    let mut title = egui::text::LayoutJob::simple_singleline(
        match ids.len() {
            1 => title_of(app, note),
            n => app.tf("{n} notes selected", "n", n),
        },
        bold(13.),
        ui.visuals().text_color(),
    );
    title.wrap = egui::text::TextWrapping::truncate_at_width(200.);
    let title = ui.fonts(|fonts| fonts.layout_job(title));
    let card = Rect::from_min_size(pos + vec2(12., 8.), title.size() + vec2(20., 14.));
    p.rect(card, 8., ui.visuals().window_fill, line, StrokeKind::Inside);
    p.galley(card.min + vec2(10., 7.), title, Color32::PLACEHOLDER);
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, PointerButton, RawInput};
    use freeink_core::{Note, PageTemplate};

    #[test]
    fn a_note_is_dragged_into_a_folder_and_out_again() {
        let mut app = crate::state::tests::app();
        app.notes.clear();
        for id in ["b", "a"] {
            app.notes
                .push(Note::new(id.into(), id, PageTemplate::Blank, 1));
        }
        app.sidebar_open = true;
        app.rename_modal.title = "Math".into();
        app.rename_modal.naming = Naming::NewFolder(vec![]);
        app.give_name();
        let ctx = egui::Context::default();
        crate::ui::configure(&ctx, &app.resources);
        let frame = |app: &mut FreeInkApp, events| {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1420., 920.))),
                events,
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| app.draw_workspace(ctx));
        };
        // The rows from the top: folders are 40 high and notes 58.
        let rows = || -> Vec<Rect> {
            let mut rows: Vec<Rect> = ctx.viewport(|v| {
                let widgets = v.prev_pass.widgets.get_layer(egui::LayerId::background());
                let rows = widgets.map(|w| w.rect);
                rows.filter(|r| r.left() < 40. && [40., 58.].contains(&r.height()))
                    .filter(|r| r.top() > 180.)
                    .collect()
            });
            rows.sort_by(|a, b| a.top().total_cmp(&b.top()));
            rows.dedup();
            rows
        };
        let drag = |app: &mut FreeInkApp, from: Pos2, to: Pos2| {
            let press = |pos, pressed| Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            };
            frame(app, vec![Event::PointerMoved(from)]);
            frame(app, vec![press(from, true)]);
            for i in 1..=4 {
                let pos = from + (to - from) * (i as f32 / 4.);
                frame(app, vec![Event::PointerMoved(pos)]);
            }
            frame(app, vec![press(to, false)]);
            frame(app, vec![]);
        };
        (0..12).for_each(|_| frame(&mut app, vec![]));
        let heights = |rows: &[Rect]| -> Vec<f32> { rows.iter().map(Rect::height).collect() };
        assert_eq!(heights(&rows()), [40., 58., 58.]);
        let folder = |app: &FreeInkApp| app.notes[1].folder.clone();
        drag(&mut app, rows()[2].center(), rows()[0].center());
        assert_eq!(folder(&app).as_deref(), Some("Math"));
        // Now it is the first below the folder. Beside the list nothing happens.
        drag(&mut app, rows()[1].center(), egui::pos2(900., 500.));
        assert_eq!(folder(&app).as_deref(), Some("Math"));
        drag(
            &mut app,
            rows()[1].center(),
            rows()[2].center() + vec2(0., 200.),
        );
        assert_eq!(folder(&app), None);
        // Above the other note, and below it again.
        let titles = |app: &FreeInkApp| {
            app.notes
                .iter()
                .map(|n| n.title.clone())
                .collect::<String>()
        };
        let open = app.library_note().id.clone();
        for (from, to, side, order) in [(2, 1, -10., "ab"), (1, 2, 10., "ba")] {
            let before = titles(&app);
            let (from, to) = (rows()[from].center(), rows()[to].center());
            drag(&mut app, from, to + vec2(0., side));
            assert_ne!(titles(&app), before);
            assert_eq!(titles(&app), order);
            assert_eq!(app.library_note().id, open, "the same note is open");
        }
        // Two that were clicked with Command or Ctrl go together, and stay in their order.
        let click = |app: &mut FreeInkApp, pos: Pos2, modifiers: egui::Modifiers| {
            let press = |pressed| Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers,
            };
            for events in [
                vec![Event::PointerMoved(pos)],
                vec![press(true)],
                vec![press(false)],
            ] {
                let input = RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1420., 920.))),
                    events,
                    modifiers,
                    ..Default::default()
                };
                let _ = ctx.run(input, |ctx| app.draw_workspace(ctx));
            }
        };
        let before = titles(&app);
        for row in [1, 2] {
            click(&mut app, rows()[row].center(), egui::Modifiers::COMMAND);
        }
        assert_eq!((app.marked.len(), &app.library_note().id), (2, &open));
        click(&mut app, rows()[1].center(), egui::Modifiers::COMMAND);
        assert_eq!(app.marked.len(), 1, "a second click takes it out");
        click(&mut app, rows()[1].center(), egui::Modifiers::COMMAND);
        drag(&mut app, rows()[2].center(), rows()[0].center());
        let inside = |app: &FreeInkApp| app.notes.iter().filter(|n| n.folder.is_some()).count();
        assert_eq!((inside(&app), titles(&app)), (2, before));
        assert!(app.marked.is_empty());
        // A click without a key opens a note and forgets the marks.
        click(&mut app, rows()[1].center(), egui::Modifiers::COMMAND);
        click(&mut app, rows()[2].center(), egui::Modifiers::NONE);
        assert!(app.marked.is_empty());
        // The plus of the folder makes a note in it.
        let row = rows()[0];
        click(
            &mut app,
            row.right_center() - vec2(52., 0.),
            egui::Modifiers::NONE,
        );
        assert!(app.new_note_modal.open && !app.folders[0].closed);
        app.new_note_modal.open = false;
        app.folders[0].closed = true;
        app.create_note("new".into(), PageTemplate::Blank);
        assert_eq!(app.library_note().folder.as_deref(), Some("Math"));
        assert!(!app.folders[0].closed, "it is seen there");
        app.create_note("other".into(), PageTemplate::Blank);
        assert_eq!(app.library_note().folder, None);
        frame(&mut app, vec![]);

        // The star of the last note brings it above the folder, and takes it back.
        let star = |row: Rect| row.right_center() - vec2(48., 0.);
        let last = *rows().last().unwrap();
        click(&mut app, star(last), egui::Modifiers::NONE);
        assert_eq!(app.pinned.len(), 1);
        frame(&mut app, vec![]);
        assert_eq!(rows()[0].height(), 58.);
        click(&mut app, star(rows()[0]), egui::Modifiers::NONE);
        frame(&mut app, vec![]);
        assert!(app.pinned.is_empty() && rows()[0].height() == 40.);

        // A click closes the folder.
        drag(&mut app, rows()[0].center(), rows()[0].center());
        assert!(app.folders[0].closed);
    }
}
