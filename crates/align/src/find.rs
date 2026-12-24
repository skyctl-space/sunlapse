//! Finding a disc without knowing where it is, also when something covers a part of it: the Moon before the Sun, the Earth's shadow on the
//! Moon, or the night side of the Moon.
//!
//! Every point of an edge votes for a centre that lies one radius away on its bright side. The votes of a disc's own edge meet in one
//! place. The edge of the Moon before the Sun curves the other way and is bright outside, so its votes scatter, and so do those of a shadow.

use crate::{edge_of, fit, mean_down, Circle, Fit, FAINT};

/// The longest side of the picture on which it is searched, in pixels.
const SIDE: usize = 480;
/// The least relative step in brightness from one pixel to the next that is an edge.
const STEP: f32 = 0.12;
/// How many places are looked at closely.
const PLACES: usize = 6;

/// A point of an edge and the direction to its bright side.
struct Vote {
    x: f32,
    y: f32,
    dx: f32,
    dy: f32,
    weight: f32,
}

fn votes(w: usize, h: usize, d: &[f32]) -> Vec<Vote> {
    // a little blurred, against noise
    let at = |x: usize, y: usize| d[y * w + x];
    let mut s = d.to_vec();
    for y in 1..h.saturating_sub(1) {
        for x in 1..w - 1 {
            let row = |y: usize| at(x - 1, y) + 2.0 * at(x, y) + at(x + 1, y);
            s[y * w + x] = (row(y - 1) + 2.0 * row(y) + row(y + 1)) / 16.0;
        }
    }
    let mut sorted = s.clone();
    let mut nth = |q: f64| {
        let k = ((sorted.len() - 1) as f64 * q) as usize;
        *sorted.select_nth_unstable_by(k, f32::total_cmp).1
    };
    let (low, top) = (nth(0.02), nth(0.995));
    let floor = 0.03 * (top - low);
    if floor.is_nan() || floor <= 0.0 {
        return vec![];
    }
    let mut out = vec![];
    let step = |x: usize, y: usize| {
        let i = y * w + x;
        let (gx, gy) = ((s[i + 1] - s[i - 1]) / 2.0, (s[i + w] - s[i - w]) / 2.0);
        // against the brightness on the bright side: the edge of a shaded part counts as much as that of a bright one
        let near = [i - 1, i, i + 1, i - w, i + w].iter().map(|k| s[*k]).fold(f32::MIN, f32::max) - low;
        (gx, gy, gx.hypot(gy) / (near + floor))
    };
    for y in 2..h.saturating_sub(2) {
        for x in 2..w - 2 {
            let (gx, gy, g) = step(x, y);
            if g < STEP {
                continue;
            }
            let n = gx.hypot(gy);
            let (dx, dy) = (gx / n, gy / n);
            // only the steepest point across the edge
            let (ax, ay) = (dx.round() as isize, dy.round() as isize);
            let other = |k: isize| step((x as isize + k * ax) as usize, (y as isize + k * ay) as usize).2;
            if other(1) <= g && other(-1) < g {
                out.push(Vote { x: x as f32, y: y as f32, dx, dy, weight: g.min(0.5) });
            }
        }
    }
    out
}

/// The strongest meeting of votes for one radius.
fn meeting(v: &[Vote], w: usize, h: usize, r: f32) -> (f32, f32, f32) {
    let cell = (0.025 * r).max(2.0);
    let (nw, nh) = (((w as f32 + 2.0 * r) / cell) as usize + 3, ((h as f32 + 2.0 * r) / cell) as usize + 3);
    let mut grid = vec![0f32; nw * nh];
    for p in v {
        let (x, y) = (p.x + r * p.dx + r, p.y + r * p.dy + r);
        if x >= 0.0 && y >= 0.0 {
            let (i, j) = ((x / cell) as usize + 1, (y / cell) as usize + 1);
            if i < nw - 1 && j < nh - 1 {
                grid[j * nw + i] += p.weight;
            }
        }
    }
    let mut best = (0.0, 0.0, 0.0);
    for j in 1..nh - 1 {
        for i in 1..nw - 1 {
            if grid[j * nw + i] == 0.0 {
                continue;
            }
            let around: f32 = (j - 1..=j + 1).map(|j| grid[j * nw + i - 1..=j * nw + i + 1].iter().sum::<f32>()).sum();
            if around > best.0 {
                best = (around, (i as f32 - 0.5) * cell - r, (j as f32 - 0.5) * cell - r);
            }
        }
    }
    best
}

/// How much of the part of a circle that lies in the picture was found as its edge, 0 to 1.
pub fn seen(w: usize, h: usize, f: &Fit) -> f64 {
    let c = f.circle;
    let inside = (0..360).filter(|a| {
        let (s, k) = (*a as f64).to_radians().sin_cos();
        let (x, y) = (c.x + c.r * k, c.y + c.r * s);
        x >= 1.0 && y >= 1.0 && x < w as f64 - 2.0 && y < h as f64 - 2.0
    });
    (f.used as f64 / (crate::RAYS * inside.count().max(1)) as f64).min(1.0)
}

