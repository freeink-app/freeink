//! FreeInk — Native Rust Desktop Handwriting Application.

// No console window beside the app.
#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]

mod canvas;
mod cloud;
#[cfg(all(windows, not(debug_assertions)))]
mod file_type;
mod graphics;
mod instance;
mod print;
#[cfg(target_os = "macos")]
mod print_mac;
#[cfg(windows)]
mod print_windows;
mod state;
mod system_cursor;
mod ui;
mod updater;
#[cfg(windows)]
mod window_windows;

use state::{ActiveTool, FreeInkApp, HeldTool};
use std::io::Write;
use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Instant;

impl eframe::App for FreeInkApp {
    fn raw_input_hook(&mut self, _ctx: &egui::Context, input: &mut egui::RawInput) {
        // Ctrl counts as it was at the key, also if it is up again: the buttons of a drawing tablet
        // can send Ctrl+Z faster than one frame.
        let keys = input.events.iter().filter_map(|event| match *event {
            egui::Event::Key {
                pressed, modifiers, ..
            } => Some((pressed, modifiers)),
            _ => None,
        });
        if let Some((_, modifiers)) = keys.max_by_key(|(pressed, _)| *pressed) {
            input.modifiers = modifiers;
        }
        // Ctrl+Tab goes to the next tab. egui would go to the next button with it.
        let mut step = 0;
        input.events.retain(|event| match event {
            egui::Event::Key {
                key: egui::Key::Tab,
                pressed,
                modifiers,
                ..
            } if modifiers.ctrl => {
                step += match (pressed, modifiers.shift) {
                    (false, _) => 0,
                    (true, false) => 1,
                    (true, true) => -1,
                };
                false
            }
            _ => true,
        });
        if step != 0 && !self.is_dialog_open() && self.drawing.is_none() {
            self.next_tab(step);
        }
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let run = catch_unwind(AssertUnwindSafe(|| self.frame(ctx)));
        if let Err(crash) = run {
            write_crash_log();
            let _ = catch_unwind(AssertUnwindSafe(|| self.save_pending()));
            resume_unwind(crash);
        }
    }

    fn on_exit(&mut self) {
        self.save_settings();
        self.commit_text_edit();
        // Saving marks the open note even if nothing changed there, so look before.
        let unsent = self.cloud.has_unsent() || self.cloud.is_on() && !self.unsaved.is_empty();
        self.persist_current_note();
        self.finish_printing();
        if unsent {
            self.finish_cloud();
        }
        if self.save_error.is_none() {
            self.updater.apply_on_exit();
        }
        self.forget_opening();
    }
}

/// The colors of the toolbar, from left to right.
const COLOR_KEYS: [egui::Key; 8] = {
    use egui::Key::*;
    [Num1, Num2, Num3, Num4, Num5, Num6, Num7, Num8]
};

/// Whether the keyboard writes into a text field. A focused button does not count.
fn typing(ctx: &egui::Context) -> bool {
    let focused = ctx.memory(|m| m.focused());
    let field = |id| egui::text_edit::TextEditState::load(ctx, id).is_some();
    focused.is_some_and(|id| id == canvas::word_text_id() || field(id))
}

