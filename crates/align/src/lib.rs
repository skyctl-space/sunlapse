//! Aligning pictures of the Sun on its limb, also when most of the disc is outside the frame.
//!
//! The edge is searched along rays from an approximate centre, a circle is fitted, and prominences and clouds are left out as outliers.
//! With a short arc the radius and the centre trade off against each other, so a sequence is aligned with one radius for all its pictures:
//! fit each picture freely, take the median radius, and fit again with it. No dependencies, no file formats.
//!
//! `find` looks for the disc without a guess, also in an eclipse; `outline` and `settle` place planets, which are not circles.

mod find;
mod outline;
pub use find::{find, seen};
pub use outline::{outline, settle, Outline};

/// A circle in pixels; pixel (0, 0)'s centre is at (0, 0).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Circle {
    pub x: f64,
    pub y: f64,
    pub r: f64,
}

/// A fitted circle and how well the edge lies on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fit {
    pub circle: Circle,
    /// Root mean square distance of the points used, in pixels.
    pub rms: f64,
    /// The points used and the points found.
    pub used: usize,
    pub found: usize,
}

/// The edge is where the light falls to this part of the disc's own brightness just inside.
const EDGE: f32 = 0.45;
/// What is inside of an edge has at least this part of its brightest value.
const THIN: f32 = 0.4;
/// Where a disc is searched, what is inside of its edge has at least this part of the picture's brightest: the glow around the Moon has not,
/// and there noise alone would make edges.
pub(crate) const FAINT: f32 = 0.04;
/// Rays per degree, and the fewest points worth fitting.
const RAYS: usize = 4;
const MIN_POINTS: usize = 60;

fn sample(d: &[f32], w: usize, h: usize, x: f64, y: f64) -> Option<f32> {
    if !(x >= 0.0 && y >= 0.0 && x < (w - 1) as f64 && y < (h - 1) as f64) {
        return None;
    }
    let (i, j) = (x as usize, y as usize);
    let (fx, fy) = ((x - i as f64) as f32, (y - j as f64) as f32);
    let p = |a: usize, b: usize| d[b * w + a];
    Some((p(i, j) * (1.0 - fx) + p(i + 1, j) * fx) * (1.0 - fy) + (p(i, j + 1) * (1.0 - fx) + p(i + 1, j + 1) * fx) * fy)
}

/// The limb's points near a guess that may be off by a tenth of the radius.
pub fn edge(w: usize, h: usize, d: &[f32], guess: Circle) -> Vec<(f64, f64)> {
    edge_of(w, h, d, guess, None)
}

/// With `least`, the brightness that a disc has at least, also that of a crescent.
fn edge_of(w: usize, h: usize, d: &[f32], guess: Circle, least: Option<f32>) -> Vec<(f64, f64)> {
    assert_eq!(d.len(), w * h);
    let (thin, least) = (least.is_some(), EDGE * least.unwrap_or(0.0));
    let mut out = vec![];
    for k in 0..360 * RAYS {
        let (s, c) = (k as f64 / RAYS as f64).to_radians().sin_cos();
        // from outside inwards: a prominence is met first, but it is darker than the disc and rarely crosses the level
        let steps = (0.24 * guess.r) as usize;
        let profile: Vec<Option<f32>> = (0..steps)
            .map(|i| {
                let r = 1.12 * guess.r - i as f64;
                sample(d, w, h, guess.x + r * c, guess.y + r * s)
            })
            .collect();
        let smooth = |i: usize| -> Option<f32> { Some((profile[i - 1]? + profile[i]? + profile[i + 1]?) / 3.0) };
        let mut last = None;
        for i in 1..steps - 1 {
            let v = smooth(i);
            if let (Some(a), Some(b)) = (last, v) {
                // the brightness 12 to 24 px further in, beyond the bright rim; nearer in a crescent that is too thin for that
                let inside = |from: usize, to: usize| {
                    let v: Vec<f32> = (i + from..(i + to).min(steps)).filter_map(|j| profile[j]).collect();
                    let (lo, hi) = v.iter().fold((f32::MAX, f32::MIN), |a, v| (a.0.min(*v), a.1.max(*v)));
                    (v.len() >= 8).then(|| (EDGE * v.iter().sum::<f32>() / v.len() as f32, !thin || lo >= THIN * hi))
                };
                let level = match inside(12, 24) {
                    Some((l, true)) => Some(l),
                    Some((_, false)) => inside(3, 12).filter(|n| n.1).map(|n| n.0),
                    None => None,
                };
                if let Some(level) = level.filter(|l| a < *l && b >= *l && b > a && *l > least) {
                    let r = 1.12 * guess.r - (i as f64 - 1.0 + ((level - a) / (b - a)) as f64);
                    out.push((guess.x + r * c, guess.y + r * s));
                    break;
                }
            }
            last = v;
        }
    }
    out
}

