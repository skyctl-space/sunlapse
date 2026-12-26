//! Gaussian blur of a picture. Narrow kernels are summed up, wide ones use the recursive filter of I. T. Young and L. J. van Vliet,
//! "Recursive implementation of the Gaussian filter", Signal Processing 44 (1995), whose time does not depend on the width.

use crate::rows::{End, Kernel, Line, Ring};
use crate::BAND;
use pixel_lanes::{Block, Lanes, Loop, BLOCK};
use rayon::prelude::*;

/// Columns, or rows, that the recursive filter takes together.
const STRIPE: usize = 2 * BLOCK;

/// The kernel from its middle outwards, cut just inside three sigma, with sum 1.
pub(crate) fn kernel(sigma: f32) -> Vec<f32> {
    let reach = ((3.0 * sigma).ceil() as usize).max(2) - 1;
    let g: Vec<f64> = (0..=reach).map(|i| (-((i * i) as f64) / (2.0 * sigma as f64 * sigma as f64)).exp()).collect();
    let sum = 2.0 * g.iter().sum::<f64>() - g[0];
    g.iter().map(|v| (v / sum) as f32).collect()
}

/// A blur of one width, for pictures of one size. Beyond the edges the picture goes on with its last pixel.
pub struct Blur {
    w: usize,
    h: usize,
    kind: Kind,
    between: Vec<f32>,
}

enum Kind {
    None,
    Sum(Kernel),
    Recursive([f32; 4]),
}

impl Blur {
    pub fn new(w: usize, h: usize, sigma: f32) -> Blur {
        let kind = if sigma.is_nan() || sigma <= 0.0 {
            Kind::None
        } else {
            Kernel::new(&kernel(sigma)).map_or_else(|| Kind::Recursive(recursive(sigma as f64)), Kind::Sum)
        };
        Blur { w, h, kind, between: vec![] }
    }

    /// The kernel, if it is summed up.
    pub(crate) fn narrow(&self) -> Option<&Kernel> {
        match &self.kind {
            Kind::Sum(k) => Some(k),
            _ => None,
        }
    }

    pub fn run(&mut self, from: &[f32], to: &mut [f32]) {
        let w = self.w;
        assert!(from.len() == w * self.h && to.len() == from.len());
        if from.is_empty() {
            return;
        }
        match &self.kind {
            Kind::None => to.copy_from_slice(from),
            Kind::Sum(k) => {
                to.par_chunks_mut(w * BAND).enumerate().for_each(|(i, to)| narrow(from, w, k, i * BAND, to));
            }
            Kind::Recursive(c) => {
                self.between.resize(from.len(), 0.0);
                along(from, &mut self.between, w, c);
                down(&self.between, to, w, c);
            }
        }
    }
}

/// Blurs the rows from `top` on with a narrow kernel.
fn narrow(from: &[f32], w: usize, k: &Kernel, top: usize, to: &mut [f32]) {
    let (h, end, reach) = (from.len() / w, top + to.len() / w, k.reach);
    let (mut ring, mut line, mut o) = (Ring::new(w, k), Line::new(w), top);
    for y in top.saturating_sub(reach)..(end + reach).min(h) {
        line.row().copy_from_slice(&from[y * w..][..w]);
        ring.put(y, &mut line);
        while o < end && (o + reach).min(h - 1) <= y {
            ring.get(o, h, &from[o * w..][..w], &mut to[(o - top) * w..][..w], End::Blur);
            o += 1;
        }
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

/// Filters rows of [`STRIPE`] columns from the first to the last and back.
struct ThereAndBack<'a> {
    d: &'a mut [f32],
    c: [f32; 4],
}

impl Loop for ThereAndBack<'_> {
    #[inline(always)]
    fn run<L: Lanes>(self) {
        let (c, rows) = (self.c.map(L::all), self.d.as_chunks_mut::<BLOCK>().0);
        const BLOCKS: usize = STRIPE / BLOCK;
        let last = rows.len() / BLOCKS - 1;
        // some columns all the way down, so that what came before stays in the registers
        for column in 0..BLOCKS {
            for i in 0..BLOCK / L::N {
                let step = |past: [L; 3], row: &mut Block| {
                    let v = L::load(row, i).times(c[0]).plus_product(past[0], c[1]).plus_product(past[1], c[2]).plus_product(past[2], c[3]);
                    v.store(row, i);
                    [v, past[0], past[1]]
                };
                let mut past = [L::load(&rows[column], i); 3];
                for y in 0..=last {
                    past = step(past, &mut rows[y * BLOCKS + column]);
                }
                past = [past[0]; 3];
                for y in (0..=last).rev() {
                    past = step(past, &mut rows[y * BLOCKS + column]);
                }
            }
        }
    }
}

/// The filter along the columns, in stripes that fit the cache.
fn down(from: &[f32], to: &mut [f32], w: usize, c: &[f32; 4]) {
    let h = from.len() / w;
    let stripes: Vec<Vec<f32>> = (0..w)
        .into_par_iter()
        .step_by(STRIPE)
        .map(|left| {
            let n = STRIPE.min(w - left);
            let mut d = vec![0.0; STRIPE * h];
            d.as_chunks_mut::<STRIPE>().0.iter_mut().zip(from.chunks(w)).for_each(|(o, r)| o[..n].copy_from_slice(&r[left..][..n]));
            pixel_lanes::run(ThereAndBack { d: &mut d, c: *c });
            d
        })
        .collect();
    to.par_chunks_mut(w).enumerate().for_each(|(y, o)| {
        for (o, d) in o.chunks_mut(STRIPE).zip(&stripes) {
            o.copy_from_slice(&d[y * STRIPE..][..o.len()]);
        }
    });
}

/// The same along the rows: some of them are turned into columns, and back.
fn along(from: &[f32], to: &mut [f32], w: usize, c: &[f32; 4]) {
    to.par_chunks_mut(w * STRIPE).zip(from.par_chunks(w * STRIPE)).for_each_init(
        || vec![0.0; w * STRIPE],
        |d, (to, from)| {
            for (y, row) in from.chunks(w).enumerate() {
                d.as_chunks_mut::<STRIPE>().0.iter_mut().zip(row).for_each(|(d, v)| d[y] = *v);
            }
            pixel_lanes::run(ThereAndBack { d, c: *c });
            for (y, row) in to.chunks_mut(w).enumerate() {
                d.as_chunks::<STRIPE>().0.iter().zip(row).for_each(|(d, v)| *v = d[y]);
            }
        },
    );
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
