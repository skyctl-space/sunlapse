//! Takes noise out of a stacked picture before it is sharpened, which would make the noise as much stronger as the details.
//!
//! Non-local means (A. Buades, B. Coll and J.-M. Morel, "A non-local algorithm for image denoising", CVPR 2005): every pixel becomes the mean of
//! pixels near it whose surroundings look the same, apart from noise. An edge is only averaged along itself, so it stays as sharp as it was. The
//! distances are summed as by J. Darbon et al., "Fast nonlocal filtering applied to electron cryomicroscopy", ISBI 2008.

use pixel_lanes::{block, block_mut, Lanes, Loop, BLOCK};
use rayon::prelude::*;

/// Half the side of the square in which like places are looked for, and of the squares that are compared.
const SEARCH: usize = 5;
const PATCH: usize = 3;
const SIDE: usize = 2 * PATCH + 1;
const MARGIN: usize = SEARCH + PATCH;
/// So many rows and columns are made at once, which keeps the work in the processor's cache.
const BAND: usize = 48;
const STRIP: usize = 256;
/// From this share of the full light on a pixel belongs to the body and not to the sky.
const LIT: f32 = 0.3;
/// How much more than by noise alone two places may differ, for a strength of 1.
const TOLERANCE: f32 = 1.2;

/// A plane with its border repeated on all sides, and further on the left and the right, so that whole blocks can be read everywhere.
struct Padded {
    d: Vec<f32>,
    w: usize,
}

impl Padded {
    const LEFT: usize = MARGIN + SEARCH;
    const RIGHT: usize = MARGIN + SEARCH + 2 * BLOCK;

    fn new(d: &[f32], w: usize) -> Padded {
        let (h, wide) = (d.len() / w, Padded::LEFT + w + Padded::RIGHT);
        let mut o = vec![0.0; wide * (h + 2 * MARGIN)];
        o.par_chunks_mut(wide).enumerate().for_each(|(y, o)| {
            let row = &d[y.saturating_sub(MARGIN).min(h - 1) * w..][..w];
            o[..Padded::LEFT].fill(row[0]);
            o[Padded::LEFT..][..w].copy_from_slice(row);
            o[Padded::LEFT + w..].fill(row[w - 1]);
        });
        Padded { d: o, w: wide }
    }

    /// `n` values from (x, y) on, which may be in the margin.
    #[inline(always)]
    fn row(&self, x: isize, y: isize, n: usize) -> &[f32] {
        let at = (y + MARGIN as isize) * self.w as isize + x + Padded::LEFT as isize;
        &self.d[at as usize..][..n]
    }
}

