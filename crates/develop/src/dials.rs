//! Five sliders over all adjustments, for a look that is good enough in a minute (ADR 0027). They change a starting look and never replace it: in
//! their middle they give it back as it was.

use crate::{Color, Joined, Mask, Outside, Sharpening, Tone};
use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Dials {
    /// -100 to 100: from nothing sharpened to twice as much.
    pub detail: f32,
    /// 0 to 100.
    pub grain: f32,
    /// -100 to 100, of the finished picture.
    pub bright: f32,
    /// -100 to 100: what is outside the Sun's disc, from a quarter of the light to four times as much.
    pub prom: f32,
    /// 0 to 200 percent.
    pub sat: f32,
}

impl Default for Dials {
    fn default() -> Dials {
        Dials { detail: 0.0, grain: 0.0, bright: 0.0, prom: 0.0, sat: 100.0 }
    }
}

/// The strongest noise reduction that the slider reaches.
const CALM: f32 = 3.0;
/// What the slider for prominences leaves of them at its lower end.
const FAINT: f32 = 0.25;

fn sharper(m: &Mask, k: f32) -> Mask {
    // one that blurs is there for another reason
    let one = |a: f32| if a > 1.0 { (1.0 + (a - 1.0) * k).min(100.0) } else { a };
    Mask { amount: one(m.amount), adaptive: m.adaptive.map(|a| crate::Adaptive { dark: one(a.dark), ..a }), ..*m }
}

/// The curve, and after it a power.
fn powered(t: &Tone, power: f32) -> Tone {
    if t.curve().is_neutral() {
        return Tone { points: vec![(0.0, 0.0), (1.0, 1.0)], join: Joined::Smooth, gamma: Some(1.0 / power) };
    }
    if let Some(g) = t.gamma.filter(|_| t.points == [(0.0, 0.0), (1.0, 1.0)]) {
        return Tone { gamma: Some((g / power).clamp(0.05, 20.0)), ..t.clone() };
    }
    // more points, because the power bends the lines between them, most of all in the dark
    let c = t.curve();
    let points = (0..=40).map(|i| (i as f32 / 40.0).powi(2)).map(|x| (x, c.at(x).max(0.0).powf(power).min(1.0))).collect();
    Tone { points, join: Joined::Smooth, gamma: None }
}

impl Dials {
    pub fn check(&self) -> Result<()> {
        ensure!([self.detail, self.bright, self.prom].iter().all(|v| (-100.0..=100.0).contains(v)), "a slider is not between -100 and 100");
        ensure!((0.0..=100.0).contains(&self.grain) && (0.0..=200.0).contains(&self.sat), "a slider is out of its range");
        Ok(())
    }

    /// `colored`: the pictures bring their own color; otherwise it comes from the curves.
    pub fn apply(&self, sharpening: &Sharpening, color: &Color, colored: bool) -> (Sharpening, Color) {
        let (mut s, mut c) = (sharpening.clone(), color.clone());
        if self.detail != 0.0 {
            let k = 1.0 + self.detail / 100.0;
            // a long deconvolution takes time and brings out noise more than anything else
            let times = |n: u32| (n as f32 * if k < 1.0 { k } else { (1.0 + k) / 2.0 }).round().min(500.0) as u32;
            let has_details = s.wavelets.as_ref().is_some_and(|w| w.layers.iter().any(|l| l.amount > 1.0)) || s.masks.iter().any(|m| m.amount > 1.0);
            s.iterations = times(s.iterations);
            s.masks.iter_mut().for_each(|m| *m = sharper(m, k));
            if let Some(w) = &mut s.wavelets {
                w.layers.iter_mut().filter(|l| l.amount > 1.0).for_each(|l| l.amount = (1.0 + (l.amount - 1.0) * k).min(100.0));
            }
            if let Some(o) = &mut s.outside {
                (o.iterations, o.mask) = (times(o.iterations), sharper(&o.mask, k));
            }
            if k > 1.0 && !has_details {
                s.masks.push(Mask { sigma: 1.5, amount: k, adaptive: None });
            }
        }
        if self.grain > 0.0 {
            s.denoise += (CALM - s.denoise).max(0.0) * self.grain / 100.0;
        }
        if self.prom != 0.0 {
            let by = self.prom / 100.0;
            let o = match s.outside {
                Some(o) => Outside { light: (o.light * 4f32.powf(by)).clamp(0.1, 1000.0), ..o },
                // with one exposure it begins with the picture as it is, which has no light of its own outside the disc
                None if by > 0.0 => Outside { share: by, light: 4.0 * Outside::default().light, ..Outside::default() },
                None => Outside { share: -by, light: FAINT, ..Outside::default() },
            };
            s.outside = Some(o);
        }
        if self.bright != 0.0 {
            c.all = powered(&c.all, 2f32.powf(-self.bright / 100.0));
        }
        if self.sat != 100.0 {
            let k = self.sat / 100.0;
            if colored {
                c.saturation = (c.saturation * k).min(5.0);
            } else {
                let before = c.saturated.curve();
                let points = (0..=16).map(|i| i as f32 / 16.0).map(|x| (x, (before.at(x) * k).min(1.0))).collect();
                c.saturated = Tone { points, join: Joined::Straight, gamma: None };
            }
        }
        (s, c)
    }
}

