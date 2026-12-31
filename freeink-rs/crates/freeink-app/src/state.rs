//! What the app knows. Each file in `state/` holds one part of what it does.

use crate::shortcuts::{Letters, Shortcut};
use eframe::egui::{TextureHandle, Vec2};
use freeink_core::{
    hex_to_hsv, tr, tr_fmt, tr_message, Figure, HistorySnapshot, HistoryStack, Language, MaskPoint,
    Note, Page, PageTemplate, ShapeKind,
};
use freeink_ink::{InkTool, SmoothingLevel};
use freeink_input::{InputSource, LiveStrokeBuffer, PalmRejector, PenQueue, PointerEvent};
use freeink_io::{open_library, sanitize_file_name, IoError, NotebookStore, OpenedLibrary};
use freeink_render::{ExportBackground, ExportImageFormat, RenderResources};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use uuid::Uuid;

mod backup;
mod clipboard;
mod cloud;
#[cfg(test)]
pub use cloud::tests as cloud_tests;
pub use cloud::{history::HistoryWindow, View};
mod export;
mod files;
mod first_notes;
mod folders;
mod full_screen;
mod items;
mod notes;
mod old_notes;
mod order;
pub mod overview;
mod pages;
pub mod report;
mod room;
#[cfg(test)]
pub use room::tests::open as open_exam;
mod selection;
mod settings;
mod tabs;
mod thumbs;
mod trash;
mod update;
mod word;

pub use export::{ExportModalState, ExportTab, FreeInkScope, ImageScope, PdfScope};
pub use first_notes::copy_first_notes;
pub use folders::{Folder, Naming};
pub use items::TextEditSession;
pub use old_notes::OLD_LIBRARY;
pub use order::{name_key, plain, Home, Order, Sorting};
pub use pages::{PageTurn, PageView, PAGE_MARGIN};
pub use selection::{handles, is_selected, Drag, Restyle};
pub use settings::Settings;
pub use word::{Edit, WordDoc};

pub const PALETTE: &[&str] = &[
    "#262e3a", "#db464c", "#f0a829", "#49b976", "#397cda", "#9359cb", "#ec78ad", "#ffffff",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ActiveTool {
    Pen,
    Fountain,
    Pencil,
    Highlighter,
    ObjectEraser,
    PixelEraser,
    Lasso,
    SquareLasso,
    Shape,
    Text,
    Hand,
}

impl ActiveTool {
    pub fn is_lasso(self) -> bool {
        matches!(self, Self::Lasso | Self::SquareLasso)
    }

    /// Its name for `tr`, with its kind.
    pub fn name(self) -> &'static str {
        match self {
            Self::Pen => "Pen",
            Self::Fountain => "Fountain pen",
            Self::Pencil => "Pencil",
            Self::Highlighter => "Highlighter",
            Self::ObjectEraser => "Stroke eraser",
            Self::PixelEraser => "Partial eraser",
            Self::Lasso => "Free lasso",
            Self::SquareLasso => "Square lasso",
            Self::Shape => "Shapes",
            Self::Text => "Text",
            Self::Hand => "Pan",
        }
    }
}

/// What a button of the mouse or the pen can do besides taking a tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Command {
    Nothing,
    Undo,
    Redo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(untagged)] // up to 1.40 the settings had only the name of a tool
pub enum ButtonAction {
    Tool(ActiveTool),
    Command(Command),
}

impl ButtonAction {
    pub fn name(self) -> &'static str {
        match self {
            Self::Tool(tool) => tool.name(),
            Self::Command(Command::Nothing) => "None",
            Self::Command(Command::Undo) => "Undo",
            Self::Command(Command::Redo) => "Redo",
        }
    }
}

/// The tool of a key that is down, and the one to go back to.
#[derive(Debug, Clone, Copy)]
pub struct HeldTool {
    pub key: egui::Key,
    pub tool: ActiveTool,
    pub before: ActiveTool,
    pub since: f64,
    /// The user pressed on the canvas with this tool, including a pan.
    pub used: bool,
}

