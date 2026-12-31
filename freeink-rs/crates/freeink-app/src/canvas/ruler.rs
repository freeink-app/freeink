//! The ruler that lies over the page. A pen that starts at one of its long sides draws along it.
//! It stays where it is in the window while the page moves below.

use crate::state::{ActiveTool, FreeInkApp};
use crate::ui::{bold, muted};
use egui::{vec2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke, Vec2};
use freeink_core::PAGE_W;
use std::f32::consts::{FRAC_PI_2, PI};

/// From the middle to a long side.
const HALF: f32 = 36.;
/// The part at each end that turns it.
const END: f32 = 46.;
/// How close to a side the pen follows it, inside and outside.
const NEAR: (f32, f32) = (9., 14.);
/// A page is as wide as A4 paper.
const CM: f64 = PAGE_W / 21.;

#[derive(Debug, Clone, Copy, Default)]
pub struct Ruler {
    /// The middle, from the middle of the canvas.
    at: Vec2,
    /// Clockwise, up to a quarter turn to each side: then its numbers are never upside down.
    angle: f32,
    /// While it is dragged: whether it turns, where the pointer was, and the angle without steps.
    held: Option<(bool, Pos2, f32)>,
}

/// A side of the ruler on the page, moved by half the width of the ink: a place and a direction.
#[derive(Debug, Clone, Copy)]
pub struct Side {
    at: (f64, f64),
    way: (f64, f64),
}

impl Side {
    /// The nearest place at the side that is on a page of this size.
    pub fn nearest(&self, (x, y): (f64, f64), (width, height): (f64, f64)) -> (f64, f64) {
        let (at, way) = (self.at, self.way);
        let mut u = (x - at.0) * way.0 + (y - at.1) * way.1;
        for (at, way, end) in [(at.0, way.0, width), (at.1, way.1, height)] {
            if way.abs() > 1e-6 {
                let (a, b) = (-at / way, (end - at) / way);
                u = u.clamp(a.min(b), a.max(b));
            }
        }
        (at.0 + way.0 * u, at.1 + way.1 * u)
    }
}

fn turned(angle: f32) -> f32 {
    (angle + FRAC_PI_2).rem_euclid(PI) - FRAC_PI_2
}

impl Ruler {
    /// Along the ruler and across it, from its middle.
    fn place(&self, pos: Pos2, canvas: Rect) -> Vec2 {
        let from = pos - (canvas.center() + self.at);
        let way = Vec2::angled(self.angle);
        vec2(from.dot(way), from.dot(vec2(-way.y, way.x)))
    }

    /// Up to the right counts as more, as in mathematics.
    pub fn degrees(&self) -> i32 {
        (-self.angle.to_degrees().round() as i32).rem_euclid(180)
    }

    fn turn(&mut self, by: f32) {
        self.angle = turned(self.angle + by);
    }

    fn drag(&mut self, pos: Pos2, canvas: Rect) {
        let Some((turns, last, angle)) = self.held else {
            return;
        };
        let mut free = angle;
        if turns {
            let middle = canvas.center() + self.at;
            free = turned(angle + (pos - middle).angle() - (last - middle).angle());
            // It rests at every 15 degrees.
            let step = PI / 12.;
            let rest = (free / step).round() * step;
            let rests = (free - rest).abs() < 0.03;
            self.angle = turned(if rests { rest } else { free });
        } else {
            let half = canvas.size().max(egui::Vec2::ZERO) / 2.;
            self.at = (self.at + (pos - last)).clamp(-half, half);
        }
        self.held = Some((turns, pos, free));
    }
}

impl FreeInkApp {
    /// How long the ruler is: as much as fits, but no more than 20 cm of the page.
    fn ruler_length(&self, canvas: Rect) -> (usize, f32) {
        let cm = CM as f32 * self.zoom;
        let count = (canvas.width() * 0.85 / cm).floor().clamp(3., 20.);
        (count as usize, count * cm + 24.)
    }

    /// Whether the ruler is here. Its sides belong to the tools that write.
    pub(super) fn on_ruler(&self, pos: Pos2, canvas: Rect) -> bool {
        let place = self.ruler_place.place(pos, canvas).abs();
        let half = HALF - if writes(self.tool) { NEAR.0 } else { 0. };
        self.ruler && place.y <= half && place.x <= self.ruler_length(canvas).1 / 2.
    }

    pub(super) fn hold_ruler(&mut self, pos: Pos2, canvas: Rect) {
        let end = self.ruler_length(canvas).1 / 2. - END;
        let turns = self.ruler_place.place(pos, canvas).x.abs() > end;
        self.ruler_place.held = Some((turns, pos, self.ruler_place.angle));
    }

    /// Returns whether it is the ruler that is dragged.
    pub(super) fn drag_ruler(&mut self, pos: Pos2, canvas: Rect) -> bool {
        self.ruler_place.drag(pos, canvas);
        self.ruler_place.held.is_some()
    }

