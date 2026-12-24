//! How much two pictures of the same thing agree, by the size of the details. Two stacks of different frames of one video have the same
//! planet and different noise. So what they agree on is the planet, and the rest is noise: the Fourier ring correlation (Saxton and
//! Baumeister 1982; van Heel and Schatz 2005).

use rustfft::{num_complex::Complex, FftPlanner};

type C = Complex<f32>;

/// What the two agree on.
#[derive(Clone, Debug, PartialEq)]
pub struct Agreement {
    /// From coarse to fine: ring k has details with a period of `side / k` pixels.
    pub rings: Vec<f64>,
    pub side: usize,
    /// How much both together tell about the picture, in bits: every ring counts with its size and with signal against noise. Blur lowers
    /// it as much as noise does, because a later sharpening makes both the details and the noise stronger.
    pub bits: f64,
    /// The smallest details, in pixels from one to the next, that are more than noise.
    pub finest: f64,
}

fn fft2(d: &mut [C], n: usize) {
    let p = FftPlanner::new().plan_fft_forward(n);
    for _ in 0..2 {
        p.process(d);
        for y in 0..n {
            for x in y + 1..n {
                d.swap(y * n + x, x * n + y);
            }
        }
    }
}

/// A square of `n` pixels around (x, y), less its mean, which fades out towards its edge.
fn cut(d: &[f32], w: usize, (x, y): (usize, usize), n: usize) -> Vec<C> {
    let h = d.len() / w;
    let (left, top) = (x.saturating_sub(n / 2).min(w - n), y.saturating_sub(n / 2).min(h - n));
    let at = |i: usize| d[(top + i / n) * w + left + i % n];
    let mean = (0..n * n).map(|i| at(i) as f64).sum::<f64>() as f32 / (n * n) as f32;
    let hann = |i: usize| 0.5 - 0.5 * (std::f32::consts::TAU * (i as f32 + 0.5) / n as f32).cos();
    let mut out: Vec<C> = (0..n * n).map(|i| C::new((at(i) - mean) * hann(i % n) * hann(i / n), 0.0)).collect();
    fft2(&mut out, n);
    out
}

/// Compares squares of `n` pixels around `middle`. The two pictures have to lie on each other.
pub fn compare(a: &[f32], b: &[f32], w: usize, middle: (usize, usize), n: usize) -> Agreement {
    let n = n.min(w).min(a.len() / w) & !1;
    let (fa, fb) = (cut(a, w, middle, n), cut(b, w, middle, n));
    let mut sums = vec![[0f64; 4]; n / 2];
    let away = |i: usize| i.min(n - i) as f64;
    for (i, (p, q)) in fa.iter().zip(&fb).enumerate() {
        let k = away(i % n).hypot(away(i / n)).round() as usize;
        if let Some(s) = sums.get_mut(k) {
            s[0] += (p * q.conj()).re as f64;
            s[1] += p.norm_sqr() as f64;
            s[2] += q.norm_sqr() as f64;
            s[3] += 1.0;
        }
    }
    let rings: Vec<f64> = sums.iter().map(|s| s[0] / (s[1] * s[2]).sqrt().max(1e-30)).collect();
    // both together have half the noise of one; above 0.9999 the way they were laid on each other counts more than the noise
    let signal = |c: f64| 2.0 * c.clamp(0.0, 0.9999) / (1.0 - c.clamp(0.0, 0.9999));
    // by chance alone a ring of m values, of which half are the others' mirror image, gets to about sqrt(2 / m)
    let least = |m: f64| (2.0 * (2.0 / m.max(1.0)).sqrt()).clamp(0.143, 0.8);
    // from the first ring that is lost on, a later one is taken for chance or for a pattern of the camera
    let end = (3..rings.len()).find(|k| rings[*k] < least(sums[*k][3])).unwrap_or(rings.len());
    let bits = (3..end).map(|k| sums[k][3] / 2.0 * (1.0 + signal(rings[k])).log2()).sum();
    Agreement { rings, side: n, bits, finest: n as f64 / end.max(1) as f64 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noise_and_blur_both_cost_something() {
        let n = 128;
        let picture = |noise: f32, blur: f32, mut seed: u32| -> Vec<f32> {
            let mut chance = || {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (seed >> 8) as f32 / (1u32 << 24) as f32 - 0.5
            };
            (0..n * n)
                .map(|i| {
                    let (x, y) = ((i % n) as f32 / n as f32, (i / n) as f32 / n as f32);
                    // waves of all lengths and directions, the short ones weaker, and more so with blur
                    let wave = |k: f32| {
                        let (s, c) = (k * 2.4).sin_cos();
                        6.0 / k * (-(blur * k / 32.0).powi(2)).exp() * ((c * x + s * y) * k * std::f32::consts::TAU + k * k).sin()
                    };
                    (2..60).map(|k| wave(k as f32)).sum::<f32>() + noise * chance()
                })
                .collect()
        };
        let of = |noise, blur| compare(&picture(noise, blur, 1), &picture(noise, blur, 2), n, (64, 64), n);
        let (clear, noisy, soft) = (of(0.5, 0.5), of(6.0, 0.5), of(0.5, 2.5));
        assert!(clear.bits > 1.3 * noisy.bits && clear.bits > 1.3 * soft.bits, "{} {} {}", clear.bits, noisy.bits, soft.bits);
        // two pictures of nothing agree on nothing
        let nothing = compare(&picture(6.0, 99.0, 3), &picture(6.0, 99.0, 4), n, (64, 64), n);
        assert!(nothing.bits < 0.2 * noisy.bits, "{} {}", nothing.bits, noisy.bits);
    }
}
