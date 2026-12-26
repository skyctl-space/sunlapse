//! The adjustments that turn an aligned stack into a frame of the video: sharpening (deconvolution, unsharp masks, tone curve) and color
//! (local contrast, curves). They are saved as JSON, and read from the settings files of ImPPG and PixInsight as well.

mod bench;
mod dials;
mod import;
mod outside;
pub use bench::{Bench, Shot};
pub use dials::{scaled, Dials, Tint};
pub use import::icons;
pub use outside::{Outside, Round, Shown};

use anyhow::{ensure, Context, Result};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use stack_sharpen::{Amount, Deconvolution, UnsharpMask};
use std::path::Path;
use tone_curves::{Curve, Join, LocalContrast};

/// Added to the brightness before colors are compared, so that a dark sky does not become colored noise.
const DARK: f32 = 0.02;

/// The mean of three planes of `n` pixels that come one after the other. A picture with one plane stays as it is.
pub fn grey(d: &[f32], n: usize) -> Vec<f32> {
    if d.len() != 3 * n {
        return d.to_vec();
    }
    (0..n).into_par_iter().map(|i| (d[i] + d[n + i] + d[2 * n + i]) / 3.0).collect()
}

/// Gives a picture another brightness, `to` instead of `from`, and keeps its color. Sharpening and contrast work on the brightness alone:
/// made for each color on its own, they would give the edges colored seams (ADR 0020).
fn relit(d: &[f32], from: &[f32], to: Vec<f32>) -> Vec<f32> {
    let n = from.len();
    if d.len() != 3 * n {
        return to;
    }
    let mut o = vec![0.0; d.len()];
    o.par_iter_mut().enumerate().for_each(|(i, o)| {
        let k = i % n;
        *o = (d[i] + DARK) * (to[k] + DARK) / (from[k] + DARK).max(DARK / 2.0) - DARK;
    });
    o
}

/// A curve as it is saved.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tone {
    /// Brightness in and out, 0 to 1.
    pub points: Vec<(f32, f32)>,
    pub join: Joined,
    /// Instead of a line through the points: a power between the first and the last.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gamma: Option<f32>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Joined {
    Straight,
    #[default]
    Smooth,
    Akima,
}

impl Default for Tone {
    fn default() -> Tone {
        Tone { points: vec![(0.0, 0.0), (1.0, 1.0)], join: Joined::Smooth, gamma: None }
    }
}

impl Tone {
    pub fn through(points: &[(f32, f32)], join: Joined) -> Tone {
        Tone { points: points.to_vec(), join, gamma: None }
    }

    pub fn curve(&self) -> Curve {
        let join = match (self.gamma, self.join) {
            (Some(g), _) => Join::Gamma(g),
            (_, Joined::Straight) => Join::Straight,
            (_, Joined::Smooth) => Join::Smooth,
            (_, Joined::Akima) => Join::Akima,
        };
        Curve::new(&self.points, join)
    }

    fn check(&self, what: &str) -> Result<()> {
        ensure!((1..=64).contains(&self.points.len()), "the {what} has {} points", self.points.len());
        ensure!(self.points.iter().all(|p| (0.0..=1.0).contains(&p.0) && (0.0..=1.0).contains(&p.1)), "a point of the {what} is outside 0 to 1");
        ensure!(self.gamma.is_none_or(|g| (0.05..=20.0).contains(&g)), "the gamma of the {what} is not between 0.05 and 20");
        Ok(())
    }
}

/// The darkest pixel gets `min`, the brightest `max`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Levels {
    pub min: f32,
    pub max: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Mask {
    pub sigma: f32,
    /// 1 does nothing, more sharpens, less blurs.
    pub amount: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub adaptive: Option<Adaptive>,
}

/// Another amount for the dark parts of the picture.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Adaptive {
    pub dark: f32,
    pub threshold: f32,
    pub width: f32,
}

impl Mask {
    fn mask(&self) -> UnsharpMask {
        let amount = match self.adaptive {
            None => Amount::Same(self.amount),
            Some(a) => Amount::Adaptive { dark: a.dark, bright: self.amount, threshold: a.threshold, width: a.width },
        };
        UnsharpMask { sigma: self.sigma, amount }
    }
}