/// The same adjustments for a picture of 1/k of the size: what is smaller than its pixels is left out.
pub fn scaled(s: &Sharpening, c: &Color, k: usize) -> (Sharpening, Color) {
    let (mut s, mut c) = (s.clone(), c.clone());
    if k > 1 {
        let k = k as f32;
        s.sigma /= k;
        s.masks.iter_mut().for_each(|m| m.sigma /= k);
        if let Some(w) = &mut s.wavelets {
            let gone = (k.log2().round() as usize).min(w.layers.len());
            w.layers.drain(..gone);
        }
        if let Some(o) = &mut s.outside {
            o.sigma /= k;
            o.mask.sigma /= k;
        }
        c.contrast.iter_mut().for_each(|x| x.radius = (x.radius / k).max(1.0));
    }
    (s, c)
}

/// Colors for a grey Sun besides the usual orange.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tint {
    Red,
    Gold,
    Blue,
    Grey,
}

impl Color {
    pub fn tint(t: Tint) -> Color {
        let own = Color::default();
        let curve = |p: &[(f32, f32)]| Tone::through(p, Joined::Akima);
        let [red, green, blue]: [&[(f32, f32)]; 3] = match t {
            Tint::Red => [&[(0.0, 0.0), (0.3, 0.56), (1.0, 1.0)], &[(0.0, 0.0), (0.5, 0.2), (1.0, 0.86)], &[(0.0, 0.0), (0.5, 0.12), (1.0, 0.74)]],
            Tint::Gold => [&[(0.0, 0.0), (0.3, 0.5), (1.0, 1.0)], &[(0.0, 0.0), (0.4, 0.38), (1.0, 0.94)], &[(0.0, 0.0), (0.5, 0.12), (1.0, 0.62)]],
            Tint::Blue => [&[(0.0, 0.0), (0.5, 0.24), (1.0, 0.86)], &[(0.0, 0.0), (0.5, 0.33), (1.0, 0.92)], &[(0.0, 0.0), (0.3, 0.5), (1.0, 1.0)]],
            Tint::Grey => return Color { contrast: own.contrast, ..Color::natural() },
        };
        Color { contrast: own.contrast, red: curve(red), green: curve(green), blue: curve(blue), ..Color::natural() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Layer, Round, Wavelets};

    fn starts() -> Vec<(Sharpening, Color)> {
        let layers = [1.3, 2.4, 1.0].map(|amount| Layer { amount, noise: 1.0 }).to_vec();
        let planet = Sharpening {
            wavelets: Some(Wavelets { layers, keep_edge: true }),
            masks: vec![],
            denoise: 1.5,
            tone: Tone::default(),
            ..Sharpening::default()
        };
        let bent = Tone::through(&[(0.0, 0.0), (0.3, 0.5), (1.0, 1.0)], Joined::Akima);
        vec![
            (Sharpening::default(), Color::default()),
            (Sharpening { outside: Some(Outside::default()), ..Sharpening::default() }, Color { all: bent, ..Color::tint(Tint::Blue) }),
            (planet, Color { saturation: 1.7, ..Color::natural() }),
        ]
    }

    #[test]
    fn sliders_in_the_middle_change_nothing_and_at_their_ends_everything_is_allowed() {
        let middle = Dials::default();
        for (s, c) in starts() {
            for colored in [false, true] {
                assert_eq!(middle.apply(&s, &c, colored), (s.clone(), c.clone()));
                for end in [-100.0, 100.0] {
                    let d = Dials { detail: end, grain: 50.0 + end / 2.0, bright: end, prom: end, sat: 100.0 + end };
                    d.check().unwrap();
                    let (s, c) = d.apply(&s, &c, colored);
                    s.check().unwrap();
                    c.check().unwrap();
                }
            }
        }
        assert!(Dials { detail: 101.0, ..middle }.check().is_err());
    }

    #[test]
    fn every_slider_does_what_it_says() {
        let (w, h) = (120, 100);
        let d: Vec<f32> = (0..w * h)
            .map(|i| {
                let (x, y) = ((i % w) as f32, (i / w) as f32);
                let far = (x - 60.0).hypot(y - 130.0) - 90.0;
                let disc = 1.0 / (1.0 + (far / 1.2).exp());
                disc * (0.6 + 0.12 * (x * 0.8).sin() * (y * 0.9).cos())
                    + if far > 4.0 && far < 14.0 && (50.0..60.0).contains(&x) { 0.02 } else { 0.0 }
            })
            .collect();
        let at = Some(Round { x: 60.0, y: 130.0, r: 90.0 });
        let make = |d2: Dials| {
            let (s, c) = d2.apply(&Sharpening::default(), &Color::default(), false);
            c.apply(&s.apply_at(&d, w, h, at), w, h)
        };
        let mean = |p: &[u8]| p.iter().map(|v| *v as f64).sum::<f64>() / p.len() as f64;
        let rough = |p: &[u8]| (50 * w * 3..80 * w * 3).map(|i| (p[i] as f64 - p[i + 3] as f64).abs()).sum::<f64>();
        let colorful = |p: &[u8]| p.chunks(3).map(|c| c.iter().max().unwrap() - c.iter().min().unwrap()).map(f64::from).sum::<f64>();
        // the prominence is at 30, 55
        let prominence = |p: &[u8]| p[(33 * w + 55) * 3] as f64;
        let own = Dials::default();
        let with = |f: fn(&mut Dials, f32), v: f32| {
            let mut d = own;
            f(&mut d, v);
            make(d)
        };
        assert!(rough(&with(|d, v| d.detail = v, 80.0)) > rough(&make(own)) && rough(&make(own)) > rough(&with(|d, v| d.detail = v, -100.0)));
        assert!(mean(&with(|d, v| d.bright = v, 60.0)) > mean(&make(own)) + 5.0 && mean(&with(|d, v| d.bright = v, -60.0)) < mean(&make(own)) - 5.0);
        let steps = [-100.0, -50.0, -10.0, -1.0, 0.0, 1.0, 10.0, 50.0, 100.0].map(|v| prominence(&with(|d, v| d.prom = v, v)));
        assert!(steps.windows(2).all(|v| v[0] <= v[1]) && steps[8] > steps[0] + 20.0 && (steps[5] - steps[3]).abs() < 8.0, "{steps:?}");
        assert!(colorful(&with(|d, v| d.sat = v, 160.0)) > colorful(&make(own)) && colorful(&with(|d, v| d.sat = v, 0.0)) == 0.0);
    }

    /// The window counts on this when one of these settings is changed by itself (`WORKS` in `adjust.js`).
    #[test]
    fn every_slider_changes_only_its_own_settings() {
        let works = |d: Dials, paths: &[&str]| {
            for (s, c) in starts() {
                for colored in [false, true] {
                    let (s2, c2) = d.apply(&s, &c, colored);
                    let json = |s: &Sharpening, c: &Color| serde_json::json!({ "sharpening": s, "color": c });
                    let (mut a, mut b) = (json(&s, &c), json(&s2, &c2));
                    // an outside that only the slider made counts as a whole
                    let paths: Vec<&str> = if s.outside.is_none() && s2.outside.is_some() { vec!["/sharpening/outside"] } else { paths.to_vec() };
                    for v in [&mut a, &mut b] {
                        for (of, what) in paths.iter().filter_map(|p| p.rsplit_once('/')) {
                            v.pointer_mut(of).and_then(|o| o.as_object_mut()?.remove(what));
                        }
                    }
                    assert_eq!(a, b, "{d:?}");
                }
            }
        };
        let own = Dials::default();
        for end in [-70.0, 70.0] {
            let detail =
                ["/sharpening/iterations", "/sharpening/masks", "/sharpening/wavelets", "/sharpening/outside/iterations", "/sharpening/outside/mask"];
            works(Dials { detail: end, ..own }, &detail);
            works(Dials { bright: end, ..own }, &["/color/all"]);
            works(Dials { prom: end, ..own }, &["/sharpening/outside/light"]);
            works(Dials { sat: 100.0 + end, ..own }, &["/color/saturation", "/color/saturated"]);
        }
        works(Dials { grain: 40.0, ..own }, &["/sharpening/denoise"]);
    }

    #[test]
    fn a_curve_with_a_power_is_the_curve_and_then_the_power() {
        for t in [Tone::default(), Tone { gamma: Some(1.7), ..Tone::default() }, Tone::through(&[(0.0, 0.1), (0.4, 0.7), (1.0, 0.9)], Joined::Akima)]
        {
            let (a, b) = (t.curve(), powered(&t, 0.6).curve());
            for x in [0.05f32, 0.3, 0.55, 0.9] {
                assert!((a.at(x).powf(0.6) - b.at(x)).abs() < 0.01, "{t:?} at {x}: {} {}", a.at(x).powf(0.6), b.at(x));
            }
        }
    }
}
