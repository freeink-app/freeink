//! The pages on screen: their pictures, scrolling and zoom.

use eframe::egui::{self, TextureHandle, Vec2};
use freeink_core::{Item, PageTemplate, LANDSCAPE_H, PAGE_W};
use freeink_render::{DirtyRect, Missing, WetDrySurface};
use std::borrow::Cow;
use std::sync::Arc;
use std::time::{Duration, Instant};

use super::{is_selected, new_id, FreeInkApp};

/// Unscaled page boundaries, shared by scrolling, zooming and hit testing.
pub(super) struct PageLayout {
    tops: Vec<f64>,
    widest: f64,
}

#[derive(Clone)]
pub struct PageView {
    pub surface: Arc<WetDrySurface>,
    pub texture: Option<Arc<TextureHandle>>,
    pub(super) stale: bool,
    /// There was no time yet for all of its ink.
    partial: bool,
    /// The part of a Word page that ink was added to, which is not on screen yet.
    pub(super) changed: Option<DirtyRect>,
    /// The PDF behind the page is still being drawn, and until then an older picture is shown.
    pub waiting: bool,
    /// Pictures of a Word page that are being drawn: their numbers and scales, and the ink that
    /// belongs above them.
    pub(super) orders: Vec<(u64, f32, Vec<Arc<Item>>)>,
}

/// The way to another page, `way` from its end at `to`.
pub struct PageTurn {
    to: f32,
    way: f32,
    /// In seconds, once it moves.
    age: Option<f32>,
    /// Where it left the page: anything else moved it when it is not there any more.
    pan: f32,
}

/// What is left of the way that the wheel moves the page.
#[derive(Default)]
pub struct Glide {
    way: Vec2,
    velocity: Vec2,
    braking: bool,
    /// Whether a touchpad moves it, which reports parts of a step.
    pub parts: bool,
    /// Where it left the page: anything else moved it when it is not there any more.
    pub pan: Vec2,
}

impl PageView {
    pub(super) fn new(scale: f32) -> Self {
        Self {
            surface: Arc::new(WetDrySurface::new(scale)),
            texture: None,
            stale: true,
            partial: false,
            changed: None,
            waiting: false,
            orders: Vec::new(),
        }
    }

    /// Draws the rest of the page at once when it is shown next. Returns whether there is any: then
    /// the picture on screen may be an older one, of another size.
    pub fn finish(&mut self) -> bool {
        std::mem::take(&mut self.partial)
    }

    #[cfg(test)]
    pub fn is_waiting(&self) -> bool {
        self.stale || !self.orders.is_empty()
    }

    pub fn surface_mut(&mut self) -> &mut WetDrySurface {
        Arc::make_mut(&mut self.surface)
    }

    pub fn upload(&mut self, ctx: &egui::Context, rect: DirtyRect) {
        // The first stroke on shared paper needs a private texture, including the untouched area.
        let texture = self.texture.as_mut().and_then(Arc::get_mut);
        let rect = if texture.is_some() {
            rect
        } else {
            self.surface.full_rect()
        };
        // Paper is opaque, so nothing has to be multiplied.
        let pixels = self.surface.composite_rgba_patch(rect, |[r, g, b, a]| {
            egui::Color32::from_rgba_premultiplied(r, g, b, a)
        });
        let img = egui::ColorImage {
            size: [rect.w as usize, rect.h as usize],
            pixels,
        };
        let options = egui::TextureOptions::LINEAR;
        match texture {
            Some(tex) if rect == self.surface.full_rect() => tex.set(img, options),
            Some(tex) => tex.set_partial([rect.x as usize, rect.y as usize], img, options),
            None => self.texture = Some(Arc::new(ctx.load_texture("freeink_page", img, options))),
        }
    }
}

/// Space above the first page and below the last one, in screen points.
pub const PAGE_MARGIN: f32 = 22.0;

/// Wide enough to tell two pages apart. A wider dark bar is what the eye sees jump while scrolling.
const PAGE_GAP: f32 = 10.0;

/// Scrolling this far past the last page adds one: three steps of a mouse wheel, which rounding may
/// make a little shorter.
const PULL_FOR_PAGE: f32 = 119.0;

impl FreeInkApp {
    /// Bring the current page up to date before it is next shown.
    pub fn rebuild_page(&mut self) {
        if let Some(view) = self.views.get_mut(&self.current_page_idx) {
            view.stale = true;
        }
    }

