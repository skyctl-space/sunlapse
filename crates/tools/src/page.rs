//! A web page with the video and a line of the day to play it and to drag through it (ADR 0040). It is a folder that works from a disk as well as from
//! a web site, and needs nothing else.

use crate::export::{self, Export, Source};
use crate::process;
use crate::render::{part, put_in_place};
use anyhow::{Context, Result};
use serde_json::json;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use sunlapse_core::folder::is_day;
use sunlapse_core::session::Session;
use sunlapse_core::subject::Subject;

const PAGE: &str = include_str!("../assets/page.html");
/// The page itself, in its folder.
pub const INDEX: &str = "index.html";
const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

/// What it is called if nobody says anything else: "The Sun, 24 December 2026".
pub fn title(s: &Session) -> String {
    let what = match s.subject {
        Subject::Sun => "The Sun",
        Subject::Moon => "The Moon",
        Subject::Planet => "Timelapse",
    };
    let part = |n: usize| s.date.split('-').nth(n).and_then(|v| v.parse::<usize>().ok());
    match (s.date.len(), part(0), part(1).and_then(|m| MONTHS.get(m.wrapping_sub(1))), part(2)) {
        (10, Some(year), Some(month), Some(day)) => format!("{what}, {day} {month} {year}"),
        // a day that was made from a folder of pictures has a name instead
        _ => s.date.clone(),
    }
}

