//! Sharpening by detail size, for stacked pictures of planets, the Moon and the Sun, on brightness values from 0 to 1.
//!
//! The picture is split into layers with the à trous wavelet transform and a B3 spline (J.-L. Starck and F. Murtagh, "Astronomical Image and
//! Data Analysis", Springer 2006, chapter 2 and appendix A): layer 0 has details about 1 pixel wide, each one after it twice as wide, and what is
//! left is the soft rest. Together they are the picture again. Each layer can be made stronger or weaker, and what in it is no larger than the
//! noise can be held back.

use pixel_lanes::{block, Lanes, Loop, BLOCK};
use rayon::prelude::*;

mod nearby;
use nearby::{highest, lowest};

/// What to do with the details of one size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layer {
    /// 1 leaves them, more makes them stronger, 0 takes them out.
    pub amount: f32,
    /// How many times the noise a detail has to be to pass about half: 0 lets everything pass, 3 is usual for the finest layers.
    pub noise: f32,
}

impl Default for Layer {
    fn default() -> Layer {
        Layer { amount: 1.0, noise: 0.0 }
    }
}

impl Layer {
    fn does_nothing(&self) -> bool {
        self.amount == 1.0 && self.noise <= 0.0
    }
}

/// More layers than these would be wider than any planet.
pub const MOST: usize = 8;

/// The B3 spline.
const SPLINE: [f32; 5] = [1.0 / 16.0, 4.0 / 16.0, 6.0 / 16.0, 4.0 / 16.0, 1.0 / 16.0];

/// From this share of the full light on a pixel belongs to the body and not to the sky.
const LIT: f32 = 0.3;

/// The protection of the edge does not reach further than this into the body.
const FAR: usize = 48;
/// Of what would be brighter than it may be, this share stays: cut off, it would be a flat patch.
const PASSES: f32 = 0.3;

/// The place that is mirrored at the border when it is outside.
fn inside(i: isize, n: usize) -> usize {
    let last = n as isize - 1;
    let i = i.abs();
    (if i > last { 2 * last - i } else { i }).clamp(0, last) as usize
}

/// The sum of five rows after the spline. They are longer than `to`, by at least a block.
struct Mix<'a> {
    of: [&'a [f32]; 5],
    to: &'a mut [f32],
}

impl Loop for Mix<'_> {
    #[inline(always)]
    fn run<L: Lanes>(self) {
        let [edge, side, middle] = [SPLINE[0], SPLINE[1], SPLINE[2]].map(L::all);
        for (b, to) in self.to.chunks_mut(BLOCK).enumerate() {
            let of = self.of.map(|d| block(d, b * BLOCK));
            let mut o = [0.0; BLOCK];
            for i in 0..BLOCK / L::N {
                let at = |k: usize| L::load(of[k], i);
                at(0).plus(at(4)).times(edge).plus_product(at(1).plus(at(3)), side).plus_product(at(2), middle).store(&mut o, i);
            }
            to.copy_from_slice(&o[..to.len()]);
        }
    }
}

/// Blurs with the spline, its points `step` pixels apart.
fn smooth(d: &[f32], w: usize, step: usize) -> Vec<f32> {
    let (h, side, pad) = (d.len() / w, 2 * step, w + BLOCK);
    let mut across = vec![0.0; pad * h];
    across.par_chunks_mut(pad).zip(d.par_chunks(w)).for_each_init(
        || vec![0.0; side + w + side + BLOCK],
        |line, (o, row)| {
            line[side..][..w].copy_from_slice(row);
            for i in 0..side {
                line[i] = row[inside(i as isize - side as isize, w)];
                line[side + w + i] = row[inside((w + i) as isize, w)];
            }
            pixel_lanes::run(Mix { of: [0, 1, 2, 3, 4].map(|k| &line[k * step..]), to: &mut o[..w] });
        },
    );
    let mut o = vec![0.0; d.len()];
    o.par_chunks_mut(w).enumerate().for_each(|(y, to)| {
        let row = |k: isize| &across[inside(y as isize + (k - 2) * step as isize, h) * pad..][..pad];
        pixel_lanes::run(Mix { of: [0, 1, 2, 3, 4].map(row), to });
    });
    o
}

