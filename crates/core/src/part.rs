//! The part of a picture that is worked on (ADR 0035). A telescope of short focal length shows a small Sun in a large sky: to sharpen, color
//! and store all of that sky takes many times longer and more space than the Sun, and in the video the Sun would be a dot.

use crate::canvas::shrink;
use crate::crop::{self, Size};
use crate::session::{Disc, Frame};
use serde::{Deserialize, Serialize};

/// Where a frame's picture is in its file, seen from the top, and how large the whole one is. The frame's `size` is that of the part.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Part {
    pub x: u32,
    pub y: u32,
    pub of: Size,
}

/// A rectangle in a picture: its first pixel, and its size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cut {
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub h: usize,
}

impl Cut {
    pub fn of(f: &Frame) -> Option<Cut> {
        f.part.map(|p| Cut { x: p.x as usize, y: p.y as usize, w: f.size.w as usize, h: f.size.h as usize })
    }

    /// Of size `w` x `h` around a place, as far as the picture reaches. It begins at an even pixel, for the filters of a color camera.
    fn around((x, y): (f64, f64), (w, h): (usize, usize), of: (usize, usize)) -> Cut {
        let even = |v: usize| v / 2 * 2;
        let (w, h) = (even(w.min(of.0)), even(h.min(of.1)));
        let first = |c: f64, n: usize, all: usize| even((c - n as f64 / 2.0 + 0.5).clamp(0.0, (all - n) as f64) as usize);
        Cut { x: first(x, w, of.0), y: first(y, h, of.1), w, h }
    }

    /// This part of every plane of a picture that is `w` pixels wide.
    pub fn take(self, (w, h): (usize, usize), d: &[f32]) -> Vec<f32> {
        let rows = |p: &[f32]| (self.y..self.y + self.h).flat_map(|y| p[y * w + self.x..][..self.w].to_vec()).collect::<Vec<f32>>();
        d.chunks_exact(w * h).flat_map(rows).collect()
    }
}

/// Smaller pictures are read as a whole: that is quick enough.
const LARGE: usize = 4_000_000;
/// On a small copy of about this many pixels across the light is looked for.
const SIDE: usize = 300;
/// What is so much brighter than the sky, as a part of the brightest, is the disc or what is left of it.
const LIT: f32 = 0.25;

/// The part of a large picture that has all of the disc whose light is in it, with sky around; `None` when that is most of the picture anyway.
/// Of a crescent, only a part of the disc is lit: so there is as much room on every side as the light is long.
pub fn lit(w: usize, h: usize, d: &[f32]) -> Option<Cut> {
    if w * h < LARGE || d.len() != w * h {
        return None;
    }
    let k = w.max(h).div_ceil(SIDE);
    let (sw, _, s) = shrink((w, h, d), k);
    let mut order = s.clone();
    order.sort_by(f32::total_cmp);
    let (sky, top) = (order[order.len() / 20], order[order.len() - 1 - order.len() / 2000]);
    // through a thick cloud there is no disc to be found, only noise
    if sky.is_nan() || top <= 1.3 * sky.max(0.0) {
        return None;
    }
    let bright = (0..s.len()).filter(|i| s[*i] > sky + LIT * (top - sky)).map(|i| (i % sw, i / sw));
    let (x0, y0, x1, y1) = bright.fold((usize::MAX, usize::MAX, 0, 0), |b, (x, y)| (b.0.min(x), b.1.min(y), b.2.max(x + 1), b.3.max(y + 1)));
    let long = (x1.checked_sub(x0)?).max(y1.checked_sub(y0)?);
    let middle = ((x0 + x1) as f64 / 2.0 * k as f64, (y0 + y1) as f64 / 2.0 * k as f64);
    let c = Cut::around(middle, ((x1 - x0 + 2 * long) * k, (y1 - y0 + 2 * long) * k), (w, h));
    (2 * c.w * c.h <= w * h).then_some(c)
}

/// So many radii of the disc the picture is high, or wide when it stands upright.
const HIGH: f64 = 4.0;
/// Below this part of the picture's shorter side it is worth it.
const WORTH: f64 = 0.7;

/// The size of the part around the disc, when the disc is small in the pictures. It is half as high as that part.
fn size(frames: &[Frame]) -> Option<(usize, usize)> {
    let full = |f: &Frame| f.part.map_or(f.size, |p| p.of);
    let r = crate::session::median(frames.iter().filter(|f| f.verdict.keep).filter_map(|f| f.disc).map(|d| d.r).collect());
    let usual = crop::usual(frames.iter().map(full))?;
    let (w, h) = (usual.w as f64, usual.h as f64);
    let k = HIGH * r / w.min(h);
    (r > 0.0 && k <= WORTH && w * h >= LARGE as f64 && crate::scan::is_whole(frames)).then_some(((k * w) as usize, (k * h) as usize))
}

