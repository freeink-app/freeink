//! The keys that work everywhere, and the tools that a key gives while it is down.

use crate::state::{ActiveTool, FreeInkApp, HeldTool, PALETTE};
use crate::{canvas, ui};

/// The colors of the toolbar, from left to right.
const COLOR_KEYS: [egui::Key; 8] = {
    use egui::Key::*;
    [Num1, Num2, Num3, Num4, Num5, Num6, Num7, Num8]
};

/// What a letter does on the page. The user can give it another one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shortcut {
    Pen,
    Pencil,
    Highlighter,
    Eraser,
    Lasso,
    Shapes,
    Text,
    Pan,
    Ruler,
    Dashes,
    Overview,
    Fountain,
}

/// With their names for `tr`, in the order of `Letters`.
pub const SHORTCUTS: [(Shortcut, &str); 12] = [
    (Shortcut::Pen, "Pen"),
    (Shortcut::Pencil, "Pencil"),
    (Shortcut::Highlighter, "Highlighter"),
    (Shortcut::Eraser, "Eraser"),
    (Shortcut::Lasso, "Lasso"),
    (Shortcut::Shapes, "Shapes"),
    (Shortcut::Text, "Text"),
    (Shortcut::Pan, "Pan"),
    (Shortcut::Ruler, "Ruler"),
    (Shortcut::Dashes, "Dashed line"),
    (Shortcut::Overview, "Show all pages"),
    (Shortcut::Fountain, "Fountain pen"),
];

/// The letter of each shortcut, all different.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Letters([char; SHORTCUTS.len()]);

impl Default for Letters {
    fn default() -> Self {
        Self(['P', 'K', 'H', 'E', 'L', 'S', 'T', 'V', 'R', 'D', 'G', 'F'])
    }
}

impl Letters {
    pub fn get(&self, shortcut: Shortcut) -> char {
        self.0[shortcut as usize]
    }

    /// One that has this letter already takes the old one instead.
    pub fn set(&mut self, shortcut: Shortcut, letter: char) {
        match self.0.iter().position(|&other| other == letter) {
            Some(other) => self.0.swap(shortcut as usize, other),
            None => self.0[shortcut as usize] = letter,
        }
    }

    /// From the settings. What is no letter there is left out.
    pub fn read(text: &str) -> Self {
        let mut letters = Self::default();
        for ((shortcut, _), letter) in SHORTCUTS.iter().zip(text.chars()) {
            if letter.is_ascii_uppercase() {
                letters.set(*shortcut, letter);
            }
        }
        letters
    }

    pub fn write(&self) -> String {
        self.0.iter().collect()
    }

    /// A text of the help, such as "Hold E / L / V", with these letters.
    pub fn put_into(&self, text: &str) -> String {
        let own = |word: &str| {
            let key = word.trim_end_matches([' ', '+']);
            let was = Self::default().0.map(String::from);
            match was.iter().position(|was| was == key) {
                Some(i) => format!("{}{}", self.0[i], &word[key.len()..]),
                None => word.into(),
            }
        };
        text.split_inclusive([' ', '+']).map(own).collect()
    }
}

/// The letter that is pressed in this frame, alone.
pub fn pressed_letter(i: &egui::InputState) -> Option<char> {
    let free = !i.modifiers.command && !i.modifiers.ctrl && !i.modifiers.alt;
    let mut keys = i.events.iter().filter_map(|event| match event {
        egui::Event::Key {
            key, pressed: true, ..
        } => Some(key.name()),
        _ => None,
    });
    let letter = keys.find(|k| k.len() == 1 && k.as_bytes()[0].is_ascii_uppercase());
    letter.and_then(|k| k.chars().next()).filter(|_| free)
}

/// Whether the keyboard writes into a text field. A focused button does not count.
pub(crate) fn typing(ctx: &egui::Context) -> bool {
    let focused = ctx.memory(|m| m.focused());
    let field = |id| egui::text_edit::TextEditState::load(ctx, id).is_some();
    focused.is_some_and(|id| id == canvas::word_text_id() || field(id))
}

