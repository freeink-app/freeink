//! The fountain pen.

use super::ribbon::{pen_width, pressure_for};
use super::{dist, RawSample};

/// The nib is a broad edge that lies like this in the hand: up to the right is its thin way.
const EDGE: (f64, f64) = (0.766, -0.643);
/// The width along the edge, compared with the way across it.
const THIN: f64 = 0.4;
/// The direction of a line is that of so much of it, in page units.
const WAY: f64 = 1.5;

/// The line that a fountain pen writes along these points: thin up, broad down, and more so with
/// force. Its width goes into the pressure, so the ink is that of a pen everywhere else, also in
/// older versions, in the web version, in Word and in a PDF.
pub fn fountain(points: &[RawSample]) -> Vec<RawSample> {
    let far = |from: usize, step: isize| {
        let mut at = from;
        while let Some(next) = at.checked_add_signed(step).filter(|&i| i < points.len()) {
            at = next;
            if dist(points[at].x - points[from].x, points[at].y - points[from].y) >= WAY {
                break;
            }
        }
        points[at]
    };
    let widths = (0..points.len()).map(|i| {
        let (a, b) = (far(i, -1), far(i, 1));
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let way = dist(dx, dy);
        // A dot is as broad as the nib.
        let across = match way > 1e-6 {
            true => (dx * EDGE.1 - dy * EDGE.0) / way,
            false => 1.0,
        };
        let nib = (across * across + THIN * THIN * (1.0 - across * across)).sqrt();
        1.2 * nib * (0.25 + 0.75 * pen_width(points[i].p))
    });
    let widths: Vec<f64> = widths.collect();
    let line = points.iter().enumerate().map(|(i, point)| {
        // The nib turns round a corner, it does not jump.
        let near = &widths[i.saturating_sub(2)..(i + 3).min(widths.len())];
        RawSample {
            p: pressure_for(near.iter().sum::<f64>() / near.len() as f64),
            tx: 0.0,
            ty: 0.0,
            ..*point
        }
    });
    line.collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thin_up_and_broad_down() {
        for width in [0.35, 0.7, 1.0, 1.5] {
            assert!((pen_width(pressure_for(width)) - width).abs() < 1e-9);
        }
        let line = |dx: f64, dy: f64, p: f64| {
            let at = |i: i32| RawSample::new(dx * f64::from(i), dy * f64::from(i), p);
            let line = fountain(&(0..30).map(at).collect::<Vec<_>>());
            assert!(
                line.iter().all(|s| s.p == line[0].p),
                "a straight line is even"
            );
            pen_width(line[0].p)
        };
        let (up, down) = (line(0.8, -0.7, 0.5), line(0.5, 0.9, 0.5));
        assert!(down > 2.2 * up, "{up} {down}");
        assert!(down > 1.0 && down < 1.3, "{down}");
        assert!(line(0.5, 0.9, 0.9) > 1.2 * down, "force makes it broader");
        assert!(
            line(0.8, -0.7, 0.05) > 0.22,
            "and a light hand is still seen"
        );

        // Round a corner the width changes over some points. A dot is broad.
        let corner = (0..30).map(|i| {
            let i = f64::from(i);
            RawSample::new(i, if i < 15.0 { -i } else { i - 30.0 }, 0.5)
        });
        let turned = fountain(&corner.collect::<Vec<_>>());
        for two in turned.windows(2) {
            assert!((pen_width(two[0].p) - pen_width(two[1].p)).abs() < 0.25);
        }
        assert!(pen_width(fountain(&[RawSample::new(1.0, 1.0, 0.5)])[0].p) > 1.0);
    }
}
