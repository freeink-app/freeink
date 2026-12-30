//! A page on screen: finished items below, the stroke being drawn above.

use crate::draw::{
    draw_first, draw_item, draw_items, draw_page_background, draw_stroke_on_pixmap, item_rect,
    stroke_blend,
};
use crate::eraser::uncover;
use crate::page_pixels;
use crate::resources::RenderResources;
use freeink_core::{
    stroke_bounds, BoxRect, ErasureMask, Item, MaskPoint, Page, PageTemplate, PAGE_H, PAGE_W,
};
use freeink_ink::{InkTool, RawSample, StrokeStyle};
use std::collections::HashSet;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tiny_skia::{BlendMode, Pixmap};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DirtyRect {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

const BLOCK_PIXELS: usize = 64;

impl DirtyRect {
    pub fn union(self, other: Self) -> Self {
        let x0 = self.x.min(other.x);
        let y0 = self.y.min(other.y);
        let x1 = (self.x + self.w).max(other.x + other.w);
        let y1 = (self.y + self.h).max(other.y + other.h);
        Self {
            x: x0,
            y: y0,
            w: x1 - x0,
            h: y1 - y0,
        }
    }

    fn rows(self, stride: u32) -> impl Iterator<Item = std::ops::Range<usize>> {
        (self.y..self.y + self.h).map(move |y| {
            let start = (y as usize * stride as usize + self.x as usize) * 4;
            start..start + self.w as usize * 4
        })
    }

    fn blocks(self, stride: u32) -> impl Iterator<Item = (DirtyRect, std::ops::Range<usize>)> {
        self.rows(stride).enumerate().flat_map(move |(i, row)| {
            (0..self.w).step_by(BLOCK_PIXELS).map(move |x| {
                let w = (self.w - x).min(BLOCK_PIXELS as u32);
                let rect = Self {
                    x: self.x + x,
                    y: self.y + i as u32,
                    w,
                    h: 1,
                };
                let start = row.start + x as usize * 4;
                (rect, start..start + w as usize * 4)
            })
        })
    }

    fn meets(self, other: Self) -> bool {
        self.x < other.x + other.w
            && other.x < self.x + self.w
            && self.y < other.y + other.h
            && other.y < self.y + self.h
    }

    /// The pixels that something with these bounds can touch.
    pub(crate) fn around(b: BoxRect, scale: f32, pixmap: &Pixmap) -> Option<Self> {
        let pad = 24.0;
        let (w, h) = (b.w + pad * 2.0, b.h + pad * 2.0);
        let (max_w, max_h) = (pixmap.width(), pixmap.height());
        Self::from_page_box(b.x - pad, b.y - pad, w, h, scale, max_w, max_h)
    }

    pub(crate) fn from_page_box(
        bx: f64,
        by: f64,
        bw: f64,
        bh: f64,
        scale: f32,
        max_w: u32,
        max_h: u32,
    ) -> Option<Self> {
        let s = scale as f64;
        let x0 = (bx * s).floor().max(0.0) as u32;
        let y0 = (by * s).floor().max(0.0) as u32;
        let x1 = ((bx + bw) * s).ceil().max(0.0).min(max_w as f64) as u32;
        let y1 = ((by + bh) * s).ceil().max(0.0).min(max_h as f64) as u32;
        if x1 > x0 && y1 > y0 {
            Some(Self {
                x: x0,
                y: y0,
                w: x1 - x0,
                h: y1 - y0,
            })
        } else {
            None
        }
    }
}

/// Pixels a stroke can touch, with room for anti-aliasing.
pub(crate) fn stroke_rect(
    points: &[RawSample],
    width: f64,
    tool: InkTool,
    scale: f32,
    (page_w, page_h): (u32, u32),
) -> Option<DirtyRect> {
    let b = stroke_bounds(points, width, tool);
    let pad = (width * 3.0).max(12.0);
    DirtyRect::from_page_box(
        b.x - pad,
        b.y - pad,
        b.w + pad * 2.0,
        b.h + pad * 2.0,
        scale,
        page_w,
        page_h,
    )
}

/// The page and the stroke that is being drawn, each with its own picture.
#[derive(Clone)]
pub struct WetDrySurface {
    pub dry: Pixmap,
    /// Allocated on first use: most pages on screen are never drawn on.
    wet: Option<Pixmap>,
    wet_blend: BlendMode,
    pub scale: f32,
    pub last_wet_dirty: Option<DirtyRect>,
    /// What is in `dry`, unless a better picture of the PDF is on its way.
    shown: Option<Page>,
    wiped: Wiped,
}

/// What an eraser takes away while it moves: the paper shows there before the ink is cut.
#[derive(Clone, Default)]
struct Wiped {
    /// The page without anything that can be erased.
    paper: Option<Pixmap>,
    /// So many points of its way are done.
    done: usize,
    part: Option<DirtyRect>,
}

/// So many items are drawn before the next look at the clock.
const AT_ONCE: usize = 32;

/// What a picture of a page still needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Missing {
    Nothing,
    /// The PDF behind the page is still being drawn.
    Pdf,
    /// There was no time for all items.
    Items,
}