impl FreeInkApp {
    /// Ctrl+W closes the window once no tab is left, but not while the key that closed the last
    /// one is still down. A Mac app has to minimize itself, Windows does it for every window.
    pub(crate) fn window_keys(&self, ctx: &egui::Context, dialog_open: bool) {
        let (close, minimize) = ctx.input(|i| {
            let close = |event: &egui::Event| {
                matches!(event, egui::Event::Key { key: egui::Key::W, pressed: true, repeat: false, modifiers, .. } if modifiers.command)
            };
            let minimize = i.modifiers.mac_cmd && i.key_pressed(egui::Key::M);
            (i.events.iter().any(close), minimize)
        });
        if close && self.is_home() && !dialog_open {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if minimize {
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
        }
    }

    pub(crate) fn shortcuts(&mut self, i: &egui::InputState, typing: bool) {
        let last_page = self.current_note().pages.len() - 1;
        if i.key_pressed(egui::Key::F1) {
            self.show_help = true;
            return;
        }
        if i.modifiers.command && i.key_pressed(egui::Key::Comma) {
            self.settings = Some(ui::settings::Group::General);
            return;
        }
        if i.modifiers.command && i.key_pressed(egui::Key::W) {
            if i.modifiers.shift {
                self.close_all_tabs();
            } else if let Some(tab) = self.tab {
                self.close_tab(tab);
            }
            return;
        }
        if i.modifiers.command && i.key_pressed(egui::Key::O) {
            self.open_file_dialog();
            return;
        }
        // With Ctrl, too, it is full screen on a Mac.
        let only_command = !(i.modifiers.mac_cmd && i.modifiers.ctrl);
        if i.modifiers.command && only_command && i.key_pressed(egui::Key::F) {
            self.commit_text_edit();
            (self.sidebar_open, self.sidebar_pages, self.to_search) = (true, false, true);
            return;
        }
        if i.modifiers.command && i.key_pressed(egui::Key::N) {
            self.ask_for_new_note();
            return;
        }
        if self.is_home() {
            return;
        }
        if i.modifiers.command && i.key_pressed(egui::Key::S) {
            if i.modifiers.shift {
                self.save_as_freeink(true);
            } else {
                self.smart_save();
            }
            return;
        }
        if i.modifiers.command && i.key_pressed(egui::Key::E) {
            self.open_export_modal();
            return;
        }
        if i.modifiers.command {
            for (key, zoom) in [
                (egui::Key::Plus, self.zoom + 0.15),
                (egui::Key::Equals, self.zoom + 0.15),
                (egui::Key::Minus, self.zoom - 0.15),
                (egui::Key::Num0, 1.),
            ] {
                if i.key_pressed(key) {
                    self.set_zoom(zoom);
                }
            }
        }
        if typing {
            return;
        }
        // Auto-repeat of a held tool must not start a new hold or mask another key. A key that
        // went down during a stroke still gives its tool after the lift.
        let holding = self.held_tool.is_some();
        let first_press = |wanted| {
            i.events.iter().any(|event| match event {
                egui::Event::Key {
                    key,
                    pressed: true,
                    repeat,
                    ..
                } => *key == wanted && !(*repeat && holding),
                _ => false,
            })
        };
        let letters = self.letters;
        let key = |shortcut| {
            let name = letters.get(shortcut).to_string();
            egui::Key::from_name(&name).expect("a letter")
        };
        let pressed = |shortcut| i.key_pressed(key(shortcut));
        if i.modifiers.command && i.key_pressed(egui::Key::Z) {
            if i.modifiers.shift {
                self.redo()
            } else {
                self.undo()
            }
        } else if i.modifiers.command && i.key_pressed(egui::Key::Y) {
            self.redo();
        } else if self.overview.is_some() {
            self.overview_keys(i);
        } else if i.modifiers.command && i.key_pressed(egui::Key::A) {
            self.select_all();
        } else if i.modifiers.command && i.key_pressed(egui::Key::D) {
            self.duplicate_selection();
        } else if i.events.contains(&egui::Event::Copy) {
            self.copy_selection();
        } else if i.events.contains(&egui::Event::Cut) {
            self.cut_selection();
        } else if i.modifiers.command || i.modifiers.alt {
            // Other combinations are not tools.
        } else if i.key_pressed(egui::Key::PageDown) {
            self.turn_to_page((self.current_page_idx + 1).min(last_page));
        } else if i.key_pressed(egui::Key::PageUp) {
            self.turn_to_page(self.current_page_idx.saturating_sub(1));
        } else if i.key_pressed(egui::Key::Home) {
            self.turn_to_page(0);
        } else if i.key_pressed(egui::Key::End) {
            self.turn_to_page(last_page);
        } else if i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace) {
            self.delete_selection();
        } else if pressed(Shortcut::Pen) {
            self.tool = ActiveTool::Pen;
        } else if i.key_pressed(egui::Key::OpenBracket) {
            self.resize_tool(-1.0);
        } else if i.key_pressed(egui::Key::CloseBracket) {
            self.resize_tool(1.0);
        } else if let Some(color) = COLOR_KEYS.iter().position(|key| i.key_pressed(*key)) {
            self.pick_color(PALETTE[color]);
        } else if pressed(Shortcut::Fountain) {
            self.tool = ActiveTool::Fountain;
        } else if pressed(Shortcut::Pencil) {
            self.tool = ActiveTool::Pencil;
        } else if pressed(Shortcut::Highlighter) {
            self.tool = ActiveTool::Highlighter;
        } else if first_press(key(Shortcut::Eraser)) {
            if i.modifiers.shift {
                self.last_eraser = ActiveTool::PixelEraser;
            }
            self.hold_tool(i, key(Shortcut::Eraser), self.last_eraser);
        } else if first_press(key(Shortcut::Lasso)) {
            self.hold_tool(i, key(Shortcut::Lasso), self.last_lasso);
        } else if pressed(Shortcut::Shapes) {
            self.tool = ActiveTool::Shape;
        } else if pressed(Shortcut::Text) {
            self.tool = ActiveTool::Text;
        } else if first_press(key(Shortcut::Pan)) {
            self.hold_tool(i, key(Shortcut::Pan), ActiveTool::Hand);
        } else if pressed(Shortcut::Ruler) {
            self.ruler = !self.ruler;
        } else if pressed(Shortcut::Dashes) {
            self.toggle_dashes();
        } else if pressed(Shortcut::Overview) {
            self.toggle_overview();
        } else if i.key_pressed(egui::Key::B) {
            // The buttons of a drawing tablet send the keys of Photoshop: B, and the brackets.
            self.tool = ActiveTool::Pen;
        } else if i.key_pressed(egui::Key::Escape) {
            if self.text_edit.is_some() {
                self.finish_text();
            } else {
                self.selection.clear();
            }
            self.color_picker.open = false;
        }
    }