fn median(v: &mut [f64]) -> f64 {
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

/// The picture made smaller by averaging `k` x `k` pixels: its width, height and pixels.
fn mean_down(w: usize, h: usize, d: &[f32], k: usize) -> (usize, usize, Vec<f32>) {
    let (sw, sh) = (w / k, h / k);
    let mean = |i: usize| (0..k).map(|y| d[(i / sw * k + y) * w + i % sw * k..][..k].iter().sum::<f32>()).sum::<f32>() / (k * k) as f32;
    (sw, sh, (0..sw * sh).map(mean).collect())
}

/// One Gauss-Newton step per call; with `free` the radius moves too.
fn step(p: &[(f64, f64)], c: Circle, free: bool) -> Option<Circle> {
    let rows = p.iter().map(|(x, y)| {
        let (dx, dy) = (x - c.x, y - c.y);
        let d = dx.hypot(dy).max(1e-9);
        ([dx / d, dy / d, 1.0], d - c.r)
    });
    let s = solve(rows, if free { 3 } else { 2 })?;
    Some(Circle { x: c.x + s[0], y: c.y + s[1], r: c.r + s[2] })
}

/// The first `n` unknowns (the others stay 0) for which the rows come closest to their values.
fn solve(rows: impl Iterator<Item = ([f64; 3], f64)>, n: usize) -> Option<[f64; 3]> {
    let (mut a, mut b) = ([[0.0f64; 3]; 3], [0.0f64; 3]);
    for (j, e) in rows {
        for m in 0..3 {
            b[m] += j[m] * e;
            for n in 0..3 {
                a[m][n] += j[m] * j[n];
            }
        }
    }
    // Gaussian elimination with pivoting
    for i in 0..n {
        let k = (i..n).max_by(|x, y| a[*x][i].abs().total_cmp(&a[*y][i].abs()))?;
        a.swap(i, k);
        b.swap(i, k);
        if a[i][i].abs() < 1e-6 {
            return None;
        }
        for m in i + 1..n {
            let f = a[m][i] / a[i][i];
            for q in i..n {
                a[m][q] -= f * a[i][q];
            }
            b[m] -= f * b[i];
        }
    }
    let mut s = [0.0; 3];
    for i in (0..n).rev() {
        s[i] = (b[i] - (i + 1..n).map(|q| a[i][q] * s[q]).sum::<f64>()) / a[i][i];
    }
    Some(s)
}

/// Fits a circle to the edge's points, leaving out those that stand off. `radius`: use this one instead of measuring it.
pub fn fit(points: &[(f64, f64)], guess: Circle, radius: Option<f64>) -> Option<Fit> {
    if points.len() < MIN_POINTS {
        return None;
    }
    let mut c = Circle { r: radius.unwrap_or(guess.r), ..guess };
    let mut used = points.to_vec();
    for _ in 0..12 {
        for _ in 0..3 {
            c = step(&used, c, radius.is_none())?;
        }
        let off: Vec<f64> = points.iter().map(|p| (p.0 - c.x).hypot(p.1 - c.y) - c.r).collect();
        let m = median(&mut off.clone());
        let spread = 1.4826 * median(&mut off.iter().map(|o| (o - m).abs()).collect::<Vec<_>>());
        let limit = (2.5 * spread).max(1.0);
        let next: Vec<(f64, f64)> = points.iter().zip(&off).filter(|(_, o)| (**o - m).abs() <= limit).map(|(p, _)| *p).collect();
        let settled = next.len() == used.len();
        used = next;
        if used.len() < MIN_POINTS || used.len() * 3 < points.len() {
            return None;
        }
        if settled {
            break;
        }
    }
    let rms = (used.iter().map(|p| ((p.0 - c.x).hypot(p.1 - c.y) - c.r).powi(2)).sum::<f64>() / used.len() as f64).sqrt();
    let sane = (c.x - guess.x).hypot(c.y - guess.y) < 0.12 * guess.r && (c.r / guess.r - 1.0).abs() < 0.06;
    (sane && rms.is_finite()).then_some(Fit { circle: c, rms, used: used.len(), found: points.len() })
}

/// A picture's width and height, and by how much it is moved.
pub type Moved = ((usize, usize), (f64, f64));

/// The part that every picture covers when each one is moved: left, top, width, height. They may have different sizes.
pub fn common(pictures: &[Moved]) -> (f64, f64, usize, usize) {
    let max = |f: fn(&Moved) -> f64| pictures.iter().map(f).fold(f64::MIN, f64::max).ceil();
    let min = |f: fn(&Moved) -> f64| pictures.iter().map(f).fold(f64::MAX, f64::min).floor();
    let (l, t) = (max(|p| p.1 .0), max(|p| p.1 .1));
    let (r, b) = (min(|p| p.0 .0 as f64 + p.1 .0), min(|p| p.0 .1 as f64 + p.1 .1));
    (l, t, (r - l).max(0.0) as usize, (b - t).max(0.0) as usize)
}

/// A windowed sinc over six pixels: keeps the fine detail that a cubic one softens.
fn lanczos(f: f64) -> [f32; 6] {
    let k: [f64; 6] = std::array::from_fn(|i| {
        let x = i as f64 - 2.0 - f;
        if x.abs() < 1e-9 {
            1.0
        } else if x.abs() >= 3.0 {
            0.0
        } else {
            let p = std::f64::consts::PI * x;
            3.0 * p.sin() * (p / 3.0).sin() / (p * p)
        }
    });
    let sum: f64 = k.iter().sum();
    k.map(|v| (v / sum) as f32)
}

/// The `ow` x `oh` pixels whose upper left corner is at (x, y) in the picture; fractions are resampled. Outside the picture its border
/// is repeated. Never brighter or darker than the pixels around, so a sharp edge gets no ring.
pub fn window(w: usize, h: usize, d: &[f32], x: f64, y: f64, ow: usize, oh: usize) -> Vec<f32> {
    assert_eq!(d.len(), w * h);
    let (ix, iy) = (x.floor(), y.floor());
    let (kx, ky) = (lanczos(x - ix), lanczos(y - iy));
    let (ix, iy) = (ix as isize, iy as isize);
    let col = |i: isize| i.clamp(0, w as isize - 1) as usize;
    // rows first, for the rows needed and two more above and three below
    let rows = oh + 5;
    let mut mid = vec![0f32; ow * rows];
    for (j, line) in mid.chunks_exact_mut(ow).enumerate() {
        let r = (iy + j as isize - 2).clamp(0, h as isize - 1) as usize;
        let src = &d[r * w..(r + 1) * w];
        for (i, v) in line.iter_mut().enumerate() {
            let at = |n: usize| src[col(ix + i as isize + n as isize - 2)];
            let s: f32 = (0..6).map(|n| kx[n] * at(n)).sum();
            let (a, b) = (at(2), at(3));
            *v = s.clamp(a.min(b).min(at(1)).min(at(4)), a.max(b).max(at(1)).max(at(4)));
        }
    }
    let mut out = vec![0f32; ow * oh];
    for (j, line) in out.chunks_exact_mut(ow).enumerate() {
        for (i, v) in line.iter_mut().enumerate() {
            let at = |n: usize| mid[(j + n) * ow + i];
            let s: f32 = (0..6).map(|n| ky[n] * at(n)).sum();
            let (lo, hi) = (1..5).fold((f32::MAX, f32::MIN), |a, n| (a.0.min(at(n)), a.1.max(at(n))));
            *v = s.clamp(lo, hi);
        }
    }
    out
}

/// The `ow` x `oh` pixels around the point `middle`, turned back by `angle` degrees (clockwise as it is seen): the first one lies at `corner`
/// from the middle, in the picture that is made. Resampled once, like `window`.
pub fn turned(w: usize, h: usize, d: &[f32], middle: (f64, f64), angle: f64, corner: (f64, f64), (ow, oh): (usize, usize)) -> Vec<f32> {
    assert_eq!(d.len(), w * h);
    const PARTS: usize = 512;
    let table: Vec<[f32; 6]> = (0..=PARTS).map(|i| lanczos(i as f64 / PARTS as f64)).collect();
    let (s, c) = angle.to_radians().sin_cos();
    let mut out = vec![0f32; ow * oh];
    for (j, line) in out.chunks_exact_mut(ow).enumerate() {
        let y = corner.1 + j as f64;
        for (i, v) in line.iter_mut().enumerate() {
            let x = corner.0 + i as f64;
            let (px, py) = (middle.0 + c * x - s * y, middle.1 + s * x + c * y);
            let (ix, iy) = (px.floor(), py.floor());
            let (kx, ky) = (&table[((px - ix) * PARTS as f64).round() as usize], &table[((py - iy) * PARTS as f64).round() as usize]);
            let (ix, iy) = (ix as isize, iy as isize);
            let (mut sum, mut lo, mut hi) = (0.0, f32::MAX, f32::MIN);
            for (n, ky) in ky.iter().enumerate() {
                let row = (iy + n as isize - 2).clamp(0, h as isize - 1) as usize * w;
                let mut part = 0.0;
                for (m, kx) in kx.iter().enumerate() {
                    let p = d[row + (ix + m as isize - 2).clamp(0, w as isize - 1) as usize];
                    part += kx * p;
                    if (1..5).contains(&n) && (1..5).contains(&m) {
                        (lo, hi) = (lo.min(p), hi.max(p));
                    }
                }
                sum += ky * part;
            }
            *v = sum.clamp(lo, hi);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: usize = 900;
    const H: usize = 700;

    /// A disc mostly below the frame, with a soft limb, granulation, a bright prominence and a sky glow.
    fn sun(c: Circle) -> Vec<f32> {
        (0..W * H)
            .map(|i| {
                let (x, y) = ((i % W) as f64 - c.x, (i / W) as f64 - c.y);
                let r = x.hypot(y);
                let disc = 1.0 / (1.0 + ((r - c.r) / 1.5).exp()) * (1.0 - 0.3 * (r / c.r).min(1.0).powi(4));
                let grain = 0.04 * ((x * 0.7).sin() * (y * 0.6).cos());
                let prominence = if r > c.r && r < c.r + 40.0 && x > 60.0 && x < 110.0 { 0.55 } else { 0.0 };
                (disc * (1.0 + grain) + prominence + 0.03) as f32
            })
            .collect()
    }

    #[test]
    fn a_partial_limb_is_found_to_a_tenth_of_a_pixel() {
        let c = Circle { x: 430.3, y: 760.8, r: 620.0 };
        let guess = Circle { x: 450.0, y: 740.0, r: 630.0 };
        let p = edge(W, H, &sun(c), guess);
        let f = fit(&p, guess, None).unwrap();
        assert!((f.circle.r - c.r).abs() < 2.0, "{f:?}");
        // with one radius, two pictures are compared to a fraction of a pixel, whatever the radius' own error
        let g = Circle { x: 437.8, y: 752.3, r: 620.0 };
        let q = fit(&edge(W, H, &sun(g), guess), guess, Some(f.circle.r)).unwrap();
        let a = fit(&p, guess, Some(f.circle.r)).unwrap();
        assert!((q.circle.x - a.circle.x - 7.5).abs() < 0.1 && (q.circle.y - a.circle.y + 8.5).abs() < 0.1, "{a:?} {q:?}");
    }

    #[test]
    fn a_picture_without_a_limb_gives_none() {
        let guess = Circle { x: 450.0, y: 740.0, r: 630.0 };
        assert!(fit(&edge(W, H, &vec![0.5; W * H], guess), guess, None).is_none());
        assert!(fit(&edge(W, H, &vec![0.0; W * H], guess), guess, None).is_none());
    }

    #[test]
    fn a_whole_move_copies_the_pixels() {
        let d: Vec<f32> = (0..W * H).map(|i| (i * 7919 % 1000) as f32).collect();
        let o = window(W, H, &d, 5.0, 3.0, 50, 40);
        for j in 0..40 {
            for i in 0..50 {
                assert!((o[j * 50 + i] - d[(j + 3) * W + i + 5]).abs() < 1e-3);
            }
        }
    }

    #[test]
    fn a_moved_limb_lands_where_it_should() {
        let c = Circle { x: 430.3, y: 760.8, r: 620.0 };
        let o = window(W, H, &sun(c), 10.4, 4.7, W - 20, H - 20);
        let guess = Circle { x: 430.0, y: 750.0, r: 625.0 };
        let r = fit(&edge(W, H, &sun(c), guess), guess, None).unwrap().circle;
        let q = fit(&edge(W - 20, H - 20, &o, guess), guess, Some(r.r)).unwrap().circle;
        assert!((r.x - q.x - 10.4).abs() < 0.05 && (r.y - q.y - 4.7).abs() < 0.05, "{r:?} {q:?}");
    }

    #[test]
    fn a_turned_picture_is_turned_back() {
        // a place at the angle a from the middle is seen at a + 30
        let at = |i: usize| ((i % W) as f64 - 400.3, (i / W) as f64 - 350.6);
        let mark = |x: f64, y: f64| ((-((x - 120.0).powi(2) + (y + 40.0).powi(2)) / 200.0).exp()) as f32;
        let (s, c) = 30f64.to_radians().sin_cos();
        let seen: Vec<f32> = (0..W * H).map(at).map(|(x, y)| mark(c * x + s * y, -s * x + c * y)).collect();
        let o = turned(W, H, &seen, (400.3, 350.6), 30.0, (-200.0, -150.0), (400, 300));
        let worst = o.iter().enumerate().map(|(i, v)| (v - mark((i % 400) as f64 - 200.0, (i / 400) as f64 - 150.0)).abs()).fold(0.0, f32::max);
        assert!(worst < 0.005, "{worst}");
        // without an angle it is the same as a move
        let (a, b) = (turned(W, H, &seen, (400.25, 350.5), 0.0, (-100.0, -100.0), (200, 200)), window(W, H, &seen, 300.25, 250.5, 200, 200));
        assert!(a.iter().zip(&b).all(|(a, b)| (a - b).abs() < 0.002));
    }

    #[test]
    fn what_all_pictures_share() {
        let all = |last| [((100, 80), (0.0, 0.0)), ((100, 80), (3.2, -2.5)), last];
        assert_eq!(common(&all(((100, 80), (-1.0, 4.0)))), (4.0, 4.0, 95, 73));
        // a smaller picture from the middle of a larger one
        assert_eq!(common(&all(((60, 50), (20.0, 15.0)))), (20.0, 15.0, 60, 50));
    }
}
