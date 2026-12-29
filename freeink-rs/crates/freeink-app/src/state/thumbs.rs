//! Small pictures of the pages for the list in the sidebar, which stands beside the page.

use super::{FreeInkApp, PageView};
use eframe::egui;
use freeink_render::PdfPictures;
use std::collections::HashMap;
use std::mem::swap;
use std::ops::Range;
use std::time::{Duration, Instant};

/// Pictures of so many pages before and after those in the list are kept.
const KEPT: usize = 12;

/// Typing in a Word file goes on for longer than that between two letters.
const WORD_RESTS: Duration = Duration::from_millis(500);

#[derive(Default)]
pub struct Thumbs {
    pub views: HashMap<usize, PageView>,
    /// The pages that the list shows. Empty while it is closed.
    pub shown: Range<usize>,
    /// The page that the list last scrolled to.
    pub seen: Option<usize>,
    /// Of each page there is one picture in here, and the page area needs a large one.
    pdfs: PdfPictures,
    /// `views` and `pdfs` are in the place of those of the page area.
    pub(super) at_work: bool,
    word_changed: Option<Instant>,
}

impl Thumbs {
    /// Another note is shown.
    pub(super) fn clear(&mut self) {
        *self = Self::default();
    }

    pub(super) fn rebuild(&mut self) {
        self.word_changed = Some(Instant::now());
        for view in self.views.values_mut() {
            view.stale = true;
        }
    }
}

impl FreeInkApp {
    /// Brings one page of the list up to date. Returns whether one was not. The page area comes
    /// first, so this is only for a frame in which that had nothing to draw.
    pub fn prepare_thumb(&mut self, ctx: &egui::Context) -> bool {
        let shown = self.thumbs.shown.clone();
        let kept = shown.start.saturating_sub(KEPT)..shown.end + KEPT;
        let views = &mut self.thumbs.views;
        views.retain(|idx, _| !shown.is_empty() && kept.contains(idx));
        if shown.is_empty() || self.drawing.is_some() || self.drag.is_some() {
            return false;
        }
        let changed = self.thumbs.word_changed.filter(|_| self.word.is_some());
        let rest = changed.map_or(Duration::ZERO, |at| WORD_RESTS.saturating_sub(at.elapsed()));
        if !rest.is_zero() {
            ctx.request_repaint_after(rest);
            return false;
        }
        self.swap_thumbs();
        self.receive_pdf_pages();
        let done = shown.into_iter().any(|idx| {
            // What is typed is not on its page yet.
            let typed = self.text_edit.is_some() && idx == self.current_page_idx;
            !typed && self.prepare_thumb_of(ctx, idx)
        });
        self.swap_thumbs();
        done
    }

    fn prepare_thumb_of(&mut self, ctx: &egui::Context, idx: usize) -> bool {
        if self.word.is_none() {
            let page = &self.notes[self.current_note_idx].pages[idx];
            if let Some(view) = self.views.get_mut(&idx).filter(|v| !v.waiting) {
                view.stale |= !view.surface.shows(page);
            }
        }
        self.prepare_spare_page(ctx, idx, Instant::now() + Duration::from_millis(4))
    }

    fn swap_thumbs(&mut self) {
        let thumbs = &mut self.thumbs;
        thumbs.pdfs.wake = self.resources.pdfs.wake.clone();
        swap(&mut thumbs.views, &mut self.views);
        swap(&mut thumbs.pdfs, &mut self.resources.pdfs);
        thumbs.at_work = !thumbs.at_work;
    }
}

#[cfg(test)]
mod tests {
    use crate::state::tests::app;
    use crate::state::FreeInkApp;
    use eframe::egui;
    use std::sync::Arc;

    #[test]
    fn small_pictures_follow_the_pages_and_leave_the_large_ones_alone() {
        let mut app = app();
        (0..3).for_each(|_| app.add_page());
        let ctx = egui::Context::default();
        let show = |app: &mut FreeInkApp| {
            let mut frames = 0;
            let _ = ctx.run(Default::default(), |ctx| {
                app.prepare_page(ctx, 0, std::time::Instant::now(), false);
                while app.prepare_thumb(ctx) {
                    frames += 1;
                    assert!(frames < 50, "it never rests");
                }
            });
            frames
        };
        show(&mut app);
        assert!(app.thumbs.views.is_empty(), "the list is closed");
        app.thumbs.shown = 0..3;
        assert!(show(&mut app) >= 3);
        assert_eq!((app.thumbs.views.len(), app.views.len()), (3, 1));
        let picture = |app: &FreeInkApp, idx| app.thumbs.views[&idx].texture.as_ref().unwrap().id();
        assert_eq!(picture(&app, 1), picture(&app, 2));
        assert_eq!(app.views[&0].surface.scale, app.zoom);
        let dark = |app: &FreeInkApp| {
            let view = &app.thumbs.views[&1];
            assert!(view.texture.is_some() && view.surface.scale < 0.3);
            let pixels = view.surface.dry.pixels().iter();
            pixels.filter(|p| p.red() < 90).count()
        };
        assert_eq!((dark(&app), show(&mut app)), (0, 0));

        // Ink appears there, and goes with an undo.
        app.select_page(1);
        app.push_history();
        let line = freeink_core::line_ink(None, &[(100., 100.), (700., 700.)], "#000000", 20.);
        app.current_page_mut().items.push(Arc::new(line));
        show(&mut app);
        assert!(dark(&app) > 50);
        assert_ne!(picture(&app, 1), picture(&app, 2));
        app.undo();
        show(&mut app);
        assert_eq!(dark(&app), 0);
        app.thumbs.shown = 0..0;
        show(&mut app);
        assert!(app.thumbs.views.is_empty());
    }
}