    /// Takes a tool. If its key stays down, that is only until it is let go.
    fn hold_tool(&mut self, i: &egui::InputState, key: egui::Key, tool: ActiveTool) {
        self.held_tool = Some(HeldTool {
            key,
            tool,
            // Another key may still be down.
            before: self.held_tool.map_or(self.tool, |held| held.before),
            since: i.time,
            used: false,
        });
        self.tool = tool;
    }

    /// Goes back to the tool before when a key was held down and is let go, but not in a line.
    pub(crate) fn release_tool(&mut self, ctx: &egui::Context, before_canvas: bool) {
        const TAP: f64 = 0.3;
        let Some(held) = self.held_tool else {
            return;
        };
        if self.drawing.is_some() {
            return;
        }
        let (down, time, focused) = ctx.input(|i| (i.key_down(held.key), i.time, i.focused));
        if down && focused {
            return;
        }
        // A press before key-up still belongs to this hold. Let the canvas use it first.
        if before_canvas && focused {
            let press_first = ctx.input(|i| {
                let press = i
                    .events
                    .iter()
                    .position(|e| matches!(e, egui::Event::PointerButton { pressed: true, .. }))?;
                let released = i.events[..press].iter().any(|e| {
                    matches!(e, egui::Event::Key { key, pressed: false, .. } if *key == held.key)
                });
                Some(!released)
            });
            // A tablet can deliver the contact through the native pen queue alone.
            if press_first.unwrap_or_else(|| {
                self.pen_queue.lock().is_ok_and(|queue| {
                    queue
                        .iter()
                        .any(|e| e.phase == freeink_input::PointerPhase::Down)
                })
            }) {
                return;
            }
        }
        self.held_tool = None;
        if !before_canvas {
            ctx.request_repaint(); // the toolbar and cursor still show the borrowed tool
        }
        if (held.used || !focused || time - held.since > TAP) && self.tool == held.tool {
            self.tool = held.before;
            self.back_from_lasso = held.tool.is_lasso().then_some(held.before);
        }
    }

