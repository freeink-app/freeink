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
mod shortcuts;
mod state;
mod system_cursor;
mod ui;
mod updater;
#[cfg(windows)]
mod window_windows;

use shortcuts::typing;
use state::FreeInkApp;
use std::io::Write;
use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Instant;

impl eframe::App for FreeInkApp {
    fn raw_input_hook(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) {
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
        self.set_clicks(ctx, input);
        #[cfg(windows)]
        {
            self.read_wheel(input);
            self.read_touchpad(ctx, input);
        }
        #[cfg(not(windows))]
        let _ = ctx;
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

    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.work_ms = frame.info().cpu_usage.unwrap_or(0.) * 1e3;
        if ctx.data(|d| d.get_temp(eframe::egui_wgpu::FAILED.into()) == Some(true)) {
            write_crash_log();
            if self.leave_window() {
                open_again();
            }
            std::process::exit(0);
        }
        let run = catch_unwind(AssertUnwindSafe(|| self.frame(ctx)));
        if let Err(crash) = run {
            write_crash_log();
            let _ = catch_unwind(AssertUnwindSafe(|| self.save_pending()));
            resume_unwind(crash);
        }
    }

    fn on_exit(&mut self) {
        self.commit_text_edit();
        // Saving marks the open note even if nothing changed there, so look before.
        let unsent = self.cloud.has_unsent() || self.cloud.is_on() && !self.unsaved.is_empty();
        self.save_all();
        if unsent {
            self.finish_cloud();
        }
        if self.save_error.is_none() {
            self.updater.apply_on_exit();
        }
        if let Some(card) = &self.card {
            card.closed();
        }
    }
}

/// The same app in a new process.
fn open_again() {
    let _ = std::env::current_exe().and_then(|app| std::process::Command::new(app).spawn());
}

impl FreeInkApp {
    /// What egui takes for a click. A tip slides while it taps, and on a small tablet 1 mm is 11
    /// points of the screen. A mouse has less, or it could not select single letters.
    fn set_clicks(&self, ctx: &egui::Context, input: &egui::RawInput) {
        let is_touch = |event: &egui::Event| matches!(event, egui::Event::Touch { .. });
        let touches = ctx.input(|i| i.any_touches()) || input.events.iter().any(is_touch);
        let tip = touches || self.pen_queue.lock().is_ok_and(|queue| !queue.is_empty());
        ctx.options_mut(|o| {
            o.input_options.max_click_dist = if tip { 15. } else { 6. };
            // A long touch opens a menu. Any other press is a click, however slow the hand is.
            o.input_options.max_click_duration = if touches { 0.8 } else { f64::INFINITY };
        });
    }

    fn save_all(&mut self) {
        self.save_settings();
        self.commit_text_edit();
        self.persist_current_note();
        self.autosave_word_file();
        self.finish_printing();
        self.forget_opening();
    }

    /// The graphics card is gone, and with it all that can be drawn here. Returns whether to open a
    /// new window. It sends to the cloud what this one did not.
    fn leave_window(&mut self) -> bool {
        self.save_all();
        self.instance = None;
        self.card.as_ref().is_some_and(graphics::Watch::lost)
    }

    fn frame(&mut self, ctx: &egui::Context) {
        self.note_shown(ctx);
        let now = Instant::now();
        let gap = now.duration_since(self.last_frame_at).as_secs_f64() * 1000.0;
        self.last_frame_at = now;
        // Nothing is drawn while nothing moves: that is no slow frame.
        if gap > 250. {
            self.frame_gaps.clear();
        } else {
            self.frame_gaps.push_back(gap);
            if self.frame_gaps.len() > 120 {
                self.frame_gaps.pop_front();
            }
        }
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
                if let Some(card) = &self.card {
                    card.shown();
                }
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

    fn apply_theme(&self, ctx: &egui::Context) {
        ui::set_edges(ctx, self.simple);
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
            self.sidebar_open = ctx.screen_rect().width() >= 1100. && !self.simple;
        }
        self.apply_theme(ctx);
        // The sidebar comes first: its edge is one line from the top of the window to the bottom.
        ui::sidebar::draw_sidebar(self, ctx);
        match self.is_simple() {
            true => ui::simple::draw_bar(self, ctx),
            false => ui::topbar::draw_topbar(self, ctx),
        }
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
            self.sidebar_open &= !self.is_simple();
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

    let watched = data_dir.as_deref().filter(|_| cfg!(windows));
    let card = watched.map(graphics::Watch::begin);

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
                app.card = card;
                if let Some(shown) = &cc.wgpu_render_state {
                    let by = shown.adapter.get_info();
                    app.drawn_by = format!("{} ({} {})", by.name, by.backend, by.driver);
                }
                if app.card.as_ref().is_some_and(|card| card.gave_up) {
                    app.tell_card_off();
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
    let from_old_app = std::env::var_os("FREEINK_FROM_OLD_APP");
    if let (Err(eframe::Error::Wgpu(_)), None, Some(dir)) = (&result, &from_old_app, watched) {
        if graphics::failed(dir) {
            open_again();
            return Ok(());
        }
    }
    // Without a console nobody would see why. The old app shows its own message.
    if let (Err(e), None) = (&result, from_old_app) {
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
    use freeink_core::{tr, Language, PageTemplate};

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
    fn a_lost_graphics_card_loses_no_change() {
        let mut app = app();
        app.create_note("open".into(), PageTemplate::Blank);
        app.current_note_mut().title = "changed".into();
        assert!(!app.leave_window(), "nothing watches the card in a test");
        let saved = app.store.as_ref().unwrap().list().unwrap().notes;
        assert!(saved.iter().any(|(note, _)| note.title == "changed"));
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