#[derive(Debug, Clone)]
pub struct LinkedFile {
    pub path: PathBuf,
    pub dirty: bool,
    /// The `fingerprint` of the file when it was last read or written here.
    pub seen: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ToastItem {
    pub message: String,
    pub reveal_path: Option<PathBuf>,
    pub open_path: Option<PathBuf>,
    /// Offer to restart into the downloaded update.
    pub update: bool,
    pub expires_at: Instant,
}

pub struct ColorPickerState {
    pub open: bool,
    pub h: f32,
    pub s: f32,
    pub v: f32,
    pub hex_input: String,
}

pub struct NewNoteModalState {
    pub open: bool,
    pub title: String,
    pub template: PageTemplate,
    pub landscape: bool,
    /// Where the note goes.
    pub folder: Option<String>,
}

pub struct RenameModalState {
    pub open: bool,
    pub naming: Naming,
    pub title: String,
}

/// PDFs that need a password. The last one is asked for first.
#[derive(Default)]
pub struct PasswordModal {
    pub files: Vec<PathBuf>,
    pub password: String,
    pub wrong: bool,
}

pub struct FreeInkApp {
    /// `Err` holds why the database cannot be used; nothing is saved then.
    pub store: Result<NotebookStore, String>,
    pub notes: Vec<Note>,
    pub folders: Vec<Folder>,
    /// The notes in the order that somebody gave them. Empty: the last changed one is first.
    pub note_order: Vec<String>,
    /// Ids of notes that are always first. Like the order, only on this computer.
    pub pinned: HashSet<String>,
    /// How the sidebar sorts the notes.
    pub list_order: Sorting,
    pub home: Home,
    /// When each note was last opened on this computer.
    pub opened: HashMap<String, i64>,
    pub current_note_idx: usize,
    pub tabs: Vec<tabs::Tab>,
    /// The tab of the open note. None shows the start page.
    pub tab: Option<usize>,
    pub current_page_idx: usize,
    /// The Word file of the open note, if it is one.
    pub word: Option<WordDoc>,
    pub linked_files: HashMap<String, LinkedFile>,
    pub history: HistoryStack,
    /// That of the note that was open before, for somebody who goes to and fro. Only of one: it
    /// keeps all pages in memory.
    pub left: Option<(String, HistoryStack)>,
    pub lang: Language,

    pub resources: RenderResources,
    /// Rendered pages near the viewport, by page index.
    pub views: HashMap<usize, PageView>,
    pub thumbs: thumbs::Thumbs,
    /// Canvas size on screen, set every frame.
    pub view_size: Vec2,