fn union(a: Option<DirtyRect>, b: Option<DirtyRect>) -> Option<DirtyRect> {
    a.into_iter().chain(b).reduce(DirtyRect::union)
}

/// The items that are only in one of these lists, or all if they changed their order.
fn changed_items<'a>(old: &'a [Arc<Item>], new: &'a [Arc<Item>]) -> Vec<&'a Arc<Item>> {
    let mut start = 0;
    let common = old.len().min(new.len());
    while start < common && Arc::ptr_eq(&old[start], &new[start]) {
        start += 1;
    }
    let (mut old_end, mut new_end) = (old.len(), new.len());
    while old_end > start && new_end > start && Arc::ptr_eq(&old[old_end - 1], &new[new_end - 1]) {
        old_end -= 1;
        new_end -= 1;
    }
    let (old, new) = (&old[start..old_end], &new[start..new_end]);
    if old.is_empty() {
        return new.iter().collect();
    }
    if new.is_empty() {
        return old.iter().collect();
    }
    let set = |items: &[Arc<Item>]| items.iter().map(Arc::as_ptr).collect::<HashSet<_>>();
    let (was, is) = (set(old), set(new));
    let kept = |it: &&Arc<Item>| was.contains(&Arc::as_ptr(it)) && is.contains(&Arc::as_ptr(it));
    let order = |items: &'a [Arc<Item>]| items.iter().filter(kept).map(Arc::as_ptr);
    let same_order = order(old).eq(order(new));
    let all = old.iter().chain(new);
    all.filter(|it| !same_order || !kept(it)).collect()
}

impl WetDrySurface {
    pub fn new(scale: f32) -> Self {
        Self::with_size(scale, (PAGE_W, PAGE_H))
    }

    fn with_size(scale: f32, size: (f64, f64)) -> Self {
        let s = scale.clamp(0.1, 4.0);
        let (w, h) = page_pixels(size, s);
        Self {
            dry: Pixmap::new(w, h).expect("allocate dry pixmap"),
            wet: None,
            wet_blend: BlendMode::SourceOver,
            scale: s,
            last_wet_dirty: None,
            shown: None,
            wiped: Wiped::default(),
        }
    }

    /// Whether all of this page is on it already.
    pub fn shows(&self, page: &Page) -> bool {
        self.shown.as_ref().is_some_and(|it| it.same_content(page))
    }

    /// `page` is the width and height of the page.
    pub fn resize(&mut self, scale: f32, page: (f64, f64)) {
        let s = scale.clamp(0.1, 4.0);
        let size = (self.dry.width(), self.dry.height());
        if s != self.scale || size != page_pixels(page, s) {
            *self = Self::with_size(s, page);
        }
    }

    /// Take a page that was drawn elsewhere: opaque pixels, `width` in a row. What is missing
    /// stays white.
    pub fn show_pixels(&mut self, width: u32, pixels: &[u8]) {
        self.shown = None;
        self.wiped = Wiped::default();
        let rows = self.dry.width() as usize * 4;
        let given = width.max(1) as usize * 4;
        if rows == given && pixels.len() == self.dry.data().len() {
            self.dry.data_mut().copy_from_slice(pixels);
            self.clear_wet();
            return;
        }
        self.dry.fill(tiny_skia::Color::WHITE);
        let shared = rows.min(given);
        let to = self.dry.data_mut().chunks_exact_mut(rows);
        for (to, from) in to.zip(pixels.chunks_exact(given)) {
            to[..shared].copy_from_slice(&from[..shared]);
        }
        self.clear_wet();
    }

