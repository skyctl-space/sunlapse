//! Turns a planet back to where it was some minutes ago, or on to where it will be.
//!
//! A picture of a planet is laid on a globe that is flattened at its poles, the globe is turned about its axis, and seen from the front again.
//! Which way the axis points, and which way round the planet turns, is found in the pictures: with the right axis, two pictures from different
//! times look most alike after the turn. The axis is taken to lie in the plane of the picture. That is right to 3.5 degrees for Jupiter.

use rayon::prelude::*;

/// Where a planet is in a picture, in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Globe {
    pub x: f64,
    pub y: f64,
    /// The radius at the equator.
    pub r: f64,
    /// How much shorter the radius to the poles is, as a share of it.
    pub flat: f64,
}

/// How a planet turns.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spin {
    /// The direction in which what is in the middle of the disc moves: 0 is to the right, a quarter turn is down.
    pub to: f64,
    /// Radians in a minute.
    pub rate: f64,
}

/// What `find` found out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Found {
    pub spin: Spin,
    /// How alike the pictures are after the turn, 1 for the same.
    pub alike: f64,
    /// The same if the planet turned the other way round.
    pub other_way: f64,
}

/// Beyond this angle from the middle, what is seen of the globe is too narrow to be turned.
const EDGE: f64 = 1.3;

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

/// For a place in the picture, the place where the same piece of the planet is `minutes` later. `None` beside the disc and close to its edge.
fn later(g: &Globe, s: &Spin, minutes: f64, x: f64, y: f64) -> Option<(f64, f64)> {
    let (sin, cos) = s.to.sin_cos();
    let (dx, dy) = ((x - g.x) / g.r, (y - g.y) / g.r);
    let (along, up) = (dx * cos + dy * sin, dy * cos - dx * sin);
    let round = (1.0 - (up / (1.0 - g.flat)).powi(2)).max(0.0).sqrt();
    if along.abs() >= round {
        return None;
    }
    let from = (along / round).asin();
    let to = from + s.rate * minutes;
    if from.abs() > EDGE || to.abs() > EDGE {
        return None;
    }
    let along = round * to.sin();
    Some((g.x + g.r * (along * cos - up * sin), g.y + g.r * (along * sin + up * cos)))
}

/// Makes one picture from several of the same size: each is a plane of `w` pixels in a row, how many minutes later than the wanted time it was
/// taken, and how much it counts. What is beside the planet, and at its edge, is averaged where it is.
pub fn average(w: usize, g: &Globe, s: &Spin, all: &[(&[f32], f64, f32)]) -> Vec<f32> {
    let Some(first) = all.first() else { return vec![] };
    let mut out = vec![0f32; first.0.len()];
    out.par_chunks_mut(w.max(1)).enumerate().for_each(|(y, row)| {
        for (x, o) in row.iter_mut().enumerate() {
            let (mut sum, mut n) = (0f32, 0f32);
            for (d, minutes, counts) in all {
                let v = match later(g, s, *minutes, x as f64, y as f64) {
                    Some((x, y)) if *minutes != 0.0 => at(d, w, x, y),
                    _ => d[y * w + x],
                };
                (sum, n) = (sum + counts * v, n + counts);
            }
            *o = sum / n;
        }
    });
    out
}

/// A blur with a bell curve, across and down.
fn blurred(d: &[f32], w: usize, sigma: f64) -> Vec<f32> {
    let half = (3.0 * sigma).ceil() as usize;
    let mut k: Vec<f32> = (0..=2 * half).map(|i| (-0.5 * ((i as f64 - half as f64) / sigma).powi(2)).exp() as f32).collect();
    let sum: f32 = k.iter().sum();
    k.iter_mut().for_each(|v| *v /= sum);
    let h = d.len() / w;
    let near = |i: usize, q: usize, n: usize| (i + q).saturating_sub(half).min(n - 1);
    let mut across = vec![0f32; d.len()];
    across.par_chunks_mut(w).zip(d.par_chunks(w)).for_each(|(o, row)| {
        o.iter_mut().enumerate().for_each(|(x, o)| *o = k.iter().enumerate().map(|(q, k)| k * row[near(x, q, w)]).sum());
    });
    let mut out = vec![0f32; d.len()];
    out.par_chunks_mut(w).enumerate().for_each(|(y, o)| {
        for (q, k) in k.iter().enumerate() {
            o.iter_mut().zip(&across[near(y, q, h) * w..][..w]).for_each(|(o, v)| *o += k * v);
        }
    });
    out
}

