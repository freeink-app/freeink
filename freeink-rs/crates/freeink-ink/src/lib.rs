//! Platform-neutral stabilized ink geometry for FreeInk.
//!
//! The way of a stroke:
//! `geometry_points` -> `detect_corners` -> `smooth_points`
//! (zero-phase arc-length Gaussian) -> `simplify_knots` (corner-preserving RDP)
//! -> `width_at` (non-linear pressure curve anchored at p=0.5 -> 1.0x)
//! -> `subdivide_spline` (Centripetal Catmull-Rom) -> `apply_taper`
//! -> `build_ribbons` (seamless round-capped strips).

use serde::{Deserialize, Serialize};

mod nib;
mod ribbon;
mod smooth;
mod steady;

pub use nib::fountain;
pub use ribbon::width_at;
pub use smooth::{append_sample, detect_corners, smooth_points};
pub use steady::steady;

use ribbon::{apply_taper, build_ribbons, subdivide_spline};
pub use ribbon::{arc_curves, dashes};
use smooth::{geometry_points, simplify_knots};

pub const PATH_BATCH_SIZE: usize = 64;
pub(crate) const MAX_RIBBON_SAMPLES: usize = 180;

#[inline]
pub fn clamp(x: f64, lo: f64, hi: f64) -> f64 {
    x.max(lo).min(hi)
}