/// The details by size, each with a strength of its own (ADR 0022).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Wavelets {
    /// From details 1 pixel wide on, each twice as wide as the one before.
    pub layers: Vec<Layer>,
    /// No dark ring around a disc and no bright rim in it.
    pub keep_edge: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Layer {
    /// 1 does nothing, more sharpens, less blurs.
    pub amount: f32,
    /// What is not larger than so many times the noise is held back; 0 for none.
    pub noise: f32,
}

impl Wavelets {
    fn apply(&self, d: &[f32], w: usize) -> Vec<f32> {
        let layers: Vec<_> = self.layers.iter().map(|l| wavelet_layers::Layer { amount: l.amount, noise: l.noise }).collect();
        wavelet_layers::sharpen(d, w, &layers, self.keep_edge)
    }

    fn check(&self) -> Result<()> {
        ensure!(self.layers.len() <= wavelet_layers::MOST, "more than {} wavelet layers", wavelet_layers::MOST);
        ensure!(self.layers.iter().all(|l| (0.0..=100.0).contains(&l.amount)), "the amount of a wavelet layer is not between 0 and 100");
        ensure!(self.layers.iter().all(|l| (0.0..=20.0).contains(&l.noise)), "the noise limit of a wavelet layer is not between 0 and 20");
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sharpening {
    /// How much noise is taken out before everything else: 0 none, 1 is usual.
    #[serde(skip_serializing_if = "is_none")]
    pub denoise: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub normalize: Option<Levels>,
    /// Of the deconvolution.
    pub sigma: f32,
    pub iterations: u32,
    pub prevent_ringing: bool,
    /// After the deconvolution.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wavelets: Option<Wavelets>,
    pub masks: Vec<Mask>,
    /// How much more the dark parts are lightened than the bright ones, before the curve; 0 leaves them. For what several exposures show.
    #[serde(skip_serializing_if = "is_none")]
    pub dark: f32,
    pub tone: Tone,
    /// What is outside the Sun's disc gets its own adjustments (ADR 0021).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub outside: Option<Outside>,
}

impl Sharpening {
    /// Leaves the picture as it is.
    pub fn none() -> Sharpening {
        Sharpening { sigma: 0.0, iterations: 0, prevent_ringing: false, masks: vec![], tone: Tone::default(), ..Sharpening::default() }
    }
}

impl Default for Sharpening {
    /// A mild start for a disc in H-alpha, shown inverted.
    fn default() -> Sharpening {
        let tone = [(0.0, 0.0), (0.015, 0.14), (0.04, 0.54), (0.12, 0.82), (0.3, 0.82), (0.69, 0.39), (1.0, 0.11)];
        Sharpening {
            denoise: 0.0,
            normalize: None,
            sigma: 1.7,
            iterations: 40,
            prevent_ringing: true,
            wavelets: None,
            masks: vec![Mask { sigma: 1.3, amount: 1.3, adaptive: None }],
            dark: 0.0,
            tone: Tone::through(&tone, Joined::Smooth),
            outside: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Contrast {
    pub radius: f32,
    pub limit: f32,
    pub amount: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Color {
    pub contrast: Vec<Contrast>,
    /// How bright the sky is in red, green and blue: that is taken off before the white balance, so that it is black. Grey pictures have none.
    #[serde(skip_serializing_if = "is_black")]
    pub sky: [f32; 3],
    /// The white balance: what red, green and blue of the pictures are multiplied by. Grey pictures have none.
    #[serde(skip_serializing_if = "is_even")]
    pub balance: [f32; 3],
    /// How strong the color is that the pictures bring along: 1 as it is, 0 grey. Grey pictures have none.
    #[serde(skip_serializing_if = "is_one")]
    pub saturation: f32,
    /// For the three colors alike, after their own.
    pub all: Tone,
    pub red: Tone,
    pub green: Tone,
    pub blue: Tone,
    /// How strong a color becomes for how strong it is, after all other curves.
    pub saturated: Tone,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pixinsight: Option<Process>,
}

fn is_one(v: &f32) -> bool {
    *v == 1.0
}

fn is_none(v: &f32) -> bool {
    *v == 0.0
}

fn is_black(v: &[f32; 3]) -> bool {
    *v == [0.0; 3]
}

fn is_even(v: &[f32; 3]) -> bool {
    *v == [1.0; 3]
}

/// A process icon of PixInsight that runs on every frame (ADR 0019).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Process {
    /// The file with the icon, which is kept beside the file with these settings.
    pub file: String,
    pub icon: String,
    /// On the sharpened grey picture, instead of the color made here. Otherwise after that color.
    pub alone: bool,
    /// What the file was called when it was chosen.
    #[serde(default)]
    pub from: String,
}

impl Process {
    /// The name under which a file is kept: from its content, given as a fingerprint.
    pub fn name(fingerprint: &str) -> String {
        format!("pixinsight-{fingerprint}.xpsm")
    }

    fn check(&self) -> Result<()> {
        let middle = self.file.strip_prefix("pixinsight-").and_then(|f| f.strip_suffix(".xpsm"));
        ensure!(middle.is_some_and(|m| !m.is_empty() && m.bytes().all(|b| b.is_ascii_hexdigit())), "\"{}\" is no file with process icons", self.file);
        ensure!(!self.icon.is_empty(), "no process icon is chosen");
        Ok(())
    }
}

impl Default for Color {
    /// Grey to H-alpha orange, with a little local contrast.
    fn default() -> Color {
        let curve = |p: &[(f32, f32)]| Tone::through(p, Joined::Akima);
        Color {
            contrast: vec![Contrast { radius: 40.0, limit: 1.5, amount: 0.2 }, Contrast { radius: 75.0, limit: 1.5, amount: 0.2 }],
            sky: [0.0; 3],
            balance: [1.0; 3],
            saturation: 1.0,
            all: Tone::default(),
            red: curve(&[(0.0, 0.0), (0.27, 0.49), (1.0, 1.0)]),
            green: curve(&[(0.0, 0.0), (1.0, 1.0)]),
            blue: curve(&[(0.0, 0.0), (0.48, 0.3), (1.0, 1.0)]),
            saturated: Tone::default(),
            pixinsight: None,
        }
    }
}

/// Either kind, as it is in a file.
#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
#[allow(clippy::large_enum_variant)] // it only lives while a file is read or written
enum Saved {
    Sharpening(Sharpening),
    // as it was spelled before the first release that had it
    #[serde(alias = "colour")]
    Color(Color),
}

/// Settings from a file, and what of it could not be taken over.
#[derive(Clone, Debug, PartialEq)]
pub struct Read<T> {
    pub settings: T,
    pub left_out: Vec<String>,
}

const MOST: usize = 12;

impl Sharpening {
    /// Refuses what would take for ever or make no picture.
    pub fn check(&self) -> Result<()> {
        ensure!((0.0..=5.0).contains(&self.denoise), "the noise reduction is not between 0 and 5");
        self.wavelets.as_ref().map_or(Ok(()), Wavelets::check)?;
        ensure!((0.0..=20.0).contains(&self.sigma), "the sigma of the deconvolution is not between 0 and 20");
        ensure!(self.iterations <= 500, "more than 500 iterations");
        ensure!(self.masks.len() <= MOST, "more than {MOST} unsharp masks");
        for m in &self.masks {
            ensure!((0.0..=100.0).contains(&m.sigma), "the sigma of an unsharp mask is not between 0 and 100");
            let a = m.adaptive.unwrap_or(Adaptive { dark: 1.0, threshold: 0.0, width: 0.0 });
            ensure!([m.amount, a.dark].iter().all(|v| (0.0..=100.0).contains(v)), "the amount of an unsharp mask is not between 0 and 100");
            ensure!([a.threshold, a.width].iter().all(|v| (0.0..=1.0).contains(v)), "the threshold and the width of an unsharp mask are 0 to 1");
        }
        if let Some(l) = self.normalize {
            ensure!([l.min, l.max].iter().all(|v| (-10.0..=10.0).contains(v)), "a brightness level is not between -1000% and 1000%");
        }
        ensure!((0.0..=100_000.0).contains(&self.dark), "the lightening of the dark parts is not between 0 and 100000");
        if let Some(o) = &self.outside {
            o.check()?;
        }
        self.tone.check("tone curve")
    }

    /// From a file of ours or of ImPPG.
    pub fn read(p: &Path) -> Result<Read<Sharpening>> {
        let text = std::fs::read_to_string(p).with_context(|| format!("cannot read {}", p.display()))?;
        Sharpening::parse(&text).with_context(|| format!("in {}", p.display()))
    }

    pub fn parse(text: &str) -> Result<Read<Sharpening>> {
        let r = if text.trim_start().starts_with('<') {
            import::imppg(text)?
        } else {
            match serde_json::from_str(text)? {
                Saved::Sharpening(settings) => Read { settings, left_out: vec![] },
                Saved::Color(_) => anyhow::bail!("these are settings for the color"),
            }
        };
        r.settings.check()?;
        Ok(r)
    }

    pub fn to_text(&self) -> String {
        serde_json::to_string_pretty(&Saved::Sharpening(self.clone())).unwrap_or_default() + "\n"
    }

    /// The picture and its brightness without noise, for everything that follows; `None` when that is not wanted.
    /// `noise` is what is known of it already.
    fn calm(&self, d: &[f32], light: &[f32], w: usize, noise: Option<(f32, f32)>) -> Option<(Vec<f32>, Vec<f32>)> {
        (self.denoise > 0.0).then(|| {
            let d = stack_denoise::denoise_as(d, light, w, self.denoise, || noise.or_else(|| stack_denoise::noise(light, w)));
            let light = grey(&d, light.len());
            (d, light)
        })
    }

    /// Everything before the wavelets and the unsharp masks.
    pub fn deconvolve(&self, d: &[f32], w: usize) -> Vec<f32> {
        let s = Deconvolution { sigma: self.sigma, iterations: self.iterations, prevent_ringing: self.prevent_ringing };
        stack_sharpen::deconvolve(&self.input(d), w, &s)
    }

    fn input<'a>(&self, d: &'a [f32]) -> std::borrow::Cow<'a, [f32]> {
        match self.normalize {
            None => d.into(),
            Some(l) => {
                let mut o = d.to_vec();
                stack_sharpen::normalize(&mut o, l.min, l.max);
                o.into()
            }
        }
    }

    /// The wavelet layers on what `deconvolve` made.
    fn layered(&self, deconvolved: &[f32], w: usize) -> Vec<f32> {
        self.wavelets.as_ref().map_or_else(|| deconvolved.to_vec(), |l| l.apply(deconvolved, w))
    }

    /// The unsharp masks on what was made of `d` before.
    pub fn mask(&self, deconvolved: &[f32], d: &[f32], w: usize) -> Vec<f32> {
        let mut o = deconvolved.to_vec();
        let masks: Vec<UnsharpMask> = self.masks.iter().map(Mask::mask).collect();
        stack_sharpen::unsharp(&mut o, &self.input(d), w, &masks);
        if self.dark > 0.0 {
            let (k, most) = (self.dark, self.dark.asinh());
            o.par_iter_mut().for_each(|v| *v = (*v * k).asinh() / most);
        }
        o
    }

    /// `d` has `w x h` values, or the same for red, green and blue one after the other.
    pub fn apply(&self, d: &[f32], w: usize, h: usize) -> Vec<f32> {
        self.apply_at(d, w, h, None)
    }

    /// The same when it is known where the Sun's disc is: then what is outside gets its own adjustments, if there are any.
    pub fn apply_at(&self, d: &[f32], w: usize, h: usize, disc: Option<Round>) -> Vec<f32> {
        let light = grey(d, w * h);
        if let Some((d, light)) = self.calm(d, &light, w, None) {
            return self.apply_to(&d, &light, w, disc);
        }
        self.apply_to(d, &light, w, disc)
    }

    fn apply_to(&self, d: &[f32], light: &[f32], w: usize, disc: Option<Round>) -> Vec<f32> {
        let mut o = self.mask(&self.layered(&self.deconvolve(light, w), w), light, w);
        tone_curves::apply(&mut o, &self.tone.curve());
        if let Some((s, at)) = self.outside.as_ref().zip(disc) {
            s.place(&mut o, &s.sharpen(light, w), w, at);
        }
        relit(d, light, o)
    }
}

impl Color {
    /// The orange that version 0.1 gave to pictures without a process of PixInsight: medians measured on a finished H-alpha session.
    pub fn of_version_0_1() -> Color {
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
        let [red, green, blue] = [0, 1, 2].map(|c| Tone::through(&RAMP.map(|(x, rgb)| (x, rgb[c] / 255.0)), Joined::Straight));
        Color { contrast: vec![], red, green, blue, ..Color::natural() }
    }

    /// The colors as the pictures have them.
    pub fn natural() -> Color {
        let same = Tone::default;
        Color {
            contrast: vec![],
            sky: [0.0; 3],
            balance: [1.0; 3],
            saturation: 1.0,
            all: same(),
            red: same(),
            green: same(),
            blue: same(),
            saturated: same(),
            pixinsight: None,
        }
    }

    pub fn check(&self) -> Result<()> {
        ensure!(self.balance.iter().all(|v| (0.05..=20.0).contains(v)), "the white balance is not between 0.05 and 20");
        ensure!(self.sky.iter().all(|v| (0.0..=0.9).contains(v)), "the brightness of the sky is not between 0 and 0.9");
        ensure!((0.0..=5.0).contains(&self.saturation), "the saturation is not between 0 and 5");
        ensure!(self.contrast.len() <= MOST, "more than {MOST} local contrasts");
        for c in &self.contrast {
            ensure!((1.0..=500.0).contains(&c.radius), "the radius of a local contrast is not between 1 and 500");
            ensure!((1.0..=64.0).contains(&c.limit), "the limit of a local contrast is not between 1 and 64");
            ensure!((0.0..=1.0).contains(&c.amount), "the amount of a local contrast is not between 0 and 1");
        }
        self.pixinsight.as_ref().map_or(Ok(()), Process::check)?;
        [
            (&self.all, "curve"),
            (&self.red, "red curve"),
            (&self.green, "green curve"),
            (&self.blue, "blue curve"),
            (&self.saturated, "saturation curve"),
        ]
        .into_iter()
        .try_for_each(|(t, name)| t.check(name))
    }

    /// From a file of ours, or the process icon of PixInsight with this name.
    pub fn read(p: &Path, icon: Option<&str>) -> Result<Read<Color>> {
        let text = std::fs::read_to_string(p).with_context(|| format!("cannot read {}", p.display()))?;
        Color::parse(&text, icon).with_context(|| format!("in {}", p.display()))
    }

    pub fn parse(text: &str, icon: Option<&str>) -> Result<Read<Color>> {
        let r = if text.trim_start().starts_with('<') {
            import::pixinsight(text, icon)?
        } else {
            match serde_json::from_str(text)? {
                Saved::Color(settings) => Read { settings, left_out: vec![] },
                Saved::Sharpening(_) => anyhow::bail!("these are settings for the sharpening"),
            }
        };
        r.settings.check()?;
        Ok(r)
    }

    pub fn to_text(&self) -> String {
        serde_json::to_string_pretty(&Saved::Color(self.clone())).unwrap_or_default() + "\n"
    }

    pub fn local(&self, d: &[f32], w: usize) -> Vec<f32> {
        self.contrast
            .iter()
            .fold(d.to_vec(), |d, c| tone_curves::local_contrast(&d, w, &LocalContrast { radius: c.radius, limit: c.limit, amount: c.amount }))
    }

    /// Red, green and blue bytes. `light` is the brightness that `local` made, `from` that of `d` before it.
    fn color(&self, d: &[f32], from: &[f32], light: &[f32]) -> Vec<u8> {
        if !self.saturated.curve().is_neutral() {
            return self.deep(d, from, light).iter().map(|v| ((*v as u32 + 128) / 257) as u8).collect();
        }
        let c = [&self.red, &self.green, &self.blue].map(Tone::curve);
        let c = [&c[0], &c[1], &c[2]];
        if d.len() != 3 * from.len() {
            return tone_curves::color(light, c, &self.all.curve());
        }
        tone_curves::recolor(&self.tinted(relit(d, from, light.to_vec())), c, &self.all.curve())
    }

    /// The same with 16 bits.
    fn deep(&self, d: &[f32], from: &[f32], light: &[f32]) -> Vec<u16> {
        let c = [&self.red, &self.green, &self.blue].map(Tone::curve);
        let c = [&c[0], &c[1], &c[2]];
        let mut o = if d.len() != 3 * from.len() {
            tone_curves::color16(light, c, &self.all.curve())
        } else {
            tone_curves::recolor16(&self.tinted(relit(d, from, light.to_vec())), c, &self.all.curve())
        };
        let s = self.saturated.curve();
        if !s.is_neutral() {
            const LEVELS: usize = 4096;
            // how much farther the weaker colors are from the strongest one, which stays
            let more: Vec<f32> = (0..=LEVELS).map(|i| i.max(1) as f32 / LEVELS as f32).map(|v| s.at(v) / v).collect();
            o.par_chunks_mut(3 << 14).for_each(|part| {
                for p in part.as_chunks_mut::<3>().0 {
                    let (top, low) = (p[0].max(p[1]).max(p[2]) as f32, p[0].min(p[1]).min(p[2]) as f32);
                    if top > low {
                        let k = more[((top - low) / top * LEVELS as f32).round() as usize];
                        *p = p.map(|v| (top - (top - v as f32) * k).round().clamp(0.0, 65535.0) as u16);
                    }
                }
            });
        }
        o
    }

    /// The sky, the white balance, and then how far the three planes are from their brightness.
    fn tinted(&self, mut d: Vec<f32>) -> Vec<f32> {
        let n = d.len() / 3;
        if !is_even(&self.balance) || !is_black(&self.sky) {
            d.par_iter_mut().enumerate().for_each(|(i, v)| *v = (*v - self.sky[i / n]).max(0.0) * self.balance[i / n]);
        }
        if self.saturation != 1.0 {
            let light = grey(&d, n);
            d.par_iter_mut().enumerate().for_each(|(i, v)| *v = light[i % n] + (*v - light[i % n]) * self.saturation);
        }
        d
    }

    /// `d` has `w x h` values, or the same for red, green and blue one after the other.
    pub fn apply(&self, d: &[f32], w: usize, h: usize) -> Vec<u8> {
        let light = grey(d, w * h);
        self.color(d, &light, &self.local(&light, w))
    }

    /// What PixInsight gets of a sharpened picture, with 16 bits: the picture itself, or our color. In color, three values for each pixel.
    pub fn for_pixinsight(&self, d: &[f32], w: usize, h: usize, alone: bool) -> Vec<u16> {
        let (n, same) = (w * h, Curve::default());
        if alone && d.len() == 3 * n {
            return tone_curves::recolor16(d, [&same; 3], &same);
        }
        if alone {
            return d.iter().map(|v| (v.clamp(0.0, 1.0) * 65535.0).round() as u16).collect();
        }
        let from = grey(d, n);
        self.deep(d, &from, &self.local(&from, w))
    }
}

/// Which adjustments a file has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Sharpening,
    Color,
}

/// What kind of settings a text is, of ours or of another program.
pub fn kind(text: &str) -> Option<Kind> {
    if text.trim_start().starts_with('<') {
        return import::kind(text);
    }
    match serde_json::from_str(text).ok()? {
        Saved::Sharpening(_) => Some(Kind::Sharpening),
        Saved::Color(_) => Some(Kind::Color),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_come_back_from_their_file_as_they_were() {
        let mut s = Sharpening { normalize: Some(Levels { min: 0.0, max: 1.2 }), ..Sharpening::default() };
        s.masks.push(Mask { sigma: 0.8, amount: 2.0, adaptive: Some(Adaptive { dark: 0.5, threshold: 0.1, width: 0.05 }) });
        s.tone.gamma = Some(2.2);
        s.denoise = 0.8;
        s.wavelets = Some(Wavelets { layers: vec![Layer { amount: 2.0, noise: 1.0 }; 6], keep_edge: true });
        assert_eq!(Sharpening::parse(&s.to_text()).unwrap().settings, s);
        // files from before there were these stay as they are
        assert!(!Sharpening::default().to_text().contains("wavelets") && !Sharpening::default().to_text().contains("denoise"));
        let c = Color::default();
        assert_eq!(Color::parse(&c.to_text(), None).unwrap().settings, c);
        assert_eq!(Color::parse(&c.to_text().replace("color", "colour"), None).unwrap().settings, c);
        assert_eq!((kind(&s.to_text()), kind(&c.to_text()), kind("{}"), kind("x")), (Some(Kind::Sharpening), Some(Kind::Color), None, None));
        assert!(Sharpening::parse(&c.to_text()).is_err() && Color::parse(&s.to_text(), None).is_err());
    }

    #[test]
    fn color_is_kept_when_the_brightness_changes() {
        let (w, h) = (40, 30);
        let light: Vec<f32> = (0..w * h).map(|i| 0.4 + 0.2 * ((i % w) as f32 * 0.5).sin()).collect();
        let d: Vec<f32> = [1.2, 1.0, 0.8].iter().flat_map(|k| light.iter().map(move |v| v * k)).collect();
        let s = Sharpening { tone: Tone::default(), ..Sharpening::default() };
        let (o, alone) = (s.apply(&d, w, h), s.apply(&light, w, h));
        for i in 0..w * h {
            assert!((grey(&o, w * h)[i] - alone[i]).abs() < 1e-4);
            assert!((o[i] / o[2 * w * h + i] - 1.5).abs() < 0.1, "{i}");
        }
        let natural = Color::natural();
        let rgb = natural.apply(&o, w, h);
        assert!((0..w * h).all(|i| (rgb[3 * i + 2] as f32 - o[2 * w * h + i] * 255.0).abs() < 1.0));
        let warm = Color { balance: [1.25, 1.0, 0.5], ..natural.clone() }.apply(&o, w, h);
        assert!((0..3 * w * h).all(|i| ((rgb[i] as f32 * [1.25, 1.0, 0.5][i % 3]).min(255.0) - warm[i] as f32).abs() < 1.5));
        // twice as strong up to a half
        let strong = Color { saturated: Tone::through(&[(0.0, 0.0), (0.5, 1.0), (1.0, 1.0)], Joined::Straight), ..natural.clone() }.apply(&o, w, h);
        let sat = |p: &[u8]| 1.0 - *p.iter().min().unwrap() as f32 / *p.iter().max().unwrap() as f32;
        assert!(strong.chunks(3).zip(rgb.chunks(3)).all(|(a, b)| a[0] == b[0] && (sat(a) - 2.0 * sat(b)).abs() < 0.03));
        let black = Color { sky: [0.1, 0.0, 0.05], ..natural.clone() }.apply(&o, w, h);
        assert!((0..3 * w * h).all(|i| (rgb[i] as f32 - [25.5, 0.0, 12.75][i % 3] - black[i] as f32).abs() < 1.5));
        let none = Color { saturation: 0.0, ..natural.clone() }.apply(&o, w, h);
        assert!(none.chunks(3).all(|p| p[0] == p[1] && p[1] == p[2]));
        let deep = natural.for_pixinsight(&o, w, h, false);
        assert!(deep.iter().zip(&rgb).all(|(a, b)| (*a as f32 / 257.0 - *b as f32).abs() < 1.0));
        assert_eq!(deep, natural.for_pixinsight(&o, w, h, true));
        assert!(!natural.to_text().contains("saturation") && !natural.to_text().contains("balance") && !natural.to_text().contains("sky"));
    }

    #[test]
    fn impossible_settings_are_refused() {
        for change in [
            |s: &mut Sharpening| s.sigma = f32::NAN,
            |s: &mut Sharpening| s.iterations = 100_000,
            |s: &mut Sharpening| s.denoise = 50.0,
            |s: &mut Sharpening| s.wavelets = Some(Wavelets { layers: vec![Layer { amount: -1.0, noise: 0.0 }], keep_edge: true }),
            |s: &mut Sharpening| s.wavelets = Some(Wavelets { layers: vec![Layer { amount: 1.0, noise: 0.0 }; 9], keep_edge: true }),
            |s: &mut Sharpening| s.masks[0].sigma = -1.0,
            |s: &mut Sharpening| s.tone.points.clear(),
            |s: &mut Sharpening| s.tone.points[0].1 = 1.5,
        ] {
            let mut s = Sharpening::default();
            change(&mut s);
            assert!(s.check().is_err(), "{s:?}");
        }
        assert!(Sharpening::default().check().is_ok() && Color::default().check().is_ok());
        let with = |file: &str| {
            let p = Process { file: file.into(), icon: "a".into(), alone: true, from: String::new() };
            Color { pixinsight: Some(p), ..Color::default() }.check()
        };
        assert!(with(&Process::name("00ff")).is_ok());
        assert!(["../pixinsight-00.xpsm", "pixinsight-/../a.xpsm", "pixinsight-.xpsm", "/etc/hosts"].iter().all(|f| with(f).is_err()));
    }
}
