//! The frame on the screen with adjustments that are being tried: made in memory, in a fraction of a second.

use crate::draft;
use crate::picture::{encode, narrow, WIDTH};
use anyhow::{ensure, Context, Result};
use image::RgbImage;
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex, MutexGuard};
use sunlapse_core::canvas::Canvas;
use sunlapse_core::fits;
use sunlapse_core::session::{Frame, Session, Stage};
use sunlapse_core::subject::Subject;
use sunlapse_develop::{scaled, Bench, Color, Round, Sharpening, Shown, Tone};
use sunlapse_tools::frame;

/// Frames that stay ready to be adjusted (about 60 MB each), and pictures that were not fetched yet.
const BENCHES: usize = 4;
const SHOTS: usize = 32;
/// Bars of a histogram.
const BARS: usize = 158;
/// How much wider the dark part is drawn when it is widened (see `curve`): curves for the Sun have most of their points there.
const WIDE: f32 = 2.5;

/// Pictures by their number, the latest last.
#[derive(Default)]
struct Shots {
    last: u32,
    all: VecDeque<(u32, Vec<u8>)>,
}

#[derive(Default)]
struct Benches {
    /// By what the picture is made from, the one used last in front.
    all: VecDeque<(String, Ready)>,
    /// The ones that are being worked with.
    out: Vec<String>,
}

#[derive(Default)]
pub struct Live {
    benches: Mutex<Benches>,
    back: Condvar,
    shots: Mutex<Shots>,
    /// How many pictures for a moving adjustment were asked for.
    trials: AtomicUsize,
}

/// A frame that somebody works with. Who else wants it waits until it is put back, which happens in any case.
struct Taken<'a> {
    live: &'a Live,
    key: String,
    ready: Option<Ready>,
}

impl Drop for Taken<'_> {
    fn drop(&mut self) {
        let mut b = self.live.benches();
        b.out.retain(|k| *k != self.key);
        if let Some(r) = self.ready.take() {
            b.all.push_front((std::mem::take(&mut self.key), r));
            b.all.truncate(BENCHES);
        }
        self.live.back.notify_all();
    }
}

/// What to make of a frame.
pub struct Wanted<'a> {
    pub sharpening: &'a Sharpening,
    /// Without it, the sharpened picture in grey.
    pub color: Option<&'a Color>,
    pub shown: Shown,
    /// Every pixel, or small enough to follow the hand.
    pub full: bool,
    /// An adjustment is moving. The whole picture with every pixel that is being made for an earlier one is given up for it.
    pub trying: bool,
    /// Only what is on the screen: left, top, right and bottom as parts of the picture. With every pixel it follows the hand, too.
    pub area: Option<[f64; 4]>,
}

/// So many pixels around what is on the screen are made with it, because they have an effect on it. More change nothing that one could see.
const AROUND: f64 = 64.0;

/// A JPEG is made of blocks of this size. A part that starts with one loses the same as the whole picture does, so nothing flickers when that
/// takes its place.
const BLOCK: f64 = 16.0;

/// A frame that is ready to be adjusted.
struct Ready {
    bench: Bench,
    /// Of a part: what is on the screen, in the pixels of the bench and as parts of the picture.
    view: Option<([usize; 4], [f64; 4])>,
}

impl Ready {
    fn part(whole: &Bench, area: [f64; 4], around: f64) -> Ready {
        let (w, h) = whole.size();
        let span = |a: f64, b: f64, n: usize| {
            let from = ((a.clamp(0.0, 1.0) * n as f64).min(n as f64 - 1.0) / BLOCK).floor() * BLOCK;
            (from, (b.clamp(0.0, 1.0) * n as f64).ceil().max(from + 1.0))
        };
        let (l, r) = span(area[0], area[2], w);
        let (t, b) = span(area[1], area[3], h);
        let (x, y) = ((l - around).max(0.0), (t - around).max(0.0));
        let (right, low) = ((r + around).min(w as f64), (b + around).min(h as f64));
        let bench = whole.part([x, y, right - x, low - y].map(|v| v as usize));
        let (fw, fh) = (w as f64, h as f64);
        Ready { bench, view: Some(([l - x, t - y, r - l, b - t].map(|v| v as usize), [l / fw, t / fh, r / fw, b / fh])) }
    }
}

/// Width, height, and one plane or three.
type Pixels = (usize, usize, Vec<f32>);

