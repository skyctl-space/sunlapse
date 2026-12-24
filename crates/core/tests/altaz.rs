//! A short day at an alt-azimuth mount, from the stacks to aligned pictures: the field's turning is found, and taken back in the right sense.

use disc_roll::fake::{Shot, Sun};
use sunlapse_core::{fits, scan};

const N: usize = 14;

/// How alike two pictures are around their middle, from -1 to 1.
fn alike(a: &[f32], b: &[f32], w: usize, r: f64) -> f64 {
    let mid = (w as f64 - 1.0) / 2.0;
    let inside: Vec<usize> = (0..w * w).filter(|i| ((i % w) as f64 - mid).hypot((i / w) as f64 - mid) < r).collect();
    let mean = |d: &[f32]| inside.iter().map(|i| d[*i] as f64).sum::<f64>() / inside.len() as f64;
    let (ma, mb) = (mean(a), mean(b));
    let sum = |x: &[f32], mx: f64, y: &[f32], my: f64| inside.iter().map(|i| (x[*i] as f64 - mx) * (y[*i] as f64 - my)).sum::<f64>();
    sum(a, ma, b, mb) / (sum(a, ma, a, ma) * sum(b, mb, b, mb)).sqrt()
}

#[test]
fn a_turning_field_is_found_and_taken_back() {
    let root = std::env::temp_dir().join(format!("sunlapse-altaz-{}", std::process::id()));
    let dir = root.join("stacks/2026-06-21/Sun");
    std::fs::create_dir_all(&dir).unwrap();
    let sun = Sun { seed: 5, north: 12.0, lean: 2.0, structure: 1.0 };
    let roll = |i: usize| 5.0 * i as f64;
    for i in 0..N {
        let k = i as f64;
        let (x, y) = (260.0 + 6.0 * k.sin(), 250.0 + 5.0 * (1.7 * k).cos());
        let shot = Shot { w: 520, h: 500, x, y, r: 200.0, roll: roll(i), hours: k / 20.0, blur: 1.0, noise: 0.008, seed: i as u32 };
        let data: Vec<f32> = sun.shot(&shot).iter().map(|v| (v * 0.7).min(1.0)).collect();
        let cards = [
            ("DATE-OBS", format!("'2026-06-21T10:{:02}:00'", 3 * i)),
            ("EXPTIME", "0.007".into()),
            ("GAIN", "71".into()),
            ("KEPTBRIT", "0.999".into()),
        ]
        .map(|(k, v)| (k.to_string(), v, String::new()));
        sunlapse_stacks::fits::write(&dir.join(format!("stack_burst_10{:02}00_Sun_b{i:03}.fits", 3 * i)), 520, 500, &data, true, &cards).unwrap();
    }

    let s = scan::scan(&root, &dir, &scan::Rules::default(), &|_, _| true).unwrap();
    assert!(s.frames.iter().all(|f| f.verdict.keep), "{:?}", s.frames.iter().map(|f| &f.verdict).collect::<Vec<_>>());
    for (i, f) in s.frames.iter().enumerate() {
        assert!((f.roll - roll(i)).abs() < 0.6, "frame {i}: {} instead of {}", f.roll, roll(i));
    }
    assert!(scan::turns(&s.frames, scan::Derotate::Auto) && !scan::turns(&s.frames, scan::Derotate::Off));

    let points: Vec<_> = scan::points(s.frames.iter().enumerate());
    let all: Vec<_> = points.iter().map(|p| (*p, s.frames[p.index].roll)).collect();
    let t = sunlapse_core::crop::turned(s.frames[0].size, 200.0, &all);
    let made = [0, N - 1].map(|i| {
        let (f, to) = (&s.frames[i], root.join(format!("{i}.fits")));
        fits::write_turned(&f.source, &to, (points[i].x, points[i].y), f.roll, &t, Default::default()).unwrap();
        let (w, h, d) = sunlapse_stacks::fits::read(&to).unwrap();
        assert_eq!((w as u32, h as u32), (t.size.w, t.size.h));
        assert_eq!(w, h, "a disc turned this far leaves a square");
        (w, d)
    });
    let c = alike(&made[0].1, &made[1].1, made[0].0, 150.0);
    assert!(c > 0.7, "{c}");
    std::fs::remove_dir_all(root).unwrap();
}
