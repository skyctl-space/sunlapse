//! The list of days, and a small picture of each.

use crate::draft::{develop, Far, Wanted};
use crate::picture::{encode, narrow, FOLDER};
use crate::Review;
use anyhow::{ensure, Context, Result};
use image::{ImageReader, RgbImage};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use sunlapse_core::canvas::shrink;
use sunlapse_core::folder::{self, is_day};
use sunlapse_core::session::{self, fingerprint, Session, Stage};
use sunlapse_core::subject::{self, Subject};
use sunlapse_core::{fits, looks, scan, space};
use sunlapse_develop::Color;
use sunlapse_tools::{videos, Pipeline};

/// The width of a cover.
const WIDTH: usize = 480;

/// Covers of days that have no folder of their own yet.
#[derive(Default)]
pub struct Covers(Mutex<HashMap<PathBuf, Vec<u8>>>);

/// The day that a session is listed under: that of its first picture, or the one in the name of a folder, or the one when it was last changed.
pub fn day_of(s: &Session) -> String {
    if is_day(&s.date) {
        return s.date.clone();
    }
    let changed = || s.dir.join(session::FILE).metadata().and_then(|m| m.modified()).ok();
    let day = s.pictures.as_ref().and_then(|p| p.day.clone());
    let named = || folder::day_in(&videos::videos_of(&s.stacks).unwrap_or_else(|| s.stacks.clone()));
    day.or_else(named).or_else(|| changed().map(|t| chrono::DateTime::<chrono::Local>::from(t).format("%Y-%m-%d").to_string())).unwrap_or_default()
}

/// The bytes of all files in a folder and in those inside it.
fn below(dir: &Path) -> u64 {
    let all = std::fs::read_dir(dir).into_iter().flatten().flatten();
    all.map(|e| match e.file_type() {
        Ok(t) if t.is_dir() => below(&e.path()),
        Ok(t) if t.is_file() => e.metadata().map_or(0, |m| m.len()),
        _ => 0,
    })
    .sum()
}

fn file_name(p: &Path) -> String {
    p.file_name().unwrap_or_default().to_string_lossy().to_string()
}

/// What a day shows, in one or two words.
fn title(subject: Subject, names: &[String]) -> String {
    match subject {
        Subject::Sun => "Sun".into(),
        Subject::Moon => "Moon".into(),
        Subject::Planet => subject::planet_in(names).unwrap_or_else(|| "Planet".into()),
    }
}

/// What the window tells of a day in the list, and at the top when it is open.
pub fn about(s: &Session) -> Value {
    let video = s.in_video.as_ref().filter(|_| Pipeline::video(s).is_file());
    let mut names = vec![file_name(&s.stacks), s.date.clone()];
    names.extend(s.stacks.parent().map(file_name));
    names.extend(s.frames.first().map(|f| f.name.clone()));
    let clock = |f: Option<&session::Frame>| f.map(|f| f.clock.clone()).filter(|c| !s.is_numbered() && !c.is_empty());
    let kind = match (&s.pictures, videos::made(&s.stacks)) {
        (None, _) => "skyctl",
        (_, Some(_)) => "videos",
        _ => "folder",
    };
    let same = || s.first_stale().is_none() && videos::to_stack(s).0.is_empty();
    json!({
        "day": day_of(s), "title": title(s.subject, &names), "from": clock(s.kept().next()), "to": clock(s.kept().last()), "kind": kind,
        "new": s.new_stacks(),
        "exposures": s.frames.iter().map(|f| 1 + f.more.len()).max(), "kept": s.kept().count(),
        "state": match video { None => "draft", Some(_) if same() => "done", _ => "changed" },
        "seconds": video.map(|v| v.frames.len() as f64 / v.fps.unwrap_or(s.video.fps)),
    })
}

/// The frame that stands for a day: one in the middle.
fn face(s: &Session) -> Option<&session::Frame> {
    let made = s.kept().filter(|f| s.path(Stage::Finish, &f.name).is_file()).collect::<Vec<_>>();
    let all = if made.is_empty() { s.kept().collect() } else { made };
    all.get(all.len() / 2).copied()
}

fn has_cover(s: &Session) -> bool {
    face(s).is_some_and(|f| s.path(Stage::Finish, &f.name).is_file() || f.source.is_file()) || last_cover(s).is_some()
}

