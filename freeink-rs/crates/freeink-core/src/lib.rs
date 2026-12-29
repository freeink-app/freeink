pub mod color;
mod figure;
pub mod history;
pub mod hit;
mod i18n;
mod image_tools;
pub mod model;
mod paper;
pub mod room;
pub mod runtime;
pub mod split;
pub mod words;

pub use color::{hex_to_hsv, hsv_to_hex, normalize_hex, parse_rgba8, Hsv};
pub use figure::Figure;
pub use history::{HistorySnapshot, HistoryStack};
pub use hit::{
    duplicate_page, hit_item, ink_distance, item_bounds, move_item, point_in_polygon, Face,
    TextHeight,
};
pub use i18n::{tr, tr_fmt, tr_message, Language};
pub use image_tools::{
    place_image, resize_box, stretch_item, transform_image, BoxRect, ResizeHandle,
};
pub use model::{
    stroke_style, ErasureMask, Ink, Item, LibraryBackupEnvelope, Limits, MaskPoint, Note,
    NoteFiles, Page, PageTemplate, PdfPage, ShapeKind, SingleNoteEnvelope, WordFile, LANDSCAPE_H,
    LIMITS, MAX_PAGE_H, PAGE_H, PAGE_W,
};
pub use runtime::{
    check_files, erase_items, fitted_image, parse_backup, parse_page_range, stroke_bounds,
    validate_page, RuntimeError, ValidatedBackup,
};
pub use split::{cut_ink, line_ink, set_dashed, shape_stroke, split_ink};
