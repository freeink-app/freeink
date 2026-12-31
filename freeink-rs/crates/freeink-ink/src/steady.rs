//! Finds the movement that the hand meant while the pen shook.

use super::{clamp, dist, RawSample};

/// Time between two points of the result, in ms.
const STEP: f64 = 5.0;
/// Movements that are faster than this many turns in a second are a shake, unless they are wide.
const HAND: f64 = 5.0;
/// The longest time between two samples, in ms. A pen that rests sends nothing.
const REST: f64 = 25.0;
/// How far around a step its speed is taken from, in ms.
const NEAR: f64 = 25.0;
/// Each round holds the places tighter that are still too far away.
const ROUNDS: usize = 6;
/// How far the line may bend between two samples with a gap, as a part of the way between them.
const SLACK: f64 = 0.05;
/// How little such a place counts while the line is within that.
const LOOSE: f64 = 0.01;

/// A place that the line goes near to.
struct Hold {
    /// In steps from the start.
    at: f64,
    x: f64,
    y: f64,
    reach: f64,
    force: f64,
}

/// The movement with the least jerk that stays about `reach` away from the samples: a hand moves
/// like that. A filter with a fixed length cannot do this. It leaves a slow shake, and it takes the
/// steps between two pixels for corners. Here only the width of a shake counts, so corners, small
/// marks and the shape of the letters stay. `times` are in ms, one for each sample.
///
/// What is drawn already stays in place, as a sample moves only what is less than half a second old.
pub fn steady(samples: &[RawSample], times: &[f64], reach: f64) -> Vec<RawSample> {
    if samples.len() < 3 || samples.len() != times.len() || reach <= 0.0 {
        return samples.to_vec();
    }
    // Where each sample is between the points of the result.
    let mut at = Vec::with_capacity(samples.len());
    let mut now = 0.0;
    at.push(now);
    for ms in even_times(samples, times, reach) {
        now += ms / STEP;
        at.push(now);
    }
    let n = (now.ceil() as usize + 1).max(4);
    let place = |at: f64| {
        let i = (at as usize).min(n - 2);
        (i, at - i as f64)
    };
    let stiff = (std::f64::consts::TAU * HAND * STEP / 1000.0).powi(-6);
    let mut holds = Vec::with_capacity(samples.len());
    for (i, s) in samples.iter().enumerate() {
        holds.push(Hold {
            at: at[i],
            x: s.x,
            y: s.y,
            reach,
            force: 1.0,
        });
        let Some(next) = samples.get(i + 1) else {
            break;
        };
        // Nothing came for a while, as the pen rested or the computer was slow. The pen cannot have
        // been far from the way to the next sample. Without this, a fast line that stops runs on.
        let steps = at[i + 1] - at[i];
        let empty = if steps < 2.0 { 1.0 } else { steps.ceil() };
        for k in 1..empty as usize {
            let u = k as f64 / steps;
            holds.push(Hold {
                at: at[i] + k as f64,
                x: s.x + (next.x - s.x) * u,
                y: s.y + (next.y - s.y) * u,
                reach: reach + SLACK * dist(next.x - s.x, next.y - s.y),
                force: LOOSE,
            });
        }
    }
    let mut path = Vec::new();
    for _ in 0..ROUNDS {
        // Least squares with a penalty on the third difference. Only the middle of the matrix and
        // three values beside it are not zero.
        let mut rows = vec![[0.0; 4]; n];
        path = vec![[0.0; 2]; n];
        for hold in &holds {
            let ((i, u), force) = (place(hold.at), hold.force);
            for (j, w) in [(i, force * (1.0 - u)), (i + 1, force * u)] {
                path[j][0] += w * hold.x;
                path[j][1] += w * hold.y;
            }
            rows[i][0] += force * (1.0 - u) * (1.0 - u);
            rows[i][1] += force * (1.0 - u) * u;
            rows[i + 1][0] += force * u * u;
        }
        let jerk = [-1.0, 3.0, -3.0, 1.0];
        for k in 0..n - 3 {
            for i in 0..4 {
                for j in i..4 {
                    rows[k + i][j - i] += stiff * jerk[i] * jerk[j];
                }
            }
        }
        solve(&mut rows, &mut path);
        for hold in &mut holds {
            let (i, u) = place(hold.at);
            let mix = |k: usize| path[i][k] + (path[i + 1][k] - path[i][k]) * u;
            let off = dist(mix(0) - hold.x, mix(1) - hold.y) / hold.reach;
            hold.force *= (off * off).max(1.0);
        }
    }
    // The line ends with the last sample, not with the step after it.
    let steps = (0..n).map(|i| i as f64).take_while(|i| *i < now - 0.5);
    let mut from = 0;
    let points = steps.chain([now]).map(|t| {
        while from + 2 < at.len() && at[from + 1] < t {
            from += 1;
        }
        let along = clamp((t - at[from]) / (at[from + 1] - at[from]), 0.0, 1.0);
        let (i, u) = place(t);
        let mix = |k: usize| path[i][k] + (path[i + 1][k] - path[i][k]) * u;
        // No hand turns as fast as a mouse that sends much at once after the computer was busy. The
        // rounds do not get near enough to that, so the line would leave the way of the pen.
        let (a, b) = (&samples[from], &samples[from + 1]);
        let (x, y) = (a.x + (b.x - a.x) * along, a.y + (b.y - a.y) * along);
        let (dx, dy) = (mix(0) - x, mix(1) - y);
        let most = 2.0 * (reach + SLACK * dist(b.x - a.x, b.y - a.y));
        let part = most / dist(dx, dy).max(most);
        a.between(b, along, x + dx * part, y + dy * part)
    });
    let mut points: Vec<_> = points.collect();
    // The force only needs an average, which is never more than what was there.
    for _ in 0..2 {
        let force: Vec<_> = points.iter().map(|s| s.p).collect();
        for (i, point) in points.iter_mut().enumerate() {
            let near = &force[i.saturating_sub(2)..(i + 3).min(force.len())];
            point.p = near.iter().sum::<f64>() / near.len() as f64;
        }
    }
    points
}

