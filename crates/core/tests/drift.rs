//! A day at an equatorial mount that is not aligned well, with only a part of the disc in the picture: the field turns by two degrees, and
//! the camera is upside down after the meridian flip. A mark has to stay on its spot, also when the Sun's axis leans towards us.

use disc_measure::{Body, Mark, North, Time, What};
use disc_roll::fake::{Shot, Sun};
use rayon::prelude::*;
use sunlapse_core::canvas::Canvas;
use sunlapse_core::overlay::{Laid, Noted};
use sunlapse_core::scan;
use sunlapse_core::session::{Session, Stage};

const N: usize = 36;
const NORTH: f64 = 24.0;

#[test]
fn a_mark_stays_on_its_spot() {
    let root = std::env::temp_dir().join(format!("sunlapse-drift-{}", std::process::id()));
    let dir = root.join("stacks/2026-09-08/Sun");
    std::fs::create_dir_all(&dir).unwrap();
    // 2026-09-08T09:00:00Z
    let begin = 1_788_858_000.0;
    let sky = Body::Sun.sky(Time(begin));
    assert!(sky.b0 > 7.0);
    let sun = Sun { seed: 5, north: NORTH, lean: sky.b0, structure: 0.7 };
    let hours = |i: usize| i as f64 / 6.0;
    let flipped = |i: usize| i >= 20;
    let roll = |i: usize| -0.4 * hours(i) + if flipped(i) { 0.6 } else { 0.0 };
    (0..N).into_par_iter().for_each(|i| {
        let k = i as f64;
        let (w, h) = (486, 368);
        let (x, y) = (250.0 + 5.0 * k.sin(), 2.0 + 4.0 * (1.7 * k).cos());
        let (x, y, turn) = if flipped(i) { (485.0 - x, 367.0 - y, 180.0) } else { (x, y, 0.0) };
        let shot = Shot { w, h, x, y, r: 307.0, roll: roll(i) + turn, hours: hours(i), blur: 1.0, noise: 0.008, seed: i as u32 };
        let data: Vec<f32> = sun.shot(&shot).iter().map(|v| (v * 0.7).min(1.0)).collect();
        let clock = (9 + i / 6, i % 6 * 10);
        let cards = [
            ("DATE-OBS", format!("'2026-09-08T{:02}:{:02}:00'", clock.0, clock.1)),
            ("EXPTIME", "0.007".into()),
            ("GAIN", "71".into()),
            ("KEPTBRIT", "0.999".into()),
        ]
        .map(|(k, v)| (k.to_string(), v, String::new()));
        let name = format!("stack_burst_{:02}{:02}00_Sun_b{i:03}.fits", clock.0, clock.1);
        sunlapse_stacks::fits::write(&dir.join(name), w, h, &data, true, &cards).unwrap();
    });

    let found = scan::scan(&root, &dir, &scan::Rules::default(), &|_, _| true).unwrap();
    std::fs::remove_dir_all(&root).unwrap();
    assert!(found.frames.iter().enumerate().all(|(i, f)| f.rotate == flipped(i)));
    println!("{:?} axis {:?}", found.frames.iter().map(|f| f.roll).collect::<Vec<_>>(), found.axis);
    // the artificial Sun turns as in a mirrored picture
    assert!((found.axis.unwrap() - NORTH).abs() < 6.0, "{:?}", found.axis);
    assert!(!scan::turns(&found.frames, scan::Derotate::Auto) && !scan::turns(&found.frames, scan::Derotate::On));

    let s = Session::new(&root, "2026-09-08", &root, &dir, scan::Rules::default(), found.clone());
    // a day of an earlier version takes over the angles, and nothing has to be made again
    let mut old = s.clone();
    old.frames.iter_mut().for_each(|f| f.roll = 0.0);
    (old.axis, old.field_known) = (None, false);
    let before = old.wanted(Stage::Finish);
    old.take_field(&found);
    assert_eq!((old.axis, old.field_known, old.wanted(Stage::Finish)), (s.axis, true, before));
    assert!(old.frames.iter().zip(&s.frames).all(|(a, b)| a.roll == b.roll));

    let canvas = Canvas::of(&s).unwrap();
    let north = Some(North::of_axis(NORTH, true, &sky));
    for at in [[0.1, 0.3], [-0.5, 0.45], [0.45, 0.6]] {
        let laid = Laid {
            marks: vec![Noted { mark: Mark { what: What::Place { at }, name: String::new() }, frame: s.frames[0].name.clone() }],
            north,
            frame: s.frames[0].name.clone(),
            ..Laid::default()
        };
        for i in [10, 19, 20, N - 1] {
            let d = s.drawn(&laid, &canvas, &s.frames[i]).unwrap();
            let What::Place { at: now } = d.contents.marks[0].what else { unreachable!() };
            let truth = moved(at, sky.b0, hours(i), roll(i));
            let off = (now[0] - truth[0]).hypot(now[1] - truth[1]);
            println!("{at:?} after {:.1} h: {:.4} of the radius off, moved by {:.3}", hours(i), off, (at[0] - truth[0]).hypot(at[1] - truth[1]));
            assert!(off < 0.003, "{at:?} frame {i}: {now:?} instead of {truth:?}");
        }
    }
}

/// Where the artificial Sun shows a place later (see `disc_roll::fake`).
fn moved(at: [f64; 2], lean: f64, hours: f64, roll: f64) -> [f64; 2] {
    let ((sn, cn), (sb, cb)) = (NORTH.to_radians().sin_cos(), lean.to_radians().sin_cos());
    let n = [sn * cb, -cn * cb, sb];
    let p = [at[0], at[1], (1.0 - at[0] * at[0] - at[1] * at[1]).sqrt()];
    let up: f64 = (0..3).map(|k| p[k] * n[k]).sum();
    let (s, c) = ((14.71 - 2.39 * up.powi(2) - 1.79 * up.powi(4) - 0.986) * hours / 24.0).to_radians().sin_cos();
    let cross = [n[1] * p[2] - n[2] * p[1], n[2] * p[0] - n[0] * p[2]];
    let q: [f64; 2] = std::array::from_fn(|k| p[k] * c + cross[k] * s + n[k] * up * (1.0 - c));
    let (s, c) = roll.to_radians().sin_cos();
    [q[0] * c - q[1] * s, q[0] * s + q[1] * c]
}