    /// Redraw every page: the note or the page order changed.
    pub fn rebuild_all_pages(&mut self) {
        self.layout.take();
        for view in self.views.values_mut() {
            view.stale = true;
        }
        self.thumbs.rebuild();
        // Other pages may be at the places that were chosen.
        if let Some(overview) = &mut self.overview {
            overview.chosen.clear();
            overview.dragged = None;
        }
    }

    /// The width and height of a page of the open note or Word file.
    pub fn page_size(&self, idx: usize) -> (f64, f64) {
        match self.word.as_ref().and_then(|w| w.session.view()) {
            Some(view) => view.page_size(idx),
            None => (PAGE_W, self.current_note().pages[idx].height()),
        }
    }

    /// One texture pixel per screen pixel, or pages look soft on scaled displays.
    pub(super) fn page_scale(&self, ctx: &egui::Context, idx: usize) -> f32 {
        let (width, height) = self.page_size(idx);
        let gpu_limit = ctx.input(|i| i.max_texture_side) as f32 / height.max(width) as f32;
        let (zoom, least) = match self.overview.is_some() || self.thumbs.at_work {
            true => (crate::ui::overview::scale_of((width, height)), 0.1),
            false => (self.zoom, 0.4),
        };
        let scale = zoom * ctx.pixels_per_point();
        scale.min(gpu_limit).clamp(least, 4.0)
    }

    /// Render a page in view if needed. Returns whether it had to. A page that scrolls into view, or
    /// gets sharp after zooming, stops at `by`, and the next frames draw the rest of its ink.
    pub fn prepare_page(
        &mut self,
        ctx: &egui::Context,
        idx: usize,
        by: Instant,
        moving: bool,
    ) -> bool {
        self.prepare_page_until(ctx, idx, by, true, moving)
    }

    /// Work on one page just outside the window for part of a frame.
    pub fn prepare_spare_page(&mut self, ctx: &egui::Context, idx: usize, by: Instant) -> bool {
        self.prepare_page_until(ctx, idx, by, false, true)
    }

    fn prepare_page_until(
        &mut self,
        ctx: &egui::Context,
        idx: usize,
        by: Instant,
        in_view: bool,
        moving: bool,
    ) -> bool {
        if self.word.is_some() {
            return self.prepare_word_page(ctx, idx, in_view);
        }
        let page = &self.notes[self.current_note_idx].pages[idx];
        let scale = self.page_scale(ctx, idx);
        let old = self.views.get(&idx);
        if old.is_some_and(|v| !v.stale && !v.waiting && v.surface.scale == scale) {
            return false;
        }
        // Blank pages of the same paper share both pictures until the first edit.
        if page.pdf.is_none() && page.items.is_empty() {
            let same = |v: &&PageView| {
                !v.stale
                    && !v.waiting
                    && v.texture.is_some()
                    && v.surface.scale == scale
                    && v.surface.last_wet_dirty.is_none()
                    && v.surface.shows(page)
            };
            if let Some(paper) = self.views.values().find(same).cloned() {
                self.views.insert(idx, paper);
                // The sidebar was already painted before its picture became available.
                return self.thumbs.at_work;
            }
        }
        let settle = Duration::from_millis(150).saturating_sub(self.zoomed_at.elapsed());
        let draws = self.drawing.is_some();
        let view = self
            .views
            .entry(idx)
            .or_insert_with(|| PageView::new(scale));
        let in_steps = view.partial
            || if view.texture.is_some() {
                view.surface.scale != scale
            } else {
                moving
            };
        let until = (!in_view || (!draws && in_steps)).then_some(by);
        // An edit is drawn at once, but not a picture that the next step of the zoom replaces.
        // Nor does a line go on one that was drawn in part.
        let unchanged = !view.stale || (view.partial && view.texture.is_some() && !draws);
        if unchanged && view.surface.scale != scale && !settle.is_zero() {
            ctx.request_repaint_after(settle); // stretch the old picture meanwhile
            return false;
        }
        // To stretch an old picture of a PDF takes longer than a frame, and the pages would jerk.
        // The one on screen is stretched without that, and a page out of view has time.
        if let Some(pdf) = page.pdf.as_ref().filter(|_| unchanged || !in_view) {
            let is_empty = view.texture.is_none() && in_view;
            if !is_empty && !self.resources.pdfs.is_ready(pdf, scale) {
                return !std::mem::replace(&mut view.waiting, true);
            }
        }
        if view.surface.scale != scale && Arc::strong_count(&view.surface) > 1 {
            view.surface = Arc::new(WetDrySurface::new(scale));
        }
        view.surface_mut().resize(scale, (PAGE_W, page.height()));
        // Finished pictures are not shown while the pen is down, so do not start one then.
        let wait = draws;
        // What is being moved or typed is shown above the page.
        let dragged = self.drag.as_ref().is_some_and(|d| d.moved);
        let typed = self.text_edit.as_ref().map(|t| t.item_id.as_str());
        let mut page = Cow::Borrowed(page);
        if idx == self.current_page_idx && (dragged || typed.is_some()) {
            page.to_mut().items.retain(|it| {
                !(dragged && is_selected(&self.selection, it))
                    && (typed.is_none() || it.id() != typed)
            });
        }
        let (part, missing) = view
            .surface_mut()
            .update(&page, &mut self.resources, wait, until);
        // A page out of view goes on screen in the next frame if this one was busy enough.
        let late = !in_view && part.is_some() && Instant::now() > by;
        view.stale = missing == Missing::Items || late;
        view.partial = view.stale;
        view.waiting = missing == Missing::Pdf;
        let full = view.surface.full_rect();
        let size = [full.w as usize, full.h as usize];
        match &view.texture {
            Some(texture) if texture.size() == size => {
                if let Some(part) = part {
                    view.upload(ctx, part);
                }
            }
            // An old picture is replaced by a whole one. Without one, some of the ink is better than
            // an empty place.
            old => {
                if !view.stale || (old.is_none() && in_view) {
                    view.upload(ctx, full);
                }
            }
        }
        true
    }