    /// Ctrl+V. egui reports it only when the clipboard holds text, and hides the key press;
    /// for a picture, all that arrives is the release of a V that was never pressed.
    pub(crate) fn paste_requested(&mut self, ctx: &egui::Context) -> bool {
        ctx.input(|i| {
            if i.modifiers.command {
                self.command_at = Some(i.time);
            }
            let mut paste = false;
            for e in &i.events {
                if let egui::Event::Key {
                    key: egui::Key::V,
                    pressed,
                    ..
                } = e
                {
                    // Ctrl may be let go just before V.
                    paste |= !pressed
                        && !self.v_pressed
                        && self.command_at.is_some_and(|t| i.time - t < 0.5);
                    self.v_pressed = *pressed;
                }
            }
            paste
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::tests::app;
    use egui::{Event, Key, Modifiers};
    use freeink_core::{Page, PageTemplate};

    #[test]
    fn keys_close_and_minimize_the_window() {
        let mut app = app();
        app.create_note("second".into(), PageTemplate::Blank);
        let ctx = egui::Context::default();
        ui::configure(&ctx, &app.resources);
        let mut press = |key, pressed, modifiers| {
            let event = Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers,
            };
            let input = egui::RawInput {
                events: vec![event],
                modifiers,
                ..Default::default()
            };
            let mut out = ctx.run(input, |ctx| app.frame(ctx));
            let window = out.viewport_output.remove(&egui::ViewportId::ROOT).unwrap();
            let asked = |command| window.commands.contains(&command);
            let close = asked(egui::ViewportCommand::Close);
            let minimize = asked(egui::ViewportCommand::Minimized(true));
            (app.tabs.len(), close, minimize)
        };
        let ctrl = Modifiers::COMMAND;
        assert_eq!(press(Key::M, true, ctrl), (2, false, false));
        let cmd = Modifiers::MAC_CMD | ctrl;
        assert_eq!(press(Key::M, true, cmd), (2, false, true));
        assert_eq!(press(Key::W, true, ctrl), (1, false, false));
        // The key repeats while it is down.
        assert_eq!(press(Key::W, true, ctrl), (0, false, false));
        assert_eq!(press(Key::W, true, ctrl), (0, false, false));
        press(Key::W, false, ctrl);
        assert_eq!(press(Key::W, true, ctrl), (0, true, false));
    }

    #[test]
    fn the_app_works_from_the_keyboard() {
        let mut app =
            FreeInkApp::with_store(freeink_io::NotebookStore::open_in_memory(), Vec::new());
        app.current_note_mut()
            .pages
            .push(Page::new(PageTemplate::Blank));
        let ctx = egui::Context::default();
        ui::configure(&ctx, &app.resources);
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1420., 920.));
        let frame = |app: &mut FreeInkApp, events: Vec<Event>, modifiers| {
            let mut input = egui::RawInput {
                screen_rect: Some(screen),
                events,
                modifiers,
                ..Default::default()
            };
            eframe::App::raw_input_hook(app, &ctx, &mut input);
            let _ = ctx.run(input, |ctx| {
                app.shortcuts(&ctx.input(|i| i.clone()), typing(ctx));
                app.draw_workspace(ctx);
            });
        };
        let press = |app: &mut FreeInkApp, key, modifiers| {
            for pressed in [true, false] {
                let event = Event::Key {
                    key,
                    physical_key: None,
                    pressed,
                    repeat: false,
                    modifiers,
                };
                frame(app, vec![event], modifiers);
            }
        };
        let none = Modifiers::NONE;
        frame(&mut app, vec![], none);

        press(&mut app, Key::PageDown, none);
        assert_eq!(app.current_page_idx, 1);
        press(&mut app, Key::PageDown, none);
        assert_eq!(app.current_page_idx, 1);
        press(&mut app, Key::Home, none);
        assert_eq!(app.current_page_idx, 0);
        let zoom = app.zoom;
        press(&mut app, Key::Minus, Modifiers::COMMAND);
        assert!(app.zoom < zoom && ctx.zoom_factor() == 1.);

        // Tab reaches the sidebar button, Enter presses it, and tool keys still work there.
        let open = app.sidebar_open;
        press(&mut app, Key::Tab, none);
        assert!(ctx.memory(|m| m.focused()).is_some());
        press(&mut app, Key::K, none);
        assert_eq!(app.tool, ActiveTool::Pencil);
        press(&mut app, Key::P, Modifiers::COMMAND);
        assert_eq!(app.tool, ActiveTool::Pencil);
        press(&mut app, Key::R, none);
        assert!(app.ruler);
        press(&mut app, Key::R, none);
        assert!(!app.ruler);

        // Keys of the user. The two shortcuts change places, and a held key works as before.
        app.letters.set(Shortcut::Eraser, 'K');
        press(&mut app, Key::K, none);
        assert_eq!(app.tool, ActiveTool::ObjectEraser);
        press(&mut app, Key::E, none);
        assert_eq!(app.tool, ActiveTool::Pencil);
        let help = app.letters.put_into("Hold E / L / Shift+E / Page");
        assert_eq!(help, "Hold K / L / Shift+K / Page");
        assert_eq!(Letters::read(&app.letters.write()), app.letters);
        // Two of the same, no letter and too few do no harm.
        assert_eq!(Letters::read("XX?").write(), "KXHELSTVRDGF");
        app.letters = Letters::default();

        // The keys that the buttons of a tablet send.
        press(&mut app, Key::B, none);
        assert_eq!((app.tool, app.width), (ActiveTool::Pen, 3.0));
        press(&mut app, Key::CloseBracket, none);
        assert_eq!(app.width, 4.0);
        for _ in 0..20 {
            press(&mut app, Key::OpenBracket, none);
        }
        assert_eq!(app.width, 1.0);
        app.tool = ActiveTool::PixelEraser;
        press(&mut app, Key::CloseBracket, none);
        assert_eq!((app.width, app.eraser_width), (1.0, 24.0));
        press(&mut app, Key::Num2, none);
        assert_eq!(
            (app.tool, app.color.as_str()),
            (ActiveTool::Pen, PALETTE[1])
        );
        app.tool = ActiveTool::Pencil;
        press(&mut app, Key::Enter, none);
        assert_ne!(app.sidebar_open, open);

        // Letters typed into the title are not tools.
        while !typing(&ctx) {
            press(&mut app, Key::Tab, none);
        }
        press(&mut app, Key::P, none);
        assert_eq!(app.tool, ActiveTool::Pencil);

        // A mouse click leaves no focus mark behind.
        press(&mut app, Key::Escape, none);
        let pos = egui::pos2(1160., 62.);
        for pressed in [true, false] {
            let click = Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: none,
            };
            frame(&mut app, vec![Event::PointerMoved(pos), click], none);
        }
        assert!(ctx.memory(|m| m.focused()).is_none());

