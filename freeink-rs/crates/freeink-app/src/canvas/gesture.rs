//! What the pen, the mouse and fingers do to the page.

use crate::state::{new_id, ActiveTool, ButtonAction, Command, Drag, FreeInkApp};
use egui::Pos2;
use freeink_core::{line_ink, point_in_polygon, set_dashed, Figure, Item, MaskPoint};
use freeink_ink::{InkTool, RawSample, SmoothingLevel};
use freeink_input::{Button, InputSource, LiveStrokeBuffer, PenQueue, PointerEvent, PointerPhase};
use std::sync::Arc;

/// A pen button that stands for a double click does not move between the two. Dots that somebody
/// writes are further apart, in points.
pub(super) const STILL: f32 = 3.;
pub(super) const DOUBLE_CLICK_MS: f64 = 300.;

/// Pointer samples of this frame in window points, with times in ms spread over the frame.
/// Pen samples come from the platform hook. egui repeats them as touches, which the palm
/// rejector drops because the pen was just seen.
/// egui's drag and click states are not used for drawing: a drag only starts after 6 points
/// or 0.8 s, which loses dots and slow strokes, and they merge everything within a frame.
pub(super) fn pointer_events(ctx: &egui::Context, pen: &PenQueue) -> Vec<PointerEvent> {
    let ppp = f64::from(ctx.pixels_per_point());
    let mut pen = pen.lock().map(|mut q| q.split_off(0)).unwrap_or_default();
    for e in &mut pen {
        e.x /= ppp;
        e.y /= ppp;
    }
    ctx.input(|i| {
        let touch = |e: &egui::Event| matches!(e, egui::Event::Touch { .. });
        let source = if i.events.iter().any(touch) {
            InputSource::Touch
        } else {
            InputSource::Mouse
        };
        let mut other: Vec<_> = i
            .events
            .iter()
            .filter_map(|e| {
                use egui::PointerButton::{Middle, Primary, Secondary};
                let mut which = Button::Main;
                let (phase, pos) = match *e {
                    egui::Event::PointerMoved(pos) => (PointerPhase::Move, pos),
                    egui::Event::PointerButton {
                        pos,
                        button: button @ (Primary | Secondary | Middle),
                        pressed,
                        ..
                    } => {
                        which = match button {
                            Secondary => Button::Right,
                            Middle => Button::Middle,
                            _ => Button::Main,
                        };
                        let phase = match pressed {
                            true => PointerPhase::Down,
                            false => PointerPhase::Up,
                        };
                        (phase, pos)
                    }
                    // The system took the finger away, as Windows does with a palm. After a
                    // normal lift this comes too, when the gesture has ended.
                    egui::Event::PointerGone if source == InputSource::Touch => {
                        (PointerPhase::Cancel, egui::Pos2::ZERO)
                    }
                    _ => return None,
                };
                Some(PointerEvent {
                    pointer_id: 0,
                    source,
                    phase,
                    x: f64::from(pos.x),
                    y: f64::from(pos.y),
                    pressure: 0.5,
                    tilt_x: 0.0,
                    tilt_y: 0.0,
                    twist: 0.0,
                    eraser_tip: false,
                    button: which,
                    time_ms: 0.0,
                    pen_ms: None,
                })
            })
            .collect();
        let span = f64::from(i.unstable_dt.min(0.05));
        for list in [&mut pen, &mut other] {
            let n = list.len() as f64;
            for (k, e) in list.iter_mut().enumerate() {
                e.time_ms = (i.time - span * (n - 1.0 - k as f64) / n) * 1000.0;
            }
        }
        pen.append(&mut other);
        pen
    })
}

