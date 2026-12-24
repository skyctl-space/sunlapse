//! Placing something that is not a circle, or too small for one: a flattened planet, one with a phase, or Saturn with its rings.
//!
//! What shows on a planet moves as it turns, so its features would lead the alignment away. Its outline does not. The outlines of all
//! pictures of a sequence are laid on their common shape, whatever that is.

use crate::median;

/// The outline of the largest bright thing in a picture.
#[derive(Clone, Debug, PartialEq)]
pub struct Outline {
    /// The middle of its light, a first guess.
    pub x: f64,
    pub y: f64,
    /// The radius of a circle with the same area.
    pub r: f64,
    /// One point for each degree, as far as it was found.
    pub points: Vec<(f64, f64)>,
}

/// The places of a shape, which has a radius for each degree.
const N: usize = 360;
/// The least area, in pixels.
const LEAST: usize = 150;

/// `None` when nothing stands out from the sky, or when it reaches the edge of the picture.
pub fn outline(w: usize, h: usize, d: &[f32]) -> Option<Outline> {
    assert_eq!(d.len(), w * h);
    if w < 16 || h < 16 {
        return None;
    }
    let border: Vec<f64> = (0..w * h).filter(|i| i % w < 2 || i % w >= w - 2 || i / w < 2 || i / w >= h - 2).map(|i| d[i] as f64).collect();
    let sky = median(&mut border.clone());
    let noise = 1.4826 * median(&mut border.iter().map(|v| (v - sky).abs()).collect::<Vec<_>>());
    // 3 x 3 means, so that a single hot pixel is not the brightest thing
    let at = |x: usize, y: usize| (y - 1..=y + 1).map(|y| d[y * w + x - 1..=y * w + x + 1].iter().sum::<f32>()).sum::<f32>() as f64 / 9.0;
    let mut s = vec![sky; w * h];
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            s[y * w + x] = at(x, y);
        }
    }
    let top = s.iter().copied().fold(f64::MIN, f64::max);
    if (top - sky).is_nan() || top - sky <= 8.0 * noise.max(1e-12) {
        return None;
    }
    let level = sky + (0.25 * (top - sky)).max(4.0 * noise);
    // the largest group of bright pixels
    let mut group = vec![0u32; w * h];
    let (mut best, mut count, mut all) = (0, 0usize, 0);
    for start in 0..w * h {
        if s[start] < level || group[start] != 0 {
            continue;
        }
        all += 1;
        group[start] = all;
        let (mut stack, mut n) = (vec![start], 0);
        while let Some(i) = stack.pop() {
            n += 1;
            let (x, y) = (i % w, i / w);
            for (ok, j) in [(x > 0, i.wrapping_sub(1)), (x + 1 < w, i + 1), (y > 0, i.wrapping_sub(w)), (y + 1 < h, i + w)] {
                if ok && s[j] >= level && group[j] == 0 {
                    group[j] = all;
                    stack.push(j);
                }
            }
        }
        if n > count {
            (best, count) = (all, n);
        }
    }
    if count < LEAST {
        return None;
    }
    let mine: Vec<usize> = (0..w * h).filter(|i| group[*i] == best).collect();
    if mine.iter().any(|i| i % w < 2 || i % w >= w - 2 || i / w < 2 || i / w >= h - 2) {
        return None;
    }
    let mean = |f: fn(usize, usize) -> usize| mine.iter().map(|i| f(*i, w) as f64).sum::<f64>() / count as f64;
    let (x, y, r) = (mean(|i, w| i % w), mean(|i, w| i / w), (count as f64 / std::f64::consts::PI).sqrt());
    // the edge is where the light is half of what the disc usually has
    let half = sky + 0.5 * (median(&mut mine.iter().map(|i| s[*i]).collect::<Vec<_>>()) - sky);
    let steps = (2.6 * r) as usize;
    let mut points = vec![];
    for a in 0..N {
        let (sin, cos) = (a as f64).to_radians().sin_cos();
        let place = |k: usize| (x + k as f64 * cos, y + k as f64 * sin);
        let value = |k: usize| {
            let (x, y) = place(k);
            crate::sample(d, w, h, x, y).map(|v| v as f64)
        };
        let own = |k: usize| {
            let (x, y) = place(k);
            x >= 0.0 && y >= 0.0 && x < w as f64 - 0.5 && y < h as f64 - 0.5 && group[y.round() as usize * w + x.round() as usize] == best
        };
        // from outside: a moon's shadow on the disc, or the gap before a ring, is not its edge
        let last = (0..steps).rev().find(|k| own(*k) && value(*k).is_some_and(|v| v >= half));
        if let Some((k, (v, next))) = last.and_then(|k| Some((k, (value(k)?, value(k + 1)?)))) {
            if next < half {
                let r = k as f64 + (v - half) / (v - next);
                points.push((x + r * cos, y + r * sin));
            }
        }
    }
    (points.len() > N / 2).then_some(Outline { x, y, r, points })
}

