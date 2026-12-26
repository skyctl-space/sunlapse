//! One picture to try adjustments on. What an adjustment does not change is not calculated again, so that a curve follows the hand.

use crate::{Color, Contrast, Levels, Mask, Outside, Round, Sharpening, Shown, Tone, Wavelets};
use std::cell::OnceCell;
use tone_curves::histogram;

/// Fine enough to show the darkest hundredth of the brightness on its own.
const BINS: usize = 1 << 14;

/// The result of a step, and the settings it was made with.
struct Step<K> {
    of: Option<K>,
    d: Vec<f32>,
}

impl<K: PartialEq> Step<K> {
    fn new() -> Step<K> {
        Step { of: None, d: vec![] }
    }

    /// Makes the step again if its settings changed, or if what it is made from did (see `outdate`). Tells whether it did.
    fn update(&mut self, of: K, make: impl FnOnce() -> Vec<f32>) -> bool {
        let new = self.of.as_ref() != Some(&of);
        if new {
            (self.of, self.d) = (Some(of), make());
        }
        new
    }

    /// What it is made from is another one now. This is noted at once, so the work can stop between two steps and go on later.
    fn outdate(&mut self) {
        self.of = None;
    }
}

pub struct Bench {
    w: usize,
    /// One plane or three, and their brightness.
    input: Vec<f32>,
    light: Vec<f32>,
    /// Where the Sun's disc is, when that is known.
    disc: Option<Round>,
    /// Of a part: the light around the disc in the whole picture, which the part alone would tell wrong.
    glow: Option<Vec<f32>>,
    /// How strong the noise is, once that was asked for; of a part, what it is in the whole picture.
    noise: OnceCell<Option<(f32, f32)>>,
    /// The input without its noise, and the brightness of that; empty when the noise stays.
    calm: Step<f32>,
    calm_light: Vec<f32>,
    deconvolved: Step<(Option<Levels>, f32, u32, bool)>,
    layered: Step<Option<Wavelets>>,
    masked: Step<(Vec<Mask>, f32)>,
    /// What is outside the disc, before its brightness is changed.
    outside: Step<(f32, u32, Mask)>,
    toned: Step<(Tone, Option<Outside>)>,
    local: Step<Vec<Contrast>>,
}

/// A picture with its adjustments.
pub struct Shot {
    pub w: usize,
    pub rgb: Vec<u8>,
    /// What the tone curve gets, and what the color curves get.
    pub before_tone: Vec<u32>,
    pub before_color: Vec<u32>,
}

impl Bench {
    /// Rows from the top, values 0 to 1, in one plane or in three.
    pub fn new(w: usize, h: usize, input: Vec<f32>) -> Bench {
        let light = crate::grey(&input, w * h);
        Bench {
            w,
            input,
            light,
            disc: None,
            glow: None,
            noise: OnceCell::new(),
            calm: Step::new(),
            calm_light: vec![],
            deconvolved: Step::new(),
            layered: Step::new(),
            masked: Step::new(),
            outside: Step::new(),
            toned: Step::new(),
            local: Step::new(),
        }
    }

    /// With the Sun's disc at this place.
    pub fn with_disc(self, disc: Option<Round>) -> Bench {
        Bench { disc, ..self }
    }

    pub fn size(&self) -> (usize, usize) {
        (self.w, self.light.len() / self.w.max(1))
    }

    /// A part of the picture to try adjustments on: left, top, width, height. Near its edge it differs from the whole picture, so it should be
    /// larger than what is looked at. Only wavelets measure the noise in the part alone.
    pub fn part(&self, [x, y, w, h]: [usize; 4]) -> Bench {
        let (wide, high) = self.size();
        let rows = |p: usize| (y..y + h).map(move |r| p * wide * high + r * wide + x);
        let input = (0..self.input.len() / (wide * high)).flat_map(rows).flat_map(|i| self.input[i..i + w].iter().copied()).collect();
        // as it was sharpened last, or not at all: that changes the glow little
        let from = if self.outside.d.is_empty() { &self.light } else { &self.outside.d };
        let glow = self.disc.map(|at| crate::outside::glow(from, wide, at));
        let disc = self.disc.map(|at| Round { x: at.x - x as f64, y: at.y - y as f64, ..at });
        let noise = OnceCell::from(self.noise());
        Bench { disc, glow, noise, ..Bench::new(w, h, input) }
    }

    fn noise(&self) -> Option<(f32, f32)> {
        *self.noise.get_or_init(|| stack_denoise::noise(&self.light, self.w))
    }

    /// What everything after the noise reduction starts from, and its brightness.
    fn start(&self) -> (&[f32], &[f32]) {
        if self.calm.d.is_empty() {
            (&self.input, &self.light)
        } else {
            (&self.calm.d, &self.calm_light)
        }
    }

    /// The sharpened picture, before its color is changed.
    pub fn sharpened(&mut self, s: &Sharpening) -> Shot {
        self.make(s, None, &|| true).expect("nothing stops it")
    }