impl FreeInkApp {
    /// Feed one pointer sample, in page coordinates, to the active tool.
    pub(crate) fn tool_sample(&mut self, sample: PointerEvent) {
        let PointerEvent { phase, x, y, .. } = sample;
        let (width, height) = self.page_size(self.current_page_idx);
        let side = self.ruler_side;
        let (px, py) = side.map_or((x, y), |side| side.nearest((x, y), (width, height)));
        let p = (px.clamp(0.0, width), py.clamp(0.0, height));
        let down = phase == PointerPhase::Down;
        use ActiveTool::{Lasso, ObjectEraser, PixelEraser, SquareLasso};
        let edits = |tool| matches!(tool, Lasso | SquareLasso | ObjectEraser | PixelEraser);
        if down && edits(self.gesture_tool) {
            self.write_drawn_ink();
        }
        match self.gesture_tool {
            ActiveTool::Pen
            | ActiveTool::Fountain
            | ActiveTool::Pencil
            | ActiveTool::Highlighter => {
                let marks = self.gesture_tool == ActiveTool::Highlighter;
                if self.marking.is_some() {
                    self.mark_to((px, py));
                } else if down && marks && side.is_none() && p == (px, py) && self.start_marking(p)
                {
                    // It marks the text.
                } else if down && p == (px, py) {
                    let straight = side.is_some() || self.straight;
                    self.live_tool = match self.gesture_tool {
                        ActiveTool::Pencil => InkTool::Pencil,
                        ActiveTool::Highlighter => InkTool::Highlighter,
                        _ => InkTool::Pen,
                    };
                    let mut stroke =
                        LiveStrokeBuffer::start(self.live_tool, self.pressure, straight);
                    // A hand shakes as much on a page that is shown larger.
                    stroke.reach = self.smoothing.reach() / f64::from(self.zoom);
                    // Without pressure, every stroke has the same width.
                    stroke.fountain = self.pressure && self.gesture_tool == ActiveTool::Fountain;
                    self.live_stroke = Some(stroke);
                }
                if let Some(buf) = &mut self.live_stroke {
                    buf.push(&PointerEvent {
                        x: p.0,
                        y: p.1,
                        ..sample
                    });
                    self.input_count_window += 1;
                }
            }
            // Not on lift: one tap must not take two stacked items.
            ActiveTool::ObjectEraser if phase == PointerPhase::Up => {}
            ActiveTool::ObjectEraser => {
                if down {
                    self.erase_from = (px, py);
                    self.erase_object((px, py), false);
                    return;
                }
                let (x, y) = self.erase_from;
                let way = (px - x).hypot(py - y);
                // A tap takes one thing, however much the hand shakes.
                if way * f64::from(self.zoom) < 4.0 {
                    return;
                }
                let steps = (way / 4.0).ceil();
                for k in 1..=steps as i32 {
                    let u = f64::from(k) / steps;
                    self.erase_object((x + (px - x) * u, y + (py - y) * u), true);
                }
                self.erase_from = (px, py);
            }
            ActiveTool::PixelEraser => {
                let view = self.views.get_mut(&self.current_page_idx);
                if let Some(view) = view.filter(|_| down) {
                    view.surface_mut().start_wipe();
                }
                if down || !self.live_erase_pts.is_empty() {
                    let at = RawSample::new(p.0, p.1, 0.5).rounded();
                    self.live_erase_pts.push(MaskPoint { x: at.x, y: at.y });
                }
            }
            ActiveTool::Shape => {
                if down {
                    self.live_shape = Some((p, p));
                } else if let Some((_, end)) = &mut self.live_shape {
                    *end = p;
                }
            }
            ActiveTool::Lasso | ActiveTool::SquareLasso if down && self.drag.is_none() => {
                if self.adds || !self.start_drag((px, py), self.reach()) {
                    if !self.adds {
                        self.selection.clear();
                    }
                    self.live_lasso = vec![p];
                }
            }
            ActiveTool::Lasso | ActiveTool::SquareLasso => {
                if let Some(drag) = &mut self.drag {
                    drag.to = (px, py);
                    // A small jitter while tapping is not a move.
                    let far = (px - drag.from.0).hypot(py - drag.from.1) * f64::from(self.zoom);
                    if !drag.moved && far > 2.0 {
                        drag.moved = true;
                        self.rebuild_page();
                    }
                } else if !self.live_lasso.is_empty() {
                    if self.gesture_tool == ActiveTool::SquareLasso {
                        let (x, y) = self.live_lasso[0];
                        self.live_lasso = vec![(x, y), (p.0, y), p, (x, p.1), (x, y)];
                    } else {
                        self.live_lasso.push(p);
                    }
                }
            }
            ActiveTool::Text | ActiveTool::Hand => {}
        }
    }