fn last_cover(s: &Session) -> Option<PathBuf> {
    let all = std::fs::read_dir(s.dir.join(FOLDER)).ok()?.flatten().map(|e| e.path());
    all.filter(|p| file_name(p).starts_with("cover-") && file_name(p).ends_with(".jpg")).max_by_key(|p| p.metadata().and_then(|m| m.modified()).ok())
}

fn make(s: &Session) -> Result<Vec<u8>> {
    let f = face(s).context("there is no frame")?;
    let made = s.path(Stage::Finish, &f.name);
    let key = if made.is_file() { s.made(Stage::Finish, &f.name).unwrap_or("").to_string() } else { s.wanted(Stage::Finish) };
    let file = s.dir.join(FOLDER).join(format!("cover-{}.jpg", fingerprint([key.as_bytes(), f.name.as_bytes()])));
    if let Ok(b) = std::fs::read(&file) {
        return Ok(b);
    }
    let bytes = if made.is_file() {
        let i = ImageReader::open(&made)?.with_guessed_format()?.decode()?.into_rgb8();
        encode(&narrow(&i, WIDTH as u32), 84)?
    } else if f.source.is_file() {
        let (w, h, d) = fits::read_frame(f, s.light.gain(&f.quality))?;
        let k = (w / WIDTH).max(1);
        let (w, h, d) = shrink((w, h, &d), k);
        let disc = s.round_in_stack(f).map(|r| sunlapse_develop::Round { x: r.x / k as f64, y: r.y / k as f64, r: r.r / k as f64 });
        let (sharpening, color) = s.in_use().map_or_else(|_| looks::usual(s), |p| (p.sharpening, p.color));
        rgb(develop(&d, (w, h), &Wanted { sharpening, color, far: Far::Finished }, k, disc), w)?
    } else {
        return Ok(std::fs::read(last_cover(s).context("there is no picture of this day")?)?);
    };
    std::fs::create_dir_all(s.dir.join(FOLDER))?;
    if let Some(old) = last_cover(s) {
        let _ = std::fs::remove_file(old);
    }
    std::fs::write(file, &bytes)?;
    Ok(bytes)
}

/// Takes the green out of a stack from a color camera: it has the balance that its session will find on all frames, from this one alone.
fn neutral(d: &mut [f32], n: usize, title: &str) {
    if n == 0 || d.len() != 3 * n {
        return;
    }
    let light: Vec<f32> = (0..n).map(|i| (d[i] + d[n + i] + d[2 * n + i]) / 3.0).collect();
    let top = light.iter().copied().fold(0f32, f32::max);
    let Some(tint) = subject::tint(d, &light, top) else { return };
    let names = [title.to_string()];
    let gains = subject::balance(tint, Subject::named(&names).unwrap_or_default(), subject::color_of(&names));
    for (plane, gain) in d.chunks_mut(n).zip(gains) {
        let sky = subject::sky(plane);
        plane.iter_mut().for_each(|v| *v = (*v - sky) * gain as f32);
    }
}

fn rgb(d: Vec<u8>, w: usize) -> Result<Vec<u8>> {
    let h = d.len() / 3 / w.max(1);
    encode(&RgbImage::from_raw(w as u32, h as u32, d).context("the picture has a wrong size")?, 84)
}

impl Review {
    /// The days that have a session or stacks on a connected drive, the latest first.
    pub(crate) fn days(&self) -> Result<Value> {
        let mut days: BTreeMap<String, Value> = BTreeMap::new();
        let made = self.config().made()?;
        for s in &made {
            let video = s.in_video.as_ref().map(|v| v.at).filter(|_| Pipeline::video(s).is_file());
            let folder = s.pictures.as_ref().map(|_| &s.stacks);
            let mut day = about(s);
            let more = json!({ "session": true, "stacks": s.frames.len(), "video": video, "folder": folder, "cover": has_cover(s) });
            day.as_object_mut().into_iter().for_each(|d| d.extend(more.as_object().cloned().unwrap_or_default()));
            days.insert(s.date.clone(), day);
        }
        for r in self.config().recorded(&made) {
            if let Some(known) = days.get_mut(&r.day) {
                known["stacks"] = json!(r.count);
                continue;
            }
            let files = scan::stacks_in(&r.stacks);
            let clock = |p: Option<&PathBuf>| p.and_then(|p| scan::clock_of(p));
            // the lanes of a round are beside each other
            let lanes = files.first().and_then(|f| f.parent()).filter(|p| file_name(p).starts_with("lane-")).and_then(Path::parent);
            let lanes = lanes
                .and_then(|p| std::fs::read_dir(p).ok())
                .map_or(1, |d| d.flatten().filter(|e| e.file_name().to_string_lossy().starts_with("lane-")).count());
            days.insert(
                r.day,
                json!({
                    "session": false, "stacks": r.count, "video": null, "folder": null, "day": r.date, "title": r.title, "from": clock(files.first()), "to": clock(files.last()),
                    "kind": "skyctl", "exposures": lanes, "kept": r.count, "new": 0, "state": "new", "seconds": null, "cover": !files.is_empty(),
                }),
            );
        }
        let mut days: Vec<(String, Value)> = days.into_iter().collect();
        // of one date the latest first, too
        let text = |v: &Value| v.as_str().unwrap_or("").to_string();
        days.sort_by_key(|(name, v)| (text(&v["day"]), text(&v["from"]), name.clone()));
        let named = |(d, mut v): (String, Value)| {
            v["date"] = json!(d);
            v
        };
        Ok(days.into_iter().rev().map(named).collect())
    }

