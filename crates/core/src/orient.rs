//! Finding the meridian flip: after it the camera sees the Sun turned by 180 degrees.
//!
//! The day is cut into segments wherever the disc jumps or the capture pauses, and the pictures on both sides of a cut are compared in
//! both orientations. The comparison finds the shift by itself, so it does not matter how the Sun was re-centred.

use rustfft::{num_complex::Complex, FftPlanner};

type C = Complex<f32>;

/// The side of the square, in reduced pixels, on which pictures are compared.
const N: usize = 512;
/// How much better the turned picture has to match before a flip is believed, and how well it has to match at all.
const MARGIN: f32 = 0.10;
const MIN_MATCH: f32 = 0.25;

/// A small, windowed copy of a picture, ready to be compared.
#[derive(Clone)]
pub struct Small(Vec<f32>);

impl Small {
    /// How many pixels become one, for pictures up to this size.
    pub fn step(w: usize, h: usize) -> usize {
        w.max(h).div_ceil(N).max(1)
    }

    /// `data` top-down, `w` x `h`; box-averaged by `f` (the same for all that are compared) and centred on an N x N field.
    pub fn new(w: usize, h: usize, data: &[f32], f: usize) -> Small {
        let (sw, sh) = (w / f, h / f);
        let mut s = vec![0f32; sw * sh];
        for y in 0..sh {
            for x in 0..sw {
                let mut a = 0.0;
                for dy in 0..f {
                    let row = (y * f + dy) * w + x * f;
                    a += data[row..row + f].iter().sum::<f32>();
                }
                s[y * sw + x] = a / (f * f) as f32;
            }
        }
        let mean = (s.iter().sum::<f32>() / s.len().max(1) as f32).max(1e-9);
        let hann = |i: usize, n: usize| 0.5 - 0.5 * (std::f32::consts::TAU * (i as f32 + 0.5) / n as f32).cos();
        let (ox, oy) = ((N - sw) / 2, (N - sh) / 2);
        let mut out = vec![0f32; N * N];
        for y in 0..sh {
            for x in 0..sw {
                out[(y + oy) * N + x + ox] = s[y * sw + x] / mean * hann(x, sw) * hann(y, sh);
            }
        }
        Small(out)
    }

    pub fn turned(&self) -> Small {
        Small(self.0.iter().rev().copied().collect())
    }
}

fn fft2(d: &mut [C], inverse: bool) {
    let mut p = FftPlanner::new();
    let f = if inverse { p.plan_fft_inverse(N) } else { p.plan_fft_forward(N) };
    for _ in 0..2 {
        f.process(d);
        for y in 0..N {
            for x in y + 1..N {
                d.swap(y * N + x, x * N + y);
            }
        }
    }
}

fn band_spectrum(s: &Small) -> Vec<C> {
    let mut d: Vec<C> = s.0.iter().map(|v| C::new(*v, 0.0)).collect();
    fft2(&mut d, false);
    let freq = |i: usize| if i < N / 2 { i as f32 } else { i as f32 - N as f32 } / N as f32;
    for y in 0..N {
        for x in 0..N {
            let r = freq(x).hypot(freq(y));
            // keeps filaments, spots and the limb; drops the slow brightness of the disc and the pixel noise
            d[y * N + x] *= (-(r / 0.15).powi(2)).exp() * (1.0 - (-(r / 0.03).powi(2)).exp());
        }
    }
    d
}

/// How alike two pictures are at the best shift: 1 for the same picture, near 0 for unrelated ones.
pub fn similarity(a: &Small, b: &Small) -> f32 {
    let (a, b) = (band_spectrum(a), band_spectrum(b));
    let norm = |v: &[C]| v.iter().map(|c| c.norm_sqr() as f64).sum::<f64>().sqrt();
    let n = norm(&a) * norm(&b);
    if n <= 0.0 {
        return 0.0;
    }
    let mut c: Vec<C> = a.iter().zip(&b).map(|(x, y)| x * y.conj()).collect();
    fft2(&mut c, true);
    (c.iter().map(|v| v.re).fold(0.0, f32::max) as f64 / n) as f32
}

/// What comparing two pictures says about their orientation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Verdict {
    pub same: f32,
    pub turned: f32,
}

impl Verdict {
    pub fn compare(a: &Small, b: &Small) -> Verdict {
        Verdict { same: similarity(a, b), turned: similarity(a, &b.turned()) }
    }

