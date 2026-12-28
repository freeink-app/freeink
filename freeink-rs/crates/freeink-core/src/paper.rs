//! What is printed on the paper, for the screen, for a PDF and for the small pictures of it.

use crate::model::{PageTemplate, PAGE_W};

type Rgb = [u8; 3];

/// Lines or dots of one color.
#[derive(Default)]
pub struct PaperInk {
    pub color: Rgb,
    /// From one point to another.
    pub lines: Vec<[f64; 4]>,
    pub dots: Vec<(f64, f64)>,
}

const LINE: Rgb = [0xd8, 0xe6, 0xf7];
const STRONG: Rgb = [0xa9, 0xc4, 0xe6];
const MARGIN: Rgb = [0xff, 0xce, 0xd0];

impl PageTemplate {
    /// Whether black ink cannot be seen on it.
    pub fn is_dark(self) -> bool {
        matches!(self, Self::Dark | Self::DarkSquares)
    }

    pub fn color(self) -> Rgb {
        match self.is_dark() {
            true => [0x24, 0x33, 0x40],
            false => [0xff; 3],
        }
    }

    /// The page may be longer than usual, for a printer with a longer paper.
    pub fn ink(self, height: f64) -> Vec<PaperInk> {
        let from = |start: f64, step: f64, end: f64| {
            (0..)
                .map(move |i| start + step * f64::from(i))
                .take_while(move |at| *at < end)
        };
        let across = |y: f64| [0.0, y, PAGE_W, y];
        let down = |x: f64| [x, 0.0, x, height];
        let ink = |color, lines: Vec<[f64; 4]>| PaperInk {
            color,
            lines,
            dots: Vec::new(),
        };
        let ruled = |start, step| ink(LINE, from(start, step, height).map(across).collect());
        let squares = |color, step| {
            let lines = from(0.5, step, PAGE_W).map(down);
            ink(
                color,
                lines.chain(from(0.5, step, height).map(across)).collect(),
            )
        };
        match self {
            Self::Blank | Self::Dark => Vec::new(),
            Self::Ruled => vec![ruled(31.5, 32.0), ink(MARGIN, vec![down(72.0)])],
            Self::Narrow => vec![ruled(23.5, 24.0), ink(MARGIN, vec![down(72.0)])],
            Self::Graph => vec![squares(LINE, 32.0)],
            Self::Squares => vec![squares(LINE, 16.0)],
            Self::DarkSquares => vec![squares([0x3b, 0x4d, 0x5c], 32.0)],
            // Four small squares in a large one, as in the exercise books of Vietnamese schools.
            Self::School => vec![
                squares([0xe6, 0xed, 0xf8], 10.0),
                squares([0xb9, 0xcc, 0xec], 40.0),
                ink(MARGIN, vec![down(80.5)]),
            ],
            Self::Isometric => {
                // Triangles with sides of 32.
                let rise = PAGE_W / 3_f64.sqrt();
                let up = from(0.0, 32.0, height + rise).map(|y| [0.0, y, PAGE_W, y - rise]);
                let fall = from(-(rise / 32.0).ceil() * 32.0, 32.0, height);
                let lines = up.chain(fall.map(|y| [0.0, y, PAGE_W, y + rise]));
                let step = 16.0 * 3_f64.sqrt();
                vec![ink(
                    LINE,
                    lines.chain(from(0.0, step, PAGE_W).map(down)).collect(),
                )]
            }
            // Questions on the left, notes on the right, and a summary at the bottom.
            Self::Cornell => {
                let (top, bottom) = (95.5, ((height - 200.0) / 32.0).floor() * 32.0 - 0.5);
                let lines = from(top + 32.0, 32.0, bottom).map(across).collect();
                let frame = vec![across(top), across(bottom), [232.5, top, 232.5, bottom]];
                vec![ink(LINE, lines), ink(STRONG, frame)]
            }
            Self::Music => {
                let staffs = from(19.5, 168.0, height);
                let lines = staffs.flat_map(|top| (0..5).map(move |k| top + f64::from(k) * 12.0));
                vec![ink(LINE, lines.map(across).collect())]
            }
            Self::Dots => {
                let rows = from(12.0, 24.0, height);
                let dots = rows.flat_map(|y| from(12.0, 24.0, PAGE_W).map(move |x| (x, y)));
                vec![PaperInk {
                    color: [0xb8, 0xcd, 0xe5],
                    dots: dots.collect(),
                    lines: Vec::new(),
                }]
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{LANDSCAPE_H, PAGE_H};
    use PageTemplate::*;

    #[test]
    fn every_paper_is_full_but_not_too_full() {
        for paper in [
            Ruled,
            Narrow,
            Graph,
            Squares,
            School,
            Dots,
            Isometric,
            Cornell,
            Music,
            DarkSquares,
        ] {
            for height in [PAGE_H, PAGE_H * 1.1, LANDSCAPE_H] {
                let ink = paper.ink(height);
                let count = |ink: &PaperInk| ink.lines.len() + ink.dots.len();
                let all: usize = ink.iter().map(count).sum();
                assert!((10..2000).contains(&all), "{paper:?} has {all}");
                let ends = ink
                    .iter()
                    .flat_map(|ink| &ink.lines)
                    .map(|l| l[1].max(l[3]));
                let ends = ends.chain(ink.iter().flat_map(|ink| &ink.dots).map(|dot| dot.1));
                assert!(ends.fold(0.0, f64::max) > height - 230.0, "{paper:?}");
            }
        }
    }
}