    /// What was shown last is all that stays under an eraser. Call this before `draw_over`.
    pub fn keep_paper(&mut self) {
        self.wiped.paper = Some(self.dry.clone());
    }

    /// An eraser of this `width` goes along `points`, more of them each time, until `start_wipe`
    /// or `update`. Returns the part to update on screen.
    pub fn wipe(&mut self, points: &[MaskPoint], width: f64) -> Option<DirtyRect> {
        let paper = self.wiped.paper.as_ref()?;
        let new = points.get(self.wiped.done.saturating_sub(1)..)?;
        if self.wiped.done == points.len() {
            return None;
        }
        let mark = ErasureMask {
            width,
            points: new.to_vec(),
            aspect: None,
            even: true,
        };
        let part = uncover(&mut self.dry, paper, &mark, self.scale);
        self.wiped.done = points.len();
        self.wiped.part = union(self.wiped.part, part);
        part
    }

    /// Draws what `wipe` needs, unless it is there. A page of a Word file has it from `keep_paper`.
    pub fn prepare_wipe(&mut self, page: &Page, resources: &mut RenderResources) {
        if self.wiped.paper.is_some() {
            return;
        }
        let size = (self.dry.width(), self.dry.height());
        let mut paper = Pixmap::new(size.0, size.1).expect("allocate paper pixmap");
        draw_page_background(&mut paper, page, self.scale, resources, true);
        let locked: Vec<_> = page.items.iter().filter(|it| it.is_locked()).collect();
        let (scale, rows) = (self.scale, 0..size.1);
        draw_items(&mut paper, &locked, page.template, scale, resources, rows);
        self.wiped.paper = Some(paper);
    }

    /// The next points are those of another eraser.
    pub fn start_wipe(&mut self) {
        self.wiped.done = 0;
    }

    /// Draw items above what is there.
    pub fn draw_over(&mut self, items: &[Arc<Item>], resources: &mut RenderResources) {
        let items: Vec<_> = items.iter().collect();
        let rows = 0..self.dry.height();
        let paper = PageTemplate::Blank;
        draw_items(&mut self.dry, &items, paper, self.scale, resources, rows);
    }

    /// Draws the whole page. `wait` also waits for the PDF behind it.
    pub fn rebuild_dry(&mut self, page: &Page, resources: &mut RenderResources, wait: bool) {
        self.shown = None;
        self.update(page, resources, wait, None);
    }

