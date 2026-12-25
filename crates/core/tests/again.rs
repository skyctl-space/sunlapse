//! A day that is still being recorded: only what is new is read, and all of it is judged together as if it was read at once.

use disc_roll::fake::{Shot, Sun};
use std::path::{Path, PathBuf};
use sunlapse_core::scan::{self, Rules, Scan};

fn write(dir: &Path, i: usize) -> PathBuf {
    let sun = Sun { seed: 5, north: 12.0, lean: 2.0, structure: 1.0 };
    let k = i as f64;
    let (x, y) = (260.0 + 6.0 * k.sin(), 250.0 + 5.0 * (1.7 * k).cos());
    let light = if i == 9 { 0.2 } else { 0.7 };
    let shot = Shot { w: 520, h: 500, x, y, r: 200.0, roll: 5.0 * k, hours: k / 20.0, blur: 1.0, noise: 0.008, seed: i as u32 };
    let data: Vec<f32> = sun.shot(&shot).iter().map(|v| (v * light).min(1.0)).collect();
    let cards =
        [("DATE-OBS", format!("'2026-06-21T10:{:02}:00'", 3 * i)), ("EXPTIME", "0.007".into()), ("GAIN", "71".into()), ("KEPTBRIT", "0.999".into())]
            .map(|(k, v)| (k.to_string(), v, String::new()));
    let to = dir.join(format!("stack_burst_10{:02}00_Sun_b{i:03}.fits", 3 * i));
    sunlapse_stacks::fits::write(&to, 520, 500, &data, true, &cards).unwrap();
    to
}

fn told(s: &Scan) -> String {
    serde_json::to_string(&(&s.frames, &s.skipped)).unwrap()
}

#[test]
fn only_new_pictures_are_read() {
    let root = std::env::temp_dir().join(format!("sunlapse-again-{}", std::process::id()));
    let dir = root.join("stacks/2026-06-21/Sun");
    std::fs::create_dir_all(&dir).unwrap();
    let look = || scan::scan(&root, &dir, &Rules::default(), &|_, _| true).unwrap();
    let first: Vec<PathBuf> = (0..8).map(|i| write(&dir, i)).collect();
    assert_eq!(look().frames.len(), 8);

    // rubbish that looks like the same file: nobody looks into it again
    let bytes = std::fs::read(&first[3]).unwrap();
    let time = first[3].metadata().unwrap().modified().unwrap();
    std::fs::write(&first[3], vec![b' '; bytes.len()]).unwrap();
    std::fs::File::options().append(true).open(&first[3]).unwrap().set_modified(time).unwrap();
    (8..12).for_each(|i| drop(write(&dir, i)));
    let s = look();
    assert_eq!((s.frames.len(), s.skipped.len()), (12, 0));
    // a dark one among the new ones is judged by the old ones
    assert!(!s.frames[9].verdict.keep && s.frames.iter().filter(|f| f.verdict.keep).count() == 11);

    // once it was changed it is read, and is no picture
    let later = time + std::time::Duration::from_secs(60);
    std::fs::File::options().append(true).open(&first[3]).unwrap().set_modified(later).unwrap();
    assert_eq!(look().skipped.len(), 1);
    std::fs::write(&first[3], bytes).unwrap();
    let again = look();
    assert_eq!(told(&again), told(&s));

    // another day in between, and everything is read once more: it says the same
    let other = root.join("stacks/2026-06-22/Sun");
    std::fs::create_dir_all(&other).unwrap();
    write(&other, 0);
    scan::scan(&root, &other, &Rules::default(), &|_, _| true).unwrap();
    assert_eq!(told(&look()), told(&s));
    std::fs::remove_dir_all(root).unwrap();
}