/// A frame to adjust: aligned as the video has it, in full or as the draft has it.
pub struct Input {
    /// Tells it from every other one.
    pub key: String,
    /// It is 1/k of the size.
    pub k: usize,
    pub disc: Option<Round>,
    pub picture: Pixels,
}

/// The frame with every pixel. One in which the edge was not found is shown as it was recorded.
fn whole(s: &Session, f: &Frame, canvas: Option<&Canvas>) -> Result<(Option<Round>, Pixels)> {
    let sun = s.subject == Subject::Sun;
    if let Some(c) = canvas.filter(|_| f.disc.is_some_and(|d| d.fitted)) {
        return Ok((sun.then_some(c.round(1)), frame::aligned(s, f, c)?));
    }
    ensure!(f.source.is_file(), "This frame cannot be shown: its stack is not there ({}). Is its drive connected?", f.source.display());
    Ok((s.round_in_stack(f), fits::read_frame(f, s.light.gain(&f.quality))?))
}

/// The sharpened picture of a frame with the settings in use, every pixel: from its file, or made now.
pub fn sharpened(s: &Session, f: &Frame, canvas: Option<&Canvas>) -> Result<(usize, usize, Vec<f32>)> {
    if let Some(p) = s.find_made(Stage::Calibrate, &f.name, &s.wanted(Stage::Calibrate)) {
        return fits::read_sharpened(&p);
    }
    let (disc, (w, h, d)) = whole(s, f, canvas)?;
    let d = s.sharpening()?.settings.apply_at(&d, w, h, disc);
    Ok((w, h, d))
}

impl Live {
    fn benches(&self) -> MutexGuard<'_, Benches> {
        self.benches.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The frame with this key, if it is there.
    fn take(&self, key: String) -> Taken<'_> {
        let mut b = self.benches();
        while b.out.contains(&key) {
            b = self.back.wait(b).unwrap_or_else(|e| e.into_inner());
        }
        let ready = b.all.iter().position(|x| x.0 == key).and_then(|i| b.all.remove(i)).map(|x| x.1);
        b.out.push(key.clone());
        Taken { live: self, key, ready }
    }

    /// Makes the picture and tells its number, to fetch it with, and the histograms that belong behind the curves.
    pub fn make(&self, s: &Session, f: &Frame, canvas: Option<&Canvas>, small: Option<Input>, how: &Wanted) -> Result<Value> {
        let is_small = small.is_some();
        let key = small.as_ref().map_or_else(|| format!("{} {canvas:?}", draft::made_from(s, f)), |i| i.key.clone());
        // a small picture must not wait until a large one is done: each has its frame for itself while it works
        let k = small.as_ref().map_or(1, |i| i.k);
        // levels go by the darkest and the brightest pixel of the whole picture
        let area = how.area.filter(|_| !is_small && how.sharpening.normalize.is_none());
        let widest = how.sharpening.masks.iter().fold(0.0, |m: f32, x| m.max(x.sigma)) as f64;
        let around = AROUND.max((2.0 * widest).ceil());
        let part = area.map(|a| (format!("{key} {a:?} {around}"), a));
        // the hand must not wait for a picture that nobody will look at
        let turn = self.trials.fetch_add(how.trying as usize, Ordering::Relaxed);
        let go_on = || how.trying || is_small || self.trials.load(Ordering::Relaxed) == turn;
        let whole = || -> Result<Taken> {
            let mut t = self.take(key.clone());
            if t.ready.is_none() {
                let (disc, (w, h, d)) = match small {
                    Some(i) => (i.disc, i.picture),
                    None => whole(s, f, canvas)?,
                };
                t.ready = Some(Ready { bench: Bench::new(w, h, d).with_disc(disc), view: None });
            }
            Ok(t)
        };
        let mut taken = match part {
            None => whole()?,
            Some((of_part, a)) => {
                let mut t = self.take(of_part);
                if t.ready.is_none() {
                    t.ready = whole()?.ready.as_ref().map(|r| Ready::part(&r.bench, a, around));
                }
                t
            }
        };
        let Ready { bench, view } = taken.ready.as_mut().context("the frame is there")?;
        let (sharpening, color) = scaled(how.sharpening, how.color.unwrap_or(&Color::natural()), k);
        let Some(mut shot) = go_on().then(|| bench.make(&sharpening, how.color.map(|_| &color), &go_on)).flatten() else {
            return Ok(json!({ "given_up": true }));
        };
        bench.cover(&mut shot, how.shown);
        let view = *view;
        drop(taken);
        let (w, h) = (shot.w as u32, (shot.rgb.len() / 3 / shot.w) as u32);
        let mut picture = RgbImage::from_raw(w, h, shot.rgb).context("the picture has a wrong size")?;
        if let Some(([x, y, w, h], _)) = view {
            picture = image::imageops::crop_imm(&picture, x as u32, y as u32, w as u32, h as u32).to_image();
        }
        if !how.full && w > WIDTH as u32 {
            picture = narrow(&picture, WIDTH as u32);
        }
        let bytes = encode(&picture, if how.full { 93 } else { 86 })?;
        let mut shots = self.shots.lock().unwrap_or_else(|e| e.into_inner());
        shots.last += 1;
        let id = shots.last;
        shots.all.push_back((id, bytes));
        while shots.all.len() > SHOTS {
            shots.all.pop_front();
        }
        let bars = |h: &[u32]| json!({ "even": bars(h, 1.0), "wide": bars(h, WIDE) });
        Ok(
            json!({ "id": id, "small": is_small, "area": view.map_or([0.0, 0.0, 1.0, 1.0], |v| v.1), "before_tone": bars(&shot.before_tone), "before_color": bars(&shot.before_color) }),
        )
    }

    pub fn picture(&self, id: &str) -> Result<Vec<u8>> {
        let shots = self.shots.lock().unwrap_or_else(|e| e.into_inner());
        shots.all.iter().find(|s| s.0.to_string() == id).map(|s| s.1.clone()).context("this picture is gone")
    }

    /// Lets go of the frames: their files are about to be removed, or another day is looked at.
    pub fn clear(&self) {
        self.benches().all.clear();
    }
}

