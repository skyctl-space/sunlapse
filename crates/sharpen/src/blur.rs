//! Gaussian blur of a picture. Narrow kernels are summed up, wide ones use the recursive filter of I. T. Young and L. J. van Vliet,
//! "Recursive implementation of the Gaussian filter", Signal Processing 44 (1995), whose time does not depend on the width.

use rayon::prelude::*;

/// The widest kernel that is summed up, in pixels from its middle.
const MAX_REACH: usize = 6;
/// Columns that the recursive filter takes together.
const STRIPE: usize = 64;

/// The kernel from its middle outwards, cut just inside three sigma, with sum 1.
fn kernel(sigma: f32) -> Vec<f32> {
    let reach = ((3.0 * sigma).ceil() as usize).max(2) - 1;
    let g: Vec<f64> = (0..=reach).map(|i| (-((i * i) as f64) / (2.0 * sigma as f64 * sigma as f64)).exp()).collect();
    let sum = 2.0 * g.iter().sum::<f64>() - g[0];
    g.iter().map(|v| (v / sum) as f32).collect()
}

/// A blur of one width, for pictures of one size. Beyond the edges the picture goes on with its last pixel.
pub struct Blur {
    w: usize,
    kind: Kind,
    between: Vec<f32>,
}

enum Kind {
    None,
    Sum(Vec<f32>),
    Recursive([f32; 4]),
}

impl Blur {
    pub fn new(w: usize, h: usize, sigma: f32) -> Blur {
        let kind = if sigma.is_nan() || sigma <= 0.0 {
            Kind::None
        } else {
            let k = kernel(sigma);
            if k.len() <= MAX_REACH + 1 {
                Kind::Sum(k)
            } else {
                Kind::Recursive(recursive(sigma as f64))
            }
        };
        Blur { w, kind, between: vec![0.0; w * h] }
    }

    pub fn run(&mut self, from: &[f32], to: &mut [f32]) {
        let w = self.w;
        assert!(from.len() == self.between.len() && to.len() == from.len());
        if from.is_empty() {
            return;
        }
        match &self.kind {
            Kind::None => to.copy_from_slice(from),
            Kind::Sum(k) => {
                self.between.par_chunks_mut(w).zip(from.par_chunks(w)).for_each(|(o, i)| along(i, o, k));
                let (between, h) = (&self.between, from.len() / w);
                to.par_chunks_mut(w).enumerate().for_each(|(y, o)| {
                    let row = |y: usize| &between[y * w..][..w];
                    o.iter_mut().zip(row(y)).for_each(|(o, v)| *o = v * k[0]);
                    for (d, k) in k.iter().enumerate().skip(1) {
                        let (a, b) = (row(y.saturating_sub(d)), row((y + d).min(h - 1)));
                        o.iter_mut().zip(a).zip(b).for_each(|((o, a), b)| *o += k * (a + b));
                    }
                });
            }
            Kind::Recursive(c) => {
                self.between.par_chunks_mut(w).zip(from.par_chunks(w)).for_each(|(o, i)| {
                    o.copy_from_slice(i);
                    there_and_back(o, 1, c);
                });
                down(&self.between, to, w, c);
            }
        }
    }
}

fn along(i: &[f32], o: &mut [f32], k: &[f32]) {
    let (n, reach) = (i.len(), k.len() - 1);
    let one = |x: usize| {
        let at = |x: isize| i[x.clamp(0, n as isize - 1) as usize];
        k[0] * i[x] + (1..=reach).map(|d| k[d] * (at(x as isize - d as isize) + at(x as isize + d as isize))).sum::<f32>()
    };
    if n <= 2 * reach {
        o.iter_mut().enumerate().for_each(|(x, o)| *o = one(x));
        return;
    }
    for x in (0..reach).chain(n - reach..n) {
        o[x] = one(x);
    }
    let (inner, m) = (&mut o[reach..n - reach], n - 2 * reach);
    inner.iter_mut().zip(&i[reach..]).for_each(|(o, v)| *o = v * k[0]);
    for (d, k) in k.iter().enumerate().skip(1) {
        inner.iter_mut().zip(&i[reach - d..][..m]).zip(&i[reach + d..][..m]).for_each(|((o, a), b)| *o += k * (a + b));
    }
}

