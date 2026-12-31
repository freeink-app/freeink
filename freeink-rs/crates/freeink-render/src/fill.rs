//! Fills the shape of a stroke. Each pixel gets exactly the part of it that the ink covers, where
//! tiny-skia knows only four steps in each direction, which the eye sees along flat lines.

use std::cell::RefCell;
use tiny_skia::{Path, PathSegment, PixmapMut, Point, PremultipliedColorU8, Transform};
use zeno::{Command, Mask, Origin, Scratch, Vector};

/// How far a straight line may be from the curve it stands for, in pixels.
const FLAT: f32 = 0.01;

thread_local! {
    static FILLER: RefCell<Filler> = RefCell::default();
}

/// Draws the parts of one stroke. They lie over each other where they meet, so they are put
/// together first, or their edges would be darker there.
pub(crate) fn fill(pixels: &mut PixmapMut, parts: &[Path], color: [u8; 3], place: Transform) {
    FILLER.with_borrow_mut(|filler| filler.fill(pixels, parts, color, place));
}

/// Memory that is used again for the next stroke.
#[derive(Default)]
struct Filler {
    scratch: Scratch,
    lines: Vec<Command>,
    part: Vec<u8>,
    /// What all parts of the stroke cover, for the pixels in `area`. Zero between two strokes.
    ink: Vec<u8>,
    /// The first pixel with ink in each row of `area`, and the one after the last.
    rows: Vec<(usize, usize)>,
}

/// The pixels of an area: left, top, right, bottom.
type Area = [i32; 4];

impl Filler {
    fn fill(
        &mut self,
        pixels: &mut PixmapMut,
        paths: &[Path],
        [r, g, b]: [u8; 3],
        place: Transform,
    ) {
        let page = [0, 0, pixels.width() as i32, pixels.height() as i32];
        let area = |path: &Path| {
            let b = path.bounds().transform(place)?;
            let area = [
                (b.left().floor() as i32).max(page[0]),
                (b.top().floor() as i32).max(page[1]),
                (b.right().ceil() as i32).min(page[2]),
                (b.bottom().ceil() as i32).min(page[3]),
            ];
            (area[0] < area[2] && area[1] < area[3]).then_some(area)
        };
        let around = |a: Area, b: Area| {
            [
                a[0].min(b[0]),
                a[1].min(b[1]),
                a[2].max(b[2]),
                a[3].max(b[3]),
            ]
        };
        let Some(all) = paths.iter().filter_map(area).reduce(around) else {
            return;
        };
        let wide = (all[2] - all[0]) as usize;
        let high = (all[3] - all[1]) as usize;
        if self.ink.len() < wide * high {
            self.ink.resize(wide * high, 0);
        }
        self.rows.clear();
        self.rows.resize(high, (wide, 0));
        for path in paths {
            if let Some(area) = area(path) {
                self.add(path, place, area, all);
            }
        }
        let page = page[2] as usize;
        let below = pixels.pixels_mut();
        for (y, &(from, to)) in self.rows.iter().enumerate() {
            let ink = &mut self.ink[y * wide..][from.min(to)..to];
            let row = (all[1] as usize + y) * page + all[0] as usize + from.min(to);
            for (below, ink) in below[row..].iter_mut().zip(ink) {
                let ink = u32::from(std::mem::take(ink));
                if ink == 0 {
                    continue;
                }
                let mix = |below: u8, color: u8| {
                    ((u32::from(below) * (255 - ink) + u32::from(color) * ink + 127) / 255) as u8
                };
                let (red, green, blue) = (
                    mix(below.red(), r),
                    mix(below.green(), g),
                    mix(below.blue(), b),
                );
                let alpha = mix(below.alpha(), 255);
                *below = PremultipliedColorU8::from_rgba(red, green, blue, alpha)
                    .expect("no color is above its alpha");
            }
        }
    }