/// The details by size, from 1 pixel on, and the rest without them. Added up they are the picture.
pub fn split(d: &[f32], w: usize, layers: usize) -> (Vec<Vec<f32>>, Vec<f32>) {
    let mut rest = d.to_vec();
    let details = (0..layers.min(MOST))
        .map(|j| {
            let soft = smooth(&rest, w, 1 << j);
            rest.par_iter_mut().zip(&soft).for_each(|(a, b)| *a -= b);
            std::mem::replace(&mut rest, soft)
        })
        .collect();
    (details, rest)
}

/// The calmest tiles of a layer, where `on` holds: the median of the absolute values, made comparable with a standard deviation.
fn calm(layer: &[f32], tiles: &[Vec<usize>]) -> f32 {
    /// One tile in so many is taken to be free of detail.
    const SHARE: usize = 5;
    let mut of: Vec<f32> = tiles
        .par_iter()
        .map(|t| {
            let mut v: Vec<f32> = t.iter().map(|i| layer[*i].abs()).collect();
            let middle = v.len() / 2;
            1.4826 * *v.select_nth_unstable_by(middle, f32::total_cmp).1
        })
        .collect();
    of.sort_by(f32::total_cmp);
    of.get(of.len() / SHARE).copied().unwrap_or(0.0)
}

fn tiles(w: usize, h: usize, on: impl Fn(usize) -> bool) -> Vec<Vec<usize>> {
    const SIDE: usize = 24;
    (0..h.div_ceil(SIDE))
        .flat_map(|ty| (0..w.div_ceil(SIDE)).map(move |tx| (tx * SIDE, ty * SIDE)))
        .map(|(x0, y0)| {
            let (x1, y1) = ((x0 + SIDE).min(w), (y0 + SIDE).min(h));
            (y0..y1).flat_map(|y| (x0..x1).map(move |x| y * w + x)).filter(|i| on(*i)).collect()
        })
        .filter(|t: &Vec<usize>| t.len() > SIDE * SIDE / 2)
        .collect()
}

/// How strong the noise is in each layer, as a standard deviation. `on` tells which pixels belong to the body.
///
/// It is measured where the body has the least detail. In all but the first layer there is detail everywhere; how much weaker than in the first
/// one the noise is there tells the sky, which has nothing but noise. That differs from camera to camera: neighbouring pixels of a color
/// camera's picture share their noise.
pub fn noise(layers: &[Vec<f32>], w: usize, on: &[bool]) -> Vec<f32> {
    /// Without a sky: a half from layer to layer, which is more than noise without such neighbours has.
    const USUAL: f32 = 0.5;
    let h = on.len() / w.max(1);
    let (body, sky) = (tiles(w, h, |i| on[i]), tiles(w, h, |i| !on[i]));
    let there: Vec<f32> = layers.iter().map(|l| calm(l, &sky)).collect();
    let first = layers.first().map_or(0.0, |l| calm(l, &body));
    (layers.iter().enumerate())
        .map(|(j, l)| {
            let share = if there[0] > 0.0 { (there[j] / there[0]).min(1.0) } else { USUAL.powi(j as i32) };
            if j == 0 {
                first
            } else {
                calm(l, &body).min(first * share)
            }
        })
        .collect()
}