    /// Drop the gesture in progress, such as what a palm drew before the pen arrived.
    pub fn discard_gesture(&mut self) {
        self.drawing = None;
        self.click_waits = false;
        if let Some(before) = self.before_erasing.take() {
            self.restore_snapshot(before);
        }
        self.live_stroke = None;
        self.live_erase_pts.clear();
        self.live_shape = None;
        self.marking = None;
        self.live_lasso.clear();
        self.drop_ruler();
        self.drag = None;
        self.rebuild_page();
    }

    /// Whether this press is the second of a double click that does something. In a text that
    /// belongs to the words.
    pub(super) fn is_second_click(&mut self, press: &PointerEvent, pos: Pos2) -> bool {
        let off = self.double_click == ButtonAction::Command(Command::Nothing);
        let plain = press.button == Button::Main && !press.eraser_tip;
        if off || !plain || press.source == InputSource::Touch || self.tool == ActiveTool::Text {
            self.last_click = None;
            return false;
        }
        let first = self.last_click.replace((pos, press.time_ms));
        let second = first.is_some_and(|(at, ms)| {
            at.distance(pos) <= STILL && press.time_ms - ms <= DOUBLE_CLICK_MS
        });
        if second {
            self.last_click = None;
        }
        second
    }

    /// Undo or redo. Returns the tool, if it is one.
    pub(super) fn run_button(&mut self, action: ButtonAction) -> Option<ActiveTool> {
        match action {
            ButtonAction::Tool(tool) => return Some(tool),
            ButtonAction::Command(Command::Undo) => self.undo(),
            ButtonAction::Command(Command::Redo) => self.redo(),
            ButtonAction::Command(Command::Nothing) => {}
        }
        None
    }

    /// What the double click does now: when its tool is there already, that is the one before.
    pub(super) fn second_action(&self) -> ButtonAction {
        if self.double_click == ButtonAction::Tool(self.tool) {
            return ButtonAction::Tool(self.before_double);
        }
        self.double_click
    }

    /// Takes the tool of the double click for good.
    pub(super) fn take_double_tool(&mut self) {
        if let ButtonAction::Tool(tool) = self.second_action() {
            self.before_double = std::mem::replace(&mut self.tool, tool);
        }
    }

    /// Whether new lines are dashed. Ink of a Word file cannot be.
    pub fn dashes(&self) -> bool {
        self.dashed && self.word.is_none()
    }

    /// Put what was just drawn on the page.
    pub(super) fn add_drawn(&mut self, ctx: &egui::Context, items: Vec<Item>) {
        let items: Vec<_> = items.into_iter().map(Arc::new).collect();
        let tpl = self.current_page().template;
        let view = self.views.get_mut(&self.current_page_idx);
        // A page that was drawn only in part comes with the new items when it is shown next.
        if let Some(view) = view.and_then(|view| (!view.finish()).then_some(view)) {
            for item in &items {
                if let Some(rect) = view.surface_mut().commit_stroke(item, tpl) {
                    view.upload(ctx, rect);
                }
            }
        }
        if self.word.is_some() {
            return items.into_iter().for_each(|item| self.add_word_ink(item));
        }
        self.push_history();
        self.current_page_mut().items.extend(items);
        self.mark_changed();
    }

