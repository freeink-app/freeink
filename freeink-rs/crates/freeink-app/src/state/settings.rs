//! What the app remembers between runs: language, theme, and the ink of each tool.

use crate::canvas::Cursor;
use crate::shortcuts::Letters;
use freeink_core::{hex_to_hsv, hsv_to_hex, Language, PageTemplate};
use freeink_ink::SmoothingLevel;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::ops::RangeInclusive;

use crate::ui::float::FloatTools;

use super::{ActiveTool, ButtonAction, Command, Folder, FreeInkApp, Home, Order, Sorting, PALETTE};

/// Choices remembered between runs.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    lang: Language,
    color: String,
    width: f64,
    pencil: (String, f64),
    highlighter: (String, f64),
    text: (String, f64),
    fountain: (String, f64),
    font: String,
    eraser_width: f64,
    pixel_eraser: bool,
    square_lasso: bool,
    #[serde(rename = "right_tool")]
    right_button: ButtonAction,
    #[serde(rename = "middle_tool")]
    middle_button: ButtonAction,
    double_click: ButtonAction,
    /// Off by default until 1.44, which every computer has saved as `direct_touchpad`.
    #[serde(rename = "touchpad_direct")]
    direct_touchpad: bool,
    /// See `Letters`.
    letters: String,
    follow_text: bool,
    smoothing: SmoothingLevel,
    pressure: bool,
    cursor: Cursor,
    /// None follows the system.
    dark: Option<bool>,
    float: FloatTools,
    tools_hidden: bool,
    simple: bool,
    folders: Vec<Folder>,
    /// The notes in the order that somebody gave them, or empty.
    note_order: Vec<String>,
    pinned: HashSet<String>,
    list_order: Sorting,
    home: Home,
    print_margin: Option<u16>,
    /// The paper of the last new note.
    paper: PageTemplate,
    landscape: bool,
    sidebar_pages: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            lang: Language::En,
            color: PALETTE[0].into(),
            width: 3.0,
            pencil: (PALETTE[0].into(), 2.0),
            highlighter: (PALETTE[2].into(), 4.0),
            text: (PALETTE[0].into(), 22.0),
            fountain: (PALETTE[4].into(), 3.0),
            font: String::new(),
            eraser_width: 20.0,
            pixel_eraser: false,
            square_lasso: false,
            right_button: ButtonAction::Tool(ActiveTool::PixelEraser),
            middle_button: ButtonAction::Tool(ActiveTool::Hand),
            double_click: ButtonAction::Command(Command::Nothing),
            direct_touchpad: true,
            letters: String::new(),
            follow_text: true,
            smoothing: SmoothingLevel::Natural,
            pressure: true,
            cursor: Cursor::Tool,
            dark: None,
            float: FloatTools::default(),
            tools_hidden: false,
            simple: false,
            folders: Vec::new(),
            note_order: Vec::new(),
            pinned: HashSet::new(),
            list_order: Sorting::by(Order::Own),
            home: Home::default(),
            print_margin: None,
            paper: PageTemplate::Ruled,
            landscape: false,
            sidebar_pages: false,
        }
    }
}

/// How large letters can be.
pub const TEXT_SIZES: RangeInclusive<f64> = 8.0..=96.0;

/// The language to start with, before one was chosen.
pub(super) fn system_language() -> Language {
    match sys_locale::get_locale() {
        Some(name) if name.starts_with("vi") && !cfg!(test) => Language::Vi,
        _ => Language::En,
    }
}

impl FreeInkApp {
    /// The pens, the pencil, the highlighter and the text each have their own color and width.
    pub fn use_tool_ink(&mut self) {
        self.inks[self.ink] = (self.color.clone(), self.width);
        if let ActiveTool::Pen | ActiveTool::Fountain | ActiveTool::Pencil = self.tool {
            self.last_pen = self.tool;
        }
        self.ink = match self.tool {
            ActiveTool::Pen | ActiveTool::Shape => 0,
            ActiveTool::Pencil => 1,
            ActiveTool::Highlighter => 2,
            ActiveTool::Text => 3,
            ActiveTool::Fountain => 4,
            _ => return,
        };
        let (color, width) = self.inks[self.ink].clone();
        if color != self.color {
            self.set_color(&color);
        }
        self.width = width;
    }

