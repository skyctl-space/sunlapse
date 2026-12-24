//! What gives a sharpened picture its look: tone and color curves, histograms, and local contrast. Grey values are 0 to 1.

mod curve;
mod local;
pub use curve::{Curve, Join, Table};
pub use local::{local_contrast, LocalContrast};

use rayon::prelude::*;

/// Applies a curve to every pixel.
pub fn apply(d: &mut [f32], c: &Curve) {
    if !c.is_neutral() {
        let t = c.table();
        d.par_iter_mut().with_min_len(1 << 14).for_each(|v| *v = t.at(*v));
    }
}

/// How many pixels are in each of `bins` equal steps of brightness.
pub fn histogram(d: &[f32], bins: usize) -> Vec<u32> {
    let add = |mut h: Vec<u32>, v: &f32| {
        h[((v.clamp(0.0, 1.0) * bins as f32) as usize).min(bins - 1)] += 1;
        h
    };
    d.par_iter().with_min_len(1 << 16).fold(|| vec![0; bins], add).reduce(|| vec![0; bins], |a, b| a.iter().zip(b).map(|(a, b)| a + b).collect())
}

/// Colors a grey picture: a curve for red, green and blue each, then one for all three, as PixInsight does it. Three bytes a pixel.
pub fn color(d: &[f32], rgb: [&Curve; 3], all: &Curve) -> Vec<u8> {
    // more grey levels than a byte has, because the curves can be steep
    colored::<_, { 1 << 14 }>(d, rgb, all, |v| (v * 255.0).round() as u8)
}

/// The same with 16 bits for each color, for a program that goes on with it.
pub fn color16(d: &[f32], rgb: [&Curve; 3], all: &Curve) -> Vec<u16> {
    colored::<_, { 1 << 16 }>(d, rgb, all, |v| (v * 65535.0).round() as u16)
}

/// A picture that has its own color: the curve for red gets its red, and so on. `d` has the three planes one after the other.
pub fn recolor(d: &[f32], rgb: [&Curve; 3], all: &Curve) -> Vec<u8> {
    recolored::<_, { 1 << 14 }>(d, rgb, all, |v| (v * 255.0).round() as u8)
}

/// The same with 16 bits for each color.
pub fn recolor16(d: &[f32], rgb: [&Curve; 3], all: &Curve) -> Vec<u16> {
    recolored::<_, { 1 << 16 }>(d, rgb, all, |v| (v * 65535.0).round() as u16)
}

fn recolored<T: Copy + Default + Send + Sync, const LEVELS: usize>(d: &[f32], rgb: [&Curve; 3], all: &Curve, put: impl Fn(f32) -> T) -> Vec<T> {
    let tables = rgb.map(|c| (0..=LEVELS).map(|i| put(all.at(c.at(i as f32 / LEVELS as f32)))).collect::<Vec<T>>());
    let n = d.len() / 3;
    let mut o = vec![T::default(); n * 3];
    o.par_chunks_mut(3 << 14).enumerate().for_each(|(k, o)| {
        o.as_chunks_mut::<3>().0.iter_mut().enumerate().for_each(|(i, o)| {
            *o = std::array::from_fn(|p| tables[p][(d[p * n + (k << 14) + i].clamp(0.0, 1.0) * LEVELS as f32).round() as usize]);
        });
    });
    o
}

fn colored<T: Copy + Default + Send + Sync, const LEVELS: usize>(d: &[f32], rgb: [&Curve; 3], all: &Curve, put: impl Fn(f32) -> T) -> Vec<T> {
    let table: Vec<[T; 3]> = (0..=LEVELS)
        .map(|i| {
            let v = i as f32 / LEVELS as f32;
            rgb.map(|c| put(all.at(c.at(v))))
        })
        .collect();
    let mut o = vec![T::default(); d.len() * 3];
    o.par_chunks_mut(3 << 14).zip(d.par_chunks(1 << 14)).for_each(|(o, d)| {
        o.as_chunks_mut::<3>().0.iter_mut().zip(d).for_each(|(o, v)| o.copy_from_slice(&table[(v.clamp(0.0, 1.0) * LEVELS as f32).round() as usize]));
    });
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_histogram_counts_every_pixel_once() {
        let d: Vec<f32> = (0..100_000).map(|i| i as f32 / 99_999.0).chain([-1.0, 2.0]).collect();
        let h = histogram(&d, 10);
        assert_eq!(h.iter().sum::<u32>(), 100_002);
        assert!(h.iter().all(|n| (9_999..=10_002).contains(n)), "{h:?}");
    }

    #[test]
    fn colors_come_from_the_curves() {
        let red = Curve::new(&[(0.0, 0.0), (0.5, 1.0), (1.0, 1.0)], Join::Straight);
        let (same, none) = (Curve::default(), Curve::new(&[(0.0, 0.0)], Join::Straight));
        assert_eq!(color(&[0.0, 0.25, 1.0], [&red, &same, &none], &same), [0, 0, 0, 128, 64, 0, 255, 255, 0]);
        assert_eq!(color16(&[0.25, 1.0], [&red, &same, &none], &same), [32768, 16384, 0, 65535, 65535, 0]);
        // two pixels that have their own color
        let own = [0.25, 0.0, 1.0, 0.2, 0.5, 0.5];
        assert_eq!(recolor(&own, [&red, &same, &none], &same), [128, 255, 0, 0, 51, 0]);
        assert_eq!(recolor16(&own, [&same; 3], &same), [16384, 65535, 32768, 0, 13107, 32768]);
        let many: Vec<f32> = (0..3 * 40_000).map(|i| (i % 256) as f32 / 255.0).collect();
        let o = recolor(&many, [&same; 3], &same);
        assert!((0..40_000).all(|i| (0..3).all(|p| o[3 * i + p] as usize == (p * 40_000 + i) % 256)));
    }
}