    /// What belongs to a day and nothing else: its folder, and that of the stacks if SunLapse made them. Pictures and videos that somebody recorded
    /// are never among it.
    fn belongings(&self, date: &str) -> Result<(Session, Vec<PathBuf>)> {
        let (config, dir) = (self.config(), self.dir(date)?);
        space::check_mounted(&dir)?;
        ensure!(Session::exists(&dir), "there is no day {date}");
        let s = config.session(&dir)?;
        let theirs = [Some(s.source.clone()), Some(s.stacks.clone()), videos::videos_of(&s.stacks)];
        ensure!(!theirs.iter().flatten().any(|p| p.starts_with(&dir)), "{} also has pictures that SunLapse did not make", dir.display());
        let own = |p: &Path| p.parent() == config.stacks_dir().ok().as_deref() && videos::made(p).is_some_and(|m| !m.videos.starts_with(p));
        let stacks = Some(s.stacks.clone()).filter(|p| own(p) && !config.made().is_ok_and(|all| all.iter().any(|o| o.dir != dir && o.stacks == *p)));
        Ok((s, std::iter::once(dir).chain(stacks).collect()))
    }

    /// What removing a day takes away and what it leaves.
    pub(crate) fn remains(&self, date: &str) -> Result<Value> {
        let (s, all) = self.belongings(date)?;
        let left = videos::videos_of(&s.stacks).filter(|_| all.len() > 1).unwrap_or(s.stacks.clone());
        let video = Pipeline::video(&s).is_file();
        Ok(
            json!({ "folder": all[0], "bytes": all.iter().map(|p| below(p)).sum::<u64>(), "video": video, "stacks": all.len() > 1, "left": left, "recorded": s.pictures.is_none() }),
        )
    }

    /// Takes a day out of the list: everything SunLapse made of it goes to the Trash.
    pub(crate) fn remove(&self, date: &str) -> Result<Value> {
        ensure!(!self.is_busy(), "Wait until the present work is done");
        let (_, all) = self.belongings(date)?;
        // a trial may still write into it
        self.close();
        space::trash(&all)?;
        *crate::lock(&self.open) = None;
        self.live.clear();
        self.days()
    }

    /// A small picture that stands for the day: from its video, else with its adjustments, else the stack from its middle in grey.
    pub(crate) fn cover(&self, date: &str) -> Result<Vec<u8>> {
        // before a folder for the days is chosen there are none
        if let Some(dir) = self.dir(date).ok().filter(|d| Session::exists(d)) {
            return make(&self.config().session(&dir)?);
        }
        let r = self.config().recorded_as(None, date)?;
        let all = scan::stacks_in(&r.stacks);
        let file = all.get(all.len() / 2).context("there are no stacks")?;
        let known = crate::lock(&self.covers.0).get(file).cloned();
        if let Some(b) = known {
            return Ok(b);
        }
        let (w, h, d) = sunlapse_core::picture::read_all(file)?;
        let (w, h, mut d) = shrink((w, h, &d), (w / WIDTH).max(1));
        let top = d.iter().copied().fold(0f32, f32::max).max(1e-9);
        d.iter_mut().for_each(|v| *v /= top);
        neutral(&mut d, w * h, &r.title);
        let bytes = rgb(Color::natural().apply(&d, w, h), w)?;
        crate::lock(&self.covers.0).insert(file.clone(), bytes.clone());
        Ok(bytes)
    }
}