    /// Show PDF pages that were drawn in the background.
    pub fn receive_pdf_pages(&mut self) {
        // Never swap the page picture under a moving pen.
        if self.drawing.is_none() {
            self.resources.pdfs.receive();
        }
    }

    fn page_layout(&self) -> &PageLayout {
        self.layout.get_or_init(|| {
            let count = self.current_note().pages.len();
            let mut tops = Vec::with_capacity(count + 1);
            let mut widest = 0_f64;
            tops.push(0.);
            for idx in 0..count {
                let (w, h) = self.page_size(idx);
                widest = widest.max(w);
                tops.push(tops[idx] + h + f64::from(PAGE_GAP));
            }
            PageLayout { tops, widest }
        })
    }

    /// Distance from the top of the first page to the top of another, in screen points.
    /// One past the last page is allowed.
    pub fn page_top(&self, idx: usize) -> f32 {
        (self.page_layout().tops[idx] * f64::from(self.zoom)) as f32
    }

    /// Page at a vertical position measured from the top of the canvas.
    pub fn page_at(&self, y: f32) -> usize {
        let tops = &self.page_layout().tops;
        let origin = PAGE_MARGIN + self.pan.y;
        tops[1..tops.len() - 1]
            .partition_point(|&top| origin + (top * f64::from(self.zoom)) as f32 <= y)
    }

    /// Make a page current without scrolling.
    pub fn select_page(&mut self, idx: usize) {
        if idx != self.current_page_idx {
            self.commit_text_edit();
            self.selection.clear();
            self.current_page_idx = idx;
        }
    }

    pub fn go_to_page(&mut self, idx: usize) {
        self.select_page(idx);
        self.pan.y = -self.page_top(idx);
    }

    /// Go to a page as if its paper was pulled into view.
    pub fn turn_to_page(&mut self, idx: usize) {
        let from = self.pan.y;
        self.go_to_page(idx);
        self.clamp_pan();
        // At most from one screen away: every page on the way has to be drawn.
        let screen = self.view_size.y.max(0.);
        let way = (from - self.pan.y).clamp(-screen, screen);
        self.page_turn = Some(PageTurn {
            to: self.pan.y,
            way,
            age: None,
            pan: self.pan.y,
        });
    }

