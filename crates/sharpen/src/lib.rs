//! Sharpening of stacked pictures of the Sun, the Moon and planets, on grey values from 0 to 1.
//!
//! The controls are the ones that people know from ImPPG: deconvolution, then unsharp masks one after the other. They were written from the
//! published methods and from ImPPG's manual, and compared with its results; no code comes from it.

mod blur;
mod iterate;
mod rows;
pub use blur::Blur;

use rayon::prelude::*;

/// So many rows are made at a time: few enough to stay in the cache, and enough that those needed around them do not count.
const BAND: usize = 64;

/// Lucy-Richardson deconvolution with a Gaussian: the picture that, blurred by `sigma` pixels, gives the one there is
/// (W. H. Richardson, JOSA 62 (1972); L. B. Lucy, Astron. J. 79 (1974)).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Deconvolution {
    pub sigma: f32,
    /// 0 for none; 30 to 70 are usual.
    pub iterations: u32,
    /// Leaves out of the comparison the pixels that are solid white. The camera did not see how bright they are, and taking them for exactly 1
    /// makes dark and bright rings around them.
    pub prevent_ringing: bool,
}

/// How strong an unsharp mask is: below 1 it blurs, 1 does nothing, above 1 it sharpens.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Amount {
    Same(f32),
    /// By the brightness of the picture before any sharpening: `dark` below `threshold - width`, `bright` above `threshold + width`.
    Adaptive {
        dark: f32,
        bright: f32,
        threshold: f32,
        width: f32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UnsharpMask {
    pub sigma: f32,
    pub amount: Amount,
}

/// From this value on a pixel is solid white.
const WHITE: f32 = 0.9999;
/// What the brightness for an adaptive amount is blurred by, so that it does not follow the noise.
const CALM: f32 = 1.0;
/// Around a pixel with less than this share of pixels that are not white, nothing is known.
const UNKNOWN: f32 = 1e-3;

/// The darkest pixel gets `min` and the brightest `max`, which may be the smaller one (a negative). Values beyond 0 and 1 are cut.
pub fn normalize(d: &mut [f32], min: f32, max: f32) {
    let (low, high) = d
        .par_iter()
        .fold(|| (f32::MAX, f32::MIN), |r, v| (r.0.min(*v), r.1.max(*v)))
        .reduce(|| (f32::MAX, f32::MIN), |a, b| (a.0.min(b.0), a.1.max(b.1)));
    if high > low {
        let k = (max - min) / (high - low);
        d.par_iter_mut().for_each(|v| *v = (min + (*v - low) * k).clamp(0.0, 1.0));
    }
}

/// Calls `f` for the pixels of `o` and of the others that belong to it, in parallel.
fn each<const N: usize>(o: &mut [f32], w: usize, others: [&[f32]; N], f: impl Fn(&mut f32, [f32; N]) + Sync) {
    o.par_chunks_mut(w).enumerate().for_each(|(y, o)| {
        let rows = others.map(|d| &d[y * w..][..o.len()]);
        for (x, o) in o.iter_mut().enumerate() {
            f(o, rows.map(|r| r[x]));
        }
    });
}

pub fn deconvolve(d: &[f32], w: usize, s: &Deconvolution) -> Vec<f32> {
    let mut u = d.to_vec();
    if s.iterations == 0 || s.sigma.is_nan() || s.sigma <= 0.0 || d.is_empty() {
        return u;
    }
    let mut blur = Blur::new(w, d.len() / w, s.sigma);
    // which pixels count, and how much of what surrounds a pixel does
    let weights = (s.prevent_ringing && d.par_iter().any(|v| *v >= WHITE)).then(|| {
        let counts: Vec<f32> = d.iter().map(|v| f32::from(*v < WHITE)).collect();
        let mut share = vec![0.0; d.len()];
        blur.run(&counts, &mut share);
        // the ones that do not count are 0 in what is compared
        (counts.iter().zip(d).map(|(c, d)| c * d).collect::<Vec<f32>>(), share)
    });
    let (d, share) = weights.as_ref().map_or((d, None), |(d, share)| (d, Some(&share[..])));
    if let Some(kernel) = blur.narrow() {
        return iterate::run(u, d, w, kernel, share, s.iterations);
    }
    let (mut seen, mut ratio) = (vec![0.0; d.len()], vec![0.0; d.len()]);
    for _ in 0..s.iterations {
        blur.run(&u, &mut seen);
        each(&mut ratio, w, [d, &seen], |r, [d, seen]| *r = if seen > 0.0 { d / seen } else { 0.0 });
        blur.run(&ratio, &mut seen);
        match share {
            None => each(&mut u, w, [&seen], |u, [k]| *u *= k),
            Some(share) => each(&mut u, w, [&seen, share], |u, [k, share]| *u *= if share > UNKNOWN { k / share } else { 1.0 }),
        }
    }
    u.par_iter_mut().for_each(|v| *v = v.clamp(0.0, 1.0));
    u
}

/// Applies the masks one after the other. `before` is the picture before any sharpening, which adaptive masks go by.
pub fn unsharp(d: &mut [f32], before: &[f32], w: usize, masks: &[UnsharpMask]) {
    if d.is_empty() {
        return;
    }
    let h = d.len() / w;
    let mut soft = vec![0.0; d.len()];
    let mut calm: Option<Vec<f32>> = None;
    for m in masks {
        if m.amount == Amount::Same(1.0) || m.sigma.is_nan() || m.sigma <= 0.0 {
            continue;
        }
        Blur::new(w, h, m.sigma).run(d, &mut soft);
        match m.amount {
            Amount::Same(a) => each(d, w, [&soft], |v, [s]| *v = (s + a * (*v - s)).clamp(0.0, 1.0)),
            Amount::Adaptive { dark, bright, threshold, width } => {
                let calm = calm.get_or_insert_with(|| {
                    let mut o = vec![0.0; d.len()];
                    Blur::new(w, h, CALM).run(before, &mut o);
                    o
                });
                each(d, w, [&soft, calm], |v, [s, light]| {
                    let t = ((light - threshold + width) / (2.0 * width).max(1e-6)).clamp(0.0, 1.0);
                    let a = dark + (bright - dark) * t * t * (3.0 - 2.0 * t);
                    *v = (s + a * (*v - s)).clamp(0.0, 1.0);
                });
            }
        }
    }
}

/// Deconvolution, then the unsharp masks.
pub fn sharpen(d: &[f32], w: usize, deconvolution: &Deconvolution, masks: &[UnsharpMask]) -> Vec<f32> {
    let mut u = deconvolve(d, w, deconvolution);
    unsharp(&mut u, d, w, masks);
    u
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A disc on a dark ground, as sharp as it is in the sky, and as the telescope shows it.
    fn disc(w: usize, light: f32, sigma: f32) -> (Vec<f32>, Vec<f32>) {
        let m = w as f32 / 2.0;
        let sharp: Vec<f32> = (0..w * w)
            .map(|i| {
                let (x, y) = ((i % w) as f32 - m, (i / w) as f32 - m);
                let r = x.hypot(y);
                if r < m / 2.0 {
                    light * (1.0 + 0.2 * (x * 0.9).sin() * (y * 0.7).cos())
                } else {
                    0.08
                }
            })
            .collect();
        let mut soft = vec![0.0; w * w];
        Blur::new(w, w, sigma).run(&sharp, &mut soft);
        soft.iter_mut().for_each(|v| *v = v.clamp(0.0, 1.0));
        (sharp, soft)
    }

    fn off(a: &[f32], b: &[f32], w: usize, inside: impl Fn(f32) -> bool) -> f32 {
        let m = w as f32 / 2.0;
        let d: Vec<f32> = (0..w * w)
            .filter(|i| inside(((i % w) as f32 - m).hypot((i / w) as f32 - m)))
            .map(|i| (a[i].clamp(0.0, 1.0) - b[i].clamp(0.0, 1.0)).powi(2))
            .collect();
        (d.iter().sum::<f32>() / d.len() as f32).sqrt()
    }

    #[test]
    fn deconvolution_goes_back_towards_the_sharp_picture() {
        let (sharp, soft) = disc(160, 0.6, 1.6);
        let mut last = off(&soft, &sharp, 160, |_| true);
        for iterations in [5, 20, 60] {
            let e = off(&deconvolve(&soft, 160, &Deconvolution { sigma: 1.6, iterations, prevent_ringing: true }), &sharp, 160, |_| true);
            assert!(e < 0.92 * last, "{iterations}: {e} after {last}");
            last = e;
        }
    }

    #[test]
    fn a_solid_white_disc_gets_fewer_rings() {
        let (sharp, soft) = disc(200, 2.5, 1.8);
        let ring = |prevent_ringing| {
            let d = deconvolve(&soft, 200, &Deconvolution { sigma: 1.8, iterations: 30, prevent_ringing });
            (off(&d, &sharp, 200, |r| r > 51.0 && r < 62.0), off(&d, &sharp, 200, |r| r < 49.0))
        };
        let (with, without) = (ring(true), ring(false));
        assert!(with.0 < 0.8 * without.0 && with.1 < 0.2 * without.1, "{with:?} {without:?}");
        // and without white pixels it changes nothing
        let (_, soft) = disc(100, 0.6, 1.8);
        let d = |prevent_ringing| deconvolve(&soft, 100, &Deconvolution { sigma: 1.8, iterations: 30, prevent_ringing });
        assert_eq!(d(true), d(false));
    }

    #[test]
    fn the_amount_blurs_below_one_and_sharpens_above() {
        let (_, soft) = disc(100, 0.6, 1.8);
        let rough = |d: &[f32]| d.windows(2).map(|w| (w[1] - w[0]).abs()).sum::<f32>();
        let with = |a| {
            let mut d = soft.clone();
            unsharp(&mut d, &soft, 100, &[UnsharpMask { sigma: 1.5, amount: Amount::Same(a) }]);
            d
        };
        assert_eq!(with(1.0), soft);
        assert!(rough(&with(0.0)) < rough(&soft) && rough(&soft) < rough(&with(2.0)));
    }

    #[test]
    fn an_adaptive_mask_leaves_the_dark_part_alone() {
        let (_, soft) = disc(200, 0.6, 1.8);
        let mut d = soft.clone();
        unsharp(&mut d, &soft, 200, &[UnsharpMask { sigma: 1.5, amount: Amount::Adaptive { dark: 1.0, bright: 3.0, threshold: 0.3, width: 0.05 } }]);
        let far = |i: usize| ((i % 200) as f32 - 100.0).hypot((i / 200) as f32 - 100.0);
        assert!((0..d.len()).filter(|i| far(*i) > 56.0).all(|i| (d[i] - soft[i]).abs() < 1e-6));
        assert!((0..d.len()).filter(|i| far(*i) < 40.0).any(|i| (d[i] - soft[i]).abs() > 0.02));
    }

    #[test]
    fn normalizing_can_also_make_a_negative() {
        let mut d = vec![0.2, 0.45, 0.7];
        normalize(&mut d, 0.0, 1.0);
        assert!(d.iter().zip([0.0, 0.5, 1.0]).all(|(a, b)| (a - b).abs() < 1e-6));
        normalize(&mut d, 1.2, 0.2);
        assert!(d.iter().zip([1.0, 0.7, 0.2]).all(|(a, b)| (a - b).abs() < 1e-6));
        let mut even = vec![0.3; 4];
        normalize(&mut even, 0.0, 1.0);
        assert_eq!(even, [0.3; 4]);
    }

    /// What ImPPG 2.1 made of a small picture. It counts one iteration more than it does.
    #[test]
    fn the_results_are_those_of_imppg() {
        let w = 96;
        let d: Vec<f32> = (0..w * w)
            .map(|i| {
                let (x, y) = ((i % w) as f64, (i / w) as f64);
                let edge = 1.0 / (1.0 + (((x - 40.0).hypot(y - 50.0) - 28.0) / 1.5).exp());
                (0.12 + 0.55 * edge * (1.0 + 0.15 * (x * 0.9).sin() * (y * 0.7).cos())) as f32
            })
            .collect();
        let places = [(50, 40), (50, 66), (50, 68), (50, 70), (50, 75), (30, 30), (28, 52), (70, 40), (76, 45), (80, 60)];
        let same = |name: &str, o: &[f32], theirs: [f32; 10]| {
            for ((y, x), t) in places.iter().zip(theirs) {
                assert!((o[y * w + x] - t).abs() < 3e-5, "{name} at {x}, {y}: {} instead of {t}", o[y * w + x]);
            }
        };
        same("the picture", &d, [0.74394, 0.53838, 0.43221, 0.23213, 0.12582, 0.61525, 0.61893, 0.64288, 0.50397, 0.12236]);
        same(
            "deconvolution",
            &deconvolve(&d, w, &Deconvolution { sigma: 1.6, iterations: 30, prevent_ringing: false }),
            [0.9898, 0.56001, 0.53706, 0.17541, 0.12996, 0.50872, 0.67534, 0.56728, 0.49339, 0.11967],
        );
        let with = |masks: &[UnsharpMask]| {
            let mut o = d.clone();
            unsharp(&mut o, &d, w, masks);
            o
        };
        let two = with(&[UnsharpMask { sigma: 1.3, amount: Amount::Same(1.5) }, UnsharpMask { sigma: 3.2, amount: Amount::Same(1.4) }]);
        same("two masks", &two, [0.80735, 0.56666, 0.47039, 0.19724, 0.1165, 0.6003, 0.6732, 0.62997, 0.52316, 0.11601]);
        let adaptive = Amount::Adaptive { dark: 0.4, bright: 2.5, threshold: 0.35, width: 0.15 };
        same(
            "an adaptive mask",
            &with(&[UnsharpMask { sigma: 1.5, amount: adaptive }]),
            [0.82893, 0.55979, 0.46643, 0.24364, 0.12711, 0.57811, 0.66921, 0.61716, 0.51457, 0.12335],
        );
    }
}
