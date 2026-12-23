//! One picture to try adjustments on. What an adjustment does not change is not calculated again, so that a curve follows the hand.

use crate::{Colour, Contrast, Levels, Mask, Sharpening, Tone};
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
    input: Vec<f32>,
    deconvolved: Step<(Option<Levels>, f32, u32, bool)>,
    masked: Step<Vec<Mask>>,
    toned: Step<Tone>,
    local: Step<Vec<Contrast>>,
}

/// A picture with its adjustments.
pub struct Shot {
    pub w: usize,
    pub rgb: Vec<u8>,
    /// What the tone curve gets, and what the colour curves get.
    pub before_tone: Vec<u32>,
    pub before_colour: Vec<u32>,
}

impl Bench {
    /// Rows from the top, values 0 to 1.
    pub fn new(w: usize, input: Vec<f32>) -> Bench {
        Bench { w, input, deconvolved: Step::new(), masked: Step::new(), toned: Step::new(), local: Step::new() }
    }

    /// The sharpened picture, in grey.
    pub fn sharpened(&mut self, s: &Sharpening) -> Shot {
        self.sharpen(s);
        let same = Default::default();
        Shot {
            w: self.w,
            rgb: tone_curves::colour(&self.toned.d, [&same; 3], &same),
            before_tone: histogram(&self.masked.d, BINS),
            before_colour: vec![],
        }
    }

    pub fn shot(&mut self, s: &Sharpening, c: &Colour) -> Shot {
        let (w, new) = (self.w, self.sharpen(s));
        self.local.update(c.contrast.clone(), new, || c.local(&self.toned.d, w));
        Shot { w, rgb: c.colour(&self.local.d), before_tone: histogram(&self.masked.d, BINS), before_colour: histogram(&self.local.d, BINS) }
    }

    fn sharpen(&mut self, s: &Sharpening) -> bool {
        let (w, input) = (self.w, &self.input);
        let new = self.deconvolved.update((s.normalize, s.sigma, s.iterations, s.prevent_ringing), false, || s.deconvolve(input, w));
        let new = self.masked.update(s.masks.clone(), new, || s.mask(&self.deconvolved.d, input, w));
        let new = self.toned.update(s.tone.clone(), new, || {
            let mut d = self.masked.d.clone();
            tone_curves::apply(&mut d, &s.tone.curve());
            d
        });
        // the next colour has to start from this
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
        let input: Vec<f32> = (0..60 * 50).map(|i| 0.4 + 0.3 * ((i % 60) as f32 * 0.4).sin() * ((i / 60) as f32 * 0.3).cos()).collect();
        let mut b = Bench::new(60, input.clone());
        let (mut s, mut c) = (Sharpening::default(), Colour::default());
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
            assert_eq!(shot.rgb, c.apply(&s.apply(&input, 60), 60), "{n}");
            assert_ne!(shot.rgb, last, "{n}");
            assert_eq!(b.sharpened(&s).rgb.len(), shot.rgb.len());
            assert_eq!(shot.before_tone.iter().sum::<u32>(), 3000);
            last = shot.rgb;
        }
    }
}
