//! The shapes that can be drawn with the Shapes tool.

use crate::model::ShapeKind;

type Point = (f64, f64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Figure {
    /// Saved as what it is.
    Known(ShapeKind),
    /// The others are saved as ink, so versions before 1.26 can show them, too.
    DoubleArrow,
    Axes,
    RightTriangle,
    Diamond,
    Parallelogram,
    Trapezoid,
    Pentagon,
    Hexagon,
    Star,
    Cube,
}

impl Figure {
    /// With their names, in the order of the menu.
    pub const ALL: [(Self, &str); 15] = [
        (Self::Known(ShapeKind::Line), "Line"),
        (Self::Known(ShapeKind::Arrow), "Arrow"),
        (Self::DoubleArrow, "Double arrow"),
        (Self::Axes, "Axes"),
        (Self::Cube, "Cube"),
        (Self::Known(ShapeKind::Rect), "Rectangle"),
        (Self::Known(ShapeKind::Ellipse), "Ellipse"),
        (Self::Known(ShapeKind::Triangle), "Triangle"),
        (Self::RightTriangle, "Right triangle"),
        (Self::Diamond, "Diamond"),
        (Self::Parallelogram, "Parallelogram"),
        (Self::Trapezoid, "Trapezoid"),
        (Self::Pentagon, "Pentagon"),
        (Self::Hexagon, "Hexagon"),
        (Self::Star, "Star"),
    ];

    /// The line it is drawn with, from one corner to the other, as points to connect. It goes back
    /// over itself where a pen would be lifted.
    pub fn line(self, (x, y): Point, (x2, y2): Point, width: f64) -> Vec<Point> {
        let head = |from: Point, tip: Point| {
            let angle = (tip.1 - from.1).atan2(tip.0 - from.0);
            let r = (width * 5.0).max(12.0);
            [-0.45, 0.45].map(|turn| {
                let (sin, cos) = (angle + turn).sin_cos();
                (tip.0 - r * cos, tip.1 - r * sin)
            })
        };
        let arrow = |from: Point, tip: Point| {
            let [one, other] = head(from, tip);
            [from, tip, one, tip, other]
        };
        // Places in the box, from 0 to 1.
        let corners: &[Point] = match self {
            Self::Known(ShapeKind::Line) => &[(0.0, 0.0), (1.0, 1.0)],
            Self::Known(ShapeKind::Arrow) => return arrow((x, y), (x2, y2)).to_vec(),
            Self::DoubleArrow => {
                let [one, other] = head((x2, y2), (x, y));
                let mut line = vec![one, (x, y), other];
                line.extend(arrow((x, y), (x2, y2)));
                return line;
            }
            Self::Axes => {
                // To the right and up, wherever the pen went.
                let ((left, right), (top, bottom)) =
                    ((x.min(x2), x.max(x2)), (y.min(y2), y.max(y2)));
                let middle = ((x + x2) / 2.0, (y + y2) / 2.0);
                let mut line = arrow((left, middle.1), (right, middle.1)).to_vec();
                line.extend([(right, middle.1), middle]);
                line.extend(arrow((middle.0, bottom), (middle.0, top)));
                return line;
            }
            Self::Known(ShapeKind::Ellipse) => {
                let edge = (0..=96).map(|i| {
                    let (sin, cos) = (f64::from(i) * std::f64::consts::PI / 48.0).sin_cos();
                    (
                        (x + x2) / 2.0 + (x2 - x) / 2.0 * cos,
                        (y + y2) / 2.0 + (y2 - y) / 2.0 * sin,
                    )
                });
                return edge.collect();
            }
            Self::Known(ShapeKind::Rect) => {
                &[(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0), (0.0, 0.0)]
            }
            Self::Known(ShapeKind::Triangle) => &[(0.5, 0.0), (1.0, 1.0), (0.0, 1.0), (0.5, 0.0)],
            Self::RightTriangle => &[(0.0, 0.0), (1.0, 1.0), (0.0, 1.0), (0.0, 0.0)],
            Self::Diamond => &[(0.5, 0.0), (1.0, 0.5), (0.5, 1.0), (0.0, 0.5), (0.5, 0.0)],
            Self::Parallelogram => &[
                (0.25, 0.0),
                (1.0, 0.0),
                (0.75, 1.0),
                (0.0, 1.0),
                (0.25, 0.0),
            ],
            Self::Trapezoid => &[
                (0.25, 0.0),
                (0.75, 0.0),
                (1.0, 1.0),
                (0.0, 1.0),
                (0.25, 0.0),
            ],
            Self::Pentagon => &[
                (0.5, 0.0),
                (1.0, 0.382),
                (0.809, 1.0),
                (0.191, 1.0),
                (0.0, 0.382),
                (0.5, 0.0),
            ],
            Self::Hexagon => &[
                (0.25, 0.0),
                (0.75, 0.0),
                (1.0, 0.5),
                (0.75, 1.0),
                (0.25, 1.0),
                (0.0, 0.5),
                (0.25, 0.0),
            ],
            Self::Star => &[
                (0.5, 0.0),
                (0.618, 0.382),
                (1.0, 0.382),
                (0.691, 0.618),
                (0.809, 1.0),
                (0.5, 0.764),
                (0.191, 1.0),
                (0.309, 0.618),
                (0.0, 0.382),
                (0.382, 0.382),
                (0.5, 0.0),
            ],
            Self::Cube => &[
                (0.0, 0.25),
                (0.0, 1.0),
                (0.75, 1.0),
                (0.75, 0.25),
                (0.0, 0.25),
                (0.25, 0.0),
                (1.0, 0.0),
                (0.75, 0.25),
                (1.0, 0.0),
                (1.0, 0.75),
                (0.75, 1.0),
            ],
        };
        let place = |(u, v): &Point| (x + (x2 - x) * u, y + (y2 - y) * v);
        corners.iter().map(place).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{line_ink, set_dashed, split_ink, validate_page, Item, Page, PageTemplate};

    #[test]
    fn figures_and_dashes_survive_a_file_and_the_eraser() {
        let mut page = Page::new(PageTemplate::School);
        for (figure, _) in Figure::ALL {
            let line = figure.line((100.0, 100.0), (300.0, 260.0), 3.0);
            assert!(
                line.iter().all(|p| (99.0..=301.0).contains(&p.0)),
                "{figure:?}"
            );
            let mut item = line_ink(None, &line, "#102030", 3.0);
            set_dashed(&mut item, true);
            page.items.push(item.into());
        }
        let json = serde_json::to_string(&page).unwrap();
        let read = validate_page(&json).unwrap();
        assert_eq!((read.template, &read.items), (page.template, &page.items));
        let newer = json.replace("school", "tomorrow");
        assert_eq!(validate_page(&newer).unwrap().template, PageTemplate::Blank);

        let mut item = Item::clone(&page.items[5]);
        let mark = r##"{"width":12,"points":[{"x":200,"y":90},{"x":200,"y":110}]}"##;
        item.erasures_mut()
            .push(serde_json::from_str(mark).unwrap());
        let parts = split_ink(&item, String::new).unwrap();
        assert!(!parts.is_empty());
        let dashed = |it: &Item| matches!(it, Item::Stroke { dashed: true, .. });
        assert!(parts.iter().all(dashed));
        set_dashed(&mut item, false);
        assert!(!dashed(&item) && matches!(item, Item::Stroke { .. }));
    }
}
