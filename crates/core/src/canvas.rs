//! Where every frame lies in the aligned picture, before a single file was aligned: a draft and a look at one frame are cut as the video will
//! be (ADR 0026).

use crate::crop::{self, Size, Turned};
use crate::fits;
use crate::scan;
use crate::session::{Frame, Session, Stage};
use anyhow::{Context, Result};
use rayon::prelude::*;
use std::path::Path;
use sunlapse_develop::Round;

/// The aligned picture: its size, and where the middle of the Sun, the Moon or the planet is in it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Canvas {
    pub size: Size,
    pub middle: (f64, f64),
    pub radius: f64,
    turned: Option<Turned>,
}

/// A picture of 1/k of the size: every pixel is the mean of k x k. Its first pixel lies in the middle of the ones it is made from.
fn at(x: f64, k: usize) -> f64 {
    (x - (k as f64 - 1.0) / 2.0) / k as f64
}

impl Canvas {
    /// For the last alignment as long as its files are good, so that they fit exactly; otherwise for the frames that are kept.
    pub fn of(s: &Session) -> Option<Canvas> {
        match s.done(Stage::Align).filter(|_| s.is_current_for(Stage::Align)) {
            Some(d) => Canvas::for_frames(s, &|f| d.frames.contains(&f.name)),
            None => Canvas::for_frames(s, &|f| f.verdict.keep),
        }
    }

    fn for_frames(s: &Session, used: &dyn Fn(&Frame) -> bool) -> Option<Canvas> {
        let frames = || s.frames.iter().enumerate().filter(|(_, f)| used(f) && f.disc.is_some_and(|d| d.fitted));
        let points = scan::points(frames());
        let first = points.first()?;
        let radius = s.frames[first.index].disc?.r;
        let c = if s.turns() {
            let t = s.turned(frames());
            Canvas { size: t.size, middle: (-t.corner.0, -t.corner.1), radius, turned: Some(t) }
        } else {
            let (left, top, w, h) = limb_align::common(&crop::moves(&points));
            Canvas { size: Size { w: w as u32, h: h as u32 }, middle: (first.x - left, first.y - top), radius, turned: None }
        };
        (c.size.w >= 64 && c.size.h >= 64).then_some(c)
    }

    /// The size of a picture of 1/k of the size.
    pub fn small(&self, k: usize) -> (usize, usize) {
        ((self.size.w as usize / k).max(1), (self.size.h as usize / k).max(1))
    }

    /// The disc in it.
    pub fn round(&self, k: usize) -> Round {
        Round { x: at(self.middle.0, k), y: at(self.middle.1, k), r: self.radius / k as f64 }
    }

    /// Lays a frame's prepared picture, or 1/k of it, in its place: the disc on the disc, the field turned back, and the colors on each other.
    /// `None` when it is not known where the disc is.
    pub fn lay(&self, s: &Session, f: &Frame, k: usize, (w, h, d): (usize, usize, &[f32])) -> Option<Vec<f32>> {
        f.disc.filter(|d| d.fitted)?;
        let p = scan::points([(0, f)].into_iter()).pop()?;
        let (ow, oh) = self.small(k);
        let apart = if d.len() == 3 * w * h { s.apart(f) } else { Default::default() };
        let one = |(plane, by): (&[f32], (f64, f64))| {
            let by = (by.0 / k as f64, by.1 / k as f64);
            let Some(t) = &self.turned else {
                let from = ((p.x - self.middle.0) / k as f64 + by.0, (p.y - self.middle.1) / k as f64 + by.1);
                return limb_align::window(w, h, plane, from.0, from.1, ow, oh);
            };
            let corner = (-at(self.middle.0, k), -at(self.middle.1, k));
            let mut o = limb_align::turned(w, h, plane, (at(p.x, k) + by.0, at(p.y, k) + by.1), f.roll, corner, (ow, oh));
            if let Some(r) = t.round {
                fits::even_sky(&mut o, ow, corner, r / k as f64);
            }
            o
        };
        Some(d.par_chunks_exact(w * h).zip(apart).map(one).collect::<Vec<_>>().concat())
    }

    /// Writes the aligned picture of a frame from the file with its prepared stack.
    pub fn write(&self, s: &Session, f: &Frame, prepared: &Path, to: &Path) -> Result<()> {
        let p = f.disc.filter(|d| d.fitted).and_then(|_| scan::points([(0, f)].into_iter()).pop()).context("the edge was not found in this frame")?;
        match &self.turned {
            Some(t) => fits::write_turned(prepared, to, (p.x, p.y), f.roll, t, s.apart(f)),
            None => {
                let size = (self.size.w as usize, self.size.h as usize);
                fits::write_window(prepared, to, (p.x - self.middle.0, p.y - self.middle.1), size, s.apart(f))
            }
        }
    }

    /// The part of this picture that all kept frames cover: left, top, right, bottom, as parts of the whole. It is the picture that a new
    /// alignment makes, as far as it lies in this one.
    pub fn shared(&self, s: &Session) -> [f64; 4] {
        let Some(new) = Canvas::for_frames(s, &|f| f.verdict.keep) else { return [0.0, 0.0, 1.0, 1.0] };
        let (left, top) = (self.middle.0 - new.middle.0, self.middle.1 - new.middle.1);
        let part = |v: f64, all: u32| (v / all as f64).clamp(0.0, 1.0);
        [part(left, self.size.w), part(top, self.size.h), part(left + new.size.w as f64, self.size.w), part(top + new.size.h as f64, self.size.h)]
    }
}