/// How strong the noise is where the body is `level` bright, as a standard deviation; and that level.
pub fn noise(light: &[f32], w: usize) -> Option<(f32, f32)> {
    let (layers, soft) = wavelet_layers::split(light, w, 4);
    let top = soft.par_iter().copied().reduce(|| 0.0, f32::max);
    let on: Vec<bool> = soft.par_iter().map(|v| *v > LIT * top).collect();
    let of = wavelet_layers::noise(&layers, w, &on);
    let sigma = of.iter().map(|v| v * v).sum::<f32>().sqrt();
    let (sum, n) = soft
        .par_iter()
        .zip(&on)
        .filter(|v| *v.1)
        .fold(|| (0.0f64, 0usize), |s, v| (s.0 + *v.0 as f64, s.1 + 1))
        .reduce(|| (0.0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
    (sigma > 0.0 && n > 0).then_some((sigma, (sum / n as f64) as f32))
}

/// `d` has one plane or several of the same size, one after the other, and `light` is their brightness: it decides which places are alike, for
/// all planes together. 0 for `strength` changes nothing, 1 is usual.
pub fn denoise(d: &[f32], light: &[f32], w: usize, strength: f32) -> Vec<f32> {
    denoise_as(d, light, w, strength, || noise(light, w))
}

/// The same with the noise as `of` tells it: for a part of a picture that was measured as a whole.
pub fn denoise_as(d: &[f32], light: &[f32], w: usize, strength: f32, of: impl FnOnce() -> Option<(f32, f32)>) -> Vec<f32> {
    let n = light.len();
    if w == 0 || n == 0 || !d.len().is_multiple_of(n) || strength.is_nan() || strength <= 0.0 {
        return d.to_vec();
    }
    let Some((sigma, level)) = of() else { return d.to_vec() };
    // the noise of light grows with its square root; what the camera adds is there in the dark as well
    let variance: Vec<f32> = {
        let (_, soft) = wavelet_layers::split(light, w, 2);
        soft.par_iter().map(|v| sigma * sigma * (v / level).clamp(0.02, 4.0)).collect()
    };
    let (light, variance) = (Padded::new(light, w), Padded::new(&variance, w));
    let planes: Vec<Padded> = d.chunks_exact(n).map(|p| Padded::new(p, w)).collect();
    let mut o = vec![0.0; d.len()];
    // the rows of a band, of every plane
    let mut bands: Vec<Vec<&mut [f32]>> = (0..n.div_ceil(BAND * w)).map(|_| vec![]).collect();
    for plane in o.chunks_exact_mut(n) {
        plane.chunks_mut(BAND * w).zip(&mut bands).for_each(|(rows, band)| band.push(rows));
    }
    let allow = 1.0 / (TOLERANCE * strength * strength);
    let how = How { planes: &planes, light: &light, variance: &variance, allow };
    bands.into_par_iter().enumerate().for_each(|(i, mut out)| {
        for left in (0..w).step_by(STRIP) {
            pixel_lanes::run(Tile { how: &how, out: &mut out, w, top: i * BAND, left });
        }
    });
    o
}

struct How<'a> {
    planes: &'a [Padded],
    light: &'a Padded,
    variance: &'a Padded,
    allow: f32,
}

/// The rows from `top` on, and a strip of their columns.
struct Tile<'a, 'b> {
    how: &'a How<'a>,
    out: &'a mut [&'b mut [f32]],
    w: usize,
    top: usize,
    left: usize,
}