    pub tool: ActiveTool,
    pub last_eraser: ActiveTool,
    pub last_lasso: ActiveTool,
    pub last_pen: ActiveTool,
    /// What the right button does. A tool is there while the button is held down.
    pub right_button: ButtonAction,
    pub middle_button: ButtonAction,
    /// What two quick clicks do, which many pens have on a button. A tool stays until the next two,
    /// or only until the second one is let go, if that is held down.
    pub double_click: ButtonAction,
    /// Windows says how the fingers on a touchpad move the page. Otherwise they are a mouse wheel.
    pub direct_touchpad: bool,
    /// Precision touchpads do not come as a wheel, so whatever does is one.
    pub wheel_is_no_touchpad: bool,
    #[cfg(windows)]
    touchpad: Option<freeink_input::touchpad_windows::Touchpad>,
    /// The tool before that one.
    pub before_double: ActiveTool,
    pub letters: Letters,
    /// This shortcut gets the next letter that is pressed, in the settings.
    pub new_letter: Option<Shortcut>,
    /// Where and when the last click was, while a second one can follow.
    pub last_click: Option<(egui::Pos2, f64)>,
    /// A click on the page is done, but a second one may still make something else of it.
    pub click_waits: bool,
    /// The second press of a double click, in page coordinates, until it moves or is let go.
    pub second_press: Option<PointerEvent>,
    /// A tool for as long as its key is held down.
    pub held_tool: Option<HeldTool>,
    /// The tool of the right or middle button, or of the other end of the pen, in the gesture it began.
    pub own_tool: Option<ActiveTool>,
    /// The tool that is back after a lasso was held down. What that caught can be moved with it.
    pub back_from_lasso: Option<ActiveTool>,
    pub figure: Figure,
    /// New lines of the pen, the pencil and the shapes are dashed.
    pub dashed: bool,
    /// The highlighter marks whole words where there is text.
    pub follow_text: bool,
    /// Color and width of the tool in use. For text, the width is the letter size.
    pub color: String,
    pub width: f64,
    /// The font of a text, empty for the usual one.
    pub font: String,
    pub fonts: crate::ui::fonts::FontList,
    /// What each tool goes back to: pen and shapes, pencil, highlighter, text.
    pub inks: [(String, f64); 5],
    /// The one `color` and `width` belong to.
    pub ink: usize,
    pub eraser_width: f64,
    pub smoothing: SmoothingLevel,
    pub pressure: bool,
    /// The pointer over the page.
    pub cursor: crate::canvas::Cursor,
    /// What the system shall show as the pointer after this frame.
    pub cursor_shapes: Vec<egui::epaint::ClippedShape>,
    pub system_cursor: crate::system_cursor::SystemCursor,
    /// The theme; None follows the system.
    pub dark: Option<bool>,
    /// The button that floats over the page.
    pub float: crate::ui::float::FloatTools,
    /// The tools are in the bar at the top, see `is_compact`.
    pub tools_hidden: bool,
    /// One row above the page and nothing else, see `ui::simple`.
    pub simple: bool,
    /// Whether the colors and the width are open below that bar.
    pub ink_open: bool,
    pub full_screen: Option<full_screen::FullScreen>,
    pub saved_settings: Settings,
    pub ruler: bool,
    /// The Shift key makes the line in progress straight.
    pub straight: bool,
    pub ruler_place: crate::canvas::Ruler,
    /// The side of the ruler that the line in progress follows.
    pub ruler_side: Option<crate::canvas::Side>,
    pub zoom: f32,
    /// Pages are redrawn at the new size once zooming pauses.
    pub zoomed_at: Instant,
    /// How long a frame draws pages that come into view. With none, as in some tests, they come in
    /// as many steps as on the slowest computer.
    pub page_time: Duration,
    layout: std::cell::OnceCell<pages::PageLayout>,
    pub page_turn: Option<PageTurn>,
    pub glide: pages::Glide,
    /// How much further a notch of the wheel goes than the 40 points of egui.
    pub notch: f32,
    pub beat: crate::ui::motion::Beat,
    /// All pages at once instead of the page area.
    pub overview: Option<overview::Overview>,
    /// How far the reader scrolled on after the last page.
    pulled: f32,
    pub pan: Vec2,

    pub logo: Option<TextureHandle>,
    pub sidebar_open: bool,
    /// It shows the pages of the open note instead of all notes.
    pub sidebar_pages: bool,
    pub search_query: String,
    /// The search field gets the keyboard as soon as it is there.
    pub to_search: bool,
    pub selection: HashSet<String>,
    /// Command or Ctrl was down when the gesture began: the lasso adds to the selection.
    pub adds: bool,
    /// Notes that were clicked with Command or Ctrl in the sidebar, to move them together.
    pub marked: HashSet<String>,
    pub live_stroke: Option<LiveStrokeBuffer>,
    pub live_tool: InkTool,
    /// Where its line ends, on the page.
    pub ink_tip: Vec2,
    pub live_erase_pts: Vec<MaskPoint>,
    pub live_shape: Option<((f64, f64), (f64, f64))>,
    pub live_lasso: Vec<(f64, f64)>,
    pub marking: Option<crate::canvas::Marking>,
    pub copied: Option<clipboard::Copied>,
    /// What was changed in the toolbar, for what is selected.
    pub restyle: Restyle,
    /// Moving or resizing the selection.
    pub drag: Option<Drag>,
    /// The pointer went down on the canvas and has not been lifted.
    pub drawing: Option<InputSource>,
    /// The pages before the object eraser took the first thing in this gesture. They become an
    /// undo step when it ends.
    pub before_erasing: Option<HistorySnapshot>,
    /// Where the object eraser was last.
    pub erase_from: (f64, f64),
    /// Tool of the gesture in progress: the pen's eraser end overrides `tool`.
    pub gesture_tool: ActiveTool,
    pub pen_queue: PenQueue,
    pub palm: PalmRejector,
    pub last_sample: Option<PointerEvent>,
    pub text_edit: Option<TextEditSession>,