/// The time from each sample to the next, in ms. Only some pens have a clock of their own. The others
/// tell when the app got a sample, often two at once and then none for a while. A fast line would get
/// edges from that, and even turn back. So each step takes the time that its length needs at the speed
/// around it. Steps of a few pixels say little about the speed: they share the time.
fn even_times(samples: &[RawSample], times: &[f64], reach: f64) -> Vec<f64> {
    let few = 4.0 * reach;
    let steps = samples.windows(2).zip(times.windows(2)).map(|(s, t)| {
        let way = dist(s[1].x - s[0].x, s[1].y - s[0].y);
        (clamp(t[1] - t[0], 0.5, REST), way)
    });
    let steps: Vec<(f64, f64)> = steps.collect();
    let rests = |(ms, way): (f64, f64)| ms >= REST && way < few;
    let even = steps.iter().enumerate().map(|(i, &(ms, way))| {
        if rests((ms, way)) {
            return ms;
        }
        let (mut all_ms, mut all_ways) = (ms, way + few);
        let mut add = |side: &mut dyn Iterator<Item = &(f64, f64)>| {
            let mut far = 0.0;
            for (k, &(ms, way)) in side.enumerate() {
                far += ms;
                if rests((ms, way)) || (k >= 2 && far > NEAR) {
                    break;
                }
                all_ms += ms;
                all_ways += way + few;
            }
        };
        add(&mut steps[..i].iter().rev());
        add(&mut steps[i + 1..].iter());
        all_ms * (way + few) / all_ways
    });
    even.collect()
}

