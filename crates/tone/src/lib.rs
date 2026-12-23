//! What gives a sharpened picture its look: tone and colour curves, histograms, and local contrast. Grey values are 0 to 1.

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

/// Colours a grey picture: a curve for red, green and blue each, then one for all three, as PixInsight does it. Three bytes a pixel.
pub fn colour(d: &[f32], rgb: [&Curve; 3], all: &Curve) -> Vec<u8> {
    // more grey levels than a byte has, because the curves can be steep
    const LEVELS: usize = 1 << 14;
    let table: Vec<[u8; 3]> = (0..=LEVELS)
        .map(|i| {
            let v = i as f32 / LEVELS as f32;
            rgb.map(|c| (all.at(c.at(v)) * 255.0).round() as u8)
        })
        .collect();
    let mut o = vec![0; d.len() * 3];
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
    fn colours_come_from_the_curves() {
        let red = Curve::new(&[(0.0, 0.0), (0.5, 1.0), (1.0, 1.0)], Join::Straight);
        let (same, none) = (Curve::default(), Curve::new(&[(0.0, 0.0)], Join::Straight));
        assert_eq!(colour(&[0.0, 0.25, 1.0], [&red, &same, &none], &same), [0, 0, 0, 128, 64, 0, 255, 255, 0]);
    }
}
