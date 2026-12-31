//! What is under the pen before it is finished, and how fast it gets to the screen.

use crate::state::FreeInkApp;
use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Vec2};
use freeink_core::{line_ink, parse_rgba8, Item};
use freeink_ink::{dashes, outline, InkTool, SmoothingLevel, StrokeStyle};
use std::time::{Duration, Instant};

impl FreeInkApp {
    /// Draws the stroke if the pen `sampled` something new.
    pub(super) fn draw_live_ink(&mut self, ctx: &egui::Context, mut sampled: bool) {
        // If the hand stops without lifting, take the predicted tip back.
        if let Some(buf) = self
            .live_stroke
            .as_mut()
            .filter(|b| !b.predicted.is_empty())
        {
            let now = ctx.input(|i| i.time) * 1000.;
            if self.last_sample.is_some_and(|e| now - e.time_ms >= 20.) {
                buf.predicted.clear();
                sampled = true;
            } else {
                ctx.request_repaint_after(Duration::from_millis(20));
            }
        }
        if let Some(buf) = self.live_stroke.as_ref().filter(|_| sampled) {
            let w_start = Instant::now();
            let pts = buf.wet_points();
            let style = StrokeStyle {
                tool: self.live_tool,
                width: self.width,
                smoothing: SmoothingLevel::Off, // the points are the smooth line already
                dashed: self.dashes() && self.live_tool != InkTool::Highlighter,
                ..StrokeStyle::default()
            };
            if let Some(tip) = pts.last() {
                self.ink_tip = Vec2::new(tip.x as f32, tip.y as f32);
            }
            let tpl = self.current_page().template;
            if let Some(view) = self.views.get_mut(&self.current_page_idx) {
                if let Some(rect) = view.surface_mut().paint_wet(&pts, style, &self.color, tpl) {
                    view.upload(ctx, rect);
                }
            }
            self.wet_draw_us = w_start.elapsed().as_micros();
        }
    }

    pub(super) fn draw_live_shape(&self, painter: &egui::Painter, page_rect: Rect) {
        if let Some(((x, y), (x2, y2))) = self.live_shape {
            let at =
                |x: f64, y: f64| page_rect.left_top() + Vec2::new(x as f32, y as f32) * self.zoom;
            let [red, green, blue, _] = parse_rgba8(&self.color);
            let color = Color32::from_rgb(red, green, blue);
            let stroke = Stroke::new(self.width as f32 * self.zoom, color);
            let line = self.figure.line((x, y), (x2, y2), self.width);
            let mut parts = vec![line.iter().map(|&(x, y)| at(x, y)).collect()];
            let ink = line_ink(None, &line, &self.color, self.width);
            if let Item::Stroke { points, .. } = ink {
                if self.dashes() {
                    let style = StrokeStyle {
                        width: self.width,
                        smoothing: SmoothingLevel::Off,
                        ..StrokeStyle::default()
                    };
                    let dashes = dashes(&outline(&points, &style).points, &style);
                    let dashes = dashes.iter();
                    parts = dashes
                        .map(|dash| dash.iter().map(|p| at(p.x, p.y)).collect())
                        .collect();
                }
            }
            for part in parts {
                painter.add(egui::Shape::line(part, stroke));
            }
        }
    }

    /// The numbers that help when somebody says that FreeInk is slow.
    pub(super) fn draw_info(&self, ctx: &egui::Context, at: Pos2) {
        egui::Area::new(egui::Id::new("perf_hud"))
            .fixed_pos(at)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.monospace(&self.drawn_by);
                    let gaps = &self.frame_gaps;
                    if !gaps.is_empty() {
                        let mean = gaps.iter().sum::<f64>() / gaps.len() as f64;
                        let most = gaps.iter().copied().fold(0., f64::max);
                        ui.monospace(format!("FPS:   {:5.1}", 1000. / mean));
                        ui.monospace(format!("Frame: {mean:5.2} ms, slowest {most:.2}"));
                    }
                    ui.monospace(format!("Work:  {:5.2} ms", self.work_ms));
                    ui.monospace(format!("Wet:   {:5} us", self.wet_draw_us));
                    ui.monospace(format!("Input: {:5.1} Hz", self.input_hz));
                    ui.monospace(format!("Pages: {:5}", self.views.len()));
                    if let Some(s) = self.last_sample {
                        let tip = if s.eraser_tip { " eraser" } else { "" };
                        ui.monospace(format!("From:  {:?}{tip}", s.source));
                        ui.monospace(format!("Force: {:5.2}", s.pressure));
                        ui.monospace(format!("Tilt:  {:.0}, {:.0}", s.tilt_x, s.tilt_y));
                    }
                });
            });
    }
}