/// The disc in a picture, with a radius between the two, and the points of its edge. `None` when there is none.
pub fn find(w: usize, h: usize, d: &[f32], radii: (f64, f64)) -> Option<(Fit, Vec<(f64, f64)>)> {
    assert_eq!(d.len(), w * h);
    let k = w.max(h).div_ceil(SIDE).max(1);
    let (sw, sh, s) = mean_down(w, h, d, k);
    if sw < 8 || sh < 8 {
        return None;
    }
    let v = votes(sw, sh, &s);
    let k99 = (s.len() - 1) * 199 / 200;
    let least = Some(FAINT * *s.clone().select_nth_unstable_by(k99, f32::total_cmp).1);
    let mut found: Vec<(f32, Circle)> = vec![];
    let mut r = radii.0.max(4.0 * k as f64);
    while r <= radii.1 {
        let small = (r / k as f64) as f32;
        let (n, x, y) = meeting(&v, sw, sh, small);
        let large = |v: f32| (v as f64 + 0.5) * k as f64 - 0.5;
        // a larger circle has more edge to be found by chance
        found.push((n / small.sqrt(), Circle { x: large(x), y: large(y), r }));
        r *= 1.04;
    }
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut looked: Vec<Circle> = vec![];
    let mut best: Option<(Fit, Vec<(f64, f64)>)> = None;
    for (_, c) in found {
        if looked.len() >= PLACES {
            break;
        }
        if looked.iter().any(|l| (l.r / c.r - 1.0).abs() < 0.05 && (l.x - c.x).hypot(l.y - c.y) < 0.05 * c.r) {
            continue;
        }
        looked.push(c);
        let p = edge_of(w, h, d, c, least);
        let Some(f) = fit(&p, c, None).filter(|f| f.rms < (0.006 * f.circle.r).max(1.5)) else { continue };
        // once more from the better place: the first guess may have cut off a part of the edge
        let p = edge_of(w, h, d, f.circle, least);
        let Some(f) = fit(&p, f.circle, None) else { continue };
        if best.as_ref().is_none_or(|b| f.used > b.0.used) {
            best = Some((f, p));
        }
    }
    best.filter(|b| seen(w, h, &b.0) > 0.2)
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: usize = 700;
    const H: usize = 600;

    /// A disc with a dark one before it, as in a solar eclipse; `cover` is where its middle is, from the first one's.
    fn eclipse(c: Circle, cover: (f64, f64), dark: f64) -> Vec<f32> {
        let soft = |r: f64, at: f64| 1.0 / (1.0 + ((r - at) / 1.2).exp());
        (0..W * H)
            .map(|i| {
                let (x, y) = ((i % W) as f64 - c.x, (i / W) as f64 - c.y);
                let r = x.hypot(y);
                let sun = soft(r, c.r) * (1.0 - 0.45 * (r / c.r).min(1.0).powi(3)) * (1.0 + 0.05 * (x * 0.5).sin() * (y * 0.4).cos());
                (sun * (1.0 - soft((x - cover.0).hypot(y - cover.1), dark)) + 0.02) as f32
            })
            .collect()
    }

    #[test]
    fn the_moon_before_the_sun_does_not_move_it() {
        let c = Circle { x: 352.4, y: 297.7, r: 200.0 };
        // from first contact to a thin crescent, and out on the other side
        for (dx, dy) in [(395.0, 40.0), (250.0, 30.0), (150.0, 20.0), (80.0, 10.0), (40.0, -10.0), (-30.0, 12.0), (-120.0, -30.0), (-260.0, -20.0)] {
            let d = eclipse(c, (dx, dy), 206.0);
            let (f, p) = find(W, H, &d, (50.0, 600.0)).unwrap_or_else(|| panic!("nothing found at {dx} {dy}"));
            assert!((f.circle.r / c.r - 1.0).abs() < 0.02, "{dx}: {f:?}");
            let f = fit(&p, f.circle, Some(c.r)).unwrap();
            assert!((f.circle.x - c.x).hypot(f.circle.y - c.y) < 0.25, "{dx}: {f:?}");
        }
    }

    #[test]
    fn half_a_moon_and_an_empty_sky() {
        let c = Circle { x: 340.0, y: 310.0, r: 230.0 };
        let day = |x: f64| ((x + 20.0) / 60.0).clamp(0.0, 1.0);
        let d: Vec<f32> = eclipse(c, (5000.0, 0.0), 10.0).iter().enumerate().map(|(i, v)| v * day((i % W) as f64 - c.x) as f32).collect();
        let (f, _) = find(W, H, &d, (50.0, 600.0)).unwrap();
        assert!((f.circle.x - c.x).hypot(f.circle.y - c.y) < 2.0 && (f.circle.r - c.r).abs() < 2.0, "{f:?}");
        assert!(seen(W, H, &f) < 0.65);
        assert!(find(W, H, &vec![0.1; W * H], (50.0, 600.0)).is_none());
    }

    #[test]
    fn a_short_arc_in_front_of_a_noisy_glow() {
        // a part of a large Moon: the sky's own light was taken off, and its noise around nothing also rises by half
        let c = Circle { x: 1150.0, y: 1050.0, r: 1100.0 };
        let mut seed = 7u32;
        let d: Vec<f32> = (0..W * H)
            .map(|i| {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                let r = ((i % W) as f64 - c.x).hypot((i / W) as f64 - c.y) - c.r;
                let moon = 1.0 / (1.0 + (r / 2.0).exp()) + 0.012 * (-r.max(0.0) / 40.0).exp();
                (moon + 0.02 * ((seed >> 8) as f64 / (1u32 << 24) as f64 - 0.5)) as f32
            })
            .collect();
        let (f, _) = find(W, H, &d, (50.0, 1750.0)).unwrap();
        assert!((f.circle.x - c.x).hypot(f.circle.y - c.y) < 8.0 && (f.circle.r - c.r).abs() < 8.0, "{f:?}");
        assert!(seen(W, H, &f) > 0.9, "{f:?}");
    }
}
