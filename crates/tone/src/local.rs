//! Local contrast: histogram equalization in the surroundings of each pixel, with a limit to how much it may stretch
//! (K. Zuiderveld, "Contrast limited adaptive histogram equalization", Graphics Gems IV, 1994).

use rayon::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LocalContrast {
    /// Of the round window around a pixel, in pixels.
    pub radius: f32,
    /// How much steeper than before the brightness may become; 1 for no change.
    pub limit: f32,
    /// How much of the result is mixed in, 0 to 1.
    pub amount: f32,
}

const BINS: usize = 256;

/// Moves what is above the limit to all the bins alike, until nothing is.
fn limited(h: &[u32; BINS], limit: f32) -> [f32; BINS] {
    let total: u32 = h.iter().sum();
    let top = (limit.max(1.0) * total as f32 / BINS as f32).max(1.0);
    let mut o = h.map(|n| n as f32);
    for _ in 0..BINS {
        let over: f32 = o.iter().map(|v| (v - top).max(0.0)).sum();
        if over < 0.5 {
            break;
        }
        o.iter_mut().for_each(|v| *v = v.min(top) + over / BINS as f32);
    }
    o
}

/// Where each brightness goes: the share of darker pixels. The limit has put some in every step, so an even surface nearly stays as it is.
fn mapping(h: &[u32; BINS], limit: f32) -> [f32; BINS] {
    let mut sum = 0.0;
    let mut o = limited(h, limit).map(|v| {
        sum += v;
        sum
    });
    let low = o[0];
    if sum > low {
        o.iter_mut().for_each(|v| *v = (*v - low) / (sum - low));
    } else {
        o = std::array::from_fn(|i| i as f32 / (BINS - 1) as f32);
    }
    o
}

/// The mapping changes slowly from pixel to pixel, so it is made for a grid of them and mixed in between.
pub fn local_contrast(d: &[f32], w: usize, s: &LocalContrast) -> Vec<f32> {
    let r = s.radius.round().max(1.0) as isize;
    if d.is_empty() || s.amount == 0.0 || s.radius.is_nan() || s.radius < 1.0 {
        return d.to_vec();
    }
    let h = d.len() / w;
    let bin = |v: f32| (v.clamp(0.0, 1.0) * (BINS - 1) as f32).round() as u8;
    let bins: Vec<u8> = d.par_iter().with_min_len(1 << 14).map(|v| bin(*v)).collect();
    // a finer grid than this does not show, and takes many times as long
    let step = (r as usize / 8).max(4).min((r as usize / 2).max(1));
    let (nodes, lines) = ((w - 1).div_ceil(step) + 1, (h - 1).div_ceil(step) + 1);
    let half: Vec<isize> = (-r..=r).map(|y| (((r * r - y * y) as f64).sqrt() + 0.5) as isize).collect();
    let grid: Vec<[f32; BINS]> = (0..lines)
        .into_par_iter()
        .flat_map_iter(|line| {
            let cy = ((line * step).min(h - 1)) as isize;
            let mut count = [0u32; BINS];
            let mut last: Option<isize> = None;
            let bins = &bins;
            let half = &half;
            (0..nodes).map(move |node| {
                let cx = ((node * step).min(w - 1)) as isize;
                for (y, reach) in (cy - r..=cy + r).zip(half) {
                    if y < 0 || y >= h as isize {
                        continue;
                    }
                    let row = &bins[y as usize * w..][..w];
                    let span = |a: isize, b: isize| a.clamp(0, w as isize) as usize..b.clamp(0, w as isize) as usize;
                    let (a, b) = (cx - reach, cx + reach + 1);
                    match last {
                        Some(l) if l - reach <= a && l + reach + 1 > a => {
                            row[span(l - reach, a)].iter().for_each(|v| count[*v as usize] -= 1);
                            row[span(l + reach + 1, b)].iter().for_each(|v| count[*v as usize] += 1);
                        }
                        Some(l) => {
                            row[span(l - reach, l + reach + 1)].iter().for_each(|v| count[*v as usize] -= 1);
                            row[span(a, b)].iter().for_each(|v| count[*v as usize] += 1);
                        }
                        None => row[span(a, b)].iter().for_each(|v| count[*v as usize] += 1),
                    }
                }
                last = Some(cx);
                mapping(&count, s.limit)
            })
        })
        .collect();
    let mut o = vec![0.0; d.len()];
    o.par_chunks_mut(w).zip(d.par_chunks(w)).enumerate().for_each(|(y, (o, d))| {
        let place = |v: usize, last: usize| {
            let (i, size) = (v / step, last);
            let from = i * step;
            let to = (from + step).min(size - 1);
            (i, if to > from { (v - from) as f32 / (to - from) as f32 } else { 0.0 })
        };
        let (j, fy) = place(y, h);
        let below = (j + 1).min(lines - 1);
        for (x, (o, v)) in o.iter_mut().zip(d).enumerate() {
            let (i, fx) = place(x, w);
            let right = (i + 1).min(nodes - 1);
            let p = v.clamp(0.0, 1.0) * (BINS - 1) as f32;
            let k = (p as usize).min(BINS - 2);
            let f = p - k as f32;
            let at = |j: usize, i: usize| {
                let m = &grid[j * nodes + i];
                m[k] + (m[k + 1] - m[k]) * f
            };
            let (a, b) = (at(j, i) * (1.0 - fx) + at(j, right) * fx, at(below, i) * (1.0 - fx) + at(below, right) * fx);
            *o = (v + s.amount * (a * (1.0 - fy) + b * fy - v)).clamp(0.0, 1.0);
        }
    });
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Faint waves on a slope.
    fn waves(w: usize, h: usize) -> Vec<f32> {
        (0..w * h).map(|i| 0.3 + 0.2 * (i % w) as f32 / w as f32 + 0.02 * ((i % w) as f32 * 0.7).sin() * ((i / w) as f32 * 0.6).cos()).collect()
    }

    fn rough(d: &[f32]) -> f32 {
        d.windows(2).map(|w| (w[1] - w[0]).abs()).sum()
    }

    #[test]
    fn it_brings_out_what_is_faint_and_the_limit_holds_it() {
        let d = waves(150, 120);
        let with = |limit, amount| rough(&local_contrast(&d, 150, &LocalContrast { radius: 20.0, limit, amount })) / rough(&d);
        assert_eq!(with(3.0, 0.0), 1.0);
        let (weak, strong, half) = (with(1.5, 1.0), with(4.0, 1.0), with(4.0, 0.5));
        assert!(weak > 1.2 && strong > 1.5 * weak && half < strong && half > 1.2, "{weak} {strong} {half}");
        assert!(weak < 1.8, "{weak}");
    }

    #[test]
    fn every_size_works() {
        for (w, h) in [(1, 1), (3, 200), (200, 3), (33, 47)] {
            for radius in [1.0, 16.0, 90.0] {
                let o = local_contrast(&waves(w, h), w, &LocalContrast { radius, limit: 2.0, amount: 0.5 });
                assert!(o.len() == w * h && o.iter().all(|v| (0.0..=1.0).contains(v)));
            }
        }
        // nothing to stretch: it stays as it is, or nearly
        assert!(local_contrast(&[0.4; 900], 30, &LocalContrast { radius: 5.0, limit: 2.0, amount: 1.0 }).iter().all(|v| (v - 0.4).abs() < 0.03));
    }
}
