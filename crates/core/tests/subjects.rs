//! Whole days of what is not an ordinary Sun, drawn: a partial eclipse of the Sun, an eclipse of the Moon, and Jupiter in color. The place
//! of the disc in every picture is known, clouds and a meridian flip included.

use rayon::prelude::*;
use std::path::PathBuf;
use sunlapse_core::crop::Size;
use sunlapse_core::scan::{self, Rules, Scan};
use sunlapse_core::session::{Session, Stage};
use sunlapse_core::subject::Subject;

const N: usize = 60;

struct Day {
    dir: PathBuf,
}

/// A number from -1 to 1 that looks like chance.
fn chance(i: usize, n: usize) -> f64 {
    let mut v = (i as u64 ^ (n as u64) << 32).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    v ^= v >> 29;
    v = v.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    (v >> 40) as f64 / (1u64 << 23) as f64 - 1.0
}

/// A disc's edge as the air blurs it: 1 inside, 0 outside.
fn soft(r: f64, edge: f64) -> f64 {
    1.0 / (1.0 + ((r - edge) / 1.1).exp())
}

impl Day {
    /// `at` gives where the disc is in frame n, `turned` whether it is upside down, and `light` its planes at (x, y) from its middle.
    fn new(
        name: &str,
        (w, h): (usize, usize),
        planes: usize,
        at: &(dyn Fn(usize) -> (f64, f64) + Sync),
        turned: &(dyn Fn(usize) -> bool + Sync),
        light: &(dyn Fn(usize, f64, f64) -> [f64; 3] + Sync),
    ) -> Day {
        let dir = std::env::temp_dir().join(format!("sunlapse-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        (0..N).into_par_iter().for_each(|n| {
            let ((cx, cy), sign) = (at(n), if turned(n) { -1.0 } else { 1.0 });
            let mut p = vec![vec![0f32; w * h]; planes];
            for i in 0..w * h {
                let v = light(n, sign * ((i % w) as f64 - cx), sign * ((i / w) as f64 - cy));
                for (c, p) in p.iter_mut().enumerate() {
                    p[i] = (600.0 + 40000.0 * v[c] + 60.0 * chance(i, n * 3 + c)) as f32;
                }
            }
            let time = format!("'2026-01-02T03:{n:02}:00'");
            let planes: Vec<&[f32]> = p.iter().map(Vec::as_slice).collect();
            sunlapse_stacks::fits::write_planes(&dir.join(format!("f_{n:03}.fits")), w, h, &planes, true, &[("DATE-OBS".into(), time, "".into())])
                .unwrap();
        });
        Day { dir }
    }

    fn scan(&self) -> Scan {
        scan::scan(&self.dir, &self.dir, &Rules::default(), &|_, _| true).unwrap()
    }

    /// How far the found places are from the true ones, after what they all have in common is taken away.
    fn off(&self, s: &Scan, at: impl Fn(usize) -> (f64, f64)) -> f64 {
        let d: Vec<(f64, f64)> = s
            .frames
            .iter()
            .enumerate()
            .filter(|(_, f)| f.verdict.keep)
            .map(|(n, f)| {
                let (d, t) = (f.disc.unwrap(), at(n));
                let k = if f.rotate { -1.0 } else { 1.0 };
                (k * (d.x - t.0), k * (d.y - t.1))
            })
            .collect();
        let mean = |f: fn(&(f64, f64)) -> f64| d.iter().map(f).sum::<f64>() / d.len() as f64;
        let (x, y) = (mean(|v| v.0), mean(|v| v.1));
        d.iter().map(|v| (v.0 - x).hypot(v.1 - y)).fold(0.0, f64::max)
    }
}