/// The mean of k x k pixels of each plane.
pub fn shrink((w, h, d): (usize, usize, &[f32]), k: usize) -> (usize, usize, Vec<f32>) {
    let (ow, oh) = ((w / k).max(1), (h / k).max(1));
    if k == 1 || w < k || h < k {
        return (w, h, d.to_vec());
    }
    let mut o = Vec::with_capacity(ow * oh * (d.len() / (w * h)));
    for d in d.chunks_exact(w * h) {
        for y in 0..oh {
            for x in 0..ow {
                o.push((0..k).map(|r| d[(y * k + r) * w + x * k..][..k].iter().sum::<f32>()).sum::<f32>() / (k * k) as f32);
            }
        }
    }
    (ow, oh, o)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::{Derotate, Rules, Scan};
    use crate::session::{Disc, Quality, Verdict};

    /// A disc with a spot beside its middle, in a frame of its own size and angle.
    fn picture(w: usize, h: usize, x: f64, y: f64, angle: f64) -> Vec<f32> {
        let (s, c) = angle.to_radians().sin_cos();
        let (sx, sy) = (x + 30.0 * c, y + 30.0 * s);
        let one = |i: usize| {
            let (px, py) = ((i % w) as f64, (i / w) as f64);
            let edge = |r: f64, d: f64| 1.0 / (1.0 + ((d - r) / 1.5).exp());
            (edge(60.0, (px - x).hypot(py - y)) - 0.6 * edge(9.0, (px - sx).hypot(py - sy))) as f32
        };
        (0..w * h).map(one).collect()
    }

    fn session(all: &[(f64, f64, f64)], derotate: Derotate) -> Session {
        let frame = |(i, (x, y, roll)): (usize, &(f64, f64, f64))| Frame {
            name: format!("f{i}"),
            clock: format!("10000{i}"),
            source: "none".into(),
            more: vec![],
            obs: String::new(),
            time: i as f64,
            size: Size { w: 240, h: 220 },
            quality: Quality::default(),
            disc: Some(Disc { x: *x, y: *y, r: 60.0, fitted: true }),
            segment: 0,
            rotate: false,
            roll: *roll,
            apart: None,
            way: None,
            part: None,
            verdict: Verdict::keep(),
        };
        let scan = Scan { frames: all.iter().enumerate().map(frame).collect(), ..Scan::default() };
        let dir = std::path::Path::new("none");
        Session::new(dir, "2026-01-01", dir, dir, Rules { derotate, ..Rules::default() }, scan)
    }

    /// How far two pictures are from each other, away from their borders.
    fn far(a: &[f32], b: &[f32], w: usize) -> f32 {
        let inside = |i: &usize| (6..w - 6).contains(&(i % w)) && (6..a.len() / w - 6).contains(&(i / w));
        (0..a.len()).filter(inside).map(|i| (a[i] - b[i]).abs()).fold(0.0, f32::max)
    }

    #[test]
    fn small_and_large_frames_lie_on_each_other() {
        for (all, derotate) in [
            ([(110.0, 100.0, 0.0), (117.3, 108.6, 0.0), (104.2, 111.9, 0.0)], Derotate::Off),
            ([(110.0, 100.0, 0.0), (117.3, 108.6, 25.0), (104.2, 111.9, 70.0)], Derotate::On),
        ] {
            let s = session(&all, derotate);
            let c = Canvas::of(&s).unwrap();
            for k in [1, 3] {
                let (w, h) = c.small(k);
                let at = c.round(k);
                let made: Vec<Vec<f32>> = s
                    .frames
                    .iter()
                    .zip(&all)
                    .map(|(f, (x, y, a))| {
                        let (sw, sh, d) = shrink((240, 220, &picture(240, 220, *x, *y, *a)), k);
                        c.lay(&s, f, k, (sw, sh, &d)).unwrap()
                    })
                    .collect();
                // as if it had been recorded there
                let (_, _, want) = shrink((w * k, h * k, &picture(w * k, h * k, c.middle.0, c.middle.1, 0.0)), k);
                for m in &made {
                    assert_eq!(m.len(), w * h);
                    assert!(far(m, &want, w) < 0.09, "{derotate:?} {k}: {}", far(m, &want, w));
                }
                assert!((at.x * k as f64 + (k as f64 - 1.0) / 2.0 - c.middle.0).abs() < 1e-9 && at.r * k as f64 == 60.0);
            }
        }
    }

    #[test]
    fn a_frame_taken_back_makes_the_picture_smaller() {
        let mut s = session(&[(110.0, 100.0, 0.0), (112.0, 101.0, 0.0), (70.0, 100.0, 0.0)], Derotate::Off);
        s.decide(&[2], false, "");
        let c = Canvas::of(&s).unwrap();
        assert_eq!(c.shared(&s), [0.0, 0.0, 1.0, 1.0]);
        s.decide(&[2], true, "");
        let a = c.shared(&s);
        let (w, new) = (c.size.w as f64, Canvas::of(&s).unwrap().size.w as f64);
        assert!(a[0] > 0.1 && a[2] == 1.0 && ((a[2] - a[0]) * w - new).abs() < 2.0, "{a:?} of {w}, {new}");
    }
}