    /// Move a page that is being turned by the way of this `time`. It stops where it is when the user
    /// does something else.
    pub fn move_page_turn(&mut self, ctx: &egui::Context, time: f32, busy: bool) {
        let Some(turn) = &mut self.page_turn else {
            return;
        };
        if busy || turn.pan != self.pan.y {
            self.page_turn = None;
            return;
        }
        let age = turn.age.map_or(0., |age| age + time);
        turn.age = Some(age);
        let done = crate::ui::motion::progress_at(ctx, age);
        self.pan.y = turn.to + turn.way * (1. - done);
        turn.pan = self.pan.y;
        if done == 1. {
            self.page_turn = None;
        }
    }

    /// Take over how many lines a notch of the wheel goes in the settings of Windows. All bits stand
    /// for a whole page, and some drivers use another large number for it. A line is as long as in Chrome, 100 points for three.
    #[cfg(any(windows, test))]
    pub fn set_wheel_lines(&mut self, lines: u32) {
        let way = match lines {
            121.. => self.view_size.y * 0.9,
            _ => lines.max(1) as f32 * 100. / 3.,
        };
        self.notch = way / 40.; // of egui
    }

    /// How far the page moves in the `time` of this frame when the wheel turns by `scroll`. A notch
    /// of it is a large step, so the page glides there. A `part` of one comes from a touchpad on
    /// Windows. While it is `held`, it moves at once and then stays.
    pub fn glide(
        &mut self,
        ctx: &egui::Context,
        time: f32,
        scroll: Vec2,
        part: bool,
        held: bool,
    ) -> Vec2 {
        let mut previous = std::mem::take(&mut self.glide);
        if held || ctx.style().animation_time <= 0. {
            return scroll;
        }
        if previous.pan != self.pan {
            previous = Glide::default();
        }
        let way = previous.way + scroll;
        if way == Vec2::ZERO {
            return way;
        }
        // A critically damped spring keeps its velocity across notches. From rest it covers 90% in
        // about 150 ms. Every notch feels the same: a hand turns unevenly, so a rate that follows
        // its rhythm jerks. Limit the speed if the target gets closer.
        // The parts from a touchpad come in another rhythm than the frames: none in one, two in the
        // next. The page stays closer to the fingers, but evens that out. Some parts happen to be
        // whole steps, so a touchpad remains one until the page rests.
        let parts = part || previous.parts;
        // A late frame must not spend almost all of a notch in one jump. A touchpad has made this
        // way already: with less time than went by, the page goes on after the fingers stop.
        let (rate, time) = if parts {
            (60., time)
        } else {
            (25., time.min(1. / 30.))
        };
        let limit = way * rate;
        let velocity = previous
            .velocity
            .clamp(limit.min(Vec2::ZERO), limit.max(Vec2::ZERO));
        let change = (limit - velocity) * time;
        let decay = (-rate * time).exp();
        let mut left = (way + change) * decay;
        let mut velocity = (velocity + change * rate) * decay;
        // Brake for one frame on reversal. A stray opposite notch and its correction
        // cancel before either moves the paper. A real turn keeps its full distance.
        self.glide.braking = !previous.braking && previous.way.y * way.y < 0.;
        if self.glide.braking {
            left.y = way.y;
            velocity.y = 0.;
        } else if left.length() < 0.5 {
            return way;
        }
        self.glide.way = left;
        self.glide.parts = parts;
        self.glide.velocity = velocity;
        ctx.request_repaint();
        way - left
    }

    /// Add a page with the same paper at the end of the note.
    pub fn add_page(&mut self) {
        self.commit_text_edit();
        self.push_history();
        let mut page = self.current_page().another();
        page.id = Some(new_id());
        self.current_note_mut().pages.push(page);
        self.mark_changed();
    }

    pub fn append_page(&mut self) {
        self.add_page();
        self.turn_to_page(self.current_note().pages.len() - 1);
    }

