//! The frame on the screen with adjustments that are being tried: made in memory, in a fraction of a second.

use crate::picture::{encode, narrow, WIDTH};
use anyhow::{ensure, Context, Result};
use image::RgbImage;
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;
use sunlapse_core::fits;
use sunlapse_core::session::{Frame, Session, Stage};
use sunlapse_develop::{Bench, Color, Sharpening, Shown, Tone};

/// Frames that stay ready to be adjusted (about 60 MB each), and pictures that were not fetched yet.
const BENCHES: usize = 3;
const SHOTS: usize = 8;
/// Bars of a histogram.
const BARS: usize = 158;
/// How much wider the dark part is drawn when it is widened (see `curve`): curves for the Sun have most of their points there.
const WIDE: f32 = 2.5;

/// A frame's file as it was when it was read, and by how much its colors were moved after that.
type From = (PathBuf, Option<SystemTime>, fits::Apart);

/// Pictures by their number, the latest last.
#[derive(Default)]
struct Shots {
    last: u32,
    all: VecDeque<(u32, Vec<u8>)>,
}

#[derive(Default)]
pub struct Live {
    benches: Mutex<VecDeque<(From, Bench)>>,
    shots: Mutex<Shots>,
}

/// What to make of a frame.
pub struct Wanted<'a> {
    pub sharpening: &'a Sharpening,
    /// Without it, the sharpened picture in grey.
    pub color: Option<&'a Color>,
    pub shown: Shown,
    /// Every pixel, or small enough to follow the hand.
    pub full: bool,
}

/// The aligned picture, or the stack before anything was made of it.
fn input(s: &Session, f: &Frame) -> Result<(From, bool)> {
    let aligned = s.path(Stage::Align, &f.name);
    let stack = !aligned.is_file();
    let p = if stack { f.source.clone() } else { aligned };
    let time = p.metadata().and_then(|m| m.modified()).ok();
    ensure!(time.is_some(), "This frame cannot be shown with the new settings: its stack is not there ({}). Is its drive connected?", p.display());
    let apart = if stack { s.apart(f) } else { fits::Apart::default() };
    Ok(((p, time, apart), stack))
}

fn pixels(s: &Session, f: &Frame, p: &Path, stack: bool) -> Result<(usize, usize, Vec<f32>)> {
    if stack {
        let (w, h, mut d) = fits::read_prepared(p, &f.more, f.rotate, s.light.gain(&f.quality))?;
        // the alignment will do this, together with its own move
        if d.len() == 3 * w * h {
            d.chunks_exact_mut(w * h).zip(s.apart(f)).filter(|(_, by)| *by != (0.0, 0.0)).for_each(|(plane, (x, y))| {
                let moved = color_align::moved(w, plane, x, y);
                plane.copy_from_slice(&moved);
            });
        }
        return Ok((w, h, d));
    }
    fits::read(p)
}

/// The sharpened picture of a frame with the settings in use, every pixel: from its file, or made now.
pub fn sharpened(s: &Session, f: &Frame) -> Result<(usize, usize, Vec<f32>)> {
    if let Some(p) = s.find_made(Stage::Calibrate, &f.name, &s.wanted(Stage::Calibrate)) {
        return fits::read_sharpened(&p);
    }
    let ((p, ..), stack) = input(s, f)?;
    let (w, h, d) = pixels(s, f, &p, stack)?;
    let at = if stack { s.round_in_stack(f) } else { s.round() };
    let d = s.sharpening()?.settings.apply_at(&d, w, h, at);
    Ok((w, h, d))
}

impl Live {
    /// Makes the picture and tells its number, to fetch it with, and the histograms that belong behind the curves.
    pub fn make(&self, s: &Session, f: &Frame, how: &Wanted) -> Result<Value> {
        let (from, stack) = input(s, f)?;
        let shot = {
            let mut all = self.benches.lock().unwrap_or_else(|e| e.into_inner());
            let mut mine = match all.iter().position(|b| b.0 == from).and_then(|i| all.remove(i)) {
                Some(b) => b,
                None => {
                    let (w, h, d) = pixels(s, f, &from.0, stack)?;
                    let at = if stack { s.round_in_stack(f) } else { s.round() };
                    (from.clone(), Bench::new(w, h, d).with_disc(at))
                }
            };
            let mut shot = match how.color {
                Some(c) => mine.1.shot(how.sharpening, c),
                None => mine.1.sharpened(how.sharpening),
            };
            mine.1.cover(&mut shot, how.shown);
            all.push_front(mine);
            all.truncate(BENCHES);
            shot
        };
        let (w, h) = (shot.w as u32, (shot.rgb.len() / 3 / shot.w) as u32);
        let mut picture = RgbImage::from_raw(w, h, shot.rgb).context("the picture has a wrong size")?;
        if !how.full && w > WIDTH as u32 {
            picture = narrow(&picture, WIDTH as u32);
        }
        let bytes = encode(&picture, if how.full { 93 } else { 88 })?;
        let mut shots = self.shots.lock().unwrap_or_else(|e| e.into_inner());
        shots.last += 1;
        let id = shots.last;
        shots.all.push_back((id, bytes));
        while shots.all.len() > SHOTS {
            shots.all.pop_front();
        }
        let bars = |h: &[u32]| json!({ "even": bars(h, 1.0), "wide": bars(h, WIDE) });
        Ok(json!({ "id": id, "stack": stack, "before_tone": bars(&shot.before_tone), "before_color": bars(&shot.before_color) }))
    }

    pub fn picture(&self, id: &str) -> Result<Vec<u8>> {
        let shots = self.shots.lock().unwrap_or_else(|e| e.into_inner());
        shots.all.iter().find(|s| s.0.to_string() == id).map(|s| s.1.clone()).context("this picture is gone")
    }

    /// Lets go of the frames: their files are about to be removed, or another day is looked at.
    pub fn clear(&self) {
        self.benches.lock().unwrap_or_else(|e| e.into_inner()).clear();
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