impl Loop for Tile<'_, '_> {
    #[inline(always)]
    fn run<L: Lanes>(self) {
        let How { planes, light, variance, allow } = *self.how;
        let (top, left) = (self.top as isize, self.left as isize);
        let (w, rows) = (STRIP.min(self.w - self.left), self.out[0].len() / self.w);
        let pad = w.next_multiple_of(BLOCK);
        // weights are needed up to SEARCH beside and above the tile, and differences for the squares around these
        let wide = (w + 2 * SEARCH).next_multiple_of(BLOCK);
        let across = wide + BLOCK;
        let (mut unlike, mut sum) = (vec![0.0f32; SIDE * across], vec![0.0f32; across]);
        let mut weight = vec![0.0f32; (rows + SEARCH) * wide + 2 * SEARCH + BLOCK];
        let mut mixed = vec![0.0f32; planes.len() * rows * pad];
        let (mut all, mut most) = (vec![0.0f32; rows * pad], vec![1e-6f32; rows * pad]);
        let vectors = 0..BLOCK / L::N;
        let (one, zero, share, allowed) = (L::all(1.0), L::all(0.0), L::all(1.0 / (SIDE * SIDE) as f32), L::all(allow));
        // a single difference of this size leaves no weight; larger ones would only take digits from the sums
        let cap = L::all((SIDE * SIDE) as f32 * (1.0 + 1.0 / allow) * 1.01);
        // each pair of places is looked at once, for both of them
        let reach = SEARCH as isize;
        let half = (0..=reach).flat_map(|y| (-reach..=reach).map(move |x| (x, y))).filter(|(x, y)| *y > 0 || *x > 0);
        for (sx, sy) in half {
            let above = sy as usize;
            unlike.fill(0.0);
            sum.fill(0.0);
            for e in 0..rows + above + SIDE - 1 {
                let (x, y) = (left - MARGIN as isize, top - sy - PATCH as isize + e as isize);
                let (a, b) = (light.row(x, y, across), light.row(x + sx, y + sy, across));
                let (va, vb) = (variance.row(x, y, across), variance.row(x + sx, y + sy, across));
                let row = &mut unlike[e % SIDE * across..][..across];
                for at in (0..across).step_by(BLOCK) {
                    let (a, b, va, vb) = (block(a, at), block(b, at), block(va, at), block(vb, at));
                    let (row, sum) = (block_mut(row, at), block_mut(&mut sum, at));
                    for i in vectors.clone() {
                        let d = L::load(a, i).minus(L::load(b, i));
                        let new = d.times(d).over(L::load(va, i).plus(L::load(vb, i))).least(cap);
                        let old = L::load(row, i);
                        new.store(row, i);
                        L::load(sum, i).plus(new.minus(old)).store(sum, i);
                    }
                }
                let Some(y) = (e + 1).checked_sub(SIDE) else { continue };
                for (b, k) in weight[y * wide..][..wide].as_chunks_mut::<BLOCK>().0.iter_mut().enumerate() {
                    let near: [&[f32; BLOCK]; SIDE] = std::array::from_fn(|q| block(&sum, b * BLOCK + q));
                    for i in vectors.clone() {
                        let at = |q: usize| L::load(near[q], i);
                        let s = at(0).plus(at(1)).plus(at(2).plus(at(3))).plus(at(4).plus(at(5)).plus(at(6)));
                        // 1 is what noise alone does
                        let more = s.times(share).minus(one).most(zero).times(allowed).least(one);
                        let left = one.minus(more.times(more));
                        left.times(left).store(k, i);
                    }
                }
            }
            for y in 0..rows {
                // how much this pixel is like the one at (sx, sy) from it, and like the one on the other side
                let to = &weight[(y + above) * wide + SEARCH..];
                let back = &weight[(y * wide + SEARCH).wrapping_add_signed(-sx)..];
                let (all, most) = (&mut all[y * pad..][..pad], &mut most[y * pad..][..pad]);
                for at in (0..pad).step_by(BLOCK) {
                    let (to, back, all, most) = (block(to, at), block(back, at), block_mut(all, at), block_mut(most, at));
                    for i in vectors.clone() {
                        let (k, q) = (L::load(to, i), L::load(back, i));
                        L::load(all, i).plus(k.plus(q)).store(all, i);
                        L::load(most, i).most(k.most(q)).store(most, i);
                    }
                }
                let py = top + y as isize;
                for (mixed, plane) in mixed.chunks_exact_mut(rows * pad).zip(planes) {
                    let (there, other) = (plane.row(left + sx, py + sy, pad), plane.row(left - sx, py - sy, pad));
                    let mixed = &mut mixed[y * pad..][..pad];
                    for at in (0..pad).step_by(BLOCK) {
                        let (to, back, mixed) = (block(to, at), block(back, at), block_mut(mixed, at));
                        let (there, other) = (block(there, at), block(other, at));
                        for i in vectors.clone() {
                            let o = L::load(mixed, i).plus_product(L::load(to, i), L::load(there, i));
                            o.plus_product(L::load(back, i), L::load(other, i)).store(mixed, i);
                        }
                    }
                }
            }
        }
        // the pixel itself counts as much as the one most like it: compared with itself it would always win
        for ((out, plane), mixed) in self.out.iter_mut().zip(planes).zip(mixed.chunks_exact(rows * pad)) {
            for y in 0..rows {
                let own = plane.row(left, top + y as isize, w);
                let (mixed, all, most) = (&mixed[y * pad..][..w], &all[y * pad..][..w], &most[y * pad..][..w]);
                let o = &mut out[y * self.w + self.left..][..w];
                o.iter_mut()
                    .zip(own)
                    .zip(mixed)
                    .zip(all)
                    .zip(most)
                    .for_each(|((((o, own), mixed), all), most)| *o = (mixed + most * own) / (all + most));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: usize = 220;

    fn grain(n: usize, mut s: u64) -> Vec<f32> {
        let mut next = move || {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            (s >> 40) as f32 / (1u64 << 24) as f32
        };
        (0..n).map(|_| (0..12).map(|_| next()).sum::<f32>() - 6.0).collect()
    }

    /// A planet with belts and the shadow of a moon, without noise.
    fn planet() -> Vec<f32> {
        (0..W * W)
            .map(|i| {
                let (x, y) = ((i % W) as f32 - 110.0, (i / W) as f32 - 105.0);
                let edge = 1.0 / (1.0 + ((x.hypot(y) - 80.0) / 1.5).exp());
                let shadow = 1.0 / (1.0 + (((x - 20.0).hypot(y + 12.0) - 5.0) / 0.8).exp());
                0.003 + 0.6 * edge * (1.0 + 0.12 * (y * 0.3 + x * 0.05).sin()) * (1.0 - 0.9 * shadow)
            })
            .collect()
    }

    fn off(a: &[f32], b: &[f32], on: impl Fn(f32) -> bool) -> f32 {
        let v: Vec<f32> =
            (0..b.len()).filter(|i| on(((i % W) as f32 - 110.0).hypot((i / W) as f32 - 105.0))).map(|i| (a[i] - b[i]).powi(2)).collect();
        (v.iter().sum::<f32>() / v.len() as f32).sqrt()
    }

    fn noisy(clean: &[f32], by: f32, seed: u64) -> Vec<f32> {
        clean.iter().zip(grain(clean.len(), seed)).map(|(v, g)| v + by * (v / 0.6).sqrt() * g).collect()
    }

    #[test]
    fn it_finds_how_strong_the_noise_is() {
        let clean = planet();
        for by in [0.01, 0.03] {
            let (sigma, level) = noise(&noisy(&clean, by, 88172645463325252), W).unwrap();
            // the grain is `by` where the light is 0.6
            assert!((sigma / (by * (level / 0.6).sqrt()) - 1.0).abs() < 0.2 && (level - 0.52).abs() < 0.06, "{by}: {sigma} at {level}");
        }
    }

    #[test]
    fn noise_goes_and_edges_stay() {
        let clean = planet();
        let d = noisy(&clean, 0.02, 88172645463325252);
        let o = denoise(&d, &d, W, 1.0);
        let inside = |r: f32| r < 70.0;
        assert!(off(&o, &clean, inside) < 0.5 * off(&d, &clean, inside), "{} {}", off(&o, &clean, inside), off(&d, &clean, inside));
        let edge = |r: f32| (76.0..84.0).contains(&r);
        assert!(off(&o, &clean, edge) < off(&d, &clean, edge), "{} {}", off(&o, &clean, edge), off(&d, &clean, edge));
        let shadow = (105 - 12) * W + 130;
        assert!((o[shadow] - clean[shadow]).abs() < 0.02, "{} {}", o[shadow], clean[shadow]);
        // stronger is smoother
        let rough = |d: &[f32]| d.windows(2).map(|v| (v[1] - v[0]).abs()).sum::<f32>();
        assert!(rough(&denoise(&d, &d, W, 2.0)) < rough(&o) && rough(&o) < rough(&denoise(&d, &d, W, 0.4)));
    }

    #[test]
    fn colors_lose_their_noise_together() {
        let clean = planet();
        let planes: Vec<Vec<f32>> = [1.1, 1.0, 0.7]
            .iter()
            .zip(1..)
            .map(|(k, seed)| noisy(&clean.iter().map(|v| v * k).collect::<Vec<_>>(), 0.02, seed * 88172645463325))
            .collect();
        let light: Vec<f32> = (0..W * W).map(|i| planes.iter().map(|p| p[i]).sum::<f32>() / 3.0).collect();
        let all = planes.concat();
        let o = denoise(&all, &light, W, 1.0);
        for (c, k) in [1.1, 1.0, 0.7].iter().enumerate() {
            let goal: Vec<f32> = clean.iter().map(|v| v * k).collect();
            let (before, after) = (off(&planes[c], &goal, |r| r < 70.0), off(&o[c * W * W..][..W * W], &goal, |r| r < 70.0));
            assert!(after < 0.5 * before, "{c}: {after} {before}");
        }
        assert_eq!(denoise(&all, &light, W, 0.0), all);
        // nothing to go by
        assert_eq!(denoise(&[0.0; 400], &[0.0; 400], 20, 1.0), [0.0; 400]);
        assert_eq!(denoise(&[0.5, 0.6], &[0.5, 0.6], 1, 1.0).len(), 2);
    }
}