    /// The width of the tool, or the size of its letters, and what it can be.
    pub fn tool_size(&mut self) -> (&mut f64, RangeInclusive<f64>) {
        match self.tool {
            ActiveTool::PixelEraser => (&mut self.eraser_width, 2.0..=100.0),
            ActiveTool::Text => (&mut self.width, TEXT_SIZES),
            _ => (&mut self.width, 1.0..=24.0),
        }
    }

    /// One step of the `[` and `]` keys.
    pub fn resize_tool(&mut self, direction: f64) {
        let (size, limits) = self.tool_size();
        let step = (*size * 0.2).round().max(1.0);
        *size = (*size + direction * step).clamp(*limits.start(), *limits.end());
        self.restyle.size = true;
    }

    /// Also for the lines that are selected. A Word file has no dashes.
    pub fn toggle_dashes(&mut self) {
        if self.word.is_some() {
            return;
        }
        self.dashed = !self.dashed;
        self.restyle.dashes = true;
    }

    fn settings(&self) -> Settings {
        let mut inks = self.inks.clone();
        inks[self.ink] = (self.color.clone(), self.width);
        let [(color, width), pencil, highlighter, text, fountain] = inks;
        Settings {
            lang: self.lang,
            color,
            width,
            pencil,
            highlighter,
            text,
            fountain,
            font: self.font.clone(),
            eraser_width: self.eraser_width,
            pixel_eraser: self.last_eraser == ActiveTool::PixelEraser,
            square_lasso: self.last_lasso == ActiveTool::SquareLasso,
            right_button: self.right_button,
            middle_button: self.middle_button,
            double_click: self.double_click,
            direct_touchpad: self.direct_touchpad,
            letters: self.letters.write(),
            follow_text: self.follow_text,
            smoothing: self.smoothing,
            pressure: self.pressure,
            cursor: self.cursor,
            dark: self.dark,
            float: self.float.clone(),
            tools_hidden: self.tools_hidden,
            simple: self.simple,
            folders: self.folders.clone(),
            note_order: self.note_order.clone(),
            pinned: self.pinned.clone(),
            list_order: self.list_order,
            home: self.home.clone(),
            print_margin: self.print_margin,
            paper: self.new_note_modal.template,
            landscape: self.new_note_modal.landscape,
            sidebar_pages: self.sidebar_pages,
        }
    }

    pub(super) fn load_settings(&mut self) {
        let saved = self
            .store
            .as_ref()
            .ok()
            .and_then(|st| st.get_meta("settings").ok()?);
        // Unreadable settings are no reason to bother the user: start from the defaults.
        let s: Settings = saved
            .and_then(|json| serde_json::from_str(&json).ok())
            .unwrap_or_else(|| Settings {
                lang: system_language(),
                ..Settings::default()
            });
        self.lang = s.lang;
        self.set_color(&s.color);
        self.width = s.width.clamp(1.0, 24.0);
        let pen = (self.color.clone(), self.width);
        let ink = |(color, width): (String, f64)| (color, width.clamp(1.0, 24.0));
        let text = (s.text.0, s.text.1.clamp(1.0, 200.0));
        let fountain = ink(s.fountain);
        self.inks = [pen, ink(s.pencil), ink(s.highlighter), text, fountain];
        self.ink = 0;
        self.font = s.font;
        self.eraser_width = s.eraser_width.clamp(2.0, 100.0);
        if s.pixel_eraser {
            self.last_eraser = ActiveTool::PixelEraser;
        }
        if s.square_lasso {
            self.last_lasso = ActiveTool::SquareLasso;
        }
        self.right_button = s.right_button;
        self.middle_button = s.middle_button;
        self.double_click = s.double_click;
        self.direct_touchpad = s.direct_touchpad;
        self.letters = Letters::read(&s.letters);
        self.follow_text = s.follow_text;
        self.smoothing = s.smoothing;
        self.pressure = s.pressure;
        self.cursor = s.cursor;
        self.dark = s.dark;
        self.float = s.float;
        self.tools_hidden = s.tools_hidden;
        self.simple = s.simple;
        self.folders = s.folders;
        self.find_folders();
        self.note_order = s.note_order;
        self.pinned = s.pinned;
        self.list_order = s.list_order;
        self.home = s.home;
        self.sort_notes();
        self.print_margin = s.print_margin;
        self.new_note_modal.template = s.paper;
        self.new_note_modal.landscape = s.landscape;
        self.sidebar_pages = s.sidebar_pages;
        self.saved_settings = self.settings();
    }

