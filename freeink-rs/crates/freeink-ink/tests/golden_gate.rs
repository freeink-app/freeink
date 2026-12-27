use freeink_ink::{
    dashes, detect_corners, outline, smooth_points, width_at, RawSample, SmoothingLevel,
    StrokeStyle,
};
use serde_json::Value;
use std::fs;
use std::path::PathBuf;

fn approx_eq(a: f64, b: f64, tol: f64, ctx: &str) {
    assert!(
        (a - b).abs() <= tol,
        "{ctx}: expected {b}, got {a} (diff {})",
        (a - b).abs()
    );
}

#[test]
fn replay_ink_engine_golden_fixtures() {
    let fixture_path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/ink-engine.jsonl");
    let raw = fs::read_to_string(&fixture_path).expect("read ink-engine.jsonl");
    let mut count = 0usize;

    for (line_no, line) in raw.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let case: Value = serde_json::from_str(line).expect("valid jsonl line");
        let func = case["fn"].as_str().unwrap();
        let id = case["id"].as_str().unwrap_or("");
        let label = format!("line {} {} {}", line_no + 1, func, id);

        match func {
            "widthAt" => {
                let points: Vec<RawSample> =
                    serde_json::from_value(case["input"]["points"].clone()).unwrap();
                let index = case["input"]["index"].as_u64().unwrap() as usize;
                let style: StrokeStyle =
                    serde_json::from_value(case["input"]["stroke"].clone()).unwrap();
                let expected = case["expected"].as_f64().unwrap();
                approx_eq(width_at(&points, index, &style), expected, 1e-4, &label);
            }
            "smoothPoints" => {
                let points: Vec<RawSample> =
                    serde_json::from_value(case["input"]["points"].clone()).unwrap();
                let level: SmoothingLevel =
                    serde_json::from_value(case["input"]["level"].clone()).unwrap();
                let expected: Vec<RawSample> =
                    serde_json::from_value(case["expected"].clone()).unwrap();
                let got = smooth_points(&points, level);
                assert_eq!(got.len(), expected.len(), "{label}: length mismatch");
                for (i, (g, e)) in got.iter().zip(expected.iter()).enumerate() {
                    approx_eq(g.x, e.x, 1e-3, &format!("{label}[{i}].x"));
                    approx_eq(g.y, e.y, 1e-3, &format!("{label}[{i}].y"));
                    approx_eq(g.p, e.p, 1e-3, &format!("{label}[{i}].p"));
                }
            }
            "outline" => {
                let points: Vec<RawSample> =
                    serde_json::from_value(case["input"]["points"].clone()).unwrap();
                let style: StrokeStyle =
                    serde_json::from_value(case["input"]["stroke"].clone()).unwrap();
                let got = outline(&points, &style);
                let exp = &case["expected"];
                assert_eq!(
                    got.points.len(),
                    exp["pointCount"].as_u64().unwrap() as usize,
                    "{label}: pointCount"
                );
                assert_eq!(
                    got.ribbons.len(),
                    exp["ribbonCount"].as_u64().unwrap() as usize,
                    "{label}: ribbonCount"
                );
                approx_eq(
                    got.points[0].x,
                    exp["first"]["x"].as_f64().unwrap(),
                    1e-3,
                    &format!("{label}.first.x"),
                );
                approx_eq(
                    got.points[0].y,
                    exp["first"]["y"].as_f64().unwrap(),
                    1e-3,
                    &format!("{label}.first.y"),
                );
                approx_eq(
                    got.points[0].r,
                    exp["first"]["r"].as_f64().unwrap(),
                    1e-3,
                    &format!("{label}.first.r"),
                );
                approx_eq(
                    got.points.last().unwrap().x,
                    exp["last"]["x"].as_f64().unwrap(),
                    1e-3,
                    &format!("{label}.last.x"),
                );
                approx_eq(
                    got.points.last().unwrap().y,
                    exp["last"]["y"].as_f64().unwrap(),
                    1e-3,
                    &format!("{label}.last.y"),
                );
                approx_eq(
                    got.points.last().unwrap().r,
                    exp["last"]["r"].as_f64().unwrap(),
                    1e-3,
                    &format!("{label}.last.r"),
                );
            }
            "outline_summary" => {
                let n = case["input"]["count"].as_u64().unwrap() as usize;
                let style: StrokeStyle =
                    serde_json::from_value(case["input"]["stroke"].clone()).unwrap();
                let dense: Vec<RawSample> = (0..n)
                    .map(|i| {
                        let f = i as f64;
                        RawSample::new(
                            50.0 + 10.0 * f / (n - 1) as f64,
                            82.0 + (f * 0.3).sin() * 0.05,
                            0.5,
                        )
                    })
                    .collect();
                let got = outline(&dense, &style);
                let max_pts = case["expected"]["maxPoints"].as_u64().unwrap() as usize;
                assert!(
                    got.points.len() < max_pts,
                    "{label}: got {} points",
                    got.points.len()
                );
            }
            other => panic!("Unknown fixture fn: {other}"),
        }
        count += 1;
    }
    assert!(count >= 25, "expected full ink golden fixture suite");
}

#[test]
fn ink_already_drawn_does_not_change_while_a_dot_is_filled_in() {
    let dot: Vec<RawSample> = (0..600)
        .map(|i| i as f64 * 0.45)
        .map(|turn| RawSample::new(300.0 + 2.0 * turn.cos(), 300.0 + 2.0 * turn.sin(), 0.5))
        .collect();
    let corners = detect_corners(&dot);
    for drawn in [300, 301, 302, 303, 304] {
        let before = detect_corners(&dot[..drawn]);
        assert_eq!(before[..200], corners[..200]);
    }
}

#[test]
fn dashes_stay_in_place_when_a_line_is_cut_and_begin_anew_at_corners() {
    let style = |from: f64| StrokeStyle {
        width: 3.0,
        smoothing: SmoothingLevel::Off,
        cut: [from, 0.0],
        dashed: true,
        ..StrokeStyle::default()
    };
    let line = |ends: &[(f64, f64)], from: f64| -> Vec<[f64; 2]> {
        let points = ends.iter().map(|&(x, y)| RawSample::new(x, y, 0.5));
        let line = outline(&points.collect::<Vec<_>>(), &style(from)).points;
        let dashes = dashes(&line, &style(from));
        let ends = dashes.iter().map(|d| [d[0].x, d[d.len() - 1].x]);
        ends.collect()
    };
    let whole = line(&[(0.0, 0.0), (195.0, 0.0)], 0.0);
    assert_eq!(whole.len(), 10);
    for (i, dash) in whole.iter().enumerate() {
        approx_eq(dash[0], i as f64 * 20.0, 0.01, "start");
        approx_eq(dash[1], i as f64 * 20.0 + 10.0, 0.01, "end");
    }
    let rest = line(&[(105.0, 0.0), (195.0, 0.0)], 105.0);
    approx_eq(rest[0][0], 105.0, 0.01, "the second half of a dash");
    approx_eq(rest[0][1], 110.0, 0.01, "the second half of a dash");
    assert_eq!(rest.len(), whole.len() - 5);
    // Out and back: the corner has a dash on both sides.
    let bent = line(&[(0.0, 0.0), (33.0, 0.0), (33.0, 40.0)], 0.0);
    assert!(bent.iter().any(|dash| dash[0] == 33.0), "{bent:?}");
}
