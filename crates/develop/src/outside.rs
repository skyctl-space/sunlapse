//! What is outside the Sun's disc, sharpened and lightened on its own (ADR 0021). Prominences are a hundred times fainter than the disc:
//! what suits one of them hides the other.

use crate::{Mask, Sharpening};
use anyhow::{ensure, Result};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use stack_sharpen::Deconvolution;

/// The disc in a picture: its middle, seen from the upper left pixel, and its radius.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Round {
    pub x: f64,
    pub y: f64,
    pub r: f64,
}

impl Round {
    /// Pixels from the edge, less than 0 inside.
    fn far(&self, i: usize, w: usize) -> f64 {
        ((i % w) as f64 - self.x).hypot((i / w) as f64 - self.y) - self.r
    }
}

/// What of a picture is looked at while one adjusts it: the rest is black.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Shown {
    #[default]
    Both,
    Disc,
    Outside,
}

impl Shown {
    pub(crate) fn cover(self, rgb: &mut [u8], w: usize, at: Round) {
        if self == Shown::Both {
            return;
        }
        rgb.par_chunks_exact_mut(3).enumerate().for_each(|(i, p)| {
            if (at.far(i, w) > 0.0) == (self == Shown::Disc) {
                p.fill(0);
            }
        });
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Outside {
    /// Of the deconvolution.
    pub sigma: f32,
    pub iterations: u32,
    pub mask: Mask,
    /// How much is taken off of the light that the air and the telescope spread around the disc, 0 to 1.
    pub glow: f32,
    /// How many times brighter than the disc it is shown.
    pub light: f32,
    /// How much more the faintest parts are lightened than the bright ones; 0 is the same for all.
    pub faint: f32,
    /// How much of all this is seen, 0 to 1; the rest is the picture as the disc has it. The slider for prominences begins at 0 with it.
    #[serde(skip_serializing_if = "is_whole")]
    pub share: f32,
}

// days from before it was there keep what was written for them
fn is_whole(share: &f32) -> bool {
    *share == 1.0
}

impl Default for Outside {
    fn default() -> Outside {
        Outside { sigma: 1.5, iterations: 20, mask: Mask { sigma: 2.0, amount: 1.6, adaptive: None }, glow: 1.0, light: 7.0, faint: 20.0, share: 1.0 }
    }
}

/// The glow is that of the darker directions at each distance; prominences are in the others.
const SHARE: f64 = 0.35;
/// The rings begin this far inside the edge.
const INSIDE: f64 = 20.0;
/// Next to the edge a part of the glow stays, so that the edge does not break up.
const STAYS: f64 = 0.25;

fn smooth(t: f64) -> f32 {
    let t = t.clamp(0.0, 1.0);
    (t * t * (3.0 - 2.0 * t)) as f32
}

impl Outside {
    pub(crate) fn check(&self) -> Result<()> {
        let as_usual = Sharpening { sigma: self.sigma, iterations: self.iterations, masks: vec![self.mask], outside: None, ..Sharpening::default() };
        as_usual.check()?;
        ensure!((0.0..=1.0).contains(&self.glow), "the glow that is taken off is not between 0 and 1");
        ensure!((0.1..=1000.0).contains(&self.light), "the brightness outside the disc is not between 0.1 and 1000");
        ensure!((0.0..=1.0).contains(&self.share), "the share of what is outside the disc is not between 0 and 1");
        ensure!((0.0..=1000.0).contains(&self.faint), "the lightening of the faint parts is not between 0 and 1000");
        Ok(())
    }

    /// The whole picture, sharpened for what is outside.
    pub(crate) fn sharpen(&self, d: &[f32], w: usize) -> Vec<f32> {
        let s = Deconvolution { sigma: self.sigma, iterations: self.iterations, prevent_ringing: true };
        let mut o = stack_sharpen::deconvolve(d, w, &s);
        stack_sharpen::unsharp(&mut o, d, w, &[self.mask.mask()]);
        o
    }

    /// Puts what is outside, from `sharp`, around the disc of a finished picture.
    pub(crate) fn place(&self, disc: &mut [f32], sharp: &[f32], w: usize, at: Round) {
        self.place_in(disc, &glow(sharp, w, at), sharp, w, at);
    }

    /// The same with the glow that is known already.
    pub(crate) fn place_in(&self, disc: &mut [f32], glow: &[f32], sharp: &[f32], w: usize, at: Round) {
        let (light, faint) = (self.light, self.faint);
        let tone = |v: f32| {
            let v = (v * light).max(0.0);
            (if faint > 0.0 { (v * faint).asinh() / faint.asinh() } else { v }).min(1.0)
        };
        disc.par_iter_mut().enumerate().for_each(|(i, d)| {
            let far = at.far(i, w);
            if far <= -1.0 {
                return;
            }
            let ring = (far + INSIDE).min(glow.len() as f64 - 1.001);
            let (k, t) = (ring as usize, ring.fract() as f32);
            let off = (glow[k] * (1.0 - t) + glow[k + 1] * t) * self.glow * (1.0 - STAYS as f32 * (1.0 - smooth((far - 2.0) / 22.0)));
            // the edge as the disc has it fades out, and what is outside comes up under it
            let edge = *d * (1.0 - smooth((far - 2.0) / 12.0));
            let new = edge.max(tone(sharp[i] - off) * smooth((far + 1.0) / 5.0));
            *d += (new - *d) * self.share;
        });
    }
}

/// The light around the disc for each pixel of distance, beginning `INSIDE` the edge.
pub(crate) fn glow(d: &[f32], w: usize, at: Round) -> Vec<f32> {
    let mut rings: Vec<Vec<f32>> = vec![];
    for (i, v) in d.iter().enumerate() {
        let k = at.far(i, w) + INSIDE;
        if k >= 0.0 {
            let k = k as usize;
            if k >= rings.len() {
                rings.resize_with(k + 1, Vec::new);
            }
            rings[k].push(*v);
        }
    }
    let least = (0.05 * at.r) as usize;
    let mut last = 0.0;
    let mut out: Vec<f32> = rings
        .iter_mut()
        .map(|v| {
            // the corners have too few pixels to tell
            if v.len() > least.max(20) {
                let k = (v.len() as f64 * SHARE) as usize;
                last = *v.select_nth_unstable_by(k, f32::total_cmp).1;
            }
            last
        })
        .collect();
    // far out it changes slowly, and the noise of single rings would be seen as circles
    let raw = out.clone();
    for (i, v) in out.iter_mut().enumerate().skip(INSIDE as usize + 10) {
        let r = ((i - INSIDE as usize) / 10).min(12);
        let part = &raw[i - r..(i + r + 1).min(raw.len())];
        *v = part.iter().sum::<f32>() / part.len() as f32;
    }
    out.resize(out.len().max(2), last);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: usize = 300;
    const AT: Round = Round { x: 150.0, y: 330.0, r: 200.0 };

    fn picture() -> Vec<f32> {
        (0..W * 240)
            .map(|i| {
                let far = AT.far(i, W);
                let cloud = 0.03 * (-(((i % W) as f64 - 100.0).powi(2) + ((i / W) as f64 - 100.0).powi(2)) / 100.0).exp();
                (0.6 / (1.0 + (far / 1.5).exp()) + 0.03 * (-far.max(0.0) / 60.0).exp() + cloud) as f32
            })
            .collect()
    }

    #[test]
    fn the_disc_stays_the_sky_gets_dark_and_the_faint_parts_bright() {
        let d = picture();
        let (plain, with) = (Sharpening::default(), Sharpening { outside: Some(Outside::default()), ..Sharpening::default() });
        let (a, b) = (plain.apply(&d, W, 240), with.apply_at(&d, W, 240, Some(AT)));
        let inside = |i: &usize| AT.far(*i, W) < -1.0;
        assert!((0..a.len()).filter(inside).all(|i| a[i] == b[i]));
        assert!(b[100 * W + 100] > 0.5, "{}", b[100 * W + 100]);
        let sky = |i: &usize| AT.far(*i, W) > 20.0 && ((i % W) as f64 - 100.0).hypot((i / W) as f64 - 100.0) > 45.0;
        assert!((0..a.len()).filter(sky).all(|i| b[i] < 0.12), "{:?}", (0..a.len()).filter(sky).map(|i| b[i]).fold(0.0, f32::max));
        // without a place for the disc it does nothing
        assert_eq!(with.apply(&d, W, 240), a);
    }

    #[test]
    fn nothing_dark_is_between_the_disc_and_its_surroundings() {
        let b = Sharpening { outside: Some(Outside::default()), ..Sharpening::default() }.apply_at(&picture(), W, 240, Some(AT));
        // straight up from the edge the light only goes down
        let up: Vec<f32> = (0..25).map(|k| b[(130 - k) * W + 220]).collect();
        let first = (0..25).find(|k| AT.far((130 - k) * W + 220, W) > 1.0).unwrap();
        assert!(up[first..].windows(2).all(|v| v[1] <= v[0] + 0.02), "{up:?}");
    }

    #[test]
    fn a_disc_outside_the_picture_is_no_problem() {
        let with = Sharpening { outside: Some(Outside::default()), ..Sharpening::default() };
        for y in [-900.0, 120.0, 5000.0] {
            let b = with.apply_at(&picture(), W, 240, Some(Round { x: 150.0, y, r: 200.0 }));
            assert!(b.iter().all(|v| v.is_finite()));
        }
    }
}