    /// `Some(true)` when the second picture is turned, `Some(false)` when it is not, `None` when the pictures do not tell.
    pub fn is_turned(&self) -> Option<bool> {
        let (best, other) = (self.same.max(self.turned), self.same.min(self.turned));
        (best >= MIN_MATCH && best - other >= MARGIN).then_some(self.turned > self.same)
    }
}

/// What of a disc is not the same after half a turn: its two halves subtracted. The edge, which is the same both ways, is not in it, so it
/// tells the orientation of a disc on which little is seen (ADR 0020).
#[derive(Clone)]
pub struct Halves(Vec<f32>);

/// The side of the square on which it is compared, and how alike two have to be, or how opposite.
const SIDE: usize = 40;
const SURE: f32 = 0.3;
/// Frames before a frame that it is compared with, and neighbours that have to agree.
const BEFORE: usize = 10;
const AROUND: usize = 2;

impl Halves {
    /// `half` is half the side of the square around (x, y).
    pub fn new(w: usize, h: usize, d: &[f32], (x, y): (f64, f64), half: f64) -> Halves {
        let cell = 2.0 * half / SIDE as f64;
        // between the pixels: half a pixel to one side, the edge would be all that two pictures have in common
        let at = |x: f64, y: f64| {
            let (x, y) = (x.clamp(0.0, w as f64 - 1.001), y.clamp(0.0, h as f64 - 1.001));
            let (i, j) = (x as usize, y as usize);
            let (p, q) = ((x - i as f64) as f32, (y - j as f64) as f32);
            let row = |j: usize| d[j * w + i] * (1.0 - p) + d[j * w + i + 1] * p;
            row(j) * (1.0 - q) + row(j + 1) * q
        };
        let n = cell.ceil().max(1.0) as usize;
        let mean = |i: usize, j: usize| {
            let place = |c: f64, k: usize, s: usize| c - half + (k as f64 + (s as f64 + 0.5) / n as f64) * cell;
            (0..n * n).map(|s| at(place(x, i, s % n), place(y, j, s / n))).sum::<f32>() / (n * n) as f32
        };
        let s: Vec<f32> = (0..SIDE * SIDE).map(|i| mean(i % SIDE, i / SIDE)).collect();
        let odd: Vec<f32> = s.iter().zip(s.iter().rev()).map(|(a, b)| a - b).collect();
        let n = odd.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-12);
        Halves(odd.into_iter().map(|v| v / n).collect())
    }
}

/// Which frames are turned by 180 degrees against the first one, and how alike each is to the ones before it (-1: exactly turned).
/// Every frame is compared with some before it, because what is seen on a planet moves.
pub fn half_turns(frames: &[Option<&Halves>]) -> Vec<(bool, f32)> {
    let mut known: Vec<(&Halves, f32)> = vec![];
    let mut turned = false;
    let mut out: Vec<(bool, f32)> = vec![];
    for f in frames {
        let Some(f) = f else {
            out.push((turned, 0.0));
            continue;
        };
        let last = &known[known.len().saturating_sub(BEFORE)..];
        let sum: Vec<f32> = (0..SIDE * SIDE).map(|i| last.iter().map(|(h, sign)| h.0[i] * sign).sum()).collect();
        let n = sum.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-12);
        let like = if last.is_empty() { 1.0 } else { f.0.iter().zip(&sum).map(|(a, b)| a * b).sum::<f32>() / n };
        if like.abs() >= SURE {
            turned = like < 0.0;
            known.push((f, like.signum()));
        }
        out.push((turned, like));
    }
    // a mount does not turn over for a single picture
    let of = |i: usize| {
        let near = &out[i.saturating_sub(AROUND)..(i + AROUND + 1).min(out.len())];
        let n = near.iter().filter(|o| o.0).count() * 2;
        if n == near.len() {
            out[i].0
        } else {
            n > near.len()
        }
    };
    (0..out.len()).map(|i| (of(i), out[i].1)).collect()
}