impl Drop for Day {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// Reasons of what is left out, by the number of the frame.
fn out(s: &Scan) -> Vec<(usize, String)> {
    s.frames.iter().enumerate().filter(|(_, f)| !f.verdict.keep).map(|(n, f)| (n, f.verdict.reason.clone())).collect()
}

fn wander(n: usize) -> (f64, f64) {
    (9.0 * chance(n, 1), 9.0 * chance(n, 2))
}

#[test]
fn a_partial_eclipse_of_the_sun() {
    let r = 200.0;
    let at = |n: usize| (330.0 + wander(n).0, 280.0 + wander(n).1);
    let light = |n: usize, x: f64, y: f64| {
        let d = x.hypot(y);
        let cloud = if n == 20 || n == 41 { 0.4 } else { 1.0 };
        let own = soft(d, r) * (1.0 - 0.4 * (d / r).min(1.0).powi(3)) * (1.0 + 0.04 * (x * 0.35).sin() * (y * 0.3).cos());
        // the Moon comes in at frame 6, covers nine tenths of the diameter in the middle, and leaves at frame 54
        let m = (n as f64 - 30.0) * r * 2.02 / 24.0;
        [cloud * own * (1.0 - soft((x - m).hypot(y - 0.15 * r), 1.02 * r)); 3]
    };
    let d = Day::new("sun-eclipse", (660, 560), 1, &at, &|_| false, &light);
    let s = d.scan();
    assert_eq!((s.subject, s.eclipse, s.colored), (Subject::Sun, true, false));
    let left: Vec<usize> = out(&s).iter().map(|o| o.0).collect();
    assert_eq!(left, [20, 41], "{:?}", out(&s));
    assert!(d.off(&s, at) < 0.6, "{}", d.off(&s, at));
    assert!(s.frames.iter().all(|f| f.roll == 0.0 && !f.rotate));
    // the light is evened by the Sun's own, not by how much of it is left
    let level = |n: usize| s.frames[n].quality.level;
    assert!((level(30) / level(2) - 1.0).abs() < 0.12, "{} {}", level(30), level(2));
}

#[test]
fn an_eclipse_of_the_moon() {
    let r = 190.0;
    let at = |n: usize| if n < 25 { (340.0 + wander(n).0, 290.0 + wander(n).1) } else { (300.0 + wander(n).0, 260.0 + wander(n).1) };
    let light = |n: usize, x: f64, y: f64| {
        let d = x.hypot(y);
        let seas = 1.0 - 0.35 * soft((x + 60.0).hypot(y + 50.0), 70.0) - 0.25 * soft((x - 40.0).hypot(y + 80.0), 40.0);
        let cloud = if n == 12 || n == 33 { 0.45 } else { 1.0 };
        // the shadow is much larger than the Moon, soft, and in it a little red light is left
        let s = (x - (n as f64 - 60.0) * 9.0).hypot(y + 100.0);
        let lit = 1.0 - 0.985 / (1.0 + ((s - 2.7 * r) / 14.0).exp());
        let v = cloud * 0.8 * soft(d, r) * seas * lit;
        [v * (1.0 + 0.6 * (1.0 - lit)), v, v * (1.0 - 0.6 * (1.0 - lit))]
    };
    let d = Day::new("moon-eclipse", (680, 580), 3, &at, &|n| n >= 25, &light);
    let s = d.scan();
    assert_eq!((s.subject, s.eclipse, s.colored), (Subject::Moon, false, true));
    let left: Vec<usize> = out(&s).iter().map(|o| o.0).collect();
    assert_eq!(left, [12, 33], "{:?}", out(&s));
    assert!(s.frames.iter().enumerate().all(|(n, f)| f.rotate == (n >= 25)), "{:?}", s.cuts);
    assert!(d.off(&s, at) < 1.0, "{}", d.off(&s, at));
    // the shadow is what the video shows: it is not evened away
    assert!(s.frames.iter().filter(|f| f.verdict.keep).all(|f| (f.quality.level - 1.0).abs() < 0.25));
    assert!(s.balance.is_some_and(|b| b.iter().all(|v| (v - 1.0).abs() < 0.05)), "{:?}", s.balance);
}

#[test]
fn jupiter_in_color_with_a_flip() {
    let at = |n: usize| (120.0 + wander(n).0, 100.0 + wander(n).1);
    let one = |n: usize, x: f64, y: f64| {
        let d = (x / 45.0).hypot(y / 42.0);
        let belts = 1.0 - 0.3 * (-((y + 11.0) / 4.0).powi(2)).exp() - 0.2 * (-((y - 9.0) / 5.0).powi(2)).exp();
        // the red spot goes over the disc in an hour, faster than the real one
        let spot = (-(((x + 40.0 - 1.3 * n as f64) / 7.0).powi(2) + ((y - 17.0) / 4.0).powi(2))).exp();
        let v = soft(d * 43.5, 43.5) * (1.0 - 0.5 * d.min(1.0).powi(2)) * belts * if n == 35 { 0.4 } else { 1.0 };
        [v * 0.7, v * (0.95 - 0.3 * spot), v * (0.6 - 0.3 * spot)]
    };
    // and the air pulls red and blue away from green, always the same way on the planet
    let light = |n: usize, x: f64, y: f64| [one(n, x - 1.0, y - 0.6)[0], one(n, x, y)[1], one(n, x + 1.2, y + 0.8)[2]];
    let d = Day::new("jupiter", (240, 200), 3, &at, &|n| n >= 30, &light);
    let s = d.scan();
    assert_eq!((s.subject, s.colored), (Subject::Planet, true));
    let left: Vec<usize> = out(&s).iter().map(|o| o.0).collect();
    assert_eq!(left, [35], "{:?}", out(&s));
    assert!(s.frames.iter().enumerate().all(|(n, f)| f.rotate == (n >= 30)), "{:?}", s.cuts);
    assert!(d.off(&s, at) < 0.3, "{}", d.off(&s, at));
    let b = s.balance.unwrap();
    assert!((0.7 * b[0] / (0.95 * b[1]) - 1.038).abs() < 0.03 && (0.6 * b[2] / (0.95 * b[1]) - 0.958).abs() < 0.03, "{b:?}");
    let mut day = Session::new(&d.dir, "2026-01-02", &d.dir, &d.dir, Rules::default(), s);
    for f in day.kept() {
        let [red, green, blue] = day.apart(f);
        // the red spot is on the one color and not on the other, which pulls a little
        let near = |a: (f64, f64), x: f64, y: f64| (a.0 - x).hypot(a.1 - y) < 0.25;
        assert!(near(red, 1.0, 0.6) && green == (0.0, 0.0) && near(blue, -1.2, -0.8), "{}: {red:?} {blue:?}", f.name);
    }
    let [red, blue] = day.colors_apart().unwrap();
    assert!((red - 1.17).abs() < 0.15 && (blue - 1.44).abs() < 0.15, "{red} {blue}");
    let joined = day.wanted(Stage::Align);
    day.rules.join_colors = false;
    assert!(day.kept().all(|f| day.apart(f) == [(0.0, 0.0); 3]) && day.wanted(Stage::Align) != joined);
}

#[test]
fn frames_of_other_sizes_are_used_if_they_cover_the_picture() {
    let light = |_: usize, x: f64, y: f64| {
        [soft(x.hypot(y), 40.0) * (1.0 - 0.3 * (-(y / 5.0).powi(2)).exp()) * (1.0 - 0.2 * (-((x - 9.0) / 6.0).powi(2)).exp()); 3]
    };
    let at = |n: usize| (130.0 + wander(n).0, 110.0 + wander(n).1);
    let d = Day::new("planet-sizes", (260, 220), 1, &at, &|_| false, &light);
    // most of them have a part of the sensor, some an even smaller one, and in some the planet is half as large
    let cut = |n: usize, (w, h): (usize, usize), (x, y): (usize, usize), step: usize| {
        let p = d.dir.join(format!("f_{n:03}.fits"));
        let (all_w, _, all) = sunlapse_stacks::fits::read(&p).unwrap();
        let part: Vec<f32> = (0..w * h).map(|i| all[(i / w * step + y) * all_w + i % w * step + x]).collect();
        let time = format!("'2026-01-02T03:{n:02}:00'");
        sunlapse_stacks::fits::write_planes(&p, w, h, &[&part], true, &[("DATE-OBS".into(), time, "".into())]).unwrap();
    };
    (0..6).for_each(|n| cut(n, (130, 120), (65, 50), 1));
    (6..10).for_each(|n| cut(n, (130, 110), (0, 0), 2));
    (20..60).for_each(|n| cut(n, (200, 170), (30, 25), 1));
    let s = scan::scan(&d.dir, &d.dir, &Rules { subject: Some(Subject::Planet), ..Rules::default() }, &|_, _| true).unwrap();
    assert_eq!((s.frames.len(), s.skipped.len()), (56, 4), "{:?}", s.skipped);
    let left = out(&s);
    assert_eq!(left.iter().map(|o| o.0).collect::<Vec<_>>(), (0..6).collect::<Vec<_>>(), "{left:?}");
    assert!(left.iter().all(|o| o.1.starts_with("too small: with this frame of 130 x 120")), "{left:?}");
    let mut day = Session::new(&d.dir, "2026-01-02", &d.dir, &d.dir, Rules::default(), s);
    let Size { w, h } = day.crop().0;
    assert!((180..=192).contains(&w) && (150..=162).contains(&h), "{w} x {h}");
    // every frame covers the picture, whatever its own size is
    let covered = |day: &Session| {
        let pts = scan::points(day.frames.iter().enumerate().filter(|(_, f)| f.verdict.keep));
        let (left, top, w, h) = limb_align::common(&sunlapse_core::crop::moves(&pts));
        let (first, size) = (pts[0], day.crop().0);
        assert!(size.w.abs_diff(w as u32) <= 2 && size.h.abs_diff(h as u32) <= 2, "{size:?} {w} x {h}");
        for p in &pts {
            let (x, y) = (left + p.x - first.x, top + p.y - first.y);
            assert!(x >= 0.0 && y >= 0.0 && x + w as f64 <= p.size.w as f64 && y + h as f64 <= p.size.h as f64);
        }
    };
    covered(&day);
    // the user can have the small ones all the same
    day.decide(&(0..6).collect::<Vec<_>>(), true, "");
    let Size { w, h } = day.crop().0;
    assert!((110..=122).contains(&w) && (100..=112).contains(&h), "{w} x {h}");
    covered(&day);
}