/// A histogram for a drawing in which the brightness x is at `x^(1 / b)`: the share of pixels for each bar, the highest one 1.
fn bars(h: &[u32], b: f32) -> Vec<f32> {
    if h.is_empty() {
        return vec![];
    }
    let place = |i: usize| (i as f32 / h.len() as f32).powf(1.0 / b) * BARS as f32;
    let mut o = vec![0f32; BARS];
    for (i, n) in h.iter().enumerate().filter(|x| *x.1 > 0) {
        // a step in the dark can be wider than a bar: it is spread over all that it covers
        let (a, z) = (place(i), place(i + 1));
        for (k, o) in o.iter_mut().enumerate().take((z.ceil() as usize).min(BARS)).skip(a as usize) {
            *o += *n as f32 * (z.min(k as f32 + 1.0) - a.max(k as f32)).max(0.0) / (z - a);
        }
    }
    let most = o.iter().copied().fold(1e-9, f32::max);
    o.iter().map(|v| v / most).collect()
}

/// A curve to draw: `n + 1` heights at equal distances, with the brightness x at `x^(1 / WIDE)` when the dark part is widened.
pub fn curve(t: &Tone, wide: bool, n: usize) -> Vec<f32> {
    let (c, b) = (t.curve(), if wide { WIDE } else { 1.0 });
    let n = n.clamp(1, 1000);
    (0..=n).map(|i| c.at((i as f32 / n as f32).powf(b))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_histogram_keeps_its_shape_when_the_dark_part_is_widened() {
        let even = bars(&[7; 1 << 14], 1.0);
        assert!(even.len() == BARS && even.iter().all(|v| (v - 1.0).abs() < 0.02), "{even:?}");
        // equal numbers in every step: fewer for each bar in the widened dark part, and none left out
        let wide = bars(&[7; 1 << 14], WIDE);
        assert!(wide.windows(2).all(|w| w[1] >= w[0]) && wide[0] > 0.0);
        let mut one = vec![0; 1 << 14];
        one[1 << 13] = 5;
        assert_eq!(bars(&one, 1.0).iter().position(|v| *v > 0.5), Some(BARS / 2));
    }

    #[test]
    fn a_drawn_curve_has_its_ends_where_they_belong() {
        let c = curve(&Tone::through(&[(0.0, 0.1), (0.5, 0.8), (1.0, 0.4)], Default::default()), true, 100);
        assert_eq!((c.len(), c[0], c[100]), (101, 0.1, 0.4));
        assert!((c[76] - 0.8).abs() < 0.02);
    }
}
