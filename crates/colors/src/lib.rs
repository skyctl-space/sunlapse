//! Lays the colors of a picture on each other.
//!
//! The air bends blue light more than red, so a planet that is low in the sky has a blue rim on one side and a red one on the other. The
//! distance between two colors is found by least squares on the picture itself (B. D. Lucas and T. Kanade, "An Iterative Image Registration
//! Technique", IJCAI 1981), while the brightness of the two may differ by a factor and an offset.

use rayon::prelude::*;

/// How far a color lies beside the reference.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shift {
    /// In pixels: what is at (x, y) in the reference is at (x + this.x, y + this.y) in the other color.
    pub x: f64,
    pub y: f64,
    /// How alike the two are when they lie on each other: 1 for the same picture, 0 for nothing in common.
    pub alike: f64,
}

/// Below this the two colors do not show the same thing, or one of them is only noise.
const ALIKE: f64 = 0.8;
/// The air does not pull colors further apart than this share of the picture.
const FARTHEST: f64 = 0.05;
/// So many pixels are enough for a hundredth of a pixel.
const ENOUGH: usize = 400_000;
/// From this share of the brightest on a pixel counts.
const LIT: f32 = 0.03;
const ROUNDS: usize = 20;

/// A light blur, (1 4 6 4 1) / 16 across and down: single pixels of noise would pull the result towards zero.
fn soft(d: &[f32], w: usize) -> Vec<f32> {
    const K: [f32; 5] = [1.0 / 16.0, 4.0 / 16.0, 6.0 / 16.0, 4.0 / 16.0, 1.0 / 16.0];
    let h = d.len() / w;
    let near = |i: usize, k: usize, n: usize| (i + k).saturating_sub(2).min(n - 1);
    let mut across = vec![0.0; d.len()];
    across.par_chunks_mut(w).zip(d.par_chunks(w)).for_each(|(o, row)| {
        o.iter_mut().enumerate().for_each(|(x, o)| *o = (0..5).map(|k| K[k] * row[near(x, k, w)]).sum());
    });
    let mut o = vec![0.0; d.len()];
    o.par_chunks_mut(w).enumerate().for_each(|(y, o)| {
        for (k, s) in K.iter().enumerate() {
            o.iter_mut().zip(&across[near(y, k, h) * w..][..w]).for_each(|(o, v)| *o += s * v);
        }
    });
    o
}

/// The value between the pixels, with a cubic (Catmull-Rom).
fn at(d: &[f32], w: usize, x: f64, y: f64) -> f32 {
    let h = d.len() / w;
    let (i, j) = (x.floor(), y.floor());
    let weights = |t: f32| {
        let (t2, t3) = (t * t, t * t * t);
        [(-t + 2.0 * t2 - t3) / 2.0, (2.0 - 5.0 * t2 + 3.0 * t3) / 2.0, (t + 4.0 * t2 - 3.0 * t3) / 2.0, (t3 - t2) / 2.0]
    };
    let (a, b) = (weights((x - i) as f32), weights((y - j) as f32));
    let near = |i: f64, k: usize, n: usize| (i as isize + k as isize - 1).clamp(0, n as isize - 1) as usize;
    let columns = [0, 1, 2, 3].map(|k| near(i, k, w));
    (0..4).map(|q| b[q] * columns.iter().zip(a).map(|(c, a)| a * d[near(j, q, h) * w + c]).sum::<f32>()).sum()
}

/// Solves four equations; `None` when they do not settle all four.
fn solve(mut m: [[f64; 5]; 4]) -> Option<[f64; 4]> {
    for i in 0..4 {
        let best = (i..4).max_by(|a, b| m[*a][i].abs().total_cmp(&m[*b][i].abs()))?;
        m.swap(i, best);
        if m[i][i].abs() < 1e-12 {
            return None;
        }
        for k in (0..4).filter(|k| *k != i) {
            let f = m[k][i] / m[i][i];
            let row = m[i];
            m[k].iter_mut().zip(row).for_each(|(a, b)| *a -= f * b);
        }
    }
    Some([0, 1, 2, 3].map(|i| m[i][4] / m[i][i]))
}