    /// The pointer was lifted: turn the live gesture into page content.
    pub(crate) fn finish_gesture(&mut self, ctx: &egui::Context) {
        self.drawing = None;
        self.click_waits = false;
        self.drop_ruler();
        if let Some(before) = self.before_erasing.take() {
            match self.word {
                Some(_) => self.mark_changed(),
                None => self.history.push(before),
            }
        }
        self.finish_marking(ctx);
        if let Some(buf) = self.live_stroke.take() {
            let pts = buf.finalize();
            if !pts.is_empty() {
                let item = Item::Stroke {
                    id: Some(new_id()),
                    ink_version: 2,
                    tool: self.live_tool,
                    color: self.color.clone(),
                    width: self.width,
                    smoothing: Some(SmoothingLevel::Off), // the points are the smooth line already
                    points: pts,
                    cut: [0.0; 2],
                    dashed: self.dashes() && self.live_tool != InkTool::Highlighter,
                    erasures: Vec::new(),
                };
                self.add_drawn(ctx, vec![item]);
            }
        }
        if !self.live_erase_pts.is_empty() {
            let pts = std::mem::take(&mut self.live_erase_pts);
            self.apply_pixel_eraser(pts);
        }
        if let Some(((x, y), (x2, y2))) = self.live_shape.take() {
            if (x2 - x).hypot(y2 - y) > 4.0 {
                let id = Some(new_id());
                let mut item = match self.figure {
                    Figure::Known(shape) => Item::Shape {
                        id,
                        shape,
                        x,
                        y,
                        x2,
                        y2,
                        width: self.width,
                        color: self.color.clone(),
                        erasures: Vec::new(),
                    },
                    figure => {
                        let line = figure.line((x, y), (x2, y2), self.width);
                        line_ink(id, &line, &self.color, self.width)
                    }
                };
                set_dashed(&mut item, self.dashes());
                self.add_drawn(ctx, vec![item]);
            }
        }
        // A tap on the selected text goes into it.
        let still = |d: &&Drag| !d.moved && d.resize.is_none();
        if let Some((x, y)) = self.drag.as_ref().filter(still).map(|d| d.from) {
            let text = self.selected_text_item();
            if text.is_some_and(|it| self.hits(&it, x, y)) {
                self.drag = None;
                self.tool = ActiveTool::Text;
                self.use_tool_ink();
                self.open_text_box(ctx, x, y);
            }
        }
        self.finish_drag();
        if !self.live_lasso.is_empty() {
            let poly = std::mem::take(&mut self.live_lasso);
            let (x, y) = poly[0];
            let reach = 4.0 / f64::from(self.zoom);
            // A tap selects the item under it.
            let tap = poly.iter().all(|p| (p.0 - x).hypot(p.1 - y) <= reach);
            let mut around = egui::Rect::NOTHING;
            for (x, y) in &poly {
                around.extend_with(egui::pos2(*x as f32, *y as f32));
            }
            let around = around.expand(1.0);
            let caught = |app: &Self, it: &Item| match it {
                _ if tap => app.hits(it, x, y),
                _ if it.is_locked() => false,
                Item::Stroke { points, .. } => {
                    let before = points.first().into_iter().chain(points);
                    let mut parts = before.zip(points.iter().chain(points.last()));
                    parts.any(|(a, b)| {
                        // Most ink is far away.
                        let [from, to] = [a, b].map(|p| egui::pos2(p.x as f32, p.y as f32));
                        if !around.intersects(egui::Rect::from_two_pos(from, to)) {
                            return false;
                        }
                        // Also between the points: a ruled line has only two.
                        let steps = ((b.x - a.x).hypot(b.y - a.y) / 8.0).ceil().max(1.0);
                        (0..steps as i32).any(|k| {
                            let u = f64::from(k) / steps;
                            let (x, y) = (a.x + (b.x - a.x) * u, a.y + (b.y - a.y) * u);
                            point_in_polygon(x, y, &poly)
                        })
                    })
                }
                _ => {
                    let b = app.bounds(it);
                    point_in_polygon(b.x + b.w * 0.5, b.y + b.h * 0.5, &poly)
                }
            };
            self.part_ink(caught);
            let items = &self.current_page().items;
            let picked: Vec<_> = if tap {
                self.item_at(|it| self.hits(it, x, y), x, y)
                    .map(|i| &items[i])
                    .into_iter()
                    .collect()
            } else {
                items.iter().filter(|it| caught(self, it)).collect()
            };
            let picked = picked.iter().filter_map(|it| it.id());
            let picked: Vec<_> = picked.map(String::from).collect();
            if !self.adds {
                self.selection.clear();
            }
            for id in picked {
                // A tap on what is selected already lets go of it.
                if !(self.adds && tap && self.selection.remove(&id)) {
                    self.selection.insert(id);
                }
            }
            if !self.tool.is_lasso() {
                self.back_from_lasso = Some(self.tool); // the right button had the lasso
            }
        }
    }
}