impl FreeInkApp {
    fn frame(&mut self, ctx: &egui::Context) {
        self.note_shown(ctx);
        let now = Instant::now();
        self.frame_ms = now.duration_since(self.last_frame_at).as_secs_f64() * 1000.0;
        self.last_frame_at = now;
        let win_dt = now.duration_since(self.input_window_start).as_secs_f64();
        if win_dt >= 0.5 {
            self.input_hz = self.input_count_window as f64 / win_dt;
            self.input_count_window = 0;
            self.input_window_start = now;
        }

        let dialog_open = self.is_dialog_open();
        let wants_kb = typing(ctx);
        self.follow_full_screen(ctx);
        let full = ctx.input(|i| {
            let mac = i.modifiers.mac_cmd && i.modifiers.ctrl && i.key_pressed(egui::Key::F);
            mac || i.key_pressed(egui::Key::F11)
        });
        if full && !dialog_open && self.drawing.is_none() {
            self.toggle_full_screen(ctx);
        }
        self.window_keys(ctx, dialog_open);
        if !dialog_open && self.drawing.is_none() {
            // A copy: opening a file dialog here must not hold on to egui's input.
            self.shortcuts(&ctx.input(|i| i.clone()), wants_kb);
        }
        self.release_tool(ctx, true);

        let dialog_open = dialog_open || self.is_home(); // neither has a page to paste on or print
        let no_page = dialog_open || self.overview.is_some();
        if self.paste_requested(ctx) && !no_page && !wants_kb {
            self.paste();
        }
        let print = ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::P));
        if print && !dialog_open && self.drawing.is_none() {
            self.print(ctx);
        }
        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        for path in dropped.into_iter().filter_map(|f| f.path) {
            self.import_path(&path);
        }

        let requests = self.open_requests.as_ref();
        let requests: Vec<_> = requests.map_or(Vec::new(), |r| r.try_iter().collect());
        for files in requests {
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            self.open_asked(files);
        }
        // By now the first frame was shown, so this version works.
        if self.laid_out {
            if let Some(data_dir) = self.starting.take() {
                updater::works(&data_dir);
            }
            // The old app waits for this.
            if let Some((path, report)) = self.old_notes_report.take() {
                let _ = freeink_io::write_atomic(&path, report.as_bytes());
            }
        }

        self.receive_word_print(ctx);
        self.poll_printing();
        self.poll_updater(ctx);
        self.poll_report();
        self.poll_cloud(ctx);
        if self.should_close_for_update {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        if ctx.input(|i| i.viewport().close_requested()) && !self.may_close(ctx) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }

        self.draw_workspace(ctx);
        self.release_tool(ctx, false);
        // Something above the page may have asked for another pointer.
        let mut own = std::mem::take(&mut self.cursor_shapes);
        if ctx.output(|o| o.cursor_icon) != system_cursor::MARK {
            own.clear();
        }
        self.system_cursor
            .show(own, ctx.pixels_per_point(), ctx.zoom_factor());
        self.autosave(ctx);
        self.wake_for_cloud(ctx);
        self.back_up_daily(ctx);
        if !ctx.input(|i| i.pointer.any_down()) {
            self.save_settings();
        }
    }

    /// Ctrl+W closes the window once no tab is left, but not while the key that closed the last
    /// one is still down. A Mac app has to minimize itself, Windows does it for every window.
    fn window_keys(&self, ctx: &egui::Context, dialog_open: bool) {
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

    fn shortcuts(&mut self, i: &egui::InputState, typing: bool) {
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
        } else if i.key_pressed(egui::Key::P) || i.key_pressed(egui::Key::B) {
            // The buttons of a drawing tablet send the keys of Photoshop: B, and the brackets.
            self.tool = ActiveTool::Pen;
        } else if i.key_pressed(egui::Key::OpenBracket) {
            self.resize_tool(-1.0);
        } else if i.key_pressed(egui::Key::CloseBracket) {
            self.resize_tool(1.0);
        } else if let Some(color) = COLOR_KEYS.iter().position(|key| i.key_pressed(*key)) {
            self.pick_color(state::PALETTE[color]);
        } else if i.key_pressed(egui::Key::K) {
            self.tool = ActiveTool::Pencil;
        } else if i.key_pressed(egui::Key::H) {
            self.tool = ActiveTool::Highlighter;
        } else if first_press(egui::Key::E) {
            if i.modifiers.shift {
                self.last_eraser = ActiveTool::PixelEraser;
            }
            self.hold_tool(i, egui::Key::E, self.last_eraser);
        } else if first_press(egui::Key::L) {
            self.hold_tool(i, egui::Key::L, self.last_lasso);
        } else if i.key_pressed(egui::Key::S) {
            self.tool = ActiveTool::Shape;
        } else if i.key_pressed(egui::Key::T) {
            self.tool = ActiveTool::Text;
        } else if first_press(egui::Key::V) {
            self.hold_tool(i, egui::Key::V, ActiveTool::Hand);
        } else if i.key_pressed(egui::Key::R) {
            self.ruler = !self.ruler;
        } else if i.key_pressed(egui::Key::D) {
            self.toggle_dashes();
        } else if i.key_pressed(egui::Key::G) {
            self.toggle_overview();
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
    fn release_tool(&mut self, ctx: &egui::Context, before_canvas: bool) {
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

    fn apply_theme(&self, ctx: &egui::Context) {
        use egui::{SystemTheme, ThemePreference};
        let (theme, title_bar) = match self.dark {
            None => (ThemePreference::System, SystemTheme::SystemDefault),
            Some(true) => (ThemePreference::Dark, SystemTheme::Dark),
            Some(false) => (ThemePreference::Light, SystemTheme::Light),
        };
        if ctx.options(|o| o.theme_preference) != theme {
            ctx.set_theme(theme);
            ctx.send_viewport_cmd(egui::ViewportCommand::SetTheme(title_bar));
        }
    }

    fn draw_workspace(&mut self, ctx: &egui::Context) {
        if !std::mem::replace(&mut self.laid_out, true) {
            self.sidebar_open = ctx.screen_rect().width() >= 1100.;
        }
        self.apply_theme(ctx);
        // The sidebar comes first: its edge is one line from the top of the window to the bottom.
        ui::sidebar::draw_sidebar(self, ctx);
        ui::topbar::draw_topbar(self, ctx);
        if self.is_home() {
            ui::home::draw_home(self, ctx);
        } else {
            self.draw_note(ctx);
        }
        ui::modals::draw_modals(self, ctx);
        ui::tour::draw_tour(self, ctx);
        // Show where the Tab key is.
        let focused = ctx.memory(|m| m.focused()).filter(|_| !typing(ctx));
        if let Some(widget) = focused.and_then(|id| ctx.read_response(id)) {
            ctx.layer_painter(widget.layer_id).rect_stroke(
                widget.interact_rect,
                8.,
                egui::Stroke::new(2_f32, ctx.style().visuals.hyperlink_color),
                egui::StrokeKind::Inside,
            );
        }
        if ctx.input(|i| !i.raw.hovered_files.is_empty()) {
            let layer = egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("drop_hint"));
            let painter = ctx.layer_painter(layer);
            let screen = ctx.screen_rect();
            painter.rect_filled(screen, 0., egui::Color32::from_black_alpha(140));
            painter.text(
                screen.center(),
                egui::Align2::CENTER_CENTER,
                self.t("Drop files to open or insert them"),
                ui::bold(24.),
                egui::Color32::WHITE,
            );
        }
    }

    /// The tools, the tabs and the page.
    fn draw_note(&mut self, ctx: &egui::Context) {
        let chosen = (self.color.clone(), self.width, self.font.clone());
        if self.overview.is_some() && self.tour.is_some() {
            self.toggle_overview(); // the tour shows the tools
        }
        match self.overview {
            Some(_) => ui::overview::draw_bar(self, ctx),
            None => ui::ribbon::draw_ribbon(self, ctx),
        }
        self.restyle.color |= self.color != chosen.0;
        self.restyle.size |= self.width != chosen.1;
        self.restyle.font |= self.font != chosen.2;
        if !ctx.input(|i| i.pointer.any_down()) {
            self.restyle_selection(); // one step in the history for a whole pull at a slider
        }
        if !self.is_bare() {
            ui::tabs::draw_tabs(self, ctx);
        }
        let ink = self.ink;
        self.use_tool_ink();
        if ink != self.ink {
            ctx.request_repaint(); // the ribbon still shows the old color
        }
        if self.views.is_empty() && self.overview.is_none() {
            self.set_zoom(
                ((ctx.available_rect().width() - 44.)
                    / self.page_size(self.current_page_idx).0 as f32)
                    .min(1.),
            );
        }
        if self.shown.0 != self.current_note().id {
            self.note_shown(ctx); // opened in the sidebar just now
        }
        canvas::draw_page_area(self, ctx);
    }
}

/// Where `crash.log` is, and what the last crash was. Some are caught, such as those of a damaged
/// PDF, so only the one that ends the app goes to the file.
static CRASH: Mutex<(PathBuf, String)> = Mutex::new((PathBuf::new(), String::new()));

fn remember_crashes(data_dir: &Path) {
    if let Ok(mut last) = CRASH.lock() {
        last.0 = data_dir.join("crash.log");
    }
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |crash| {
        let time = std::time::UNIX_EPOCH.elapsed().unwrap_or_default();
        let trace = std::backtrace::Backtrace::force_capture();
        let entry = format!(
            "FreeInk {} on {}, {} s after 1970\n{crash}\n{trace}\n",
            env!("CARGO_PKG_VERSION"),
            std::env::consts::OS,
            time.as_secs(),
        );
        if let Ok(mut last) = CRASH.lock() {
            last.1 = entry;
        }
        usual(crash);
    }));
}