    /// The paper of these pages. Those of a PDF have their own, and a page whose ink goes further
    /// down than a landscape page stays as it is.
    pub fn set_paper(
        &mut self,
        pages: &[usize],
        template: Option<PageTemplate>,
        landscape: Option<bool>,
    ) {
        let mut new = Vec::new();
        let mut is_full = false;
        for &idx in pages {
            let old = &self.current_note().pages[idx];
            if old.pdf.is_some() {
                continue;
            }
            let template = template.unwrap_or(old.template);
            let mut side = landscape.unwrap_or(old.landscape);
            let low = |it: &Arc<Item>| {
                let b = self.bounds(it);
                b.y + b.h > LANDSCAPE_H
            };
            if side && !old.landscape && old.items.iter().any(low) {
                (side, is_full) = (false, true);
            }
            if (template, side) != (old.template, old.landscape) {
                new.push((idx, template, side));
            }
        }
        if is_full {
            let text = "Some content near the bottom wouldn't fit on landscape paper";
            self.show_toast(self.t(text), None, None);
        }
        if new.is_empty() {
            return;
        }
        self.commit_text_edit();
        self.push_history();
        let top = self.page_top(self.current_page_idx);
        for (idx, template, landscape) in new {
            let page = &mut self.current_note_mut().pages[idx];
            (page.template, page.landscape) = (template, landscape);
            if let Some(view) = self.views.get_mut(&idx) {
                view.stale = true;
            }
        }
        // The page stays where it is when those before it get another height.
        self.pan.y -= self.page_top(self.current_page_idx) - top;
        self.mark_changed();
    }

    /// The reader scrolled, `past` points of it beyond the last page. After enough of that the
    /// note gets another page, but never a second empty one.
    pub fn pull_past_end(&mut self, past: f32) {
        let last = self.current_note().pages.last();
        let is_blank = last.is_some_and(|p| p.items.is_empty() && p.pdf.is_none());
        let busy = self.word.is_some() || self.drawing.is_some() || self.text_edit.is_some();
        let counts = past > 0. && !is_blank && !busy;
        self.pulled = if counts { self.pulled + past } else { 0. };
        if self.pulled >= PULL_FOR_PAGE {
            self.pulled = 0.;
            self.add_page();
        }
    }

    pub fn duplicate_page(&mut self, idx: usize) {
        let mut order: Vec<_> = (0..self.current_note().pages.len()).map(Some).collect();
        order.insert(idx, Some(idx));
        self.arrange_pages(&order);
        self.go_to_page(idx + 1);
    }

    pub fn clear_page(&mut self) {
        self.commit_text_edit();
        self.push_history();
        // A locked picture is the paper: an old PDF page.
        self.current_page_mut().items.retain(|it| it.is_locked());
        self.selection.clear();
        self.mark_changed();
        self.rebuild_page();
    }

    /// A note always keeps one page.
    pub fn delete_page(&mut self, idx: usize) {
        let pages = 0..self.current_note().pages.len();
        let order: Vec<_> = pages.filter(|&i| i != idx).map(Some).collect();
        if !order.is_empty() {
            self.arrange_pages(&order);
        }
    }

    /// Keep the pages in reach of the viewport.
    pub fn clamp_pan(&mut self) {
        let pages = self.current_note().pages.len();
        let mut end = self.page_top(pages) - PAGE_GAP * self.zoom;
        if let Some(text) = &self.text_edit {
            // A long text may go on below the last page.
            let top = self.page_top(self.current_page_idx) + text.y as f32 * self.zoom;
            end = end.max(top + text.rect.height());
        }
        // Below the last page is room for the buttons over it.
        let height = end + PAGE_MARGIN * 2.0 + 44.;
        let widest = self.page_layout().widest;
        let width = widest as f32 * self.zoom + PAGE_MARGIN * 2.0;
        let extra = (Vec2::new(width, height) - self.view_size).max(Vec2::ZERO);
        self.pan.x = self.pan.x.clamp(-extra.x / 2.0, extra.x / 2.0);
        self.pan.y = self.pan.y.clamp(-extra.y, 0.0);
    }

    /// The whole page in the window.
    pub fn fit_page(&mut self) {
        let (width, height) = self.page_size(self.current_page_idx);
        let room = self.view_size - Vec2::splat(PAGE_MARGIN * 2.);
        self.set_zoom((room.x / width as f32).min(room.y / height as f32));
        self.pan.x = 0.;
        self.go_to_page(self.current_page_idx);
    }

    /// Zoom around the middle of the canvas.
    pub fn set_zoom(&mut self, next: f32) {
        self.zoom_at(next, self.view_size / 2.0);
    }