/// Whether the disc is so small in these pictures that only the part around it is worth the work.
pub fn is_small(frames: &[Frame]) -> bool {
    size(frames).is_some()
}

/// Uses only the part around the disc in every frame, when the disc is small in the picture.
pub fn around_the_disc(frames: &mut [Frame]) {
    whole(frames);
    let Some(size) = size(frames) else { return };
    // a frame without a disc is cut like the one before it
    let mut last = frames.iter().find_map(|f| f.disc).map_or((0.0, 0.0), |d| (d.x, d.y));
    for f in frames {
        last = f.disc.map_or(last, |d| (d.x, d.y));
        if (f.size.w as usize) < size.0 || (f.size.h as usize) < size.1 {
            continue;
        }
        let c = Cut::around(last, size, (f.size.w as usize, f.size.h as usize));
        f.part = Some(Part { x: c.x as u32, y: c.y as u32, of: f.size });
        f.size = Size { w: c.w as u32, h: c.h as u32 };
        f.disc = f.disc.map(|d| Disc { x: d.x - c.x as f64, y: d.y - c.y as f64, ..d });
    }
}

/// Uses the whole pictures again.
pub fn whole(frames: &mut [Frame]) {
    for f in frames {
        let Some(p) = f.part.take() else { continue };
        f.size = p.of;
        f.disc = f.disc.map(|d| Disc { x: d.x + p.x as f64, y: d.y + p.y as f64, ..d });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_part_with_the_light_has_all_of_the_disc() {
        let (w, h, r) = (3000usize, 2000usize, 200.0);
        let make = |x: f64, y: f64, cover: f64| -> Vec<f32> {
            (0..w * h)
                .map(|i| {
                    let (a, b) = ((i % w) as f64 - x, (i / w) as f64 - y);
                    500.0 + if a.hypot(b) < r && (a - cover).hypot(b) > r { 9000.0 } else { 0.0 }
                })
                .collect()
        };
        for (x, y, cover) in [(1500.0, 900.0, 900.0), (400.0, 300.0, 60.0), (2700.0, 1500.0, 20.0)] {
            let c = lit(w, h, &make(x, y, cover)).unwrap();
            let within =
                |v: f64, first: usize, n: usize, all: usize| first as f64 <= (v - r).max(0.0) && (first + n) as f64 >= (v + r).min(all as f64);
            assert!(within(x, c.x, c.w, w) && within(y, c.y, c.h, h), "{c:?} for {x} {y}");
            assert!(c.x.is_multiple_of(2) && c.y.is_multiple_of(2) && c.w * c.h * 2 <= w * h);
        }
        assert_eq!(lit(w, h, &vec![500.0; w * h]), None);
        assert_eq!(lit(200, 100, &vec![500.0; 200 * 100]), None);
    }

    #[test]
    fn a_small_disc_gets_a_picture_of_its_own_and_can_give_it_back() {
        let frame = |(i, (x, y)): (usize, (f64, f64))| {
            let f = serde_json::json!({ "name": i.to_string(), "clock": "1", "source": "x", "obs": "", "time": i, "size": { "w": 6000, "h": 4000 },
                "quality": crate::session::Quality::default(), "disc": { "x": x, "y": y, "r": 400.0, "fitted": true }, "segment": 0, "rotate": false,
                "verdict": crate::session::Verdict::keep() });
            serde_json::from_value::<Frame>(f).unwrap()
        };
        // the last one is near the corner
        let mut all: Vec<Frame> = [(3000.0, 2000.0), (3100.5, 1900.25), (500.0, 450.0)].into_iter().enumerate().map(frame).collect();
        let before = all.clone();
        assert!(is_small(&all));
        around_the_disc(&mut all);
        assert!(all.iter().all(|f| f.size == Size { w: 2400, h: 1600 } && f.part.is_some()) && is_small(&all));
        let at = |f: &Frame| f.disc.map(|d| (d.x, d.y)).unwrap();
        assert!((at(&all[1]).0 - 1199.5).abs() <= 2.0 && (at(&all[1]).1 - 799.5).abs() <= 2.0 && at(&all[2]) == (500.0, 450.0));
        whole(&mut all);
        assert_eq!(all, before);
        // a disc that fills the picture
        all.iter_mut().for_each(|f| f.size = Size { w: 3000, h: 2000 });
        assert!(!is_small(&all));
    }

    #[test]
    fn a_part_is_taken_from_every_plane() {
        let d: Vec<f32> = (0..24).map(|v| v as f32).collect();
        assert_eq!(Cut { x: 2, y: 1, w: 2, h: 2 }.take((4, 3), &d), [6.0, 7.0, 10.0, 11.0, 18.0, 19.0, 22.0, 23.0]);
    }
}