/// The filter's own part and its three feedbacks.
fn recursive(s: f64) -> [f32; 4] {
    let q = if s > 2.5 { 0.98711 * s - 0.96330 } else { 3.97156 - 4.14554 * (1.0 - 0.26891 * s).sqrt() };
    let b0 = 1.57825 + 2.44413 * q + 1.4281 * q * q + 0.422205 * q * q * q;
    let b1 = (2.44413 * q + 2.85619 * q * q + 1.26661 * q * q * q) / b0;
    let b2 = -(1.4281 * q * q + 1.26661 * q * q * q) / b0;
    let b3 = 0.422205 * q * q * q / b0;
    [(1.0 - b1 - b2 - b3) as f32, b1 as f32, b2 as f32, b3 as f32]
}

/// Filters rows of `n` columns from the first to the last and back.
fn there_and_back(d: &mut [f32], n: usize, c: &[f32; 4]) {
    let rows = d.len() / n;
    let mut go = |order: &mut dyn Iterator<Item = usize>| {
        let mut past: Option<[Vec<f32>; 3]> = None;
        for y in order {
            let row = &mut d[y * n..][..n];
            let p = past.get_or_insert_with(|| std::array::from_fn(|_| row.to_vec()));
            let [p1, p2, p3] = p;
            for x in 0..n {
                let v = c[0] * row[x] + c[1] * p1[x] + c[2] * p2[x] + c[3] * p3[x];
                (row[x], p3[x], p2[x], p1[x]) = (v, p2[x], p1[x], v);
            }
        }
    };
    go(&mut (0..rows));
    go(&mut (0..rows).rev());
}

/// The filter along the columns, in stripes that fit the cache.
fn down(from: &[f32], to: &mut [f32], w: usize, c: &[f32; 4]) {
    let h = from.len() / w;
    let stripes: Vec<Vec<f32>> = (0..w.div_ceil(STRIPE))
        .into_par_iter()
        .map(|s| {
            let (a, b) = (s * STRIPE, ((s + 1) * STRIPE).min(w));
            let mut d = Vec::with_capacity((b - a) * h);
            from.chunks(w).for_each(|r| d.extend_from_slice(&r[a..b]));
            there_and_back(&mut d, b - a, c);
            d
        })
        .collect();
    to.par_chunks_mut(w).enumerate().for_each(|(y, o)| {
        for (s, o) in o.chunks_mut(STRIPE).enumerate() {
            o.copy_from_slice(&stripes[s][y * o.len()..][..o.len()]);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn blurred(d: &[f32], w: usize, s: f32) -> Vec<f32> {
        let mut o = vec![0.0; d.len()];
        Blur::new(w, d.len() / w, s).run(d, &mut o);
        o
    }

    #[test]
    fn a_point_becomes_a_gaussian_and_keeps_its_light() {
        let (w, h) = (141, 133);
        for s in [0.6f32, 1.3, 2.3, 2.5, 4.0, 9.0] {
            let mut d = vec![0.0; w * h];
            d[66 * w + 70] = 1.0;
            let o = blurred(&d, w, s);
            assert!((o.iter().sum::<f32>() - 1.0).abs() < 1e-3, "{s}: {}", o.iter().sum::<f32>());
            let peak = 1.0 / (2.0 * std::f32::consts::PI * s * s);
            // the smallest kernel has only three pixels a side, so its middle is higher
            assert!((o[66 * w + 70] / peak - 1.0).abs() < 0.12, "{s}: {} {peak}", o[66 * w + 70]);
            assert!((o[66 * w + 73] - o[69 * w + 70]).abs() < 1e-6 && (o[66 * w + 73] - o[66 * w + 67]).abs() < 1e-3 * peak);
        }
    }

    #[test]
    fn an_even_picture_stays_even_up_to_its_edges() {
        for (w, h) in [(50, 40), (3, 2), (1, 9), (70, 1)] {
            for s in [0.0, 0.3, 1.8, 6.0] {
                assert!(blurred(&vec![0.4; w * h], w, s).iter().all(|v| (v - 0.4).abs() < 1e-4), "{w} x {h}, {s}");
            }
        }
    }
}