/// Nobody sees the console.
fn write_crash_log() {
    let Ok(mut last) = CRASH.lock() else {
        return;
    };
    let entry = std::mem::take(&mut last.1);
    if entry.is_empty() || last.0.as_os_str().is_empty() {
        return;
    }
    let small = std::fs::metadata(&last.0).is_ok_and(|m| m.len() < 100_000);
    let file = std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .append(small)
        .truncate(!small)
        .open(&last.0);
    let _ = file.and_then(|mut file| file.write_all(entry.as_bytes()));
}

fn main() -> eframe::Result<()> {
    if std::env::args().nth(1).as_deref() == Some(updater::CHECK) {
        return Ok(());
    }
    let startup_files = instance::asked(std::env::args_os().skip(1));

    let data_dir = freeink_io::NotebookStore::default_dir().ok();
    let claimed = data_dir.as_deref();
    let instance = match claimed.map(|dir| instance::claim(dir, &startup_files)) {
        Some(None) => return Ok(()),
        claimed => claimed.flatten(),
    };
    if let Some(dir) = &data_dir {
        remember_crashes(dir);
    }
    let start = data_dir.as_deref().map(updater::begin);
    let go_back = || data_dir.as_deref().is_some_and(updater::go_back);
    if start == Some(updater::Start::Broken) && go_back() {
        return Ok(());
    }
    let starting = data_dir.clone();
    let first_notes = match freeink_io::from_store().then(state::copy_first_notes) {
        Some(None) => return Ok(()),
        copied => copied.flatten().unwrap_or(0),
    };
    // The package from the Microsoft Store tells Windows all of this.
    #[cfg(all(windows, not(debug_assertions)))]
    std::thread::spawn(|| {
        if freeink_io::from_store() {
            return;
        }
        if let Ok(program) = std::env::current_exe() {
            let _ = file_type::show_version(&program);
            let _ = file_type::register(&program);
            let _ = file_type::refresh_icons();
        }
    });
    // The Dock shows the icon of the app bundle, which has the empty edge of Mac icons.
    #[cfg(target_os = "macos")]
    let icon = egui::IconData::default();
    #[cfg(not(target_os = "macos"))]
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../../../../assets/app.png"))
        .expect("bundled FreeInk logo");

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(concat!("FreeInk ", env!("CARGO_PKG_VERSION")))
            .with_inner_size([1420.0, 920.0])
            // All of it fits above the taskbar of a small screen at 200%.
            .with_min_inner_size([760.0, 440.0])
            .with_icon(icon),
        renderer: eframe::Renderer::Wgpu,
        // Every frame that waits for the screen makes the ink trail the pen. The default is 2.
        wgpu_options: eframe::egui_wgpu::WgpuConfiguration {
            desired_maximum_frame_latency: Some(1),
            wgpu_setup: graphics::setup(data_dir.as_deref().is_none_or(graphics::uses_card)),
            ..Default::default()
        },
        ..Default::default()
    };

    let run = || {
        eframe::run_native(
            "FreeInk",
            options,
            Box::new(move |cc| {
                let mut app = FreeInkApp::new(cc, startup_files);
                let ctx = cc.egui_ctx.clone();
                app.open_requests = instance
                    .as_ref()
                    .map(|i| i.listen(move || ctx.request_repaint()));
                app.instance = instance;
                app.starting = starting;
                if let Some(shown) = &cc.wgpu_render_state {
                    app.drawn_by = shown.adapter.get_info().name;
                }
                if let Some(updater::Start::CameBack(version)) = start {
                    app.tell_came_back(&version);
                }
                if first_notes > 0 {
                    app.tell_first_notes(first_notes);
                }
                Ok(Box::new(app))
            }),
        )
    };
    let result = catch_unwind(AssertUnwindSafe(run)).unwrap_or_else(|crash| {
        write_crash_log();
        resume_unwind(crash)
    });
    if result.is_err() && go_back() {
        return Ok(());
    }
    // Without a console nobody would see why. The old app shows its own message.
    if let (Err(e), None) = (&result, std::env::var_os("FREEINK_FROM_OLD_APP")) {
        rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Error)
            .set_title("FreeInk")
            .set_description(format!("FreeInk could not start: {e}"))
            .show();
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::tests::app;
    use egui::{Event, Key, Modifiers};
    use freeink_core::{tr, Language, Page, PageTemplate};

    #[test]
    fn a_crash_loses_no_earlier_change() {
        let mut app = app();
        app.create_note("open".into(), PageTemplate::Blank);
        let id = app.notes[1].id.clone().unwrap();
        app.notes[1].title = "changed".into();
        app.touch_note(&id);
        app.current_note_mut().pages.clear(); // a mistake that no frame survives
        let ctx = egui::Context::default();
        let frame = |ctx: &egui::Context| {
            eframe::App::update(&mut app, ctx, &mut eframe::Frame::_new_kittest());
        };
        let crash = catch_unwind(AssertUnwindSafe(|| {
            let _ = ctx.run(Default::default(), frame);
        }));
        assert!(crash.is_err());
        let saved = app.store.as_ref().unwrap().list().unwrap().notes;
        assert!(saved.iter().any(|(note, _)| note.title == "changed"));
    }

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
            (ActiveTool::Pen, state::PALETTE[1])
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

    #[test]
    fn every_text_has_a_vietnamese_translation() {
        let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut folders = [
            "freeink-app/src",
            "freeink-core/src",
            "freeink-io/src",
            "freeink-word/src",
        ]
        .map(|folder| crates.join(folder))
        .to_vec();
        let mut sources = Vec::new();
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    folders.push(path);
                } else if !path.ends_with("tests.rs") {
                    sources.push(std::fs::read_to_string(path).unwrap());
                }
            }
        }
        let starts = [
            ".t(\"",
            ".tf(\"",
            "tr(lang,\"",
            "tr_fmt(app.lang,\"",
            "show_toast(\"",
            "Invalid(\"",
            "Unsupported(\"",
            "Damaged(\"",
            "Invalid(format!(\"",
            "Image(\"",
            "Pdf(\"",
            "Pdf(format!(\"",
        ];
        let mut missing = Vec::new();
        let mut seen = 0;
        for source in sources {
            let code = source.split("#[cfg(test)]").next().unwrap();
            // Without line breaks, a call looks the same however it was formatted.
            let code: String = code.lines().map(str::trim).collect();
            let code = code.replace(", \"", ",\"");
            for start in starts {
                for part in code.split(start).skip(1) {
                    let part = part.replace("\\\"", "\u{1}");
                    let text = part.split('"').next().unwrap().replace('\u{1}', "\"");
                    seen += 1;
                    if freeink_core::tr_message(Language::Vi, &text) == text {
                        missing.push(text);
                    }
                }
            }
        }
        assert!(seen > 150, "only {seen} texts found");
        assert!(missing.is_empty(), "{missing:#?}");
        for (_, paper) in ui::PAPERS {
            assert_ne!(tr(Language::Vi, paper), paper);
        }
    }
}
