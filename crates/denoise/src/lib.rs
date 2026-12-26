//! Takes noise out of a stacked picture before it is sharpened, which would make the noise as much stronger as the details.
//!
//! Non-local means (A. Buades, B. Coll and J.-M. Morel, "A non-local algorithm for image denoising", CVPR 2005): every pixel becomes the mean of
//! pixels near it whose surroundings look the same, apart from noise. An edge is only averaged along itself, so it stays as sharp as it was. The
//! distances are summed as by J. Darbon et al., "Fast nonlocal filtering applied to electron cryomicroscopy", ISBI 2008.

use rayon::prelude::*;

/// Half the side of the square in which like places are looked for, and of the squares that are compared.
const SEARCH: usize = 5;
const PATCH: usize = 3;
const MARGIN: usize = SEARCH + PATCH;
/// So many rows are made at once, which keeps the work in the processor's cache.
const BAND: usize = 48;
/// From this share of the full light on a pixel belongs to the body and not to the sky.
const LIT: f32 = 0.3;
/// How much more than by noise alone two places may differ, for a strength of 1.
const TOLERANCE: f32 = 1.2;

/// A plane with its border repeated on all sides.
struct Padded {
    d: Vec<f32>,
    w: usize,
}

impl Padded {
    fn new(d: &[f32], w: usize) -> Padded {
        let (h, wide) = (d.len() / w, w + 2 * MARGIN);
        let near = |i: usize, n: usize| i.saturating_sub(MARGIN).min(n - 1);
        let mut o = vec![0.0; wide * (h + 2 * MARGIN)];
        o.par_chunks_mut(wide).enumerate().for_each(|(y, o)| {
            let row = &d[near(y, h) * w..][..w];
            o.iter_mut().enumerate().for_each(|(x, o)| *o = row[near(x, w)]);
        });
        Padded { d: o, w: wide }
    }

    /// `n` values from (x, y) on, both counted with the margin.
    fn row(&self, x: usize, y: usize, n: usize) -> &[f32] {
        &self.d[y * self.w + x..][..n]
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
    bands.into_par_iter().enumerate().for_each(|(i, mut out)| band(&mut out, &planes, &light, &variance, w, i * BAND, allow));
    o
}

/// The rows from `top` on.
fn band(out: &mut [&mut [f32]], planes: &[Padded], light: &Padded, variance: &Padded, w: usize, top: usize, allow: f32) {
    const SIDE: usize = 2 * PATCH + 1;
    let rows = out[0].len() / w;
    let (mut all, mut most) = (vec![0.0f32; rows * w], vec![1e-6f32; rows * w]);
    // the differences, summed across, of the rows that a square covers
    let mut across = vec![0.0f32; (rows + 2 * PATCH) * w];
    let (mut unlike, mut sum, mut weight) = (vec![0.0f32; w + 2 * PATCH], vec![0.0f32; w], vec![0.0f32; w]);
    for (sx, sy) in (0..=2 * SEARCH).flat_map(|y| (0..=2 * SEARCH).map(move |x| (x, y))).filter(|s| *s != (SEARCH, SEARCH)) {
        // this pixel, and the one it is compared with, in the padded planes
        let (here, there) = (MARGIN, MARGIN + sx - SEARCH);
        for (e, o) in across.chunks_exact_mut(w).enumerate() {
            let (y, n) = (top + MARGIN - PATCH + e, w + 2 * PATCH);
            let (a, b) = (light.row(here - PATCH, y, n), light.row(there - PATCH, y + sy - SEARCH, n));
            let (va, vb) = (variance.row(here - PATCH, y, n), variance.row(there - PATCH, y + sy - SEARCH, n));
            for (i, u) in unlike.iter_mut().enumerate() {
                *u = (a[i] - b[i]) * (a[i] - b[i]) / (va[i] + vb[i]);
            }
            for (i, o) in o.iter_mut().enumerate() {
                *o = unlike[i..i + SIDE].iter().sum();
            }
        }
        sum.fill(0.0);
        across.chunks_exact(w).take(SIDE).for_each(|row| sum.iter_mut().zip(row).for_each(|(s, v)| *s += v));
        for y in 0..rows {
            for (k, s) in weight.iter_mut().zip(&sum) {
                // 1 is what noise alone does
                let more = ((s / (SIDE * SIDE) as f32 - 1.0).max(0.0) * allow).min(1.0);
                let left = 1.0 - more * more;
                *k = left * left;
            }
            for (o, plane) in out.iter_mut().zip(planes) {
                let from = plane.row(there, top + MARGIN + y + sy - SEARCH, w);
                o[y * w..][..w].iter_mut().zip(from).zip(&weight).for_each(|((o, v), k)| *o += k * v);
            }
            all[y * w..][..w].iter_mut().zip(&mut most[y * w..][..w]).zip(&weight).for_each(|((a, m), k)| (*a, *m) = (*a + k, m.max(*k)));
            if y + 1 < rows {
                let (new, old) = (&across[(y + SIDE) * w..][..w], &across[y * w..][..w]);
                sum.iter_mut().zip(new).zip(old).for_each(|((s, a), b)| *s = (*s + a - b).max(0.0));
            }
        }
    }
    // the pixel itself counts as much as the one most like it: compared with itself it would always win
    for (o, plane) in out.iter_mut().zip(planes) {
        for y in 0..rows {
            let own = plane.row(MARGIN, top + MARGIN + y, w);
            for (i, own) in (y * w..).zip(own) {
                o[i] = (o[i] + most[i] * own) / (all[i] + most[i]);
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