    /// Call when no button is down, so dragging a slider does not write every step.
    pub fn save_settings(&mut self) {
        let now = self.settings();
        if now == self.saved_settings {
            return;
        }
        if let (Ok(st), Ok(json)) = (&self.store, serde_json::to_string(&now)) {
            let _ = st.set_meta("settings", &json);
        }
        self.saved_settings = now;
    }

    pub fn set_color(&mut self, hex: &str) {
        if let Some(norm) = freeink_core::normalize_hex(hex) {
            self.color = norm.clone();
            if let Ok(hsv) = hex_to_hsv(&norm, self.color_picker.h as f64) {
                self.color_picker.h = hsv.h as f32;
                self.color_picker.s = hsv.s as f32;
                self.color_picker.v = hsv.v as f32;
            }
            self.color_picker.hex_input = norm;
        }
    }

    /// A color for the selection and for what is written next. Who takes one with the eraser or the
    /// hand wants to write again.
    pub fn pick_color(&mut self, hex: &str) {
        use ActiveTool::{Fountain, Hand, Highlighter, ObjectEraser, Pen, Pencil, PixelEraser};
        if matches!(self.tool, ObjectEraser | PixelEraser | Hand) {
            self.tool = [Pen, Pencil, Highlighter, Pen, Fountain][self.ink];
            self.use_tool_ink();
        }
        self.set_color(hex);
        self.restyle.color = true;
    }

