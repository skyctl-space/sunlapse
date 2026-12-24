//! One picture to try adjustments on. What an adjustment does not change is not calculated again, so that a curve follows the hand.

use crate::{Color, Contrast, Levels, Mask, Sharpening, Tone};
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

    /// Makes the step again if its settings, or what it is made from, changed. Tells whether it did.
    fn update(&mut self, of: K, before: bool, make: impl FnOnce() -> Vec<f32>) -> bool {
        let new = before || self.of.as_ref() != Some(&of);
        if new {
            (self.of, self.d) = (Some(of), make());
        }
        new
    }
}

pub struct Bench {
    w: usize,
    /// One plane or three, and their brightness.
    input: Vec<f32>,
    light: Vec<f32>,
    deconvolved: Step<(Option<Levels>, f32, u32, bool)>,
    masked: Step<Vec<Mask>>,
    toned: Step<Tone>,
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
        Bench { w, input, light, deconvolved: Step::new(), masked: Step::new(), toned: Step::new(), local: Step::new() }
    }

    /// The sharpened picture, before its color is changed.
    pub fn sharpened(&mut self, s: &Sharpening) -> Shot {
        self.sharpen(s);
        Shot {
            w: self.w,
            rgb: Color::natural().color(&self.input, &self.light, &self.toned.d),
            before_tone: histogram(&self.masked.d, BINS),
            before_color: vec![],
        }
    }

    pub fn shot(&mut self, s: &Sharpening, c: &Color) -> Shot {
        let (w, new) = (self.w, self.sharpen(s));
        self.local.update(c.contrast.clone(), new, || c.local(&self.toned.d, w));
        Shot {
            w,
            rgb: c.color(&self.input, &self.light, &self.local.d),
            before_tone: histogram(&self.masked.d, BINS),
            before_color: histogram(&self.local.d, BINS),
        }
    }

    fn sharpen(&mut self, s: &Sharpening) -> bool {
        let (w, input) = (self.w, &self.light);
        let new = self.deconvolved.update((s.normalize, s.sigma, s.iterations, s.prevent_ringing), false, || s.deconvolve(input, w));
        let new = self.masked.update(s.masks.clone(), new, || s.mask(&self.deconvolved.d, input, w));
        let new = self.toned.update(s.tone.clone(), new, || {
            let mut d = self.masked.d.clone();
            tone_curves::apply(&mut d, &s.tone.curve());
            d
        });
        // the next color has to start from this
        if new {
            self.local.of = None;
        }
        new
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Joined, Sharpening};

    #[test]
    fn a_change_gives_the_same_picture_as_starting_over() {
        let one: Vec<f32> = (0..60 * 50).map(|i| 0.4 + 0.3 * ((i % 60) as f32 * 0.4).sin() * ((i / 60) as f32 * 0.3).cos()).collect();
        let three = [0.9, 1.0, 1.1].iter().flat_map(|k| one.iter().map(move |v| v * k)).collect();
        [one.clone(), three].into_iter().for_each(changes);
    }

    fn changes(input: Vec<f32>) {
        let mut b = Bench::new(60, 50, input.clone());
        let (mut s, mut c) = (Sharpening::default(), Color::default());
        let mut last = vec![];
        for n in 0..6 {
            match n {
                1 => c.red = Tone::through(&[(0.0, 0.2), (1.0, 1.0)], Joined::Straight),
                2 => s.tone.points[2].1 = 0.3,
                3 => c.contrast[0].amount = 0.9,
                4 => s.masks[0].amount = 2.0,
                5 => s.iterations = 5,
                _ => {}
            }
            let shot = b.shot(&s, &c);
            let again = c.apply(&s.apply(&input, 60, 50), 60, 50);
            assert!(shot.rgb.iter().zip(&again).all(|(a, b)| a.abs_diff(*b) <= (input.len() > 3000) as u8), "{n}");
            assert_ne!(shot.rgb, last, "{n}");
            assert_eq!(b.sharpened(&s).rgb.len(), shot.rgb.len());
            assert_eq!(shot.before_tone.iter().sum::<u32>(), 3000);
            last = shot.rgb;
        }
    }
}
