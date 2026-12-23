//! The adjustments that turn an aligned stack into a frame of the video: sharpening (deconvolution, unsharp masks, tone curve) and color
//! (local contrast, curves). They are saved as JSON, and read from the settings files of ImPPG and PixInsight as well.

mod bench;
mod import;
pub use bench::{Bench, Shot};
pub use import::icons;

use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use stack_sharpen::{Amount, Deconvolution, UnsharpMask};
use std::path::Path;
use tone_curves::{Curve, Join, LocalContrast};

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

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sharpening {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub normalize: Option<Levels>,
    /// Of the deconvolution.
    pub sigma: f32,
    pub iterations: u32,
    pub prevent_ringing: bool,
    pub masks: Vec<Mask>,
    pub tone: Tone,
}

impl Default for Sharpening {
    /// A mild start for a disc in H-alpha, shown inverted.
    fn default() -> Sharpening {
        let tone = [(0.0, 0.0), (0.015, 0.14), (0.04, 0.54), (0.12, 0.82), (0.3, 0.82), (0.69, 0.39), (1.0, 0.11)];
        Sharpening {
            normalize: None,
            sigma: 1.7,
            iterations: 40,
            prevent_ringing: true,
            masks: vec![Mask { sigma: 1.3, amount: 1.3, adaptive: None }],
            tone: Tone::through(&tone, Joined::Smooth),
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
    /// For the three colors alike, after their own.
    pub all: Tone,
    pub red: Tone,
    pub green: Tone,
    pub blue: Tone,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pixinsight: Option<Process>,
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
            all: Tone::default(),
            red: curve(&[(0.0, 0.0), (0.27, 0.49), (1.0, 1.0)]),
            green: curve(&[(0.0, 0.0), (1.0, 1.0)]),
            blue: curve(&[(0.0, 0.0), (0.48, 0.3), (1.0, 1.0)]),
            pixinsight: None,
        }
    }
}

/// Either kind, as it is in a file.
#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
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

    /// Everything before the unsharp masks.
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

    /// The unsharp masks on what `deconvolve` made of `d`.
    pub fn mask(&self, deconvolved: &[f32], d: &[f32], w: usize) -> Vec<f32> {
        let mut o = deconvolved.to_vec();
        let masks: Vec<UnsharpMask> = self.masks.iter().map(Mask::mask).collect();
        stack_sharpen::unsharp(&mut o, &self.input(d), w, &masks);
        o
    }

    pub fn apply(&self, d: &[f32], w: usize) -> Vec<f32> {
        let mut o = self.mask(&self.deconvolve(d, w), d, w);
        tone_curves::apply(&mut o, &self.tone.curve());
        o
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
        Color { contrast: vec![], all: Tone::default(), red, green, blue, pixinsight: None }
    }

    pub fn check(&self) -> Result<()> {
        ensure!(self.contrast.len() <= MOST, "more than {MOST} local contrasts");
        for c in &self.contrast {
            ensure!((1.0..=500.0).contains(&c.radius), "the radius of a local contrast is not between 1 and 500");
            ensure!((1.0..=64.0).contains(&c.limit), "the limit of a local contrast is not between 1 and 64");
            ensure!((0.0..=1.0).contains(&c.amount), "the amount of a local contrast is not between 0 and 1");
        }
        self.pixinsight.as_ref().map_or(Ok(()), Process::check)?;
        [(&self.all, "curve"), (&self.red, "red curve"), (&self.green, "green curve"), (&self.blue, "blue curve")]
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

    /// Red, green and blue bytes of what `local` made.
    pub fn color(&self, d: &[f32]) -> Vec<u8> {
        let c = [&self.red, &self.green, &self.blue].map(Tone::curve);
        tone_curves::color(d, [&c[0], &c[1], &c[2]], &self.all.curve())
    }

    pub fn apply(&self, d: &[f32], w: usize) -> Vec<u8> {
        self.color(&self.local(d, w))
    }

    /// What PixInsight gets of a sharpened picture, with 16 bits: the grey picture itself, or three values for each pixel in our color.
    pub fn for_pixinsight(&self, d: &[f32], w: usize, alone: bool) -> Vec<u16> {
        if alone {
            return d.iter().map(|v| (v.clamp(0.0, 1.0) * 65535.0).round() as u16).collect();
        }
        let c = [&self.red, &self.green, &self.blue].map(Tone::curve);
        tone_curves::color16(&self.local(d, w), [&c[0], &c[1], &c[2]], &self.all.curve())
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
        assert_eq!(Sharpening::parse(&s.to_text()).unwrap().settings, s);
        let c = Color::default();
        assert_eq!(Color::parse(&c.to_text(), None).unwrap().settings, c);
        assert_eq!(Color::parse(&c.to_text().replace("color", "colour"), None).unwrap().settings, c);
        assert_eq!((kind(&s.to_text()), kind(&c.to_text()), kind("{}"), kind("x")), (Some(Kind::Sharpening), Some(Kind::Color), None, None));
        assert!(Sharpening::parse(&c.to_text()).is_err() && Color::parse(&s.to_text(), None).is_err());
    }

    #[test]
    fn impossible_settings_are_refused() {
        for change in [
            |s: &mut Sharpening| s.sigma = f32::NAN,
            |s: &mut Sharpening| s.iterations = 100_000,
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