    pub fn shot(&mut self, s: &Sharpening, c: &Color) -> Shot {
        self.make(s, Some(c), &|| true).expect("nothing stops it")
    }

    /// One of these, without a color the first. It is given up between two steps when `go_on` says no; what was done until then is kept.
    pub fn make(&mut self, s: &Sharpening, c: Option<&Color>, go_on: &dyn Fn() -> bool) -> Option<Shot> {
        self.sharpen(s, go_on)?;
        let w = self.w;
        if let Some(c) = c {
            self.local.update(c.contrast.clone(), || c.local(&self.toned.d, w));
            go_on().then_some(())?;
        }
        let (input, light) = self.start();
        let before_tone = histogram(&self.masked.d, BINS);
        Some(match c {
            Some(c) => Shot { w, rgb: c.color(input, light, &self.local.d), before_tone, before_color: histogram(&self.local.d, BINS) },
            None => Shot { w, rgb: Color::natural().color(input, light, &self.toned.d), before_tone, before_color: vec![] },
        })
    }

    /// Leaves only the disc or only its surroundings of a picture, when it is known where the disc is.
    pub fn cover(&self, shot: &mut Shot, shown: Shown) {
        if let Some(at) = self.disc {
            shown.cover(&mut shot.rgb, self.w, at);
        }
    }

    fn sharpen(&mut self, s: &Sharpening, go_on: &dyn Fn() -> bool) -> Option<()> {
        let w = self.w;
        let mut light = None;
        let noise = if s.denoise > 0.0 { self.noise() } else { None };
        if self.calm.update(s.denoise, || {
            let (d, l) = s.calm(&self.input, &self.light, w, noise).unwrap_or_default();
            light = Some(l);
            d
        }) {
            self.calm_light = light.unwrap_or_default();
            self.deconvolved.outdate();
            self.masked.outdate();
            self.outside.outdate();
        }
        go_on().then_some(())?;
        let input = if self.calm.d.is_empty() { &self.light } else { &self.calm_light };
        if self.deconvolved.update((s.normalize, s.sigma, s.iterations, s.prevent_ringing), || s.deconvolve(input, w)) {
            self.layered.outdate();
        }
        go_on().then_some(())?;
        if self.layered.update(s.wavelets.clone(), || s.layered(&self.deconvolved.d, w)) {
            self.masked.outdate();
        }
        go_on().then_some(())?;
        if self.masked.update((s.masks.clone(), s.dark), || s.mask(&self.layered.d, input, w)) {
            self.toned.outdate();
        }
        go_on().then_some(())?;
        let outside = s.outside.zip(self.disc);
        if let Some((o, _)) = outside {
            if self.outside.update((o.sigma, o.iterations, o.mask), || o.sharpen(input, w)) {
                self.toned.outdate();
            }
            go_on().then_some(())?;
        }
        let toned = self.toned.update((s.tone.clone(), s.outside), || {
            let mut d = self.masked.d.clone();
            tone_curves::apply(&mut d, &s.tone.curve());
            if let Some((o, at)) = outside {
                match &self.glow {
                    Some(g) => o.place_in(&mut d, g, &self.outside.d, w, at),
                    None => o.place(&mut d, &self.outside.d, w, at),
                }
            }
            d
        });
        if toned {
            self.local.outdate();
        }
        go_on().then_some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Joined, Layer, Sharpening};

    #[test]
    fn a_change_gives_the_same_picture_as_starting_over() {
        let one: Vec<f32> = (0..60 * 50).map(|i| 0.4 + 0.3 * ((i % 60) as f32 * 0.4).sin() * ((i / 60) as f32 * 0.3).cos()).collect();
        let three = [0.9, 1.0, 1.1].iter().flat_map(|k| one.iter().map(move |v| v * k)).collect();
        [one.clone(), three].into_iter().for_each(changes);
    }

    #[test]
    fn a_part_looks_as_it_does_in_the_whole_picture() {
        let (w, h, at) = (400, 300, Round { x: 200.0, y: 420.0, r: 300.0 });
        let far = |i: usize| ((i % w) as f64 - at.x).hypot((i / w) as f64 - at.y) - at.r;
        let detail = |i: usize| 0.1 * ((i % w) as f32 * 0.5).sin() * ((i / w) as f32 * 0.4).cos();
        let input: Vec<f32> = (0..w * h).map(|i| if far(i) < 0.0 { 0.6 + detail(i) } else { 0.02 * (-far(i) / 40.0).exp() as f32 }).collect();
        for denoise in [0.0, 1.0] {
            let (s, c) = (Sharpening { denoise, outside: Some(Outside::default()), ..Sharpening::default() }, Color::default());
            let mut whole = Bench::new(w, h, input.clone()).with_disc(Some(at));
            let all = whole.shot(&s, &c).rgb;
            let [x, y, pw, ph] = [60, 20, 260, 240];
            let mut part = whole.part([x, y, pw, ph]);
            assert_eq!(part.size(), (pw, ph));
            let of = part.shot(&s, &c).rgb;
            for (r, q) in (64..ph - 64).flat_map(|r| (64 * 3..(pw - 64) * 3).map(move |q| (r, q))) {
                let (a, b) = (of[r * pw * 3 + q], all[((r + y) * w + x) * 3 + q]);
                assert!(a.abs_diff(b) <= 3, "{r} {q}: {a} instead of {b}");
            }
        }
    }