fn escaped(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Every frame of the day with its time in seconds since midnight, which goes on after 24 hours, or its number.
fn times(s: &Session) -> Vec<u32> {
    if s.is_numbered() {
        return (1..=s.frames.len() as u32).collect();
    }
    let (mut before, mut days) = (0, 0);
    let clock = |c: &str| {
        let n: u32 = c.parse().unwrap_or(0);
        n / 10000 * 3600 + n / 100 % 100 * 60 + n % 100
    };
    let mut one = |c: &str| {
        let t = clock(c);
        // it is the next day only if it is much earlier; two stacks may also be in the wrong order by some seconds
        if t + 43200 < before {
            days += 1;
        }
        before = t;
        t + days * 86400
    };
    s.frames.iter().map(|f| one(&f.clock)).collect()
}

/// The text of the page. `fps` is how many frames of the day are shown in a second.
fn text(s: &Session, how: &Export, fps: f64) -> String {
    let mut times = times(s);
    // for another zone all times are in UTC, from the midnight before: those of the place would tell where it is
    let zone = how.page.as_ref().and_then(|p| p.zone.as_ref()).filter(|_| s.knows_utc());
    let midnight = zone.and(s.frames.first()).map(|f| {
        let (first, was) = (f.time.max(0.0) as u64, times[0]);
        times.iter_mut().for_each(|t| *t = (first % 86400) as u32 + t.saturating_sub(was));
        first / 86400 * 86400
    });
    let inside = |name: &String| s.in_video.as_ref().is_some_and(|v| v.frames.contains(name));
    let most = s.frames.iter().filter(|f| inside(&f.name)).map(|f| f.quality.sharp).fold(0.0, f64::max);
    let part = |v: f64| if most > 0.0 { (v / most).clamp(0.0, 1.0) } else { 0.5 };
    let all: Vec<_> = (s.frames.iter().zip(&times))
        .map(|(f, t)| if inside(&f.name) { json!([t, (part(f.quality.sharp) * 100.0).round() / 100.0]) } else { json!([t]) })
        .collect();
    let flips: Vec<u32> = (s.frames.windows(2).zip(&times[1..])).filter(|(f, _)| f[0].rotate != f[1].rotate).map(|(_, t)| *t).collect();
    let title = how.page.as_ref().map(|p| p.title.trim()).filter(|t| !t.is_empty());
    // without a title of the user's the page writes its own, in the language of whoever looks at it
    let of = title.is_none().then_some(&s.date).filter(|d| is_day(d)).map(|d| json!([s.subject, d]));
    // it is inside of a script, which must not end early
    let data = json!({ "fps": fps, "clock": !s.is_numbered(), "zone": zone, "midnight": midnight, "of": of, "all": all, "flips": flips })
        .to_string()
        .replace('<', "\\u003c");
    let title = title.map_or_else(|| self::title(s), str::to_string);
    let shape = format!("{:.4}", how.width as f64 / how.height as f64);
    // the title is last, so that nothing in it is taken for a place to fill in
    PAGE.replace("{{SHAPE}}", &shape).replace("{{DATA}}", &data).replace("{{TITLE}}", &escaped(&title))
}

/// Makes the page in the folder `to`. What else is in there stays, and the old page stays whole until the new video is there.
pub fn make(ffmpeg: &Path, s: &Session, from: &Source, how: &Export, to: &Path, stop: &AtomicBool, progress: &dyn Fn(f64)) -> Result<()> {
    let new = !to.exists();
    std::fs::create_dir_all(to).with_context(|| format!("cannot make the folder {}", to.display()))?;
    let r = fill(ffmpeg, s, from, how, to, stop, progress);
    if r.is_err() && new {
        // only what is empty goes
        let _ = std::fs::remove_dir(to);
    }
    r
}

fn fill(ffmpeg: &Path, s: &Session, from: &Source, how: &Export, to: &Path, stop: &AtomicBool, progress: &dyn Fn(f64)) -> Result<()> {
    let [video, poster, index]: [PathBuf; 3] = ["video.mp4", "poster.jpg", INDEX].map(|n| to.join(n));
    export::export(ffmpeg, from, how, &video, stop, progress)?;
    let mut c = process::command(ffmpeg);
    c.args(["-hide_banner", "-loglevel", "error", "-nostdin", "-y", "-i"]).arg(&video);
    c.args(["-frames:v", "1", "-q:v", "3", "-update", "1"]).arg(part(&poster));
    put_in_place(process::run(&mut c, stop, |_| {}), &poster)?;
    let written = std::fs::write(part(&index), text(s, how, how.fps.unwrap_or(from.fps))).context("cannot write the page");
    put_in_place(written, &index)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::export::Page;
    use sunlapse_core::crop::Size;
    use sunlapse_core::folder::{Pictures, Sort};
    use sunlapse_core::scan::{Rules, Scan};
    use sunlapse_core::session::{Frame, InVideo, Quality, Verdict};

    fn day(date: &str, clocks: &[(&str, f64)], out: &[&str]) -> Session {
        let frame = |c: &(&str, f64)| Frame {
            name: c.0.into(),
            clock: c.0.into(),
            source: "none".into(),
            more: vec![],
            obs: String::new(),
            time: 0.0,
            size: Size { w: 400, h: 300 },
            quality: Quality { sharp: c.1, ..Quality::default() },
            disc: None,
            segment: 0,
            rotate: false,
            roll: 0.0,
            apart: None,
            way: None,
            part: None,
            verdict: Verdict::keep(),
        };
        let (none, scan) = (Path::new("none"), Scan { frames: clocks.iter().map(frame).collect(), ..Scan::default() });
        let mut s = Session::new(none, date, none, none, Rules::default(), scan);
        let frames = clocks.iter().filter(|c| !out.contains(&c.0)).map(|c| c.0.to_string()).collect();
        s.in_video = Some(InVideo { frames, ..InVideo::default() });
        s
    }

    #[test]
    fn a_page_has_every_frame_with_its_time_over_midnight() {
        let mut s = day("2026-12-24", &[("235950", 2.0), ("235940", 1.0), ("000010", 4.0), ("000050", 1.0)], &["000050"]);
        s.frames[2].rotate = true;
        s.frames[3].rotate = true;
        let how = Export { width: 1200, height: 800, page: Some(Page { title: " ".into(), zone: None }), ..Export::default() };
        let t = text(&s, &how, 20.0);
        // the last one is not in the video, and has no sharpness
        assert!(t.contains(r#""all":[[86390,0.5],[86380,0.25],[86410,1.0],[86450]]"#), "{t}");
        assert!(t.contains(r#""flips":[86410]"#) && t.contains(r#""fps":20.0"#) && t.contains("aspect-ratio:1.5000"));
        assert!(t.contains("<title>The Sun, 24 December 2026</title>") && !t.contains("{{"));
    }

    #[test]
    fn times_are_told_in_another_zone_if_they_are_known_in_utc() {
        let mut s = day("2026-12-24", &[("235950", 1.0), ("000010", 1.0)], &[]);
        s.frames[0].time = 1_798_178_390.0;
        let text = |s: &Session, zone: Option<&str>| {
            text(s, &Export { page: Some(Page { zone: zone.map(str::to_string), ..Page::default() }), ..Export::default() }, 24.0)
        };
        assert!(text(&s, None).contains(r#""midnight":null,"of":["sun","2026-12-24"],"zone":null"#));
        // 05:59:50 in UTC, and nothing of the time at the place
        let t = text(&s, Some("Europe/Madrid"));
        assert!(
            t.contains(r#""all":[[21590,1.0],[21610,1.0]]"#)
                && t.contains(r#""midnight":1798156800,"of":["sun","2026-12-24"],"zone":"Europe/Madrid""#),
            "{t}"
        );
        s.pictures = Some(Pictures { by: Sort::Clock, can: vec![], day: None });
        assert!(text(&s, Some("Europe/Madrid")).contains(r#""zone":null"#));
        let bad = |z: &str| Export { page: Some(Page { zone: Some(z.into()), ..Page::default() }), ..Export::default() }.check().is_err();
        assert!(bad("") && bad("Europe/Madrid\"") && !bad("viewer") && !bad("Etc/GMT+6"));
    }

    #[test]
    fn a_title_is_only_text() {
        let s = day("Eclipse", &[("120000", 1.0)], &[]);
        assert_eq!(title(&s), "Eclipse");
        let t = text(&s, &Export { page: Some(Page { title: "</title><script>\"{{DATA}}\" & more".into(), zone: None }), ..Export::default() }, 24.0);
        assert!(t.contains("<h1>&lt;/title&gt;&lt;script&gt;&quot;{{DATA}}&quot; &amp; more</h1>"), "{t}");
        assert_eq!(t.matches("<script>").count(), 1);
    }
}
