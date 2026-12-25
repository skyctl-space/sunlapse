//! Reads a folder of pictures as the app does and tells how each one is judged: `judge FOLDER`. It writes nothing.

use sunlapse_core::scan::{scan, Rules};

fn main() {
    let dir = std::path::PathBuf::from(std::env::args().nth(1).expect("a folder"));
    let t = std::time::Instant::now();
    let s = scan(&dir, &dir, &Rules::default(), &|_, _| true).unwrap();
    println!(
        "{} frames in {:.1?}, {:?}, colored {}, eclipse {}, balance {:?}",
        s.frames.len(),
        t.elapsed(),
        s.subject,
        s.colored,
        s.eclipse,
        s.balance
    );
    for f in &s.frames {
        let (q, d) = (&f.quality, f.disc.map_or((0.0, 0.0, 0.0), |d| (d.x, d.y, d.r)));
        let kept = if f.verdict.keep { "kept" } else { "out" };
        println!(
            "{} {kept:4} {:6} level {:.4} sharp {:.2e} disc {:.1} {:.1} {:.1} {:?} {}",
            f.clock, q.grade, q.level, q.sharp, d.0, d.1, d.2, f.apart, f.verdict.reason
        );
    }
}