fn step(from: f32, to: f32, v: f32) -> f32 {
    let t = ((v - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The picture with its layers changed. `keep_edge`: the edge of the body against the sky gets neither a dark ring outside nor a bright rim
/// inside.
pub fn sharpen(d: &[f32], w: usize, layers: &[Layer], keep_edge: bool) -> Vec<f32> {
    let layers = &layers[..layers.len().min(MOST)];
    // the widest layer that changes; what comes after it stays in the rest
    let Some(widest) = layers.iter().rposition(|l| !l.does_nothing()).filter(|_| w > 0 && !d.is_empty()) else { return d.to_vec() };
    let layers = &layers[..=widest];
    let (details, mut o) = split(d, w, layers.len());
    let soft = smooth(&smooth(d, w, 1), w, 2);
    // of the softened picture: one hot pixel is not the full light
    let top = soft.par_iter().copied().reduce(|| 0.0, f32::max);
    let spread = if layers.iter().any(|l| l.noise > 0.0) {
        let on: Vec<bool> = soft.par_iter().map(|v| *v > LIT * top).collect();
        noise(&details, w, &on)
    } else {
        vec![0.0; layers.len()]
    };
    for ((l, detail), spread) in layers.iter().zip(&details).zip(spread) {
        let limit = (l.noise.max(0.0) * spread).powi(2);
        o.par_iter_mut().zip(detail).for_each(|(o, v)| {
            let square = v * v;
            let part = if limit > 0.0 { square / (square + limit) } else { 1.0 };
            *o += l.amount * part * v;
        });
    }
    if keep_edge {
        // as wide as what the strongest changes do
        let (change, sizes) = layers.iter().enumerate().fold((0.0, 0.0), |s, (j, l)| {
            let by = (l.amount - 1.0).abs();
            (s.0 + by, s.1 + by * (1 << j) as f32)
        });
        let reach = if change > 0.0 { 3.0 * sizes / change } else { 0.0 };
        hold(&mut o, d, &soft, w, top, ((3 << widest).min(FAR), (reach.ceil() as usize).clamp(2, FAR)));
    }
    o.par_iter_mut().for_each(|v| *v = v.clamp(0.0, 1.0));
    o
}

/// Near the edge nothing gets darker than the darkest, or much brighter than the brightest, that was near before. Further inside this does
/// not hold: there a small dark spot, like the shadow of a moon, has to get darker than the blur left it.
fn hold(o: &mut [f32], d: &[f32], soft: &[f32], w: usize, top: f32, (outward, inward): (usize, usize)) {
    if top <= 0.0 {
        return;
    }
    // from the softened picture, or the noise would decide
    let (low, high) = (smooth(&lowest(soft, w, outward), w, 2), smooth(&highest(soft, w, inward), w, 2));
    let dark = smooth(&lowest(soft, w, inward), w, 4);
    o.par_iter_mut().enumerate().for_each(|(i, o)| {
        let outside = 1.0 - step(0.5 * LIT, 1.3 * LIT, soft[i] / top);
        let near = 1.0 - step(0.05, 0.4, dark[i] / high[i].max(1e-9));
        // what is dark by itself, as a grain of the sky, may stay so
        let floor = low[i].min(d[i]);
        *o += outside * (o.max(floor) - *o);
        *o -= near * (1.0 - PASSES) * (*o - high[i].max(d[i])).max(0.0);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: usize = 240;

    /// The same numbers every time, near to a normal distribution around 0.
    fn grain(n: usize) -> Vec<f32> {
        let mut s = 0x2545_f491_4f6c_dd1du64;
        let mut next = move || {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            (s >> 40) as f32 / (1u64 << 24) as f32
        };
        (0..n).map(|_| (0..12).map(|_| next()).sum::<f32>() - 6.0).collect()
    }

    fn far(i: usize, x: f32, y: f32) -> f32 {
        ((i % W) as f32 - x).hypot((i / W) as f32 - y)
    }

    /// A planet with belts and the shadow of a moon, as sharp as it is, and as the air shows it.
    fn planet() -> (Vec<f32>, Vec<f32>) {
        let sharp: Vec<f32> = (0..W * W)
            .map(|i| match far(i, 120.0, 120.0) {
                r if r > 80.0 => 0.004,
                _ if far(i, 100.0, 110.0) < 4.0 => 0.05,
                r => 0.7 * (1.0 - 0.5 * (r / 80.0).powi(4)) * (1.0 + 0.12 * ((i / W) as f32 * 0.35).sin()),
            })
            .collect();
        let soft = smooth(&smooth(&smooth(&sharp, W, 1), W, 2), W, 2);
        (sharp, soft)
    }

    fn off(a: &[f32], b: &[f32], on: impl Fn(usize) -> bool) -> f32 {
        let v: Vec<f32> = (0..a.len()).filter(|i| on(*i)).map(|i| (a[i] - b[i]).powi(2)).collect();
        (v.iter().sum::<f32>() / v.len() as f32).sqrt()
    }

    fn layers(of: &[(f32, f32)]) -> Vec<Layer> {
        of.iter().map(|(amount, noise)| Layer { amount: *amount, noise: *noise }).collect()
    }

    #[test]
    fn the_layers_add_up_to_the_picture() {
        let (_, d) = planet();
        let (details, rest) = split(&d, W, 6);
        assert_eq!(details.len(), 6);
        assert!((0..d.len()).all(|i| (details.iter().map(|l| l[i]).sum::<f32>() + rest[i] - d[i]).abs() < 1e-5));
        assert_eq!(sharpen(&d, W, &[Layer::default(); 6], true), d);
        assert_eq!(sharpen(&d, W, &[], true), d);
        assert!(sharpen(&[], 0, &layers(&[(2.0, 1.0)]), true).is_empty());
        // smaller than the spline is wide
        assert_eq!(sharpen(&[0.5; 6], 3, &layers(&[(2.0, 1.0); 6]), true).len(), 6);
    }

    #[test]
    fn stronger_layers_bring_back_what_the_air_took() {
        let (sharp, soft) = planet();
        let o = sharpen(&soft, W, &layers(&[(2.0, 0.0), (3.0, 0.0), (2.0, 0.0)]), true);
        let inner = |i: usize| far(i, 120.0, 120.0) < 70.0;
        assert!(off(&o, &sharp, inner) < 0.75 * off(&soft, &sharp, inner), "{} {}", off(&o, &sharp, inner), off(&soft, &sharp, inner));
        // and the shadow of the moon gets darker
        let middle = 110 * W + 100;
        assert!(o[middle] < 0.7 * soft[middle], "{} {}", o[middle], soft[middle]);
    }

    #[test]
    fn the_noise_limit_holds_back_the_noise_and_not_the_detail() {
        let (_, soft) = planet();
        let noisy: Vec<f32> = soft.iter().zip(grain(W * W)).map(|(v, g)| v + if *v > 0.1 { 0.004 * g } else { 0.0002 * g }).collect();
        let on: Vec<bool> = soft.iter().map(|v| *v > 0.2).collect();
        // the first layer of white noise has 0.889 of it, the second 0.2 (Starck and Murtagh)
        let n = noise(&split(&noisy, W, 3).0, W, &on);
        assert!((n[0] / 0.004 - 0.889).abs() < 0.15 && (n[1] / 0.004 - 0.2).abs() < 0.12, "{n:?}");
        let inner = |i: usize| far(i, 120.0, 120.0) < 70.0;
        let with = |limit| {
            let l = layers(&[(3.0, limit), (3.0, limit), (2.0, 0.0)]);
            off(&sharpen(&noisy, W, &l, true), &sharpen(&soft, W, &layers(&[(3.0, 0.0), (3.0, 0.0), (2.0, 0.0)]), true), inner)
        };
        assert!(with(3.0) < 0.75 * with(0.0), "{} {}", with(3.0), with(0.0));
    }

    #[test]
    fn the_edge_gets_no_rings() {
        let (_, soft) = planet();
        // the light of the air around the planet, which a dark ring would show against
        let d: Vec<f32> = soft.iter().enumerate().map(|(i, v)| v + 0.03 / (1.0 + (far(i, 120.0, 120.0) / 80.0).powi(4))).collect();
        let l = layers(&[(1.0, 0.0), (4.0, 0.0), (6.0, 0.0), (4.0, 0.0)]);
        let ring = |o: &[f32]| (0..d.len()).filter(|i| (84.0..100.0).contains(&far(*i, 120.0, 120.0))).map(|i| o[i]).fold(1.0, f32::min);
        let (with, without) = (sharpen(&d, W, &l, true), sharpen(&d, W, &l, false));
        let sky = (0..d.len()).filter(|i| (108.0..126.0).contains(&far(*i, 120.0, 120.0))).map(|i| d[i]).fold(1.0, f32::min);
        assert!(ring(&without) < 0.2 * sky && ring(&with) > 0.9 * sky, "{} {} {sky}", ring(&without), ring(&with));
        // a disc that is equally bright everywhere shows the bright rim
        let flat: Vec<f32> = (0..W * W).map(|i| if far(i, 120.0, 120.0) < 80.0 { 0.5 } else { 0.0 }).collect();
        let flat = smooth(&smooth(&flat, W, 1), W, 2);
        let most = |keep| sharpen(&flat, W, &l, keep).into_iter().fold(0.0, f32::max);
        assert!(most(false) > 0.6 && most(true) < 0.7, "{} {}", most(false), most(true));
        // far from the edge both are the same
        assert!((0..d.len()).filter(|i| far(*i, 120.0, 120.0) < 40.0).all(|i| (with[i] - without[i]).abs() < 1e-4));
    }
}