    /// Brings the picture up to date. On a full page, drawing only what is different from the last
    /// time is many times faster. Stops at `until`, and goes on there when it is called again.
    /// Returns the part to update on screen, and what is missing.
    pub fn update(
        &mut self,
        page: &Page,
        resources: &mut RenderResources,
        wait: bool,
        until: Option<Instant>,
    ) -> (Option<DirtyRect>, Missing) {
        let mut part = self.clear_wet();
        let wiped = std::mem::take(&mut self.wiped).part;
        let mut missing = Missing::Nothing;
        let same_paper = |old: &Page| (old.template, &old.pdf) == (page.template, &page.pdf);
        let mut drawn = 0;
        if let Some(old) = self.shown.take().filter(same_paper) {
            let mut both = old.items.iter().zip(&page.items);
            if wiped.is_none()
                && old.items.len() <= page.items.len()
                && both.all(|(a, b)| Arc::ptr_eq(a, b))
            {
                drawn = old.items.len(); // the rest comes on top
            } else {
                let changed = changed_items(&old.items, &page.items);
                // Another note, for example. There is no time to draw all of it now.
                let too_many = until.is_some() && changed.len() > AT_ONCE;
                let rect = |it: &Arc<Item>| item_rect(it, self.scale, &self.dry, Some(resources));
                let rects: Vec<_> = changed.into_iter().filter_map(rect).collect();
                let changed = rects.into_iter().chain(wiped).reduce(DirtyRect::union);
                if !too_many
                    && changed.is_none_or(|part| self.rebuild_part(page, part, resources, wait))
                {
                    self.shown = Some(page.clone());
                    return (union(part, changed), missing);
                }
                part = Some(self.full_rect());
                missing = self.draw_background(page, resources, wait);
            }
        } else {
            part = Some(self.full_rect());
            missing = self.draw_background(page, resources, wait);
        }
        let items: Vec<_> = page.items.iter().collect();
        let high = self.dry.height();
        let before = drawn;
        while drawn < items.len() {
            // Something is drawn each time, or a page could wait forever.
            let left = until.map(|by| by.saturating_duration_since(Instant::now()));
            if missing == Missing::Nothing && drawn > before && left == Some(Duration::ZERO) {
                missing = Missing::Items;
                break;
            }
            // Give parallel workers more strokes together while there is time to spare.
            let end = left.map_or(items.len(), |left| {
                let batch = if left >= Duration::from_millis(2) {
                    2 * AT_ONCE
                } else {
                    AT_ONCE
                };
                items.len().min(drawn + batch)
            });
            let now = &items[drawn..end];
            let count = draw_first(
                &mut self.dry,
                now,
                page.template,
                self.scale,
                resources,
                0..high,
            );
            if part != Some(self.full_rect()) {
                let rect = |it: &&Arc<Item>| item_rect(it, self.scale, &self.dry, Some(resources));
                let rects = items[drawn..drawn + count].iter().map(rect);
                part = rects.fold(part, union);
            }
            drawn += count;
        }
        if missing != Missing::Pdf {
            let mut shown = page.clone();
            shown.items.truncate(drawn);
            self.shown = Some(shown);
        }
        (part, missing)
    }

    fn draw_background(
        &mut self,
        page: &Page,
        resources: &mut RenderResources,
        wait: bool,
    ) -> Missing {
        match draw_page_background(&mut self.dry, page, self.scale, resources, wait) {
            true => Missing::Nothing,
            false => Missing::Pdf,
        }
    }

    /// Draw a part of the page again, with only the items that reach into it. Does nothing and
    /// returns false when the PDF behind the page is not ready.
    fn rebuild_part(
        &mut self,
        page: &Page,
        part: DirtyRect,
        resources: &mut RenderResources,
        wait: bool,
    ) -> bool {
        let (w, h) = (self.dry.width(), self.dry.height());
        let mut fresh = Pixmap::new(w, h).expect("allocate dry pixmap");
        if !draw_page_background(&mut fresh, page, self.scale, resources, wait) {
            return false;
        }
        let near = |item: &&Arc<Item>| {
            let rect = item_rect(item, self.scale, &fresh, Some(resources));
            rect.is_some_and(|r| r.meets(part))
        };
        let near: Vec<_> = page.items.iter().filter(near).collect();
        let rows = part.y..part.y + part.h;
        draw_items(
            &mut fresh,
            &near,
            page.template,
            self.scale,
            resources,
            rows,
        );
        for row in part.rows(w) {
            self.dry.data_mut()[row.clone()].copy_from_slice(&fresh.data()[row]);
        }
        true
    }

    fn clear_rect_bytes(pixmap: &mut Pixmap, rect: DirtyRect) {
        for row in rect.rows(pixmap.width()) {
            pixmap.data_mut()[row].fill(0);
        }
    }

