//! Several exposures of the same moment as one picture (ADR 0021). The result has the brightness of the shortest one, and the light of the
//! longer ones where those are not full.

use rayon::prelude::*;

/// How a longer exposure lies on the shorter one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Match {
    /// The pixel (0, 0) of the shorter one is here in the longer one.
    pub x: f64,
    pub y: f64,
    /// So many times brighter, and so much more on top.
    pub ratio: f64,
    pub more: f64,
    /// How alike the two are where both can be used, up to 1. Below `ALIKE` the pictures did not tell, and the exposure times are believed.
    pub alike: f64,
}

pub const ALIKE: f64 = 0.9;
/// From this part of its highest value on, a longer exposure is not used: near the top a camera is not even any more.
const FULL: f32 = 0.6;
/// Pixels around a full one that are not used either, and the way from there to full use. The air smears the edge of what is full.
const AROUND: usize = 8;
const FADE: usize = 6;
/// Pixels that are compared to find the shift.
const SAMPLES: usize = 60_000;

/// The mean of the square of `2 r + 1` pixels around each one.
fn blur(d: &[f32], w: usize, r: usize) -> Vec<f32> {
    let line = |src: &dyn Fn(usize) -> f32, n: usize, put: &mut dyn FnMut(usize, f32)| {
        let at = |i: isize| src(i.clamp(0, n as isize - 1) as usize) as f64;
        let mut sum: f64 = (-(r as isize)..=r as isize).map(at).sum();
        for i in 0..n {
            put(i, (sum / (2 * r + 1) as f64) as f32);
            sum += at(i as isize + r as isize + 1) - at(i as isize - r as isize);
        }
    };
    let h = d.len() / w;
    let mut rows = vec![0f32; d.len()];
    rows.par_chunks_exact_mut(w).enumerate().for_each(|(y, o)| line(&|x| d[y * w + x], w, &mut |x, v| o[x] = v));
    let columns: Vec<Vec<f32>> = (0..w)
        .into_par_iter()
        .map(|x| {
            let mut o = vec![0f32; h];
            line(&|y| rows[y * w + x], h, &mut |y, v| o[y] = v);
            o
        })
        .collect();
    let mut out = rows;
    out.par_chunks_exact_mut(w).enumerate().for_each(|(y, o)| o.iter_mut().zip(&columns).for_each(|(v, c)| *v = c[y]));
    out
}

/// How much each pixel of a longer exposure counts, 0 to 1: not where it is full, nor where it has nothing, as under the black disc that
/// SkyCtl can draw over it.
fn weight(w: usize, n: usize, d: &[f32], top: f32) -> Vec<f32> {
    let bad = |v: f32| !v.is_finite() || v > FULL * top || v <= 0.0;
    let busy: Vec<f32> = (0..n).into_par_iter().map(|i| (i..d.len()).step_by(n).any(|k| bad(d[k])) as u8 as f32).collect();
    let near: Vec<f32> = blur(&busy, w, AROUND).into_par_iter().map(|v| (v > 1e-5) as u8 as f32).collect();
    blur(&blur(&near, w, FADE), w, FADE)
        .into_par_iter()
        .zip(&near)
        .map(|(v, near)| {
            let t = (1.0 - 2.0 * v).clamp(0.0, 1.0);
            if *near > 0.0 {
                0.0
            } else {
                t * t * (3.0 - 2.0 * t)
            }
        })
        .collect()
}

/// The least squares line through pairs, and how well they lie on it.
#[derive(Default, Clone, Copy)]
struct Line {
    n: f64,
    a: f64,
    b: f64,
    aa: f64,
    bb: f64,
    ab: f64,
}

impl Line {
    fn add(mut self, a: f64, b: f64) -> Line {
        (self.n, self.a, self.b) = (self.n + 1.0, self.a + a, self.b + b);
        (self.aa, self.bb, self.ab) = (self.aa + a * a, self.bb + b * b, self.ab + a * b);
        self
    }

    fn and(self, o: Line) -> Line {
        Line { n: self.n + o.n, a: self.a + o.a, b: self.b + o.b, aa: self.aa + o.aa, bb: self.bb + o.bb, ab: self.ab + o.ab }
    }

    /// The slope, what is added, and the correlation. The noise is taken to be in the first of each pair, the shorter exposure.
    fn fit(self) -> Option<(f64, f64, f64)> {
        let (ca, cb, cab) = (self.aa - self.a * self.a / self.n, self.bb - self.b * self.b / self.n, self.ab - self.a * self.b / self.n);
        (self.n >= 500.0 && ca > 0.0 && cb > 0.0 && cab != 0.0).then(|| (cb / cab, (self.b - cb / cab * self.a) / self.n, cab / (ca * cb).sqrt()))
    }
}