/// Solves `rows * x = path` in place. `rows[i][k]` is the value at row `i` and column `i + k` of a
/// symmetric matrix.
fn solve(rows: &mut [[f64; 4]], path: &mut [[f64; 2]]) {
    let n = rows.len();
    for i in 0..n {
        let row = rows[i];
        for k in 1..4.min(n - i) {
            let f = row[k] / row[0];
            for m in k..4 {
                if i + m < n {
                    rows[i + k][m - k] -= f * row[m];
                }
            }
            for c in 0..2 {
                path[i + k][c] -= f * path[i][c];
            }
        }
    }
    for i in (0..n).rev() {
        for c in 0..2 {
            let known: f64 = (1..4.min(n - i)).map(|k| rows[i][k] * path[i + k][c]).sum();
            path[i][c] = (path[i][c] - known) / rows[i][0];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{detect_corners, smooth_points, SmoothingLevel};

    /// `n` samples, 5 ms apart, in whole pixels as a mouse sends them.
    fn samples(n: usize, at: impl Fn(f64) -> (f64, f64)) -> (Vec<RawSample>, Vec<f64>) {
        let points = (0..n).map(|i| {
            let (x, y) = at(i as f64);
            RawSample::new(x.round(), y.round(), 0.5)
        });
        (points.collect(), (0..n).map(|i| i as f64 * 5.0).collect())
    }

    #[test]
    fn a_shake_goes_and_the_letters_stay() {
        // A slow line, almost level, by a hand that shakes ten times in a second.
        let (line, times) = samples(400, |i| (i * 0.5, i * 0.06 + 0.6 * (i * 0.314).sin()));
        let off = |points: &[RawSample]| {
            let middle = points.iter().filter(|p| p.x > 10.0 && p.x < 190.0);
            middle.fold(0.0f64, |most, p| most.max((p.y - p.x * 0.12).abs()))
        };
        let calm = steady(&line, &times, SmoothingLevel::Natural.reach());
        assert!(off(&line) > 1.0 && off(&calm) < 0.35, "{}", off(&calm));
        assert!(!detect_corners(&calm)[1..calm.len() - 1].contains(&true));
        // The filter that old notes keep takes the steps between the pixels for corners.
        assert!(off(&smooth_points(&line, SmoothingLevel::Smooth)) > 0.8);

        // The hook of a small Vietnamese mark, 6 pixels high.
        let (mark, times) = samples(24, |i| (i * 0.5, (i - 12.0).abs() * 0.5));
        let tip = |points: &[RawSample]| points.iter().map(|p| p.y).fold(f64::MAX, f64::min);
        for level in [SmoothingLevel::Natural, SmoothingLevel::Smooth] {
            let calm = steady(&mark, &times, level.reach());
            assert!(tip(&calm) < 1.3 * level.reach(), "{}", tip(&calm));
            for (at, of) in [(0, 0), (calm.len() - 1, 23)] {
                let gap = dist(calm[at].x - mark[of].x, calm[at].y - mark[of].y);
                assert!(gap < 1.3 * level.reach(), "{gap}");
            }
        }

        // What was drawn half a second ago does not move any more while the line grows.
        let (wave, times) = samples(600, |i| (i, 20.0 * (i * 0.1).sin()));
        let whole = steady(&wave, &times, 0.7);
        let part = steady(&wave[..400], &times[..400], 0.7);
        for (a, b) in part.iter().zip(&whole).take(300) {
            assert!(dist(a.x - b.x, a.y - b.y) < 0.02);
        }

        // A fast line ends where the pen did.
        let (fast, _) = samples(3, |i| (i * 40.0, 0.0));
        let calm = steady(&fast, &[0.0, 8.0, 16.0], 0.7);
        assert!((calm.last().unwrap().x - 80.0).abs() < 0.1);

        // It does not run on where the pen rests before it turns.
        let (mut stop, mut times) = samples(13, |i| (i * (24.0 - i), 0.0));
        stop.extend((1..13).map(|i| RawSample::new(144.0, f64::from(i * i) / 3.0, 0.5)));
        times.extend((1..13).map(|i| 200.0 + f64::from(i) * 5.0));
        let calm = steady(&stop, &times, 0.7);
        assert!(calm.iter().all(|p| p.x < 145.3), "{calm:?}");

        // Two fast rounds with a mouse. Its samples get the time of the frame that they came in, and
        // frames are not even. The line keeps turning the same way, without edges.
        for each in [8.0, 16.0] {
            let (round, _) = samples((1256.0 / each) as usize, |i| {
                let (x, y) = (i * each * 0.01).sin_cos();
                (200.0 * x, 120.0 * y)
            });
            let times = (0..round.len()).map(|i| {
                let (at, frames) = (i as f64 * each, [17.0, 22.0, 50.0, 64.0, 85.0]);
                let end = frames.into_iter().find(|end| *end >= at % 85.0).unwrap();
                at - at % 85.0 + end
            });
            let times: Vec<f64> = times.collect();
            let calm = steady(&round, &times, 0.7);
            for p in calm.windows(3) {
                let [(ax, ay), (bx, by)] =
                    [0, 1].map(|i| (p[i + 1].x - p[i].x, p[i + 1].y - p[i].y));
                let bend = (ax * by - ay * bx).atan2(ax * bx + ay * by);
                assert!(bend < 0.05 && bend > -0.2, "{bend} at {:?}", p[1]);
            }
        }

        // Hatching that comes in faster than a hand can move stays where the pen was.
        let (lines, times) = samples(400, |i| {
            let (row, way) = ((i / 12.0).floor(), i % 12.0);
            let down = if row % 2.0 == 0.0 { way } else { 12.0 - way };
            (row * 2.0, down * 4.0)
        });
        let times: Vec<f64> = times.iter().map(|t| t / 5.0).collect();
        let calm = steady(&lines, &times, 0.7);
        assert!(calm.iter().all(|p| p.y > -2.0 && p.y < 50.0), "{calm:?}");

        // Dots, and a level that leaves everything as it is.
        assert_eq!(steady(&wave[..2], &times[..2], 0.7), wave[..2]);
        assert_eq!(steady(&wave, &times, 0.0), wave);
        // Samples that all came at once, and one after a rest.
        for times in [
            vec![0.0; 600],
            (0..600).map(|i| f64::from(i) * 1e6).collect(),
        ] {
            let calm = steady(&wave, &times, 0.7);
            assert!(calm.iter().all(|p| p.x.is_finite() && p.y.abs() < 23.0));
        }
    }
}