    pub(super) fn drop_ruler(&mut self) {
        self.ruler_place.held = None;
        self.ruler_side = None;
    }

    /// The wheel turns the ruler when the pointer is on it.
    pub(super) fn turn_ruler(&mut self, wheel: f32) {
        self.ruler_place.turn(wheel * 0.04_f32.to_radians());
    }

    /// The side that a line follows which starts here. `page` is where the page starts.
    pub(super) fn side_at(&self, pos: Pos2, canvas: Rect, page: Pos2) -> Option<Side> {
        let ruler = &self.ruler_place;
        let place = ruler.place(pos, canvas);
        let beyond = place.y.abs() - HALF;
        let near = self.ruler && (-NEAR.0..=NEAR.1).contains(&beyond);
        if !near || place.x.abs() > self.ruler_length(canvas).1 / 2. + NEAR.1 {
            return None;
        }
        let way = Vec2::angled(ruler.angle);
        let ink = match self.gesture_tool {
            ActiveTool::Highlighter => self.width as f32 * 2.5,
            tool if writes(tool) => self.width as f32 / 2.,
            _ => return None,
        };
        let across = vec2(-way.y, way.x) * place.y.signum() * (HALF + ink * self.zoom);
        let at = (canvas.center() + ruler.at + across - page) / self.zoom;
        Some(Side {
            at: (at.x.into(), at.y.into()),
            way: (way.x.into(), way.y.into()),
        })
    }

    pub(super) fn draw_ruler(&self, ui: &egui::Ui, p: &Painter, canvas: Rect) {
        if !self.ruler {
            return;
        }
        let visuals = ui.visuals();
        let ruler = &self.ruler_place;
        let (count, length) = self.ruler_length(canvas);
        let middle = canvas.center() + ruler.at;
        let turn = egui::emath::Rot2::from_angle(ruler.angle);
        let at = |x: f32, y: f32| middle + turn * vec2(x, y);
        let (half, quiet) = (length / 2., muted(ui));
        let corners = [(-half, -HALF), (half, -HALF), (half, HALF), (-half, HALF)];
        let corners = corners.map(|(x, y)| at(x, y)).to_vec();
        let fill = visuals.window_fill.gamma_multiply(0.86);
        let edge = Stroke::new(1_f32, quiet);
        p.add(Shape::convex_polygon(corners, fill, edge));
        let text = |x: f32, y: f32, text: String, font: FontId, color: Color32| {
            let text = p.layout_no_wrap(text, font, color);
            let corner = at(x, y) - turn * (text.size() / 2.);
            p.add(egui::epaint::TextShape::new(corner, text, color).with_angle(ruler.angle));
        };
        // Millimetres of the printed page, or only halves when they would be too close.
        let mm = CM as f32 * self.zoom / 10.;
        let step = if mm < 3. { 5 } else { 1 };
        let start = 12. - half;
        for i in (0..=count * 10).step_by(step) {
            let x = start + i as f32 * mm;
            let long = match i % 10 {
                0 => 11.,
                5 => 8.,
                _ => 5.,
            };
            for side in [-HALF, HALF] {
                let to = side - side.signum() * long;
                p.line_segment([at(x, side), at(x, to)], edge);
            }
            if i % 10 == 0 && mm >= 1.6 {
                text(
                    x,
                    -18.,
                    (i / 10).to_string(),
                    FontId::proportional(10.),
                    quiet,
                );
            }
        }
        // Handles to turn it, and its angle.
        let hovered = ui.ctx().pointer_latest_pos();
        let place = hovered.map(|pos| ruler.place(pos, canvas));
        let on = hovered.is_some_and(|pos| self.on_ruler(pos, canvas));
        for side in [-1., 1.] {
            let x = side * (half - END / 2.);
            let hot = on && place.is_some_and(|at| at.x * side > half - END);
            let hot = hot || ruler.held.is_some_and(|(turns, ..)| turns);
            let color = if hot { visuals.hyperlink_color } else { quiet };
            let line = Stroke::new(1.6_f32, color);
            let arc = |i: i32| Vec2::angled(-2.2 + i as f32 * 0.31) * 7.;
            let points = (0..=14).map(|i| at(x, 6.) + turn * arc(i)).collect();
            p.add(Shape::line(points, line));
            let tip = arc(14);
            let head = [tip + vec2(-0.5, -5.), tip, tip + vec2(5., -1.)];
            let head = head.map(|to| at(x, 6.) + turn * to).to_vec();
            p.add(Shape::line(head, line));
        }
        let degrees = format!("{}°", ruler.degrees());
        text(0., 8., degrees, bold(14.), visuals.text_color());
    }
}

fn writes(tool: ActiveTool) -> bool {
    matches!(
        tool,
        ActiveTool::Pen | ActiveTool::Fountain | ActiveTool::Pencil | ActiveTool::Highlighter
    )
}
