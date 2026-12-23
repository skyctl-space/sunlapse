//! The built-in colouring, for a draft when PixInsight or a look for it is missing: grey to H-alpha orange. It has no sharpening.

use crate::process::go_on;
use anyhow::{Context, Result};
use rayon::prelude::*;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

/// Grey level (0..1) to red, green, blue: medians measured on a finished H-alpha session.
const RAMP: [(f32, [f32; 3]); 13] = [
    (0.0, [0.0, 0.0, 0.0]),
    (0.025, [10.0, 7.0, 3.0]),
    (0.075, [24.0, 15.0, 6.0]),
    (0.125, [58.0, 35.0, 15.0]),
    (0.175, [100.0, 64.0, 29.0]),
    (0.275, [119.0, 78.0, 38.0]),
    (0.375, [135.0, 92.0, 47.0]),
    (0.475, [165.0, 121.0, 70.0]),
    (0.575, [185.0, 144.0, 93.0]),
    (0.675, [205.0, 172.0, 129.0]),
    (0.775, [217.0, 189.0, 154.0]),
    (0.9, [232.0, 214.0, 188.0]),
    (1.0, [246.0, 236.0, 220.0]),
];

fn table() -> Vec<[u8; 3]> {
    (0..4096)
        .map(|i| {
            let v = i as f32 / 4095.0;
            let k = RAMP.windows(2).position(|w| v <= w[1].0).unwrap_or(RAMP.len() - 2);
            let ((a, ca), (b, cb)) = (RAMP[k], RAMP[k + 1]);
            let t = ((v - a) / (b - a)).clamp(0.0, 1.0);
            std::array::from_fn(|c| (ca[c] + t * (cb[c] - ca[c])).round() as u8)
        })
        .collect()
}

pub fn write_jpeg(target: &Path, w: usize, h: usize, rgb: &[u8]) -> Result<()> {
    let part = target.with_extension("part");
    let mut e = jpeg_encoder::Encoder::new_file(&part, 100).with_context(|| format!("cannot write {}", part.display()))?;
    e.set_sampling_factor(jpeg_encoder::SamplingFactor::F_1_1);
    e.encode(rgb, w as u16, h as u16, jpeg_encoder::ColorType::Rgb)?;
    std::fs::rename(part, target)?;
    Ok(())
}

fn colour_one(from: &Path, to: &Path, table: &[[u8; 3]]) -> Result<()> {
    let (w, h, v) = sunlapse_stacks::fits::read(from).map_err(anyhow::Error::msg)?;
    // ImPPG writes no ROWORDER, and such a FITS picture has its first row at the bottom (PixInsight shows it that way too)
    let rgb: Vec<u8> = v.chunks_exact(w).rev().flatten().flat_map(|p| table[((p / 65535.0).clamp(0.0, 1.0) * 4095.0) as usize]).collect();
    write_jpeg(to, w, h, &rgb)
}

/// `done` gets the number of each finished job.
pub fn colour(jobs: &[(PathBuf, PathBuf)], stop: &AtomicBool, done: &(dyn Fn(usize) -> Result<()> + Sync)) -> Result<()> {
    let t = table();
    jobs.par_iter().enumerate().try_for_each(|(n, (from, to))| {
        go_on(stop)?;
        colour_one(from, to, &t).with_context(|| from.display().to_string())?;
        done(n)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ramp_only_gets_brighter() {
        let t = table();
        assert_eq!((t[0], t[4095]), ([0, 0, 0], [246, 236, 220]));
        assert!(t.windows(2).all(|w| (0..3).all(|c| w[1][c] >= w[0][c])));
    }
}