/// Where the longer exposure lies on the shorter one. `ratio`: by the exposure times.
fn find(w: usize, h: usize, short: &[f32], long: &[f32], weight: &[f32], ratio: Option<f64>) -> Option<Match> {
    let usable = weight.iter().filter(|v| **v >= 1.0).count();
    let step = ((usable as f64 / SAMPLES as f64).sqrt().floor() as usize).max(1);
    let points: Vec<(usize, usize)> =
        (0..h).step_by(step).flat_map(|y| (0..w).step_by(step).map(move |x| (x, y))).filter(|(x, y)| weight[y * w + x] >= 1.0).collect();
    // between two pixels noise is averaged, which would make half pixels look better than whole ones
    let (short, long) = (blur(&blur(short, w, 1), w, 1), blur(&blur(long, w, 1), w, 1));
    // the places are those of the longer one, where it is known what can be used
    let at = |sx: f64, sy: f64| {
        points
            .par_iter()
            .fold(Line::default, |l, (x, y)| {
                let (u, v) = (*x as f64 - sx, *y as f64 - sy);
                if u < 0.0 || v < 0.0 || u >= w as f64 - 1.0 || v >= h as f64 - 1.0 {
                    return l;
                }
                let (i, j, fx, fy) = (u as usize, v as usize, u.fract() as f32, v.fract() as f32);
                let p = |a: usize, b: usize| short[b * w + a];
                let s = (p(i, j) * (1.0 - fx) + p(i + 1, j) * fx) * (1.0 - fy) + (p(i, j + 1) * (1.0 - fx) + p(i + 1, j + 1) * fx) * fy;
                l.add(s as f64, long[y * w + x] as f64)
            })
            .reduce(Line::default, Line::and)
            .fit()
    };
    let (mut x, mut y, mut best) = (0.0, 0.0, at(0.0, 0.0));
    let alike = |f: &Option<(f64, f64, f64)>| f.map_or(-1.0, |f| f.2);
    for s in [32.0, 16.0, 8.0, 4.0, 2.0, 1.0, 0.5, 0.25] {
        loop {
            let tries = [(s, 0.0), (-s, 0.0), (0.0, s), (0.0, -s)].map(|(a, b)| (x + a, y + b, at(x + a, y + b)));
            let Some(t) = tries.into_iter().max_by(|a, b| alike(&a.2).total_cmp(&alike(&b.2))).filter(|t| alike(&t.2) > alike(&best)) else { break };
            (x, y, best) = t;
        }
    }
    let told = best.filter(|f| f.2 >= ALIKE && f.0 > 0.0 && ratio.is_none_or(|r| (0.5..2.0).contains(&(f.0 / r))));
    if let Some((ratio, more, alike)) = told {
        return Some(Match { x, y, ratio, more, alike });
    }
    let ratio = ratio?;
    let middle = |d: &[f32]| {
        let mut v: Vec<f32> = points.iter().map(|(x, y)| d[y * w + x]).collect();
        v.sort_by(f32::total_cmp);
        v.get(v.len() / 2).copied().unwrap_or(0.0) as f64
    };
    Some(Match { x: 0.0, y: 0.0, ratio, more: middle(&long) - ratio * middle(&short), alike: alike(&best).max(0.0) })
}

/// Puts the light of a longer exposure into a picture, both of `w` x `h` pixels in one plane or in three. `ratio` is how many times longer
/// it is. Without it, a picture that cannot be compared is left as it was.
pub fn add(w: usize, h: usize, short: &mut [f32], long: &[f32], ratio: Option<f64>) -> Option<Match> {
    let n = w * h;
    assert!(short.len() == long.len() && short.len().is_multiple_of(n.max(1)));
    let top = long.iter().copied().filter(|v| v.is_finite()).fold(0f32, f32::max);
    if top <= 0.0 {
        return None;
    }
    let light = |d: &[f32]| crate::picture::grey(n, d.to_vec());
    let m = find(w, h, &light(short), &light(long), &weight(w, n, long, top), ratio)?;
    let moved: Vec<f32> = long.chunks_exact(n).flat_map(|p| limb_align::window(w, h, p, m.x, m.y, w, h)).collect();
    let mut weight = weight(w, n, &moved, top);
    // what was not in the longer one
    weight.par_iter_mut().enumerate().for_each(|(i, v)| {
        let (x, y) = ((i % w) as f64 + m.x, (i / w) as f64 + m.y);
        let room = x.min(y).min(w as f64 - 1.0 - x).min(h as f64 - 1.0 - y);
        *v *= (room / FADE as f64).clamp(0.0, 1.0) as f32;
    });
    // each color has its own share of what is added on top
    let share = if short.len() == n {
        vec![m.more]
    } else {
        short.chunks_exact(n).zip(moved.chunks_exact(n)).map(|(s, l)| offset(s, l, &weight, m.ratio)).collect()
    };
    short.par_iter_mut().zip(&moved).enumerate().for_each(|(i, (s, l))| {
        let k = weight[i % n];
        if k > 0.0 {
            *s = *s * (1.0 - k) + ((*l as f64 - share[i / n]) / m.ratio) as f32 * k;
        }
    });
    Some(m)
}