    /// Zoom while keeping the point under `anchor` (from the canvas top left) in place.
    pub fn zoom_at(&mut self, next: f32, anchor: Vec2) {
        let clamped = next.clamp(0.25, 3.0);
        // Two fingers on one point make a zoom of 0 / 0 or 1 / 0.
        if next.is_finite() && clamped != self.zoom {
            let from_origin = anchor - Vec2::new(self.view_size.x / 2.0, PAGE_MARGIN);
            self.pan = from_origin - (from_origin - self.pan) * (clamped / self.zoom);
            self.zoom = clamped;
            self.zoomed_at = Instant::now();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::tests::app;
    use freeink_core::PageTemplate;
    use freeink_io::IoError;
    use std::sync::Arc;

    #[test]
    fn page_boundaries_follow_zoom_paper_and_undo() {
        let mut app = app();
        app.current_note_mut()
            .pages
            .resize(1000, freeink_core::Page::new(PageTemplate::Blank));
        app.zoom = 0.731;
        app.go_to_page(928);
        let top = app.page_top(928);
        app.set_paper(&[1, 400], None, Some(true));
        assert!(app.page_top(928) < top);
        assert_eq!(app.page_at(PAGE_MARGIN - 1.), 927);
        assert_eq!(app.page_at(PAGE_MARGIN), 928);
        app.undo();
        assert_eq!(app.page_top(928), top);
        app.zoom = 1.375;
        app.go_to_page(928);
        assert_eq!(app.page_at(PAGE_MARGIN), 928);
    }

    #[test]
    fn pdf_pages_open_draw_and_come_back() {
        // A tall page and a slide.
        let mut doc = lopdf::Document::with_version("1.4");
        let tree = doc.new_object_id();
        let kids: Vec<lopdf::Object> = [[0, 0, 595, 842], [0, 0, 960, 540]]
            .into_iter()
            .map(|size| {
                let red =
                    lopdf::Stream::new(Default::default(), b"1 0 0 rg 0 0 9999 9999 re f".into());
                let red = doc.add_object(red);
                let mut page = lopdf::Dictionary::new();
                page.set("Type", "Page");
                page.set("Parent", tree);
                page.set("MediaBox", size.map(lopdf::Object::from).to_vec());
                page.set("Contents", red);
                doc.add_object(page).into()
            })
            .collect();
        let mut pages = lopdf::Dictionary::new();
        pages.set("Type", "Pages");
        pages.set("Count", 2);
        pages.set("Kids", kids);
        doc.set_object(tree, pages);
        let mut catalog = lopdf::Dictionary::new();
        catalog.set("Type", "Catalog");
        catalog.set("Pages", tree);
        let catalog = doc.add_object(catalog);
        doc.trailer.set("Root", catalog);
        let path = std::env::temp_dir().join(format!("{}.pdf", new_id()));
        doc.save(&path).unwrap();

        let mut app = app();
        app.resources.pdfs.wake = Some(Arc::new(|| {}));
        app.import_path(&path);
        std::fs::remove_file(&path).unwrap(); // the note has its own copy
        assert_eq!(app.current_note().pages.len(), 2);
        app.zoom = 0.5;
        let first = app.current_page().height() as f32;
        assert!((first - 816. * 842. / 595.).abs() < 0.1);
        assert_eq!(app.page_top(1), (first + PAGE_GAP) * 0.5);
        assert_eq!(app.page_at(PAGE_MARGIN + app.page_top(1) - 1.), 0);
        assert_eq!(app.page_at(PAGE_MARGIN + app.page_top(1) + 1.), 1);
        assert_eq!(app.page_at(1e6), 1);

        let ctx = egui::Context::default();
        let red = |app: &mut FreeInkApp, ctx: &egui::Context, idx: usize| {
            for _ in 0..500 {
                app.receive_pdf_pages();
                app.prepare_page(ctx, idx, Instant::now(), false);
                if !app.views[&idx].waiting {
                    break;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            let dry = &app.views[&idx].surface.dry;
            let p = dry.pixel(dry.width() / 2, dry.height() - 2).unwrap();
            (p.red(), p.green()) == (255, 0)
        };
        let frame = |app: &mut FreeInkApp, idx| {
            let mut ok = false;
            let _ = ctx.run(Default::default(), |ctx| ok = red(app, ctx, idx));
            ok
        };
        assert!(frame(&mut app, 0) && frame(&mut app, 1));

        // Undo keeps the original page, and so does closing the app or the note.
        app.push_history();
        app.current_page_mut().items.clear();
        app.undo();
        app.save_pending();
        let mut app = FreeInkApp::with_store(app.store.map_err(IoError::Invalid), vec![]);
        assert!(frame(&mut app, 0));
        app.create_note("other".into(), PageTemplate::Ruled);
        assert!(app.notes[1].files().is_empty());
        assert_eq!(app.complete_note(1).unwrap().files().len(), 1);
        app.switch_note(1);
        assert!(frame(&mut app, 1));
    }

    #[test]
    fn a_pdf_page_waits_for_its_picture_out_of_view_and_after_a_zoom() {
        let mut app = app();
        app.resources.pdfs.wake = Some(Arc::new(|| {}));
        let page = freeink_core::PdfPage {
            file: "f".into(),
            page: 0,
            height: 1000.,
            parts: Vec::new(),
            data: Some(Arc::new(b"not a pdf".to_vec())),
        };
        app.current_page_mut().pdf = Some(page);
        let ctx = egui::Context::default();
        // What was done, and the scale of the picture that there is.
        let show = |app: &mut FreeInkApp, in_view| {
            let mut done = false;
            let _ = ctx.run(Default::default(), |ctx| {
                app.receive_pdf_pages();
                done = app.prepare_page_until(ctx, 0, Instant::now(), in_view, true);
            });
            let view = &app.views[&0];
            let width = view.texture.as_ref().map(|t| t.size()[0] as f64 / PAGE_W);
            (done, width, view.waiting)
        };
        // Until there is nothing left to do, which must not take many frames.
        let wait = |app: &mut FreeInkApp, in_view| {
            for _ in 0..500 {
                let (done, width, waiting) = show(app, in_view);
                if !done && !waiting {
                    return width;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            panic!("it never came");
        };
        app.zoom = 1.;
        assert_eq!(show(&mut app, false), (true, None, true), "ordered");
        let _ = ctx.run(Default::default(), |ctx| {
            assert!(!app.prepare_spare_page(ctx, 0, Instant::now()), "only once");
        });
        assert_eq!(wait(&mut app, false), Some(1.));
        // The picture on screen stays until the sharp one is there.
        app.zoom = 1.5;
        app.zoomed_at -= Duration::from_secs(1);
        assert_eq!(show(&mut app, true), (true, Some(1.), true));
        assert_eq!(app.views[&0].surface.scale, 1.);
        assert_eq!(wait(&mut app, true), Some(1.5));
    }

    #[test]
    fn a_full_page_scrolls_into_view_in_steps() {
        let mut app = app();
        let lines = (0..100).map(|i| {
            let line = [100., 300.].map(|x| (x, 50. + i as f64 * 8.));
            Arc::new(freeink_core::line_ink(None, &line, "#000000", 3.))
        });
        app.current_page_mut().items = lines.collect();
        let ctx = egui::Context::default();
        let step = |app: &mut FreeInkApp, moving| {
            let mut drawn = false;
            let _ = ctx.run(Default::default(), |ctx| {
                drawn = app.prepare_page(ctx, 0, Instant::now(), moving);
            });
            let view = &app.views[&0];
            let at = |y: f64| (y * f64::from(view.surface.scale)) as u32;
            let last = view.surface.dry.pixel(at(200.), at(50. + 99. * 8.));
            let size = view.texture.as_ref().map(|t| t.size()[0] as u32);
            (drawn, last.unwrap().red() < 90, size)
        };
        app.zoom = 1.;
        let width = Some(PAGE_W as u32);
        assert_eq!(step(&mut app, true), (true, false, width), "its first ink");
        // It goes on when the page has stopped.
        let steps = (0..9).take_while(|_| step(&mut app, false).0).count();
        assert_eq!(step(&mut app, false), (false, true, width));
        assert!((2..9).contains(&steps), "{steps}");

        // After zooming, the old picture stays until all of the new one is there.
        app.zoom = 1.5;
        app.zoomed_at -= Duration::from_secs(1);
        assert_eq!(step(&mut app, false), (true, false, width));
        while step(&mut app, false).0 {}
        assert_eq!(step(&mut app, false), (false, true, Some(1224)));
        // An edit is never shown in steps, and neither is a page that did not move.
        app.rebuild_page();
        assert!(step(&mut app, true).1);
        app.views.clear();
        assert!(step(&mut app, false).1);
    }
}