    fn add(&mut self, path: &Path, place: Transform, [x, y, right, bottom]: Area, all: Area) {
        self.lines.clear();
        let mut at = Point::zero();
        let line_to = |lines: &mut Vec<Command>, p: Point| {
            lines.push(Command::LineTo(Vector::new(p.x, p.y)));
        };
        for segment in path.segments() {
            let on_page = |mut p: Point| {
                place.map_point(&mut p);
                Point::from_xy(p.x - x as f32, p.y - y as f32)
            };
            // The bend of a curve says how many lines it needs.
            let bend =
                |a: Point, b: Point, c: Point| (a.x - 2. * b.x + c.x).hypot(a.y - 2. * b.y + c.y);
            let steps = |bend: f32| (bend / FLAT).sqrt().ceil().clamp(1., 100.);
            match segment {
                PathSegment::MoveTo(p) => {
                    at = on_page(p);
                    self.lines.push(Command::MoveTo(Vector::new(at.x, at.y)));
                }
                PathSegment::LineTo(p) => {
                    at = on_page(p);
                    line_to(&mut self.lines, at);
                }
                PathSegment::QuadTo(b, c) => {
                    let (a, b, c) = (at, on_page(b), on_page(c));
                    let n = steps(bend(a, b, c) / 4.);
                    for i in 1..=n as i32 {
                        let u = i as f32 / n;
                        let v = 1. - u;
                        let mix = |a, b, c| v * v * a + 2. * u * v * b + u * u * c;
                        let p = Point::from_xy(mix(a.x, b.x, c.x), mix(a.y, b.y, c.y));
                        line_to(&mut self.lines, p);
                    }
                    at = c;
                }
                PathSegment::CubicTo(b, c, d) => {
                    let (a, b, c, d) = (at, on_page(b), on_page(c), on_page(d));
                    let n = steps(bend(a, b, c).max(bend(b, c, d)) * 0.75);
                    for i in 1..=n as i32 {
                        let u = i as f32 / n;
                        let v = 1. - u;
                        let mix = |a, b, c, d| {
                            v * v * v * a + 3. * u * v * (v * b + u * c) + u * u * u * d
                        };
                        let p = Point::from_xy(mix(a.x, b.x, c.x, d.x), mix(a.y, b.y, c.y, d.y));
                        line_to(&mut self.lines, p);
                    }
                    at = d;
                }
                PathSegment::Close => self.lines.push(Command::Close),
            }
        }
        let (wide, high) = ((right - x) as usize, (bottom - y) as usize);
        self.part.clear();
        self.part.resize(wide * high, 0);
        Mask::with_scratch(&self.lines[..], &mut self.scratch)
            .origin(Origin::TopLeft)
            .size(wide as u32, high as u32)
            .render_into(&mut self.part, None);
        let (left, top) = ((x - all[0]) as usize, (y - all[1]) as usize);
        let stride = (all[2] - all[0]) as usize;
        for (i, part) in self.part.chunks_exact(wide).enumerate() {
            let row = &mut self.rows[top + i];
            *row = (row.0.min(left), row.1.max(left + wide));
            let ink = &mut self.ink[(top + i) * stride + left..];
            for (ink, &part) in ink.iter_mut().zip(part) {
                *ink = (*ink).max(part);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tiny_skia::{PathBuilder, Pixmap, Rect};

    #[test]
    fn each_pixel_gets_what_the_ink_covers_and_joints_are_not_darker() {
        let mut page = Pixmap::new(20, 10).unwrap();
        let bar = |left, right| {
            let bar = Rect::from_ltrb(left, 2.0, right, 4.3).unwrap();
            PathBuilder::from_rect(bar)
        };
        // Two parts that lie over each other, and one that goes out of the page.
        let parts = [bar(2.0, 8.0), bar(6.0, 12.0), bar(12.0, 40.0)];
        let black = [0, 0, 0];
        fill(&mut page.as_mut(), &parts, black, Transform::identity());
        let alpha = |x, y| page.pixel(x, y).unwrap().alpha();
        for x in 2..20 {
            assert_eq!((alpha(x, 1), alpha(x, 3), alpha(x, 5)), (0, 255, 0));
            assert!(alpha(x, 4).abs_diff(77) <= 2, "{x} {}", alpha(x, 4));
        }
        assert_eq!(alpha(1, 3), 0);

        // The area of a small round dot is that of the circle. Nothing is left of the last stroke.
        let mut page = Pixmap::new(20, 10).unwrap();
        let dot = PathBuilder::from_circle(5.3, 5.1, 1.4).unwrap();
        fill(&mut page.as_mut(), &[dot], black, Transform::identity());
        let ink = page.pixels().iter().map(|p| f32::from(p.alpha()) / 255.0);
        let (ink, circle) = (ink.sum::<f32>(), std::f32::consts::PI * 1.4 * 1.4);
        assert!((ink / circle - 1.0).abs() < 0.02, "{ink} {circle}");
    }
}
