//! The pointer over the page. The system only has arrows and crosses, so the others are drawn
//! here, and `system_cursor.rs` gives them to the system.

use crate::state::{ActiveTool, FreeInkApp};
use crate::system_cursor::MARK;
use egui::{vec2, Color32, CursorIcon, Id, LayerId, Order, Painter, Pos2, Rect, Stroke};
use freeink_core::parse_rgba8;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Cursor {
    /// What the tool leaves on the page, or a dot with its icon.
    #[default]
    Tool,
    Dot,
    Cross,
    Arrow,
}

const DARK: Color32 = Color32::from_rgb(38, 57, 82);

/// It can be seen on every paper and every ink.
fn dot(p: &Painter, at: Pos2, radius: f32, color: Color32) {
    p.circle_filled(at, radius + 2., DARK.gamma_multiply(0.45));
    p.circle_filled(at, radius + 1.2, Color32::WHITE);
    p.circle_filled(at, radius, color);
}

fn ring(p: &Painter, at: Pos2, radius: f32) {
    p.circle_stroke(at, radius, Stroke::new(3_f32, Color32::WHITE));
    p.circle_stroke(at, radius, Stroke::new(1.4_f32, DARK));
}

impl FreeInkApp {
    /// Shows the pointer of a tool that works on the page. A very large one is drawn on the page,
    /// where it is a frame or two behind the hand, and so is that of a pen that writes: the one of
    /// the system would run ahead of the ink. Returns the icon for egui.
    pub(super) fn show_cursor(&mut self, p: &Painter, tool: ActiveTool, at: Pos2) -> CursorIcon {
        let ctx = p.ctx();
        let layer = LayerId::new(Order::Background, Id::new("system cursor"));
        let aside = Painter::new(ctx.clone(), layer, Rect::EVERYTHING);
        let icon = self.draw_cursor(&aside, tool, Pos2::ZERO);
        let shapes = ctx.graphics_mut(|g| std::mem::take(g.entry(layer)));
        let shapes: Vec<_> = shapes.all_entries().cloned().collect();
        if self.live_stroke.is_none()
            && self.system_cursor.can_show(&shapes, ctx.pixels_per_point())
        {
            self.cursor_shapes = shapes;
            return MARK;
        }
        for shape in shapes {
            let mut shape = shape.shape;
            shape.translate(at.to_vec2());
            p.add(shape);
        }
        icon
    }

    /// Returns the pointer of the system beside it.
    fn draw_cursor(&self, p: &Painter, tool: ActiveTool, at: Pos2) -> CursorIcon {
        let [r, g, b, _] = parse_rgba8(&self.color);
        let ink = Color32::from_rgb(r, g, b);
        let radius = |width: f64| width as f32 * self.zoom / 2.;
        match (self.cursor, tool) {
            (Cursor::Cross, _) => return CursorIcon::Crosshair,
            (Cursor::Arrow, _) => return CursorIcon::Default,
            (_, ActiveTool::Pen | ActiveTool::Fountain | ActiveTool::Pencil) => {
                dot(p, at, radius(self.width).max(2.5), ink);
            }
            (Cursor::Tool, ActiveTool::Highlighter) => {
                let radius = radius(self.width * 5.).max(4.);
                p.circle_filled(at, radius, ink.gamma_multiply(0.35));
                ring(p, at, radius);
            }
            // While it erases, the canvas draws the ring where the line ends.
            (Cursor::Tool, ActiveTool::PixelEraser) if self.live_erase_pts.is_empty() => {
                ring(p, at, radius(self.eraser_width).max(3.));
            }
            (Cursor::Tool, ActiveTool::PixelEraser) => {}
            (kind, _) => {
                let inks = matches!(tool, ActiveTool::Shape | ActiveTool::Highlighter);
                dot(p, at, 3., if inks { ink } else { DARK });
                if kind == Cursor::Tool {
                    let center = at + vec2(20., 20.);
                    let edge = Stroke::new(1_f32, DARK.gamma_multiply(0.4));
                    p.circle(center, 14., Color32::WHITE, edge);
                    let corner = center - vec2(12., 12.);
                    crate::ui::ribbon::tool_icon(p, corner, Some(tool), DARK);
                }
            }
        }
        CursorIcon::None
    }
}