        // Tabs. Nothing on the start page can change the note below it.
        app.create_note("second".into(), PageTemplate::Blank);
        press(&mut app, Key::Tab, Modifiers::CTRL);
        assert_eq!(app.tab, Some(0));
        press(&mut app, Key::Tab, Modifiers::CTRL | Modifiers::SHIFT);
        assert_eq!(app.tab, Some(1));
        assert!(ctx.memory(|m| m.focused()).is_none());
        press(&mut app, Key::W, Modifiers::COMMAND);
        assert_eq!((app.tab, app.tabs.len()), (Some(0), 1));
        press(&mut app, Key::W, Modifiers::COMMAND);
        assert!(app.is_home());
        press(&mut app, Key::W, Modifiers::COMMAND);
        press(&mut app, Key::E, none);
        press(&mut app, Key::E, Modifiers::COMMAND);
        assert!(app.tool == ActiveTool::Pencil && !app.export_modal.open);
        // Find a note by its name, and Enter opens it.
        app.sidebar_open = false;
        press(&mut app, Key::F, Modifiers::COMMAND);
        (0..15).for_each(|_| frame(&mut app, vec![], none));
        frame(&mut app, vec![Event::Text("SEC".into())], none);
        assert_eq!(app.search_query, "SEC");
        press(&mut app, Key::Enter, none);
        assert_eq!(app.current_note().title, "second");
        assert!(!app.is_home() && app.search_query.is_empty() && !typing(&ctx));
        // A button of a tablet: Ctrl is up again before the frame.
        let quick = [true, false].map(|pressed| Event::Key {
            key: Key::N,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::COMMAND,
        });
        frame(&mut app, quick.into(), none);
        assert!(app.new_note_modal.open);
    }

    #[test]
    fn ctrl_v_is_recognized_without_text_on_the_clipboard() {
        use egui::{Event, Key, Modifiers, RawInput};
        let mut app = app();
        let ctx = egui::Context::default();
        let mut time = 0.0;
        let mut v = |app: &mut FreeInkApp, pressed: Option<bool>, modifiers: Modifiers| {
            time += 0.1;
            let key = pressed.map(|pressed| Event::Key {
                key: Key::V,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers,
            });
            let input = RawInput {
                time: Some(time),
                modifiers,
                events: key.into_iter().collect(),
                ..Default::default()
            };
            let mut paste = false;
            let _ = ctx.run(input, |ctx| paste |= app.paste_requested(ctx));
            paste
        };
        let none = Modifiers::NONE;
        // Plain V picks the pan tool.
        assert!(!v(&mut app, Some(true), none) && !v(&mut app, Some(false), none));
        // Ctrl+V: the press is hidden, and Ctrl may be let go first.
        assert!(!v(&mut app, None, Modifiers::COMMAND));
        assert!(v(&mut app, Some(false), Modifiers::COMMAND));
        assert!(!v(&mut app, None, Modifiers::COMMAND));
        assert!(v(&mut app, Some(false), none));
    }
}