/// A shape as a radius for each degree, smoothed over a few of them.
struct Shape(Vec<f64>);

impl Shape {
    fn at(&self, angle: f64) -> (f64, f64) {
        let a = angle.rem_euclid(360.0);
        let (i, f) = (a as usize % N, a - a.floor());
        let (p, q) = (self.0[i], self.0[(i + 1) % N]);
        (p * (1.0 - f) + q * f, (q - p).to_degrees())
    }

    /// From the points of many outlines, each seen from its own middle.
    fn of<'a>(all: impl Iterator<Item = (&'a [(f64, f64)], (f64, f64))>) -> Shape {
        let mut at: Vec<Vec<f64>> = vec![vec![]; N];
        for (points, m) in all {
            for (x, y) in points {
                let a = (y - m.1).atan2(x - m.0).to_degrees().rem_euclid(360.0);
                at[a as usize % N].push((x - m.0).hypot(y - m.1));
            }
        }
        let raw: Vec<Option<f64>> = at.iter_mut().map(|v| (!v.is_empty()).then(|| median(v))).collect();
        let mut r: Vec<f64> = (0..N)
            .map(|i| {
                let mut near: Vec<f64> = (0..5).filter_map(|k| raw[(i + N + k - 2) % N]).collect();
                // where no picture has an edge, the nearest place that has one
                if near.is_empty() {
                    near.extend((1..N).find_map(|k| raw[(i + k) % N].or(raw[(i + N - k) % N])));
                }
                near.iter().sum::<f64>() / near.len().max(1) as f64
            })
            .collect();
        // its own middle stays where it is: otherwise the shape and all the places could wander off together
        let sum = |f: fn(f64) -> f64| r.iter().enumerate().map(|(a, r)| r * f((a as f64 + 0.5).to_radians())).sum::<f64>() * 2.0 / N as f64;
        let (c, s) = (sum(f64::cos), sum(f64::sin));
        for (a, r) in r.iter_mut().enumerate() {
            let (sin, cos) = (a as f64 + 0.5).to_radians().sin_cos();
            *r -= c * cos + s * sin;
        }
        // a value stands for the middle of its degree
        Shape((0..N).map(|i| (r[i] + r[(i + N - 1) % N]) / 2.0).collect())
    }
}

/// Where the common shape of all outlines lies in each picture, and how far its points are from it (root mean square). `None` when
/// something else was in the way. With fewer than three outlines each is its own shape.
pub fn settle(all: &[Option<Outline>]) -> Vec<Option<(f64, f64, f64)>> {
    let mut at: Vec<Option<(f64, f64, f64)>> = all.iter().map(|o| o.as_ref().map(|o| (o.x, o.y, 0.0))).collect();
    for _ in 0..6 {
        let shape = Shape::of(all.iter().zip(&at).filter_map(|(o, a)| Some((o.as_ref()?.points.as_slice(), a.map(|a| (a.0, a.1))?))));
        for (o, a) in all.iter().zip(at.iter_mut()) {
            *a = o.as_ref().zip(*a).and_then(|(o, a)| place(o, &shape, (a.0, a.1)));
        }
    }
    at
}