    #[test]
    fn work_that_was_given_up_goes_on_later() {
        let input: Vec<f32> = (0..60 * 50).map(|i| 0.4 + 0.3 * ((i % 60) as f32 * 0.4).sin() * ((i / 60) as f32 * 0.3).cos()).collect();
        let at = Some(Round { x: 30.0, y: 60.0, r: 40.0 });
        let fresh = |s: &Sharpening, c: &Color| Bench::new(60, 50, input.clone()).with_disc(at).shot(s, c).rgb;
        let (c, a) = (Color::default(), Sharpening { outside: Some(Outside::default()), ..Sharpening::default() });
        let b = Sharpening {
            denoise: 1.0,
            wavelets: Some(Wavelets { layers: vec![Layer { amount: 2.0, noise: 0.5 }; 3], keep_edge: true }),
            ..a.clone()
        };
        for steps in 0..7 {
            let mut bench = Bench::new(60, 50, input.clone()).with_disc(at);
            bench.shot(&a, &c);
            let left = std::cell::Cell::new(steps);
            assert!(bench.make(&b, Some(&c), &|| left.replace(left.get() - 1) > 0).is_none(), "{steps}");
            // neither the one that was given up nor the one before it gets anything old
            let of = if steps % 2 == 0 { &a } else { &b };
            assert_eq!(bench.shot(of, &c).rgb, fresh(of, &c), "{steps}");
            assert_eq!(bench.shot(&b, &c).rgb, fresh(&b, &c), "{steps}");
        }
    }

    #[test]
    fn the_outside_follows_what_changed_while_it_was_off() {
        let input: Vec<f32> = (0..60 * 50).map(|i| 0.4 + 0.3 * ((i % 60) as f32 * 0.4).sin() * ((i / 60) as f32 * 0.3).cos()).collect();
        let bench = || Bench::new(60, 50, input.clone()).with_disc(Some(Round { x: 30.0, y: 60.0, r: 40.0 }));
        let (c, on) = (Color::default(), Sharpening { outside: Some(Outside::default()), ..Sharpening::default() });
        let last = Sharpening { denoise: 2.0, ..on.clone() };
        let mut b = bench();
        for s in [&on, &Sharpening { outside: None, ..last.clone() }] {
            b.shot(s, &c);
        }
        assert_eq!(b.shot(&last, &c).rgb, bench().shot(&last, &c).rgb);
    }

    fn changes(input: Vec<f32>) {
        let at = Some(Round { x: 30.0, y: 60.0, r: 40.0 });
        let mut b = Bench::new(60, 50, input.clone()).with_disc(at);
        let (mut s, mut c) = (Sharpening::default(), Color::default());
        let mut last = vec![];
        for n in 0..14 {
            match n {
                1 => c.red = Tone::through(&[(0.0, 0.2), (1.0, 1.0)], Joined::Straight),
                2 => s.tone.points[2].1 = 0.3,
                3 => c.contrast[0].amount = 0.9,
                4 => s.masks[0].amount = 2.0,
                5 => s.iterations = 5,
                6 => s.outside = Some(Outside::default()),
                7 => s.outside.as_mut().unwrap().light = 1.0,
                8 => s.outside.as_mut().unwrap().sigma = 0.8,
                9 => s.dark = 3.0,
                10 => s.wavelets = Some(Wavelets { layers: vec![Layer { amount: 2.0, noise: 0.5 }; 3], keep_edge: true }),
                11 => s.wavelets.as_mut().unwrap().layers[1].amount = 4.0,
                12 => s.denoise = 1.0,
                13 => s.denoise = 0.0,
                _ => {}
            }
            let shot = b.shot(&s, &c);
            let again = c.apply(&s.apply_at(&input, 60, 50, at), 60, 50);
            assert!(shot.rgb.iter().zip(&again).all(|(a, b)| a.abs_diff(*b) <= (input.len() > 3000) as u8), "{n}");
            let mut part = |shown| {
                let mut one = b.shot(&s, &c);
                b.cover(&mut one, shown);
                one.rgb
            };
            let (disc, outside) = (part(Shown::Disc), part(Shown::Outside));
            assert!(shot.rgb.iter().zip(disc.iter().zip(&outside)).all(|(v, (d, o))| *v == d + o && (*d == 0 || *o == 0)));
            assert_eq!(part(Shown::Both), shot.rgb);
            assert_ne!(shot.rgb, last, "{n}");
            assert_eq!(b.sharpened(&s).rgb.len(), shot.rgb.len());
            assert_eq!(shot.before_tone.iter().sum::<u32>(), 3000);
            last = shot.rgb;
        }
    }
}
