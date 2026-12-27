//! Ink as a picture of its own, for documents that keep it as one.

use crate::draw::{build_ribbon_path, draw_item, stroke_style};
use freeink_core::{BoxRect, Item, PageTemplate};
use freeink_ink::outline;
use tiny_skia::Pixmap;

const MAX_SIDE: f32 = 4096.0;

/// The box around the ink of the strokes.
pub fn strokes_area(strokes: &[Item]) -> Option<BoxRect> {
    let mut edges: Option<tiny_skia::Rect> = None;
    for item in strokes {
        let Some((points, style, _)) = stroke_style(item) else {
            continue;
        };
        let ribbons = outline(points, &style).ribbons;
        for path in ribbons.iter().filter_map(build_ribbon_path) {
            let b = path.bounds();
            edges = match edges {
                Some(all) => tiny_skia::Rect::from_ltrb(
                    all.left().min(b.left()),
                    all.top().min(b.top()),
                    all.right().max(b.right()),
                    all.bottom().max(b.bottom()),
                ),
                None => Some(b),
            };
        }
    }
    let edges = edges?;
    // Soft edges reach a little over the outline.
    let (x, y) = (edges.left().floor() - 1.0, edges.top().floor() - 1.0);
    let (w, h) = (
        edges.right().ceil() + 1.0 - x,
        edges.bottom().ceil() + 1.0 - y,
    );
    let [x, y, w, h] = [x, y, w, h].map(f64::from);
    Some(BoxRect { x, y, w, h })
}

/// This box as a PNG with a clear background, `scale` pixels for each dot.
pub fn strokes_png(strokes: &[Item], area: BoxRect, scale: f32) -> Option<Vec<u8>> {
    let longest = area.w.max(area.h) as f32;
    let scale = scale.min(MAX_SIDE / longest.max(1.0));
    let side = |v: f64| ((v as f32 * scale).ceil() as u32).max(1);
    let mut pixmap = Pixmap::new(side(area.w), side(area.h))?;
    for item in strokes {
        let mut item = item.clone();
        if let Item::Stroke { points, .. } = &mut item {
            for p in points {
                p.x -= area.x;
                p.y -= area.y;
            }
        }
        // As on a dark page, the highlighter does not look for paper to darken.
        draw_item(&mut pixmap, &item, PageTemplate::Dark, scale);
    }
    pixmap.encode_png().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stroke_becomes_a_picture_around_its_edges() {
        let item: Item = serde_json::from_str(
            r##"{"kind":"stroke","tool":"highlighter","color":"#ffee00","width":4,"points":[[10,10,0.5],[60,12,0.5],[90,40,0.5]]}"##,
        )
        .unwrap();
        let area = strokes_area(std::slice::from_ref(&item)).unwrap();
        // The highlighter is five times as wide as its number.
        assert!(area.x < 1.0 && area.x > -6.0 && area.w > 95.0, "{area:?}");
        let png = strokes_png(&[item], area, 2.0).unwrap();
        let picture = Pixmap::decode_png(&png).unwrap();
        assert_eq!(picture.width(), (area.w * 2.0) as u32);
        let middle = picture
            .pixel(picture.width() / 2, 22 - 2 * area.y as u32)
            .unwrap();
        assert!(middle.alpha() > 60 && middle.alpha() < 80, "{middle:?}");
        assert!(strokes_area(&[]).is_none());
    }
}