/// Moves the shape to the points of one outline; it may also be a little larger or smaller, as with worse seeing.
fn place(o: &Outline, shape: &Shape, from: (f64, f64)) -> Option<(f64, f64, f64)> {
    let mut m = from;
    let mut rms = 0.0;
    for _ in 0..4 {
        let rows: Vec<([f64; 3], f64)> = o
            .points
            .iter()
            .map(|(x, y)| {
                let (x, y) = (x - m.0, y - m.1);
                let a = y.atan2(x);
                let (r, slope) = shape.at(a.to_degrees());
                let (s, c) = a.sin_cos();
                let k = slope / r.max(1.0);
                ([c + k * s, s - k * c, 1.0], x.hypot(y) - r)
            })
            .collect();
        let e: Vec<f64> = rows.iter().map(|r| r.1).collect();
        let mid = median(&mut e.clone());
        let spread = 1.4826 * median(&mut e.iter().map(|v| (v - mid).abs()).collect::<Vec<_>>());
        let near: Vec<&([f64; 3], f64)> = rows.iter().filter(|r| (r.1 - mid).abs() <= (3.0 * spread).max(0.5)).collect();
        if near.len() < N / 2 {
            return None;
        }
        let s = crate::solve(near.iter().map(|r| (r.0, r.1)), 3)?;
        m = (m.0 + s[0], m.1 + s[1]);
        rms = (near.iter().map(|r| (r.1 - (0..3).map(|k| r.0[k] * s[k]).sum::<f64>()).powi(2)).sum::<f64>() / near.len() as f64).sqrt();
    }
    ((m.0 - o.x).hypot(m.1 - o.y) < 0.3 * o.r).then_some((m.0, m.1, rms))
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: usize = 260;
    const H: usize = 220;

    fn noise(i: usize) -> f64 {
        ((i as u64).wrapping_mul(0x9e3779b97f4a7c15).rotate_left(31).wrapping_mul(0xbf58476d1ce4e5b9) >> 40) as f64 / (1 << 24) as f64 - 0.5
    }

    /// Jupiter: flattened, with belts, a spot that moves from picture to picture, a shadow at the edge in some of them, and a moon beside it.
    fn jupiter(n: usize, x0: f64, y0: f64, ring: bool) -> Vec<f32> {
        let blur = 1.4 + 0.5 * (n % 3) as f64;
        (0..W * H)
            .map(|i| {
                let (x, y) = ((i % W) as f64 - x0, (i / W) as f64 - y0);
                let r = x.hypot(y / 0.935);
                let disc = 1.0 / (1.0 + ((r - 50.0) / blur).exp()) * (1.0 - 0.5 * (r / 50.0).min(1.0).powi(4));
                let belts = 1.0 - 0.25 * (-((y - 12.0) / 5.0).powi(2)).exp() - 0.2 * (-((y + 14.0) / 6.0).powi(2)).exp();
                let spot = 1.0 - 0.4 * (-((x + 40.0 - 6.0 * n as f64).powi(2) + (y - 20.0).powi(2)) / 60.0).exp();
                let shadow = if n % 4 == 1 { 1.0 - 0.95 * (-((x - 44.0).powi(2) + (y - 8.0).powi(2)) / 12.0).exp() } else { 1.0 };
                let moon = 0.5 * (-((x + 75.0 - 2.0 * n as f64).powi(2) + (y - 3.0).powi(2)) / 4.0).exp();
                let e = x.hypot(y / 0.35);
                let rings = if ring && (62.0..90.0).contains(&e) { 0.6 } else { 0.0 };
                (0.7 * disc * belts * spot * shadow + moon + rings + 0.03 + 0.02 * noise(i * 31 + n * 977)) as f32
            })
            .collect()
    }

    #[test]
    fn a_planet_is_placed_by_its_outline_and_not_by_what_moves_on_it() {
        for ring in [false, true] {
            let true_at: Vec<(f64, f64)> = (0..12).map(|n| (130.0 + 7.3 * (n as f64 * 1.3).sin(), 110.0 + 5.1 * (n as f64 * 0.7).cos())).collect();
            let all: Vec<_> = true_at.iter().enumerate().map(|(n, p)| outline(W, H, &jupiter(n, p.0, p.1, ring))).collect();
            let at = settle(&all);
            // the common shape may lie beside the middle; from picture to picture it may not
            let off: Vec<(f64, f64)> = at.iter().zip(&true_at).map(|(a, t)| a.map(|a| (a.0 - t.0, a.1 - t.1)).expect("found")).collect();
            let mean = off.iter().fold((0.0, 0.0), |a, o| (a.0 + o.0 / 12.0, a.1 + o.1 / 12.0));
            for (n, o) in off.iter().enumerate() {
                assert!((o.0 - mean.0).hypot(o.1 - mean.1) < 0.2, "ring {ring}, picture {n}: {o:?} against {mean:?}");
            }
        }
    }

    #[test]
    fn what_is_cut_or_missing_gives_none() {
        assert!(outline(W, H, &jupiter(0, 30.0, 110.0, false)).is_none());
        let sky: Vec<f32> = (0..W * H).map(|i| (0.03 + 0.02 * noise(i)) as f32).collect();
        assert!(outline(W, H, &sky).is_none());
        assert_eq!(settle(&[None]), [None]);
    }
}