    pub export_modal: ExportModalState,
    pub color_picker: ColorPickerState,
    pub new_note_modal: NewNoteModalState,
    pub rename_modal: RenameModalState,
    pub password_modal: PasswordModal,
    /// The window with the deleted notes, and what it shows.
    pub trash: Option<Vec<freeink_io::Trashed>>,
    pub show_help: bool,
    /// The window with the settings, and what it shows of them.
    pub settings: Option<crate::ui::settings::Group>,
    pub show_shortcuts: bool,
    /// The step of the tour that is shown.
    pub tour: Option<usize>,
    pub printing: Option<crate::print::Printing>,
    pub print_dialog: Option<crate::print::PrintDialog>,
    pub print_backs: Option<crate::print::Backs>,
    /// How the sheets lay in the printer for their back sides the last time.
    pub last_sheet_on_top: bool,
    /// The printer of the last job, until the app closes.
    pub last_printer: Option<String>,
    /// Millimetres between the edge of the paper and the pages. `None` is what the printer needs.
    pub print_margin: Option<u16>,
    /// Ids of notes with changes not yet in the database.
    pub unsaved: HashSet<String>,
    /// When the oldest unsaved change was made.
    pub unsaved_since: Option<Instant>,
    pub backup: backup::Backup,
    pub cloud: cloud::Cloud,
    pub report: report::Report,
    /// When `autosave` writes next.
    pub save_due: Option<Instant>,
    pub save_error: Option<String>,
    pub toast: Option<ToastItem>,

    /// Files that later starts of the app were asked to open.
    pub open_requests: Option<Receiver<Vec<PathBuf>>>,
    pub instance: Option<crate::instance::Instance>,
    /// Where and what to tell the old app about its notes.
    pub old_notes_report: Option<(PathBuf, String)>,

    pub updater: crate::updater::UpdaterController,
    /// The folder of the notes, until the window was shown for the first time.
    pub starting: Option<PathBuf>,
    /// Looks whether the graphics card can draw the window.
    pub card: Option<crate::graphics::Watch>,
    pub should_close_for_update: bool,
    /// The open note, and whether a frame with it was shown.
    pub shown: (Option<String>, bool),
    /// The window has been drawn once.
    pub laid_out: bool,

    /// For `paste_requested`.
    pub command_at: Option<f64>,
    pub v_pressed: bool,

    pub show_hud: bool,
    /// The graphics card, or the driver of Windows that needs none.
    pub drawn_by: String,
    pub last_frame_at: Instant,
    /// In ms between the last frames, while something moved.
    pub frame_gaps: VecDeque<f64>,
    /// What the app itself needed for the last frame.
    pub work_ms: f32,
    pub wet_draw_us: u128,
    pub input_count_window: usize,
    pub input_hz: f64,
    pub input_window_start: Instant,
}

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

pub fn new_id() -> String {
    Uuid::new_v4().to_string()
}

pub fn doc_stem(title: &str) -> String {
    sanitize_file_name(title, "FreeInk Note")
}

impl FreeInkApp {
    pub fn new(cc: &eframe::CreationContext<'_>, startup_files: Vec<PathBuf>) -> Self {
        let library = NotebookStore::default_path().and_then(|path| {
            crate::cloud::catch_up(&path);
            open_library(&path)
        });
        let mut app = Self::with_library(library, startup_files);
        let ctx = cc.egui_ctx.clone();
        app.resources.pdfs.wake = Some(Arc::new(move || ctx.request_repaint()));
        crate::ui::configure(&cc.egui_ctx, &app.resources);
        if crate::ui::motion::unwanted() {
            cc.egui_ctx
                .all_styles_mut(|style| style.animation_time = 0.);
        }
        #[cfg(windows)]
        {
            use eframe::wgpu::rwh::{HasWindowHandle, RawWindowHandle};
            if let Ok(RawWindowHandle::Win32(w)) = cc.window_handle().map(|h| h.as_raw()) {
                // SAFETY: eframe creates the app on the thread that owns this live window.
                unsafe {
                    freeink_input::win32::install_pointer_subclass(
                        w.hwnd.get(),
                        app.pen_queue.clone(),
                    );
                    crate::window_windows::prepare(w.hwnd.get());
                    app.system_cursor.install(w.hwnd.get() as *mut _);
                    let ctx = cc.egui_ctx.clone();
                    // Without it, a touchpad remains a mouse wheel.
                    app.touchpad = freeink_input::touchpad_windows::Touchpad::new(
                        w.hwnd.get(),
                        Arc::new(move || ctx.request_repaint()),
                    )
                    .ok();
                };
            }
        }
        #[cfg(target_os = "macos")]
        {
            use eframe::wgpu::rwh::{HasWindowHandle, RawWindowHandle};
            if let Ok(RawWindowHandle::AppKit(w)) = cc.window_handle().map(|h| h.as_raw()) {
                // SAFETY: eframe creates the app on the main thread, with this live view.
                unsafe {
                    freeink_input::mac::install_pen_monitor(w.ns_view, app.pen_queue.clone());
                    app.system_cursor.install(w.ns_view.as_ptr());
                }
            }
        }
        app
    }