/// Details of the size of belts and spots, against the brightness around them.
fn details(d: &[f32], w: usize, r: f64) -> Vec<f32> {
    let (fine, coarse) = (blurred(d, w, (0.025 * r).max(0.7)), blurred(d, w, (0.12 * r).max(2.0)));
    fine.iter().zip(&coarse).map(|(a, b)| (a - b) / b.abs().max(1e-9)).collect()
}

/// Finds which way the axis points, from pairs of pictures: the first, the second, and how many minutes it was taken later. The pairs should
/// be far enough apart that the planet turned by some degrees. `rate` is how fast it turns, in radians per minute.
pub fn find(w: usize, g: &Globe, rate: f64, pairs: &[(&[f32], &[f32], f64)]) -> Option<Found> {
    if g.r < 12.0 || pairs.is_empty() || !rate.is_finite() || rate <= 0.0 {
        return None;
    }
    let pairs: Vec<(Vec<f32>, Vec<f32>, f64)> = pairs.iter().map(|(a, b, t)| (details(a, w, g.r), details(b, w, g.r), *t)).collect();
    let step = (g.r / 60.0).ceil() as usize;
    let h = pairs[0].0.len() / w;
    let inside = |v: usize, middle: f64| (v as f64 - middle).abs() < 0.8 * g.r;
    let places: Vec<(usize, usize)> = (0..h)
        .step_by(step)
        .filter(|y| inside(*y, g.y))
        .flat_map(|y| (0..w).step_by(step).filter(|x| inside(*x, g.x)).map(move |x| (x, y)))
        .collect();
    let places: Vec<(usize, usize)> = places.into_iter().filter(|(x, y)| (*x as f64 - g.x).hypot(*y as f64 - g.y) < 0.8 * g.r).collect();
    let alike = |to: f64| {
        let spin = Spin { to, rate };
        let of = |(a, b, t): &(Vec<f32>, Vec<f32>, f64)| {
            let (mut n, mut m) = (0.0f64, [0.0f64; 5]);
            for (x, y) in &places {
                if let Some((u, v)) = later(g, &spin, *t, *x as f64, *y as f64) {
                    let (p, q) = (a[y * w + x] as f64, at(b, w, u, v) as f64);
                    n += 1.0;
                    [p, q, p * p, q * q, p * q].iter().zip(&mut m).for_each(|(v, m)| *m += v);
                }
            }
            let [p, q, pp, qq, pq] = m.map(|v| v / n.max(1.0));
            (pq - p * q) / ((pp - p * p) * (qq - q * q)).max(1e-30).sqrt()
        };
        pairs.iter().map(of).sum::<f64>() / pairs.len() as f64
    };
    let round = std::f64::consts::TAU;
    let tries: Vec<(f64, f64)> = (0..72).into_par_iter().map(|i| i as f64 * round / 72.0).map(|to| (to, alike(to))).collect();
    let mut best = tries.into_iter().max_by(|a, b| a.1.total_cmp(&b.1))?;
    for part in [360.0, 1440.0] {
        let near: Vec<(f64, f64)> = (-4..=4).into_par_iter().map(|i| best.0 + i as f64 * round / part).map(|to| (to, alike(to))).collect();
        best = near.into_iter().max_by(|a, b| a.1.total_cmp(&b.1))?;
    }
    Some(Found { spin: Spin { to: best.0.rem_euclid(round), rate }, alike: best.1, other_way: alike(best.0 + round / 2.0) })
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f64 = 0.010_55;

    /// Jupiter with belts and spots, whose middle moves in the direction `to`, after some minutes. The spots are placed on the globe itself.
    fn planet(g: &Globe, to: f64, minutes: f64, noise: f32, seed: u32) -> Vec<f32> {
        let mut seed = seed;
        let mut chance = || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) as f32 / (1u32 << 24) as f32 - 0.5
        };
        let (sin, cos) = to.sin_cos();
        (0..200 * 180)
            .map(|i| {
                let (dx, dy) = (((i % 200) as f64 - g.x) / g.r, ((i / 200) as f64 - g.y) / g.r);
                let (along, up) = (dx * cos + dy * sin, (dy * cos - dx * sin) / (1.0 - g.flat));
                let depth = 1.0 - along * along - up * up;
                let light = if depth <= 0.0 {
                    0.0
                } else {
                    let (long, lat) = (along.atan2(depth.sqrt()) - RATE * minutes, up.asin());
                    let spots = (0..14).map(|k| {
                        let (l, b) = (-1.5 + 0.23 * k as f64, 0.9 * (k as f64 * 2.4).sin());
                        0.3 * (-((long - l).powi(2) + (lat - b).powi(2)) / 0.012).exp()
                    });
                    depth.sqrt().sqrt() * (0.7 + 0.12 * (lat * 9.0).cos() - spots.sum::<f64>())
                };
                1000.0 * light as f32 + noise * chance()
            })
            .collect()
    }

    #[test]
    fn the_axis_is_found_and_the_turn_taken_out() {
        let g = Globe { x: 101.3, y: 88.6, r: 70.0, flat: 0.065 };
        for to in [0.35f64, 3.9] {
            let p = |t: f64, seed| planet(&g, to, t, 60.0, seed);
            let (a, b, c) = (p(0.0, 1), p(9.0, 2), p(18.0, 3));
            let f = find(200, &g, RATE, &[(&a, &b, 9.0), (&b, &c, 9.0)]).unwrap();
            assert!((f.spin.to - to).abs() < 0.03 && f.alike > f.other_way + 0.1, "{to}: {f:?}");
            // five pictures of twelve minutes: nearer to the one without noise than a plain average, and than a single one
            let times = [-6.0, -3.0, 0.0, 3.0, 6.0];
            let all: Vec<Vec<f32>> = times.iter().enumerate().map(|(i, t)| p(20.0 + t, 10 + i as u32)).collect();
            let of = |s: &Spin| average(200, &g, s, &all.iter().zip(times).map(|(d, t)| (&d[..], t, 1.0)).collect::<Vec<_>>());
            let truth = planet(&g, to, 20.0, 0.0, 1);
            let off = |d: &[f32]| {
                let near = |i: &usize| ((i % 200) as f64 - g.x).hypot((i / 200) as f64 - g.y) < 0.8 * g.r;
                let all: Vec<f64> = (0..d.len()).filter(near).map(|i| ((d[i] - truth[i]) as f64).powi(2)).collect();
                (all.iter().sum::<f64>() / all.len() as f64).sqrt()
            };
            let (turned, plain, one) = (off(&of(&f.spin)), off(&of(&Spin { rate: 0.0, ..f.spin })), off(&all[2]));
            assert!(turned < 0.5 * one && turned < 0.75 * plain, "{turned} {plain} {one}");
        }
    }

    #[test]
    fn nothing_to_find() {
        let g = Globe { x: 100.0, y: 90.0, r: 70.0, flat: 0.0 };
        assert!(find(200, &g, RATE, &[]).is_none() && average(200, &g, &Spin { to: 0.0, rate: RATE }, &[]).is_empty());
        let flat = vec![5.0; 200 * 180];
        assert!(find(200, &g, RATE, &[(&flat, &flat, 9.0)]).is_none_or(|f| f.alike < 0.1));
    }
}