    /// The page with the wet ink on it, each pixel as `map` makes it from red, green, blue, alpha.
    pub fn composite_rgba_patch<T>(&self, rect: DirtyRect, map: impl Fn([u8; 4]) -> T) -> Vec<T> {
        let mut out = Vec::with_capacity((rect.w * rect.h) as usize);
        let stride = self.dry.width() as usize;
        let multiply = self.wet_blend == BlendMode::Multiply;
        let (paper, _) = self.dry.data().as_chunks::<4>();
        // Without wet ink the paper is copied as it is: it is always opaque.
        let wet = self.wet.as_ref().filter(|_| self.last_wet_dirty.is_some());
        for y in rect.y..(rect.y + rect.h) {
            let start = y as usize * stride + rect.x as usize;
            let row = start..start + rect.w as usize;
            let dry = paper[row.clone()].iter();
            let Some(wet) = wet else {
                out.extend(dry.map(|d| map(*d)));
                continue;
            };
            out.extend(dry.zip(&wet.pixels()[row]).map(|(d, w)| {
                if w.alpha() == 0 {
                    return map(*d);
                }
                let inv = 255 - w.alpha() as u32;
                let mix = |d: u8, w: u8| {
                    let (d, w) = (d as u32, w as u32);
                    let ink = if multiply { (w * d + 127) / 255 } else { w };
                    (ink + (d * inv + 127) / 255).min(255) as u8
                };
                map([
                    mix(d[0], w.red()),
                    mix(d[1], w.green()),
                    mix(d[2], w.blue()),
                    255,
                ])
            }));
        }
        out
    }

    pub fn full_rect(&self) -> DirtyRect {
        DirtyRect {
            x: 0,
            y: 0,
            w: self.dry.width(),
            h: self.dry.height(),
        }
    }

    /// Show a stroke while it is drawn. Returns what to update on screen.
    pub fn paint_wet(
        &mut self,
        points: &[RawSample],
        style: StrokeStyle,
        color_hex: &str,
        template: PageTemplate,
    ) -> Option<DirtyRect> {
        if points.is_empty() {
            return self.clear_wet();
        }
        let size = (self.dry.width(), self.dry.height());
        let next = stroke_rect(points, style.width, style.tool, self.scale, size);
        let dirty = union(self.last_wet_dirty, next)?;
        let blend = stroke_blend(style.tool, template);
        let wet = self
            .wet
            .get_or_insert_with(|| Pixmap::new(size.0, size.1).expect("allocate wet pixmap"));

        // Remember only blocks with ink. For small strokes it costs less to upload the whole box.
        let mut before = Vec::new();
        let blank = [0; BLOCK_PIXELS * 4];
        if self.last_wet_dirty.is_some() && self.wet_blend == blend && dirty.w * dirty.h > 256 * 256
        {
            for (_, range) in dirty.blocks(size.0) {
                let part = &mut wet.data_mut()[range.clone()];
                if part != &blank[..part.len()] {
                    let mut block = blank;
                    block[..part.len()].copy_from_slice(part);
                    before.push((range.start, block));
                    part.fill(0);
                }
            }
        } else if let Some(prev) = self.last_wet_dirty {
            Self::clear_rect_bytes(wet, prev);
        }
        // Blend with the paper only in `composite_rgba_patch`.
        draw_stroke_on_pixmap(
            wet,
            points,
            style,
            color_hex,
            PageTemplate::Dark,
            self.scale,
        );
        self.wet_blend = blend;
        self.last_wet_dirty = next;
        if before.is_empty() {
            return Some(dirty);
        }
        let mut before = before.iter().peekable();
        let mut changed = None;
        for (rect, range) in dirty.blocks(size.0) {
            let old = before.next_if(|(start, _)| *start == range.start);
            let old = old.map_or(&blank, |(_, block)| block);
            let new = &wet.data()[range];
            if new != &old[..new.len()] {
                changed = union(changed, Some(rect));
            }
        }
        changed
    }

    /// The stroke is done: draw it with the finished items.
    pub fn commit_stroke(&mut self, item: &Arc<Item>, template: PageTemplate) -> Option<DirtyRect> {
        draw_item(&mut self.dry, item, template, self.scale);
        if let Some(shown) = &mut self.shown {
            shown.items.push(item.clone());
        }
        let wet_dirty = self.clear_wet();
        let item_dirty = match &**item {
            Item::Stroke {
                points,
                width,
                tool,
                ..
            } => {
                let page = (self.dry.width(), self.dry.height());
                stroke_rect(points, *width, *tool, self.scale, page)
            }
            _ => item_rect(item, self.scale, &self.dry, None),
        };
        union(wet_dirty, item_dirty)
    }

    fn clear_wet(&mut self) -> Option<DirtyRect> {
        let prev = self.last_wet_dirty.take();
        if let (Some(r), Some(wet)) = (prev, &mut self.wet) {
            Self::clear_rect_bytes(wet, r);
        }
        prev
    }
}