/// Where a segment starts: the indices of the frames before which the disc jumped by more than `jump` pixels or the capture paused for
/// more than three usual intervals (and two minutes). `pos` is the disc's centre and `t` the time in seconds.
pub fn segments(pos: &[Option<(f64, f64)>], t: &[f64], jump: f64) -> Vec<std::ops::Range<usize>> {
    let n = t.len();
    if n == 0 {
        return vec![];
    }
    let mut steps: Vec<f64> = t.windows(2).map(|w| w[1] - w[0]).collect();
    steps.sort_by(f64::total_cmp);
    let usual = steps.get(steps.len() / 2).copied().unwrap_or(0.0);
    let (mut out, mut start, mut last) = (vec![], 0, pos[0]);
    for i in 1..n {
        let moved = matches!((last, pos[i]), (Some(a), Some(b)) if (a.0 - b.0).hypot(a.1 - b.1) > jump);
        if moved || t[i] - t[i - 1] > (3.0 * usual).max(120.0) {
            out.push(start..i);
            start = i;
        }
        last = pos[i].or(last);
    }
    out.push(start..n);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A disc with a few dark spots, cut by the frame, with its centre at (cx, cy).
    fn sun(w: usize, h: usize, cx: f32, cy: f32) -> Vec<f32> {
        let spots = [(-300.0, -500.0, 30.0), (150.0, -620.0, 22.0), (320.0, -400.0, 40.0), (-60.0, -330.0, 18.0), (420.0, -650.0, 25.0f32)];
        (0..w * h)
            .map(|i| {
                let (x, y) = ((i % w) as f32 - cx, (i / w) as f32 - cy);
                let r = x.hypot(y);
                let mut v = if r < 900.0 { 1.0 - 0.3 * (r / 900.0).powi(2) } else { 0.05 };
                for (sx, sy, s) in spots {
                    v *= 1.0 - 0.6 * (-((x - sx).powi(2) + (y - sy).powi(2)) / (s * s)).exp();
                }
                v
            })
            .collect()
    }

    #[test]
    fn a_turned_and_shifted_picture_is_recognised() {
        let (w, h) = (1200, 900);
        let a = Small::new(w, h, &sun(w, h, 600.0, 880.0), Small::step(w, h));
        let mut later = sun(w, h, 560.0, 850.0);
        assert_eq!(Verdict::compare(&a, &Small::new(w, h, &later, Small::step(w, h))).is_turned(), Some(false));
        later.reverse();
        assert_eq!(Verdict::compare(&a, &Small::new(w, h, &later, Small::step(w, h))).is_turned(), Some(true));
    }

    #[test]
    fn a_banded_planet_tells_when_it_was_turned() {
        // belts that are not alike, a spot that moves with the hours, and noise
        let picture = |n: usize, turned: bool| -> Vec<f32> {
            let mut d: Vec<f32> = (0..120 * 100)
                .map(|i| {
                    let (x, y) = ((i % 120) as f32 - 60.0, (i / 120) as f32 - 50.0);
                    let r = (x / 30.0).hypot(y / 28.0);
                    let belts = 1.0 - 0.2 * (-((y + 8.0) / 3.0).powi(2)).exp() - 0.12 * (-((y - 7.0) / 4.0).powi(2)).exp();
                    let spot = 0.2 * (-((x + 25.0 - n as f32).powi(2) + (y - 12.0).powi(2)) / 12.0).exp();
                    let noise = ((i * 7919 + n * 104729) % 1000) as f32 / 1000.0 - 0.5;
                    (if r < 1.0 { (belts - spot) * (1.0 - 0.5 * r * r) } else { 0.0 }) + 0.05 * noise
                })
                .collect();
            if turned {
                d.reverse();
            }
            d
        };
        let all: Vec<Halves> = (0..50)
            .map(|n| {
                let t = n >= 22;
                Halves::new(120, 100, &picture(n, t), if t { (59.0, 49.0) } else { (60.0, 50.0) }, 32.0)
            })
            .collect();
        let mut some: Vec<Option<&Halves>> = all.iter().map(Some).collect();
        some[30] = None;
        let t = half_turns(&some);
        assert!(t.iter().enumerate().all(|(n, t)| t.0 == (n >= 22)), "{t:?}");
        assert!(half_turns(&[None, None]).iter().all(|t| !t.0));
    }

    #[test]
    fn a_black_picture_tells_nothing() {
        let a = Small::new(800, 600, &sun(800, 600, 400.0, 700.0), Small::step(800, 600));
        assert_eq!(Verdict::compare(&a, &Small::new(800, 600, &vec![0.0; 800 * 600], Small::step(800, 600))).is_turned(), None);
    }

    #[test]
    fn a_jump_or_a_pause_starts_a_segment() {
        let t = [0.0, 45.0, 90.0, 135.0, 800.0, 845.0];
        let p = [(10.0, 10.0), (12.0, 11.0), (500.0, 10.0), (501.0, 12.0), (502.0, 12.0), (503.0, 12.0)].map(Some);
        assert_eq!(segments(&p, &t, 200.0), vec![0..2, 2..4, 4..6]);
        assert_eq!(segments(&[None; 3], &[0.0, 45.0, 90.0], 200.0), vec![0..3]);
    }
}
