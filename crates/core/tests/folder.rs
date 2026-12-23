//! A folder of pictures from another program: its order, its times, and what depends on them.

use disc_roll::fake::{Shot, Sun};
use sunlapse_core::folder::Sort;
use sunlapse_core::scan::{self, Rules};

const N: usize = 14;

/// Writes the pictures of a turning Sun, one every three minutes, as TIFF with 16 bits.
fn write(dir: &std::path::Path, name: &dyn Fn(usize) -> String) {
    std::fs::create_dir_all(dir).unwrap();
    let sun = Sun { seed: 5, north: 12.0, lean: 2.0, structure: 1.0 };
    for i in 0..N {
        let k = i as f64;
        let (x, y) = (260.0 + 6.0 * k.sin(), 250.0 + 5.0 * (1.7 * k).cos());
        let shot = Shot { w: 520, h: 500, x, y, r: 200.0, roll: 5.0 * k, hours: k / 20.0, blur: 1.0, noise: 0.008, seed: i as u32 };
        let data: Vec<u16> = sun.shot(&shot).iter().map(|v| (v * 45000.0).clamp(0.0, 65535.0) as u16).collect();
        let mut t = tiff::encoder::TiffEncoder::new(std::fs::File::create(dir.join(name(i))).unwrap()).unwrap();
        t.write_image::<tiff::encoder::colortype::Gray16>(520, 500, &data).unwrap();
    }
}

#[test]
fn pictures_without_times_are_numbered_and_the_field_is_measured_once_their_distance_is_told() {
    let dir = std::env::temp_dir().join(format!("sunlapse-folder-{}", std::process::id()));
    write(&dir, &|i| format!("sun_{}.tif", i + 1));
    let look = |rules: &Rules| scan::scan(&dir, &dir, rules, &|_, _| true).unwrap();
    let s = look(&Rules::default());
    let p = s.pictures.clone().unwrap();
    assert_eq!((p.by, p.can, p.day), (Sort::Name, vec![Sort::Name, Sort::File], None));
    assert_eq!(s.frames.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), (1..=N).map(|i| format!("sun_{i}")).collect::<Vec<_>>());
    assert_eq!((s.frames[0].clock.as_str(), s.frames[N - 1].clock.as_str()), ("1", "14"));
    assert!(s.frames.iter().all(|f| f.verdict.keep && f.disc.unwrap().fitted), "{:?}", s.frames);
    assert!(scan::is_whole(&s.frames) && scan::span(&s.frames) == 0.0);
    let s = look(&Rules { minutes: Some(3.0), ..Rules::default() });
    for (i, f) in s.frames.iter().enumerate() {
        assert!((f.roll - 5.0 * i as f64).abs() < 0.6, "frame {i}: {}", f.roll);
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_time_in_the_names_is_used_and_another_order_can_be_chosen() {
    let dir = std::env::temp_dir().join(format!("sunlapse-clock-{}", std::process::id())).join("2026-06-21");
    // written so that the names alone would give the wrong order
    write(&dir, &|i| format!("{}_10_{:02}_00_g4_ap99.tif", if i % 2 == 0 { "a" } else { "b" }, 3 * i));
    std::fs::write(dir.join("bad.tif"), "nothing").unwrap();
    let look = |rules: &Rules| scan::scan(&dir, &dir, rules, &|_, _| true);
    let s = look(&Rules::default()).unwrap();
    // the damaged one has no part in it
    let p = s.pictures.clone().unwrap();
    assert_eq!((p.by, p.day.as_deref(), s.skipped.len()), (Sort::Clock, Some("2026-06-21"), 1));
    assert_eq!((s.frames[1].clock.as_str(), s.frames[1].time - s.frames[0].time), ("100300", 180.0));
    assert!((scan::span(&s.frames) - 65.0).abs() < 1.0);
    let s = look(&Rules { sort: Some(Sort::Name), ..Rules::default() }).unwrap();
    assert!(s.frames[..N / 2].iter().all(|f| f.name.starts_with('a')) && s.frames[1].clock == "2");
    std::fs::remove_dir_all(dir.parent().unwrap()).unwrap();
}