/// How far `other` lies beside `reference`, two colors of one picture that is `w` pixels wide. `None` when they do not show the same thing.
pub fn measure(w: usize, reference: &[f32], other: &[f32]) -> Option<Shift> {
    let h = reference.len().checked_div(w)?;
    if w < 16 || h < 16 || other.len() != reference.len() {
        return None;
    }
    let (a, b) = (soft(reference, w), soft(other, w));
    let (low, high) = a
        .par_iter()
        .fold(|| (f32::MAX, f32::MIN), |r, v| (r.0.min(*v), r.1.max(*v)))
        .reduce(|| (f32::MAX, f32::MIN), |p, q| (p.0.min(q.0), p.1.max(q.1)));
    let scale = high - low;
    if scale.is_nan() || scale <= 0.0 {
        return None;
    }
    let lit: Vec<usize> = (2..h - 2).flat_map(|y| (2..w - 2).map(move |x| y * w + x)).filter(|i| a[*i] - low > LIT * scale).collect();
    let used: Vec<usize> = lit.iter().copied().step_by(lit.len().div_ceil(ENOUGH).max(1)).collect();
    // how the reference changes when it is moved a little, and how bright it is
    let row = |i: usize| [(a[i + 1] - a[i - 1]) / 2.0, (a[i + w] - a[i - w]) / 2.0, a[i] - low].map(|v| (v / scale) as f64);
    let (mut x, mut y) = (0.0f64, 0.0f64);
    let most = FARTHEST * w.min(h) as f64;
    let mut alike = 0.0;
    for _ in 0..ROUNDS {
        let zero = || ([[0.0f64; 5]; 4], 0.0f64);
        let (m, squares) = used
            .par_chunks(4096)
            .map(|part| {
                let (mut m, mut squares) = zero();
                for i in part {
                    let [gx, gy, light] = row(*i);
                    let v = at(&b, w, (i % w) as f64 + x, (i / w) as f64 + y) as f64;
                    let r = [gx, gy, light, 1.0, v];
                    (0..4).for_each(|p| (0..5).for_each(|q| m[p][q] += r[p] * r[q]));
                    squares += v * v;
                }
                (m, squares)
            })
            .reduce(zero, |mut p, q| {
                p.0.iter_mut().flatten().zip(q.0.iter().flatten()).for_each(|(a, b)| *a += b);
                (p.0, p.1 + q.1)
            });
        let c = solve(m)?;
        // the share of the other color's structure that the reference explains
        let (n, sum) = (m[3][3], m[3][4]);
        let explained: f64 = (0..4).map(|p| c[p] * m[p][4]).sum();
        alike = 1.0 - (squares - explained) / (squares - sum * sum / n).max(1e-30);
        if c[2] <= 0.0 {
            return None;
        }
        let (dx, dy) = (c[0] / c[2], c[1] / c[2]);
        // at first the two can be so far apart that the straight line through a slope points beyond the goal
        let k = (4.0 / dx.hypot(dy)).min(1.0);
        (x, y) = (x - k * dx, y - k * dy);
        if x.hypot(y).is_nan() || x.hypot(y) > most {
            return None;
        }
        if dx.hypot(dy) < 1e-3 {
            break;
        }
    }
    (alike >= ALIKE).then_some(Shift { x, y, alike })
}

/// The picture read at `x` to the right and `y` further down: with what `measure` found, a color lies on the reference.
pub fn moved(w: usize, d: &[f32], x: f64, y: f64) -> Vec<f32> {
    let mut o = vec![0.0; d.len()];
    o.par_chunks_mut(w.max(1)).enumerate().for_each(|(j, o)| o.iter_mut().enumerate().for_each(|(i, o)| *o = at(d, w, i as f64 + x, j as f64 + y)));
    o
}

/// Red and blue against green, for three planes of `w` x `h` pixels that come one after the other. `None` for any other picture, as a grey one,
/// and for a color that does not show what green shows.
pub fn against_green(w: usize, h: usize, planes: &[f32]) -> Option<[Option<Shift>; 2]> {
    let n = w * h;
    if n == 0 || planes.len() != 3 * n {
        return None;
    }
    let green = &planes[n..2 * n];
    Some([measure(w, green, &planes[..n]), measure(w, green, &planes[2 * n..])])
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: usize = 200;

    /// A planet with belts and a spot whose middle is at (x, y).
    fn planet(x: f64, y: f64) -> Vec<f32> {
        (0..W * W)
            .map(|i| {
                let (u, v) = ((i % W) as f64 - x, (i / W) as f64 - y);
                let edge = 1.0 / (1.0 + ((u.hypot(v) - 60.0) / 2.5).exp());
                let spot = 0.4 * (-((u - 20.0).powi(2) + (v + 12.0).powi(2)) / 40.0).exp();
                (0.6 * edge * (1.0 + 0.15 * (v * 0.2 + u * 0.05).sin() - spot)) as f32
            })
            .collect()
    }

    fn grain(d: &mut [f32], by: f32) {
        let mut s = 88172645463325252u64;
        for v in d {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            *v += by * ((s >> 40) as f32 / (1u64 << 23) as f32 - 1.0);
        }
    }

    #[test]
    fn it_finds_how_far_two_colors_are_apart() {
        for (x, y) in [(0.0, 0.0), (1.27, -1.5), (-2.68, 2.09), (7.4, 5.2)] {
            let (mut a, mut b) = (planet(100.0, 98.0), planet(100.0 + x, 98.0 + y));
            // another color is brighter or darker, and so is its sky
            b.iter_mut().for_each(|v| *v = *v * 0.55 + 0.02);
            grain(&mut a, 0.01);
            grain(&mut b[..], 0.01);
            let s = measure(W, &a, &b).unwrap();
            assert!((s.x - x).abs() < 0.03 && (s.y - y).abs() < 0.03 && s.alike > 0.95, "{x} {y}: {s:?}");
            let left = measure(W, &a, &moved(W, &b, s.x, s.y)).unwrap();
            assert!(left.x.hypot(left.y) < 0.02, "{left:?}");
        }
    }

    #[test]
    fn a_color_without_the_planet_is_left_alone() {
        let a = planet(100.0, 100.0);
        let mut noise = vec![0.1; W * W];
        grain(&mut noise, 0.05);
        assert_eq!(measure(W, &a, &noise), None);
        assert_eq!(measure(W, &a, &vec![0.3; W * W]), None);
        assert_eq!(measure(W, &vec![0.3; W * W], &a), None);
        assert_eq!(measure(W, &a, &a[..W * 100]), None);
        // a negative is not the same picture
        assert_eq!(measure(W, &a, &a.iter().map(|v| 1.0 - v).collect::<Vec<_>>()), None);
        let all = [planet(101.0, 100.0), a.clone(), noise].concat();
        let [red, blue] = against_green(W, W, &all).unwrap();
        assert!((red.unwrap().x - 1.0).abs() < 0.02 && blue.is_none());
        assert!(against_green(W, W, &a).is_none() && against_green(W, W, &all[1..]).is_none());
    }
}