    pub fn sync_picker_hex(&mut self) {
        let hex = hsv_to_hex(
            self.color_picker.h as f64,
            self.color_picker.s as f64,
            self.color_picker.v as f64,
        );
        self.color = hex.clone();
        self.color_picker.hex_input = hex;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::tests::app;
    use freeink_io::IoError;

    #[test]
    fn each_tool_keeps_its_own_color_and_width() {
        let mut app = app();
        let mut pick = |tool, set: Option<(&str, f64)>| {
            app.tool = tool;
            app.use_tool_ink();
            let was = (app.color.clone(), app.width);
            if let Some((color, width)) = set {
                app.set_color(color);
                app.width = width;
            }
            was
        };
        let red = || ("#ff0000".to_string(), 5.0);
        pick(ActiveTool::Pen, Some(("#ff0000", 5.0)));
        let first = pick(ActiveTool::Highlighter, Some(("#00ff00", 7.0)));
        assert_eq!(first, (PALETTE[2].to_string(), 4.0));
        assert_eq!(pick(ActiveTool::Lasso, None), ("#00ff00".to_string(), 7.0));
        assert_eq!(pick(ActiveTool::Shape, None), red());
        assert_eq!(pick(ActiveTool::Text, None).1, 22.0, "letter size");
        assert_eq!(pick(ActiveTool::Pen, None), red());

        // A color taken with the eraser is for the pen that was used before it.
        pick(ActiveTool::Highlighter, None);
        pick(ActiveTool::PixelEraser, None);
        app.pick_color("#00ff00");
        assert_eq!((app.tool, app.width), (ActiveTool::Highlighter, 7.0));
        let mut pick = |tool| {
            app.tool = tool;
            app.use_tool_ink();
            app.color.clone()
        };
        assert_eq!(
            (pick(ActiveTool::Pen), pick(ActiveTool::Highlighter)),
            (red().0, "#00ff00".into())
        );

        // Also after a restart, whichever tool was in use.
        app.save_settings();
        app.load_settings();
        app.tool = ActiveTool::Pen;
        app.use_tool_ink();
        assert_eq!((app.color.clone(), app.width), red());
        app.tool = ActiveTool::Highlighter;
        app.use_tool_ink();
        assert_eq!(app.width, 7.0);
    }

    #[test]
    fn settings_are_remembered() {
        let mut app = app();
        app.lang = Language::Vi;
        app.set_color("#db464c");
        app.width = 7.0;
        app.font = "Georgia".into();
        app.pressure = false;
        app.follow_text = false;
        app.dark = Some(false);
        app.float.at = (0.25, 0.);
        app.print_margin = Some(12);
        app.new_note_modal.template = PageTemplate::School;
        (app.sidebar_pages, app.cursor) = (true, Cursor::Dot);
        app.simple = true;
        app.direct_touchpad = false;
        (app.home.is_list, app.list_order) = (true, Sorting::by(Order::Name));
        app.last_eraser = ActiveTool::PixelEraser;
        app.last_lasso = ActiveTool::SquareLasso;
        app.right_button = ButtonAction::Tool(ActiveTool::ObjectEraser);
        app.middle_button = ButtonAction::Command(Command::Undo);
        app.double_click = ButtonAction::Tool(ActiveTool::Lasso);
        app.letters.set(crate::shortcuts::Shortcut::Pen, 'E');
        app.pin_notes(&["first".into()], true);
        app.save_settings();
        let app = FreeInkApp::with_store(app.store.map_err(IoError::Invalid), Vec::new());
        assert_eq!((app.lang, app.width), (Language::Vi, 7.0));
        assert_eq!(app.font, "Georgia");
        assert_eq!(app.color, "#db464c");
        assert!(!app.follow_text && !app.pressure && app.last_eraser == ActiveTool::PixelEraser);
        assert_eq!((app.dark, app.float.at), (Some(false), (0.25, 0.)));
        assert_eq!(app.print_margin, Some(12));
        assert_eq!(app.new_note_modal.template, PageTemplate::School);
        assert_eq!((app.sidebar_pages, app.cursor), (true, Cursor::Dot));
        assert!(app.simple && !app.tools_hidden);
        assert!(!app.direct_touchpad);
        assert!(app.home.is_list && app.list_order.by == Order::Name);
        assert_eq!(app.last_lasso, ActiveTool::SquareLasso);
        let buttons = (app.right_button, app.middle_button, app.double_click);
        let expected = (
            ButtonAction::Tool(ActiveTool::ObjectEraser),
            ButtonAction::Command(Command::Undo),
            ButtonAction::Tool(ActiveTool::Lasso),
        );
        assert_eq!(buttons, expected);
        assert_eq!(app.letters.write(), "EKHPLSTVRDGF");
        assert!(app.pinned.contains("first"));
        // As 1.40 wrote them.
        let old: Settings = serde_json::from_str(r#"{"right_tool":"SquareLasso"}"#).unwrap();
        assert_eq!(
            old.right_button,
            ButtonAction::Tool(ActiveTool::SquareLasso)
        );
        // Nobody chose what was the default until 1.44.
        let old: Settings = serde_json::from_str(r#"{"direct_touchpad":false}"#).unwrap();
        assert!(old.direct_touchpad);

        // Unreadable settings fall back to the defaults.
        app.store
            .as_ref()
            .unwrap()
            .set_meta("settings", "{oops")
            .unwrap();
        let app = FreeInkApp::with_store(app.store.map_err(IoError::Invalid), Vec::new());
        assert_eq!((app.lang, app.width), (Language::En, 3.0));
    }
}