    /// The wheel follows the settings of Windows, also when they change while the app runs.
    #[cfg(windows)]
    pub fn read_wheel(&mut self, input: &egui::RawInput) {
        use windows::Win32::UI::WindowsAndMessaging::*;
        let is_wheel = |event: &egui::Event| matches!(event, egui::Event::MouseWheel { .. });
        if !input.events.iter().any(is_wheel) {
            return;
        }
        let mut lines = 3_u32;
        let place = Some((&raw mut lines).cast());
        let flags = SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0);
        // SAFETY: this question writes one number.
        let asked = unsafe { SystemParametersInfoW(SPI_GETWHEELSCROLLLINES, 0, place, flags) };
        self.set_wheel_lines(asked.map_or(3, |()| lines));
    }

    /// Fingers on a touchpad come to egui as they do on a Mac: as points, not as steps of a wheel.
    #[cfg(windows)]
    pub fn read_touchpad(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) {
        use freeink_input::touchpad_windows::Step;
        let Some(touchpad) = &mut self.touchpad else {
            return;
        };
        self.wheel_is_no_touchpad = touchpad.set_on(self.direct_touchpad);
        let event = touchpad.step().map(|step| match step {
            Step::Scroll(x, y) => egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(x, y) / ctx.pixels_per_point(),
                modifiers: input.modifiers,
            },
            Step::Zoom(zoom) => egui::Event::Zoom(zoom),
        });
        input.events.extend(event);
        if touchpad.is_busy() {
            ctx.request_repaint();
        }
    }

    pub fn is_dialog_open(&self) -> bool {
        self.new_note_modal.open
            || self.rename_modal.open
            || !self.password_modal.files.is_empty()
            || self.export_modal.open
            || self.trash.is_some()
            || self.show_help
            || self.settings.is_some()
            || self.show_shortcuts
            || self.tour.is_some()
            || self.print_dialog.is_some()
            || self.asks_for_backs()
            || self.backup.dialog_open
            || self.cloud.dialog_open
            || self.cloud.history.is_some()
            || self.cloud.share.is_some()
            || self.cloud.opening.is_some()
            || self.report.open
    }

    #[cfg(test)]
    pub(crate) fn with_store(
        store: Result<NotebookStore, IoError>,
        startup_files: Vec<PathBuf>,
    ) -> Self {
        let opened = store.and_then(|store| {
            Ok(OpenedLibrary {
                library: store.list()?,
                store,
                replaced: None,
                lost: false,
                away: None,
            })
        });
        Self::with_library(opened, startup_files)
    }

    fn with_library(opened: Result<OpenedLibrary, IoError>, startup_files: Vec<PathBuf>) -> Self {
        let (store, library, replaced, lost, away) = match opened {
            Ok(o) => (Ok(o.store), Some(o.library), o.replaced, o.lost, o.away),
            Err(e) => (Err(e.to_string()), None, None, false, None),
        };
        let mut notes = Vec::new();
        let mut linked_files = HashMap::new();
        // Notes edited after their own .freeink file was last saved.
        let changed: Vec<String> = store
            .as_ref()
            .ok()
            .and_then(|st| serde_json::from_str(&st.get_meta("changed_links").ok()??).ok())
            .unwrap_or_default();
        let mut versions: HashMap<String, String> = store
            .as_ref()
            .ok()
            .and_then(|st| serde_json::from_str(&st.get_meta("linked_versions").ok()??).ok())
            .unwrap_or_default();
        let mut initial_current_id: Option<String> = None;

        let mut skipped = 0;
        if let Some(library) = library {
            initial_current_id = library.current_id;
            skipped = library.skipped;
            for (note, linked) in library.notes {
                if let (Some(id), Some(path)) = (&note.id, linked) {
                    let link = LinkedFile {
                        path,
                        dirty: changed.contains(id),
                        seen: versions.remove(id),
                    };
                    linked_files.insert(id.clone(), link);
                }
                notes.push(note);
            }
        }

        let is_new_library = notes.is_empty();
        if is_new_library {
            let mut note = Note::welcome(new_id(), now_ms());
            note.ensure_page_ids(new_id);
            notes.push(note);
        }

        let mut current_note_idx = initial_current_id
            .as_deref()
            .and_then(|cid| notes.iter().position(|n| n.id.as_deref() == Some(cid)))
            .unwrap_or(0);

        let account = store.as_ref().ok().and_then(|st| st.path());
        let account = account.and_then(|library| crate::cloud::Account::load(&library));
        let now = Instant::now();
        let default_color = PALETTE[0].to_string();
        let hsv = hex_to_hsv(&default_color, 0.0).unwrap_or(freeink_core::Hsv {
            h: 215.0,
            s: 0.35,
            v: 0.23,
        });
        let mut app = Self {
            store,
            notes,
            folders: Vec::new(),
            note_order: Vec::new(),
            pinned: HashSet::new(),
            list_order: Sorting::by(Order::Own),
            home: Home::default(),
            opened: HashMap::new(),
            current_note_idx,
            tabs: Vec::new(),
            tab: None,
            current_page_idx: 0,
            word: None,
            linked_files,
            history: HistoryStack::new(),
            left: None,
            lang: Language::En,
            resources: RenderResources::new(),
            views: HashMap::new(),
            thumbs: Default::default(),
            view_size: Vec2::ZERO,
            tool: ActiveTool::Pen,
            last_eraser: ActiveTool::ObjectEraser,
            last_lasso: ActiveTool::Lasso,
            last_pen: ActiveTool::Pen,
            right_button: ButtonAction::Tool(ActiveTool::PixelEraser),
            middle_button: ButtonAction::Tool(ActiveTool::Hand),
            double_click: ButtonAction::Command(Command::Nothing),
            direct_touchpad: true,
            wheel_is_no_touchpad: false,
            #[cfg(windows)]
            touchpad: None,
            before_double: ActiveTool::Pen,
            letters: Letters::default(),
            new_letter: None,
            last_click: None,
            click_waits: false,
            second_press: None,
            held_tool: None,
            own_tool: None,
            back_from_lasso: None,
            follow_text: true,
            figure: Figure::Known(ShapeKind::Line),
            dashed: false,
            color: default_color.clone(),
            width: 3.0,
            inks: Default::default(),
            font: String::new(),
            fonts: Default::default(),
            ink: 0,
            eraser_width: 20.0,
            smoothing: SmoothingLevel::Natural,
            pressure: true,
            cursor: Default::default(),
            cursor_shapes: Vec::new(),
            system_cursor: Default::default(),
            dark: None,
            float: Default::default(),
            tools_hidden: false,
            simple: false,
            ink_open: false,
            full_screen: None,
            saved_settings: Settings::default(),
            ruler: false,
            straight: false,
            ruler_place: Default::default(),
            ruler_side: None,
            zoom: 1.0,
            zoomed_at: now,
            page_time: Duration::from_millis(8),
            layout: Default::default(),
            page_turn: None,
            glide: Default::default(),
            notch: 1.,
            beat: Default::default(),
            overview: None,
            pulled: 0.,
            pan: Vec2::ZERO,
            logo: None,
            sidebar_open: false,
            sidebar_pages: false,
            search_query: String::new(),
            to_search: false,
            selection: HashSet::new(),
            adds: false,
            marked: HashSet::new(),
            live_stroke: None,
            live_tool: InkTool::Pen,
            ink_tip: Vec2::ZERO,
            live_erase_pts: Vec::new(),
            live_shape: None,
            marking: None,
            live_lasso: Vec::new(),
            copied: None,
            restyle: Restyle::default(),
            drag: None,
            drawing: None,
            before_erasing: None,
            erase_from: (0.0, 0.0),
            gesture_tool: ActiveTool::Pen,
            pen_queue: PenQueue::default(),
            palm: PalmRejector::new(500.0),
            last_sample: None,
            text_edit: None,
            export_modal: ExportModalState {
                open: false,
                tab: ExportTab::Pdf,
                filename: "FreeInk Note".into(),
                pdf_scope: PdfScope::All,
                pdf_range: "1".into(),
                pdf_range_error: String::new(),
                pdf_include_bg: true,
                img_scope: ImageScope::Current,
                img_format: ExportImageFormat::Png,
                img_scale: 2.0,
                img_bg: ExportBackground::Paper,
                freeink_scope: FreeInkScope::Current,
            },
            color_picker: ColorPickerState {
                open: false,
                h: hsv.h as f32,
                s: hsv.s as f32,
                v: hsv.v as f32,
                hex_input: default_color,
            },
            new_note_modal: NewNoteModalState {
                open: false,
                title: "Untitled note".into(),
                template: PageTemplate::Ruled,
                landscape: false,
                folder: None,
            },
            password_modal: PasswordModal::default(),
            rename_modal: RenameModalState {
                open: false,
                naming: Naming::Nothing,
                title: String::new(),
            },
            trash: None,
            show_help: false,
            settings: None,
            show_shortcuts: false,
            tour: None,
            printing: None,
            print_dialog: None,
            print_backs: None,
            last_sheet_on_top: false,
            last_printer: None,
            print_margin: None,
            unsaved: HashSet::new(),
            unsaved_since: None,
            backup: backup::Backup::new(),
            cloud: cloud::Cloud::new(account),
            report: Default::default(),
            save_due: None,
            save_error: None,
            toast: None,
            open_requests: None,
            instance: None,
            old_notes_report: None,
            updater: crate::updater::UpdaterController::new(),
            starting: None,
            card: None,
            should_close_for_update: false,
            shown: Default::default(),
            laid_out: false,
            command_at: None,
            v_pressed: false,
            show_hud: false,
            drawn_by: String::new(),
            last_frame_at: now,
            frame_gaps: VecDeque::new(),
            work_ms: 0.0,
            wet_draw_us: 0,
            input_count_window: 0,
            input_hz: 0.0,
            input_window_start: now,
        };

        app.load_settings();
        current_note_idx = app.current_note_idx;
        if is_new_library {
            let lang = app.lang;
            let note = &mut app.notes[0];
            note.title = tr(lang, &note.title);
            for item in &mut note.pages[0].items {
                if let freeink_core::Item::Text { text, .. } = std::sync::Arc::make_mut(item) {
                    *text = tr(lang, text);
                }
            }
            app.persist_current_note();
        }
        let crashed = app.pass_over_crash(&mut current_note_idx);
        let was_home = app.load_tabs();
        app.load_opened();
        app.activate_note(current_note_idx);
        if was_home {
            app.go_home();
        }
        app.take_over_word_copies();
        app.open_asked(startup_files);
        let mut warnings = Vec::new();
        let mut damaged_file = None;
        if app.store.is_err() {
            warnings.push(app.t("Could not open your saved notes. Changes are not being saved; use Save to .freeink file to keep them."));
        }
        if let Some((day, damaged)) = replaced {
            let text = match damaged {
                Some(_) => "Your notes were damaged, so FreeInk opened its backup of {day}. The damaged file was kept.",
                None => "The file with your notes was lost, so FreeInk opened its backup of {day}.",
            };
            warnings.push(app.tf(text, "day", day));
            damaged_file = damaged;
        }
        if lost {
            let text =
                "The file with your notes was lost, and no backup with notes could be opened.";
            warnings.push(app.t(text));
        }
        if let Some(folder) = away {
            let text = "A good copy may still be in {folder}: connect that drive, choose Import, and open the newest one. New backups will no longer be saved there.";
            warnings.push(app.tf(text, "folder", folder.display()));
        }
        if skipped > 0 {
            let text = "{count} damaged notes could not be opened. They were left untouched in the database.";
            warnings.push(app.tf(text, "count", skipped));
        }
        // A file at the start may have opened that note again.
        if let Some((_, title)) = crashed.filter(|(id, _)| app.current_note().id != *id) {
            let text =
                "FreeInk closed unexpectedly while opening \"{title}\", so another note was opened instead.";
            warnings.push(app.tf(text, "title", title));
        }
        if !warnings.is_empty() {
            app.show_toast(warnings.join(" "), damaged_file, None);
            if let Some(toast) = &mut app.toast {
                toast.expires_at = Instant::now() + Duration::from_secs(20);
            }
        }
        app
    }

    pub fn t(&self, key: &str) -> String {
        tr(self.lang, key)
    }

    pub fn tf(&self, key: &str, name: &str, value: impl ToString) -> String {
        tr_fmt(self.lang, key, &[(name, &value.to_string())])
    }

    /// The open note as it is in the library: that of a Word file has blank pages.
    pub fn library_note(&self) -> &Note {
        &self.notes[self.current_note_idx.min(self.notes.len() - 1)]
    }

    /// The open note. That of a Word file has the pages of the file, but no title.
    pub fn current_note(&self) -> &Note {
        if let Some(word) = &self.word {
            return &word.note;
        }
        self.library_note()
    }

    pub fn current_note_mut(&mut self) -> &mut Note {
        self.layout.take();
        if let Some(word) = &mut self.word {
            return &mut word.note;
        }
        let idx = self.current_note_idx.min(self.notes.len() - 1);
        &mut self.notes[idx]
    }

    pub fn current_page(&self) -> &Page {
        let n = self.current_note();
        &n.pages[self.current_page_idx.min(n.pages.len() - 1)]
    }

    pub fn current_page_mut(&mut self) -> &mut Page {
        let p = self.current_page_idx;
        let n = self.current_note_mut();
        let idx = p.min(n.pages.len() - 1);
        &mut n.pages[idx]
    }

    pub fn current_link(&self) -> Option<&LinkedFile> {
        let id = self.current_note().id.as_deref()?;
        self.linked_files.get(id)
    }

    pub fn show_toast(
        &mut self,
        message: impl Into<String>,
        reveal: Option<PathBuf>,
        open: Option<PathBuf>,
    ) {
        let message = tr_message(self.lang, &message.into());
        let buttons = if reveal.is_some() || open.is_some() {
            3
        } else {
            0
        };
        // Long messages, mostly errors, need more time to read.
        let dur = 3 + buttons + message.chars().count() as u64 / 25;
        self.toast = Some(ToastItem {
            message,
            reveal_path: reveal,
            open_path: open,
            update: false,
            expires_at: Instant::now() + Duration::from_secs(dur),
        });
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use freeink_core::Item;

    pub(crate) fn app() -> FreeInkApp {
        FreeInkApp::with_store(NotebookStore::open_in_memory(), Vec::new())
    }

    pub(crate) fn typing(item_id: Option<String>, text: &str) -> Option<TextEditSession> {
        Some(TextEditSession {
            item_id: item_id.unwrap_or_else(new_id),
            x: 10.0,
            y: 10.0,
            w: 200.0,
            size: 22.0,
            weight: 400,
            font: String::new(),
            color: "#000000".into(),
            text: text.into(),
            rect: egui::Rect::NOTHING,
            link_was_saved: false,
            room: None,
            follow: false,
            click: None,
        })
    }

    pub(crate) fn has_text(note: &Note, wanted: &str) -> bool {
        note.pages
            .iter()
            .flat_map(|p| &p.items)
            .any(|i| matches!(&**i, Item::Text { text, .. } if text == wanted))
    }
}
