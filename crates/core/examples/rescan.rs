//! Reads the stacks of a session again and tells what would be decided otherwise now: `rescan SESSION [FRAMES.json]`. It only
//! writes that file, with the new frames, to compare two versions. Used to check a
//! change of the scan against days that are known.

use sunlapse_core::{scan, session::Session};

fn main() {
    let s = Session::load(std::path::Path::new(&std::env::args().nth(1).expect("a session's folder"))).unwrap();
    let t = std::time::Instant::now();
    let n = scan::scan(&s.source, &s.stacks, &s.rules, &|_, _| true).unwrap();
    println!("{} frames in {:.0?}, {:?}, eclipse {}", n.frames.len(), t.elapsed(), n.subject, n.eclipse);
    println!("the field turned by {:.2}, the axis is at {:?}", scan::span(&n.frames), n.axis);
    if let Some(to) = std::env::args().nth(2) {
        std::fs::write(to, serde_json::to_vec(&n.frames).unwrap()).unwrap();
    }
    let (mut moved, mut same) = (vec![], 0);
    for f in &n.frames {
        let Some(o) = s.frames.iter().find(|o| o.name == f.name) else { continue };
        let far = o.disc.zip(f.disc).map_or(f64::from(o.disc.is_some() != f.disc.is_some()) * 999.0, |(a, b)| (a.x - b.x).hypot(a.y - b.y));
        moved.push(far);
        let what = [
            (far > 0.3).then(|| format!("moved by {far:.2}")),
            (o.quality.grade != f.quality.grade).then(|| format!("{:?} was {:?}", f.quality.grade, o.quality.grade)),
            (o.rotate != f.rotate).then(|| format!("turned: {}", f.rotate)),
            (!o.verdict.by_user && o.verdict.keep != f.verdict.keep)
                .then(|| format!("kept: {}; {}{}", f.verdict.keep, f.verdict.reason, o.verdict.reason)),
        ];
        let what: Vec<String> = what.into_iter().flatten().collect();
        if what.is_empty() {
            same += 1;
        } else {
            println!("{} {}", f.clock, what.join(", "));
        }
    }
    moved.sort_by(f64::total_cmp);
    println!("{same} the same; moved by {:.4} in the middle, at most {:.2}", moved[moved.len() / 2], moved[moved.len() - 1]);
}