#[inline]
pub(crate) fn dist(dx: f64, dy: f64) -> f64 {
    (dx * dx + dy * dy).sqrt()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum InkTool {
    #[default]
    Pen,
    Pencil,
    Highlighter,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SmoothingLevel {
    Off,
    #[default]
    Natural,
    Smooth,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct SmoothingPreset {
    pub sigma: f64,
    pub rdp: f64,
    pub p_sigma: f64,
}

impl SmoothingLevel {
    /// How far new ink may go away from the pen, in points of the screen, see `steady`.
    pub const fn reach(self) -> f64 {
        match self {
            SmoothingLevel::Off => 0.0,
            SmoothingLevel::Natural => 0.7,
            SmoothingLevel::Smooth => 1.1,
        }
    }

    pub(crate) const fn preset(self) -> SmoothingPreset {
        match self {
            SmoothingLevel::Off => SmoothingPreset {
                sigma: 0.0,
                rdp: 0.0,
                p_sigma: 1.5,
            },
            SmoothingLevel::Natural => SmoothingPreset {
                sigma: 2.0,
                rdp: 0.35,
                p_sigma: 4.0,
            },
            SmoothingLevel::Smooth => SmoothingPreset {
                sigma: 3.6,
                rdp: 0.65,
                p_sigma: 6.0,
            },
        }
    }
}

/// A full notebook has millions of them. Tilt needs no more digits.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RawSample {
    pub x: f64,
    pub y: f64,
    #[serde(default = "default_pressure")]
    pub p: f64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub tx: f32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub ty: f32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub twist: f32,
}

const fn default_pressure() -> f64 {
    0.5
}

fn is_zero(v: &f32) -> bool {
    *v == 0.0
}

impl RawSample {
    pub fn new(x: f64, y: f64, p: f64) -> Self {
        Self {
            x,
            y,
            p,
            tx: 0.0,
            ty: 0.0,
            twist: 0.0,
        }
    }

    /// Without the digits that no screen or printer can show, which make notes twice as large.
    pub fn rounded(self) -> Self {
        let round = |v: f64, steps: f64| (v * steps).round() / steps;
        Self {
            x: round(self.x, 1e3),
            y: round(self.y, 1e3),
            p: round(self.p, 1e4),
            ..self
        }
    }

    /// A sample at `x`, `y` that is held as if it were `u` of the way from here to `next`.
    pub fn between(&self, next: &Self, u: f64, x: f64, y: f64) -> Self {
        let mix = |a: f64, b: f64| a + (b - a) * u;
        Self {
            x,
            y,
            p: mix(self.p, next.p),
            tx: mix(self.tx.into(), next.tx.into()) as f32,
            ty: mix(self.ty.into(), next.ty.into()) as f32,
            twist: self.twist,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct StrokeStyle {
    #[serde(default)]
    pub tool: InkTool,
    #[serde(default = "default_width")]
    pub width: f64,
    #[serde(default)]
    pub smoothing: SmoothingLevel,
    /// Length of the ink that was cut away before the start and after the end. A cut end is
    /// straight, and it gets thin only as far as the whole stroke did there.
    #[serde(default)]
    pub cut: [f64; 2],
    /// Short pieces between two corners stay whole, such as those of the head of an arrow.
    #[serde(default)]
    pub dashed: bool,
}

const fn default_width() -> f64 {
    3.0
}

impl Default for StrokeStyle {
    fn default() -> Self {
        Self {
            tool: InkTool::Pen,
            width: 3.0,
            smoothing: SmoothingLevel::Natural,
            cut: [0.0; 2],
            dashed: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point2 {
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SplinePoint {
    pub x: f64,
    pub y: f64,
    pub r: f64,
    pub corner: bool,
    /// Place among the points it was made from: 2.5 is halfway between 2 and 3.
    pub at: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Ribbon {
    Dot {
        x: f64,
        y: f64,
        r: f64,
    },
    Strip {
        start: SplinePoint,
        end: SplinePoint,
        left: Vec<Point2>,
        right: Vec<Point2>,
        end_left_angle: f64,
        end_right_angle: f64,
        start_right_angle: f64,
        start_left_angle: f64,
    },
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct StrokeOutline {
    pub points: Vec<SplinePoint>,
    pub ribbons: Vec<Ribbon>,
}

/// Whether the way through three points has a corner of more than 40 degrees at the second one.
fn turns(points: &[RawSample]) -> bool {
    let (ax, ay) = (points[1].x - points[0].x, points[1].y - points[0].y);
    let (bx, by) = (points[2].x - points[1].x, points[2].y - points[1].y);
    ax * bx + ay * by < 0.76 * dist(ax, ay) * dist(bx, by)
}

/// The points a stroke is drawn through and which of them are corners.
fn knots(raw: &[RawSample], style: &StrokeStyle) -> (Vec<RawSample>, Vec<bool>) {
    let smoothed = smooth_points(raw, style.smoothing);
    let mut corners = detect_corners(&smoothed);
    if style.smoothing == SmoothingLevel::Off {
        // What is smooth already has no corner where a small letter bends from point to point.
        for (points, corner) in smoothed.windows(3).zip(&mut corners[1..]) {
            *corner &= turns(points);
        }
    }
    simplify_knots(smoothed, corners, style.smoothing.preset().rdp)
}

fn knot_spline(knots: &[RawSample], corners: &[bool], style: &StrokeStyle) -> Vec<SplinePoint> {
    let radii: Vec<f64> = (0..knots.len())
        .map(|i| width_at(knots, i, style) * 0.5)
        .collect();
    subdivide_spline(knots, &radii, corners)
}

/// The middle of the ink as it is drawn, with the distance from there to its edge. As samples
/// without smoothing, it draws the same ink again.
pub fn middle_line(raw: &[RawSample], style: &StrokeStyle) -> Vec<(RawSample, f64)> {
    let (knots, corners) = knots(&geometry_points(raw, style), style);
    let line = knot_spline(&knots, &corners, style).into_iter().map(|p| {
        let a = knots[p.at as usize];
        let b = knots.get(p.at as usize + 1).copied().unwrap_or(a);
        (a.between(&b, p.at.fract(), p.x, p.y), p.r)
    });
    line.collect()
}

/// Build smooth spline ribbons from raw editable stroke samples.
pub fn outline(raw: &[RawSample], style: &StrokeStyle) -> StrokeOutline {
    let geom = geometry_points(raw, style);
    let raw_count = geom.len();
    let (knots, corners) = knots(&geom, style);
    if knots.is_empty() {
        return StrokeOutline::default();
    }
    let mut spline = knot_spline(&knots, &corners, style);
    apply_taper(&mut spline, style, raw_count);
    if style.dashed {
        let ribbons = dashes(&spline, style);
        let ribbons = ribbons.iter().flat_map(|dash| build_ribbons(dash));
        return StrokeOutline {
            ribbons: ribbons.collect(),
            points: spline,
        };
    }
    let mut ribbons = build_ribbons(&spline);
    // Without an angle between its sides, an end is straight.
    if let Some(Ribbon::Strip {
        start_right_angle,
        start_left_angle,
        ..
    }) = ribbons.first_mut().filter(|_| style.cut[0] > 0.0)
    {
        *start_right_angle = *start_left_angle;
    }
    if let Some(Ribbon::Strip {
        end_right_angle,
        end_left_angle,
        ..
    }) = ribbons.last_mut().filter(|_| style.cut[1] > 0.0)
    {
        *end_right_angle = *end_left_angle;
    }

    StrokeOutline {
        points: spline,
        ribbons,
    }
}