fn offset(short: &[f32], long: &[f32], weight: &[f32], ratio: f64) -> f64 {
    let (n, sum) = weight
        .par_iter()
        .enumerate()
        .filter(|(_, k)| **k >= 1.0)
        .map(|(i, _)| (1.0, long[i] as f64 - ratio * short[i] as f64))
        .reduce(|| (0.0, 0.0), |a, b| (a.0 + b.0, a.1 + b.1));
    sum / f64::max(n, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: usize = 300;
    const H: usize = 240;

    /// Light at a place: a bright disc, a glow around it, and a faint cloud.
    fn light(x: f64, y: f64) -> f64 {
        let r = (x - 150.0).hypot(y - 330.0) - 200.0;
        let disc = 0.8 / (1.0 + (r / 1.5).exp());
        let glow = 0.02 * (-r.max(0.0) / 40.0).exp();
        disc + glow + 0.03 * (-((x - 100.0).powi(2) + (y - 90.0).powi(2)) / 200.0).exp()
    }

    /// A camera's picture: with noise, a dark level, and nothing above 1.
    fn shot(times: f64, (sx, sy): (f64, f64), seed: u32) -> Vec<f32> {
        let mut s = seed;
        (0..W * H)
            .map(|i| {
                s = s.wrapping_mul(1664525).wrapping_add(1013904223);
                let noise = (s >> 16) as f64 / 65536.0 - 0.5;
                (0.01 + times * light((i % W) as f64 - sx, (i / W) as f64 - sy) + 0.004 * noise).min(1.0) as f32
            })
            .collect()
    }

    #[test]
    fn a_longer_exposure_is_found_and_takes_the_noise_out_of_the_dark() {
        let (mut d, long) = (shot(1.0, (0.0, 0.0), 1), shot(8.0, (3.0, -2.5), 2));
        let before = d.clone();
        let m = add(W, H, &mut d, &long, Some(8.0)).unwrap();
        assert!((m.x - 3.0).abs() <= 0.25 && (m.y + 2.5).abs() <= 0.25 && (m.ratio - 8.0).abs() < 0.15, "{m:?}");
        // away from the edge, where the longer one is full
        let off = |d: &[f32], inside: bool| {
            let far = |i: &usize| {
                let r = ((i % W) as f64 - 150.0).hypot((i / W) as f64 - 330.0) - 200.0;
                (if inside { r < -10.0 } else { r > 40.0 }) && i % W > 20 && i % W < W - 20 && i / W > 20
            };
            let v: Vec<f64> = (0..W * H).filter(far).map(|i| (d[i] as f64 - 0.01 - light((i % W) as f64, (i / W) as f64)).powi(2)).collect();
            (v.iter().sum::<f64>() / v.len() as f64).sqrt()
        };
        assert!(off(&d, false) < 0.4 * off(&before, false), "{} {}", off(&d, false), off(&before, false));
        // the bright part is only in the shorter one
        assert_eq!(off(&d, true), off(&before, true));
    }

    #[test]
    fn what_was_painted_black_is_not_used() {
        let (mut d, mut long) = (shot(1.0, (0.0, 0.0), 1), shot(8.0, (0.0, 0.0), 2));
        let before = d.clone();
        let inside = |i: usize| ((i % W) as f64 - 150.0).hypot((i / W) as f64 - 330.0) < 203.0;
        (0..W * H).filter(|i| inside(*i)).for_each(|i| long[i] = 0.0);
        assert!(add(W, H, &mut d, &long, Some(8.0)).unwrap().alike > ALIKE);
        assert!((0..W * H).filter(|i| inside(*i)).all(|i| d[i] == before[i]));
    }

    #[test]
    fn pictures_that_do_not_tell_are_put_together_by_their_exposure_times() {
        let flat = |level: f32, seed: u32| shot(0.0, (0.0, 0.0), seed).iter().map(|v| v + level).collect::<Vec<f32>>();
        let mut d = flat(0.1, 3);
        let m = add(W, H, &mut d, &flat(0.4, 4), Some(4.0)).unwrap();
        assert_eq!((m.x, m.y, m.ratio), (0.0, 0.0, 4.0));
        assert!(add(W, H, &mut d, &flat(0.4, 4), None).is_none());
        assert!(add(W, H, &mut d, &vec![0.0; W * H], Some(4.0)).is_none());
    }

    #[test]
    fn colors_keep_their_own_level() {
        let one = shot(1.0, (0.0, 0.0), 1);
        let long = shot(8.0, (0.0, 0.0), 2);
        let mut d: Vec<f32> = [1.0, 0.7, 0.4].iter().flat_map(|k| one.iter().map(move |v| v * k)).collect();
        let l: Vec<f32> = [1.0, 0.7, 0.4].iter().flat_map(|k| long.iter().map(move |v| v * k)).collect();
        add(W, H, &mut d, &l, Some(8.0)).unwrap();
        let mean = |d: &[f32]| (0..40 * W).map(|i| d[i] as f64).sum::<f64>() / (40 * W) as f64;
        for (c, k) in [1.0, 0.7, 0.4].iter().enumerate() {
            assert!((mean(&d[c * W * H..]) / k - mean(&one)).abs() < 5e-4, "{c}");
        }
    }
}
