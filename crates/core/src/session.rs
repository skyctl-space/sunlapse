//! A session: one day's timelapse, in one folder, described by `session.json`. It remembers every decision and what each stage was made
//! from, so a change re-runs only what depends on it.

use crate::crop::{self, Size};
use crate::folder::Pictures;
use crate::looks::{self, Looks, Used};
use crate::overlay::Laid;
use crate::part::Part;
use crate::scan::{Cut, Rules};
use crate::start::{Earlier, Pair, Start};
use crate::subject::{Subject, Turning};
use anyhow::{bail, ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use sunlapse_develop::Round;

pub const FILE: &str = "session.json";
const VERSION: u32 = 1;
/// Version 0.1 kept frames here that it had made only to try settings on.
pub const TRIES: &str = ".tries";
/// Two writers in one program (a run and the window) take turns.
static WRITING: Mutex<()> = Mutex::new(());

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Disc {
    pub x: f64,
    pub y: f64,
    pub r: f64,
    /// Fitted to the stack's own limb with the session's radius; otherwise only a rough position.
    pub fitted: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Quality {
    /// `good`, `soft`, `noisy`, `patchy`, `dim`, `dark`, or empty when there were too few frames to compare.
    pub grade: String,
    pub score: u8,
    pub reason: String,
    pub level: f64,
    pub sharp: f64,
    pub peak: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Verdict {
    pub keep: bool,
    /// Decided by the user; a new automatic run never changes it.
    pub by_user: bool,
    pub reason: String,
}

impl Verdict {
    pub fn keep() -> Verdict {
        Verdict { keep: true, by_user: false, reason: String::new() }
    }
    pub fn auto(reason: String) -> Verdict {
        Verdict { keep: false, by_user: false, reason }
    }
}

/// A longer exposure of the same moment as a stack (ADR 0021).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Exposure {
    pub source: PathBuf,
    /// How many times longer it is, when the recorder's notes tell.
    pub times: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Frame {
    /// The stack's file name without its extension.
    pub name: String,
    /// The local time in the file name, HHMMSS: how frames are named to people. Pictures without times have their number, from 1.
    pub clock: String,
    pub source: PathBuf,
    /// Longer exposures that are put together with it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub more: Vec<Exposure>,
    pub obs: String,
    pub time: f64,
    pub size: Size,
    pub quality: Quality,
    pub disc: Option<Disc>,
    pub segment: usize,
    pub rotate: bool,
    /// By how many degrees the field has turned since the first frame, clockwise as it is seen, besides `rotate`.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub roll: f64,
    /// How far red and blue lie beside green in the stack, to the right and down, in pixels.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub apart: Option<[(f64, f64); 2]>,
    pub verdict: Verdict,
    /// How SunLapse stacked it from a video. Without that it is the stack of another program, or only a rough one to begin with (ADR 0028).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub way: Option<String>,
    /// Where the picture is in its file, when only a part of that is used. `size` and `disc` are those of the part.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part: Option<Part>,
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Stage {
    Blink,
    Align,
    Calibrate,
    Finish,
    Render,
}

impl Stage {
    pub const ALL: [Stage; 5] = [Stage::Blink, Stage::Align, Stage::Calibrate, Stage::Finish, Stage::Render];

    /// The stage's folder; the videos go in the session's own.
    pub fn folder(self) -> Option<&'static str> {
        match self {
            Stage::Blink => Some("blinked"),
            Stage::Align => Some("aligned"),
            Stage::Calibrate => Some("calibrated"),
            Stage::Finish => Some("processed"),
            Stage::Render => None,
        }
    }

    pub fn file(self, frame: &str) -> String {
        match self {
            Stage::Blink => format!("{frame}.fits"),
            Stage::Align => format!("{frame}_aligned.fit"),
            Stage::Calibrate => format!("{frame}_aligned_out.fit"),
            Stage::Finish => format!("{frame}_aligned_out.jpeg"),
            Stage::Render => format!("{frame}.mov"),
        }
    }
}

impl std::fmt::Display for Stage {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(match self {
            Stage::Blink => "blink",
            Stage::Align => "align",
            Stage::Calibrate => "calibrate",
            Stage::Finish => "finish",
            Stage::Render => "render",
        })
    }
}

/// What a stage was made from, and for which frames. Sharpening and coloring can have several of these: a run that was stopped leaves some
/// frames with new settings and the others with old ones.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Done {
    pub stage: Stage,
    pub key: String,
    pub frames: BTreeSet<String>,
}

/// How brightness is made the same over the day (ADR 0006): every frame is multiplied by `level / its own level / peak`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Light {
    pub level: f64,
    pub peak: f64,
    pub even: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Video {
    pub fps: f64,
}

impl Default for Video {
    fn default() -> Video {
        Video { fps: 24.0 }
    }
}

/// What the finished video has, to compare with what is decided now.
#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct InVideo {
    /// The keys of its sharpened and colored pictures.
    pub calibrate: String,
    pub finish: String,
    pub looks: Used,
    pub frames: BTreeSet<String>,
    /// When it was made, in seconds since 1970.
    pub at: i64,
    /// Its speed. Videos of earlier versions have that of the session.
    pub fps: Option<f64>,
}

/// One stage of the work ahead.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Step {
    pub stage: Stage,
    pub frames: usize,
    pub seconds: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Session {
    pub version: u32,
    /// The day, YYYY-MM-DD, or the name of the day that a folder of pictures is (see `folder::is_name`).
    pub date: String,
    /// The recorder's data folder and the folder of this session's stacks in it. For a folder of pictures both are that folder.
    pub source: PathBuf,
    pub stacks: PathBuf,
    pub rules: Rules,
    pub light: Light,
    pub looks: Looks,
    pub video: Video,
    pub frames: Vec<Frame>,
    pub cuts: Vec<Cut>,
    pub skipped: Vec<(String, String)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pictures: Option<Pictures>,
    /// What the pictures show, and whether they have color. Sessions of earlier versions all have a grey Sun.
    #[serde(default)]
    pub subject: Subject,
    /// The Moon is in front of the Sun in some of the frames.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub eclipse: bool,
    #[serde(default)]
    pub colored: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub balance: Option<[f64; 3]>,
    /// The sky around a planet, in the values of the stacks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sky: Option<[f64; 3]>,
    /// How the planet turns, if it is known which one it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turning: Option<Turning>,
    /// Where the Sun's axis points to in the first frame (see `Scan::axis`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub axis: Option<f64>,
    /// How the field turns was looked for, also on a part of the disc: versions up to 1.0 beta 6 did not (ADR 0033).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub field_known: bool,
    pub done: Vec<Done>,
    /// What is measured and laid over the pictures. No stage depends on it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub overlay: Option<Laid>,
    #[serde(default)]
    pub in_video: Option<InVideo>,
    /// Where the adjustments in use came from, and what the day began with if that was another day's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<Start>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last: Option<Pair>,
    /// The adjustments of all videos so far, the latest last.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub earlier: Vec<Earlier>,
    /// The size of the aligned pictures that are there. Sessions of earlier versions do not have it.
    #[serde(default)]
    pub aligned: Option<Size>,
    /// Seconds that a frame took in each stage the last time.
    #[serde(default)]
    pub pace: BTreeMap<String, f64>,
    #[serde(skip)]
    pub dir: PathBuf,
}

/// FNV-1a: a short, stable fingerprint (not a security measure).
pub fn fingerprint<'a>(parts: impl IntoIterator<Item = &'a [u8]>) -> String {
    let mut h = 0xcbf29ce484222325u64;
    let mut eat = |b: u8| h = (h ^ b as u64).wrapping_mul(0x100000001b3);
    for p in parts {
        p.iter().for_each(|b| eat(*b));
        eat(0xff);
    }
    format!("{h:016x}")
}

pub(crate) fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v.get(v.len() / 2).copied().unwrap_or(0.0)
}

impl Light {
    pub fn of(frames: &[Frame], subject: Subject, eclipse: bool) -> Light {
        let all =
            |f: fn(&Quality) -> f64| -> Vec<f64> { frames.iter().filter(|x| x.verdict.keep).map(|x| f(&x.quality)).filter(|v| *v > 0.0).collect() };
        let level = median(all(|q| q.level));
        // so many of all are below it
        let above = |mut v: Vec<f64>, part: usize, of: usize| {
            v.sort_by(f64::total_cmp);
            v.get(v.len().saturating_sub(1) * part / of).copied().unwrap_or(0.0)
        };
        let peak = match subject {
            // Most frames may have only the darker edge of the Sun: then the full Sun before and after it would be cut off, one color first.
            // In a few of the others, a hot pixel is the brightest.
            Subject::Sun if eclipse => {
                let even = |q: &Quality| q.peak * if q.level > 0.0 { level / q.level } else { 1.0 };
                above(frames.iter().filter(|f| f.verdict.keep).map(|f| even(&f.quality)).filter(|v| *v > 0.0).collect(), 9, 10)
            }
            Subject::Sun => median(all(|q| q.peak)),
            // sharpening makes the brightest spots brighter, and these are what one looks at on a planet
            Subject::Planet => 1.25 * median(all(|q| q.peak)),
            // the full light before and after an eclipse
            Subject::Moon => 1.2 * above(all(|q| q.peak), 49, 50),
        };
        Light { level, peak, even: true }
    }

    pub fn gain(&self, q: &Quality) -> f64 {
        let even = if self.even && q.level > 0.0 && self.level > 0.0 { self.level / q.level } else { 1.0 };
        even / if self.peak > 0.0 { self.peak } else { 1.0 }
    }
}

impl Session {
    pub fn new(dir: &Path, date: &str, source: &Path, stacks: &Path, rules: Rules, scan: crate::scan::Scan) -> Session {
        Session {
            version: VERSION,
            date: date.into(),
            source: source.into(),
            stacks: stacks.into(),
            rules,
            light: Light::of(&scan.frames, scan.subject, scan.eclipse),
            looks: Looks::default(),
            video: Video::default(),
            frames: scan.frames,
            cuts: scan.cuts,
            skipped: scan.skipped,
            pictures: scan.pictures,
            subject: scan.subject,
            eclipse: scan.eclipse,
            colored: scan.colored,
            balance: scan.balance,
            sky: scan.sky,
            turning: scan.turning,
            axis: scan.axis,
            field_known: true,
            done: vec![],
            in_video: None,
            start: None,
            last: None,
            earlier: vec![],
            overlay: None,
            aligned: None,
            pace: BTreeMap::new(),
            dir: dir.into(),
        }
    }

    pub fn exists(dir: &Path) -> bool {
        dir.join(FILE).is_file()
    }

    pub fn load(dir: &Path) -> Result<Session> {
        let p = dir.join(FILE);
        let b = std::fs::read(&p).with_context(|| format!("no session in {}", dir.display()))?;
        let mut s: Session = serde_json::from_slice(&b).with_context(|| format!("{} is damaged", p.display()))?;
        ensure!(s.version == VERSION, "{} was made by another version of sunlapse", p.display());
        s.dir = dir.into();
        s.adopt_looks();
        s.adopt_video();
        Ok(s)
    }

    /// Changes the session on disk. The run and the window both write it, so each changes only its own part of what is there.
    pub fn update<T>(dir: &Path, f: impl FnOnce(&mut Session) -> Result<T>) -> Result<(Session, T)> {
        let _turn = WRITING.lock().unwrap_or_else(|e| e.into_inner());
        let mut s = Session::load(dir)?;
        let r = f(&mut s)?;
        s.save()?;
        Ok((s, r))
    }

    /// Writes what a run has made. What was decided meanwhile stays for the next one.
    pub fn save_work(&self) -> Result<()> {
        Session::update(&self.dir, |d| {
            d.done = self.done.clone();
            (d.in_video, d.aligned, d.pace) = (self.in_video.clone(), self.aligned, self.pace.clone());
            d.earlier = self.earlier.clone();
            Ok(())
        })?;
        Ok(())
    }

    /// A video made before the session remembered what is in it.
    fn adopt_video(&mut self) {
        self.adopt_in_video();
        if let Some(v) = self.in_video.clone().filter(|_| self.earlier.is_empty()) {
            self.note_look(&v.looks, crate::start::name_of("").into(), v.at);
        }
    }

    fn adopt_in_video(&mut self) {
        let Some(frames) = self.done(Stage::Render).map(|d| d.frames.clone()).filter(|_| self.in_video.is_none()) else { return };
        let key = |s: Stage| self.done(s).map(|d| d.key.clone()).unwrap_or_default();
        let (calibrate, finish) = (key(Stage::Calibrate), key(Stage::Finish));
        // with other settings since then, nobody knows any more which ones it had
        let same = finish == self.wanted(Stage::Finish);
        let looks = if same { self.looks.used() } else { Used::default() };
        let at = looks::changed_at(&self.dir.join(format!("SunLapse {}.mov", self.date))).unwrap_or(0);
        self.in_video = Some(InVideo { calibrate, finish, looks, frames, at, fps: None });
    }

    pub fn save(&self) -> Result<()> {
        std::fs::create_dir_all(&self.dir)?;
        let part = self.dir.join("session.part");
        std::fs::write(&part, serde_json::to_vec_pretty(self)?).with_context(|| format!("cannot write {}", part.display()))?;
        std::fs::rename(part, self.dir.join(FILE))?;
        Ok(())
    }

    /// Takes over a new scan of the same folder (more bursts, other rules). What the user decided stays.
    pub fn rescan(&mut self, scan: crate::scan::Scan) {
        let old = std::mem::replace(&mut self.frames, scan.frames);
        for f in &mut self.frames {
            let Some(o) = old.iter().find(|o| o.name == f.name) else { continue };
            f.way = o.way.clone();
            if o.verdict.by_user {
                f.verdict = o.verdict.clone();
            }
        }
        self.cuts = scan.cuts;
        self.skipped = scan.skipped;
        self.pictures = scan.pictures;
        (self.subject, self.colored, self.balance, self.sky, self.turning) = (scan.subject, scan.colored, scan.balance, scan.sky, scan.turning);
        (self.axis, self.field_known, self.eclipse) = (scan.axis, true, scan.eclipse);
        let even = self.light.even;
        self.light = Light { even, ..Light::of(&self.frames, self.subject, self.eclipse) };
    }

    /// Whether it can still be found out how the field turns on this day.
    pub fn lacks_field(&self) -> bool {
        !self.field_known && self.subject == Subject::Sun && self.knows_utc() && self.stacks.is_dir()
    }

    /// Takes over from a new scan only how the field turns, so that nothing that was made becomes out of date. Days with the whole disc know
    /// their angles already, and may have been turned back with them.
    pub fn take_field(&mut self, scan: &crate::scan::Scan) {
        (self.axis, self.field_known) = (scan.axis, true);
        if !crate::scan::is_whole(&self.frames) {
            let rolls: BTreeMap<&str, f64> = scan.frames.iter().map(|f| (f.name.as_str(), f.roll)).collect();
            self.frames.iter_mut().for_each(|f| f.roll = rolls.get(f.name.as_str()).copied().unwrap_or(0.0));
        }
    }

    /// Takes over a new scan after some rough pictures were replaced by stacks, made in the `way` that is given for each. What was decided on
    /// the rough ones stays, or the video would not have the frames that one saw. Only one whose edge is lost now cannot stay.
    pub fn take_stacks(&mut self, scan: crate::scan::Scan, way: &dyn Fn(&str) -> Option<String>) {
        let old: BTreeMap<String, Frame> = self.frames.iter().map(|f| (f.name.clone(), f.clone())).collect();
        self.rescan(scan);
        for f in &mut self.frames {
            let Some(o) = old.get(&f.name) else { continue };
            f.way = way(&f.name);
            if !o.verdict.keep || f.disc.is_some_and(|d| d.fitted) {
                f.verdict = o.verdict.clone();
            }
        }
        let even = self.light.even;
        self.light = Light { even, ..Light::of(&self.frames, self.subject, self.eclipse) };
    }

    /// Whether the frames have numbers, because the pictures do not tell when they were taken.
    pub fn is_numbered(&self) -> bool {
        self.pictures.as_ref().is_some_and(|p| !p.by.has_times())
    }

    /// How many files there are that no run has seen yet.
    pub fn new_stacks(&self) -> usize {
        let (files, left_out) = crate::scan::files(&self.source, &self.stacks);
        (files.len() + left_out.len()).saturating_sub(self.frames.len() + self.skipped.len())
    }

    /// Follows the stacks to another data folder, when the drive they were on has them no more: the same folders and names under one of
    /// `sources`. Nothing has to be made again for that. Only when every stack that is missing is there.
    pub fn follow(&mut self, sources: &[PathBuf]) -> bool {
        let gone = |p: &Path| !p.is_file();
        // one look is enough for the usual case; a drive that is only away is no reason, but then its stacks do for now
        if self.pictures.is_some() || self.stacks.is_dir() && self.frames.first().is_none_or(|f| !gone(&f.source)) {
            return false;
        }
        for new in sources.iter().filter(|n| **n != self.source) {
            let moved = |p: &Path| p.strip_prefix(&self.source).ok().map(|r| new.join(r));
            let Some(stacks) = moved(&self.stacks).filter(|s| s.is_dir()) else { continue };
            let place = |p: &Path| if gone(p) { moved(p).filter(|n| !gone(n)) } else { Some(p.to_path_buf()) };
            let one = |f: &Frame| Some((place(&f.source)?, f.more.iter().map(|e| place(&e.source)).collect::<Option<Vec<_>>>()?));
            let Some(all) = self.frames.iter().map(one).collect::<Option<Vec<_>>>() else { continue };
            for (f, (source, more)) in self.frames.iter_mut().zip(all) {
                f.source = source;
                f.more.iter_mut().zip(more).for_each(|(e, p)| e.source = p);
            }
            (self.source, self.stacks) = (new.clone(), stacks);
            return true;
        }
        false
    }

    pub fn path(&self, stage: Stage, frame: &str) -> PathBuf {
        self.dir.join(stage.folder().unwrap_or("")).join(stage.file(frame))
    }

    pub fn kept(&self) -> impl Iterator<Item = &Frame> {
        self.frames.iter().filter(|f| f.verdict.keep)
    }

    /// The kept frames from the sharpest to the softest. Noisy and otherwise marked ones are left out: noise also counts as sharpness.
    pub fn by_sharpness(&self) -> Vec<usize> {
        let good = |f: &Frame| f.verdict.keep && f.quality.sharp > 0.0 && (f.quality.grade.is_empty() || f.quality.grade == "good");
        let mut v: Vec<usize> = (0..self.frames.len()).filter(|i| good(&self.frames[*i])).collect();
        v.sort_by(|a, b| self.frames[*b].quality.sharp.total_cmp(&self.frames[*a].quality.sharp));
        v
    }

    /// The frames to tune the looks on: the sharpest ones of the middle half of the day.
    pub fn to_tune_on(&self) -> Vec<usize> {
        let kept: Vec<usize> = (0..self.frames.len()).filter(|i| self.frames[*i].verdict.keep).collect();
        let q = kept.len() / 4;
        let middle = kept.get(q)..=kept.get((kept.len() - q).saturating_sub(1));
        self.by_sharpness().into_iter().filter(|i| middle.contains(&Some(i))).take(3).collect()
    }

    fn kept_names(&self) -> BTreeSet<String> {
        self.kept().map(|f| f.name.clone()).collect()
    }

    pub fn done(&self, stage: Stage) -> Option<&Done> {
        self.done.iter().find(|d| d.stage == stage)
    }

    /// The key of the settings that a frame's file of this stage was made with.
    pub fn made(&self, stage: Stage, frame: &str) -> Option<&str> {
        self.done.iter().find(|d| d.stage == stage && d.frames.contains(frame)).map(|d| d.key.as_str())
    }

    /// Notes that these frames' files were made with the settings of `key`, whatever they were before.
    pub fn set_made(&mut self, stage: Stage, key: &str, frames: impl IntoIterator<Item = String>) {
        let new: BTreeSet<String> = frames.into_iter().collect();
        if new.is_empty() {
            return;
        }
        for d in self.done.iter_mut().filter(|d| d.stage == stage) {
            d.frames.retain(|f| !new.contains(f));
        }
        match self.done.iter_mut().find(|d| d.stage == stage && d.key == key) {
            Some(d) => d.frames.extend(new),
            None => self.done.push(Done { stage, key: key.into(), frames: new }),
        }
        self.done.retain(|d| d.stage != stage || !d.frames.is_empty());
    }

    /// A frame's file of a stage if it was made with the settings of `key`.
    pub fn find_made(&self, stage: Stage, frame: &str, key: &str) -> Option<PathBuf> {
        (self.made(stage, frame) == Some(key)).then(|| self.path(stage, frame)).filter(|p| p.is_file())
    }

    pub fn set_done(&mut self, stage: Stage, frames: BTreeSet<String>) {
        let key = self.key(stage, &frames);
        self.done.retain(|d| d.stage != stage);
        self.done.push(Done { stage, key, frames });
    }

    pub fn forget(&mut self, stage: Stage) {
        self.done.retain(|d| d.stage != stage);
    }

    fn look_bytes(&self, look: &Option<String>) -> Vec<u8> {
        look.as_ref().and_then(|l| std::fs::read(self.dir.join(l)).ok()).unwrap_or_default()
    }

    /// The key that a stage's files have when they are made now.
    pub fn wanted(&self, stage: Stage) -> String {
        self.wanted_with(stage, &self.looks.used())
    }

    /// The same with other settings. A frame's sharpened and colored pictures depend only on the alignment and on these.
    pub fn wanted_with(&self, stage: Stage, u: &Used) -> String {
        let s = stage.to_string();
        match stage {
            Stage::Blink | Stage::Align => self.key(stage, &self.kept_names()),
            Stage::Calibrate => {
                let before = self.done(Stage::Align).map(|d| d.key.as_str()).unwrap_or_default();
                fingerprint([s.as_bytes(), before.as_bytes(), &self.look_bytes(&u.sharpening)])
            }
            Stage::Finish => {
                let icon = u.color_icon.as_deref().unwrap_or_default();
                fingerprint([s.as_bytes(), self.wanted_with(Stage::Calibrate, u).as_bytes(), &self.look_bytes(&u.color), icon.as_bytes()])
            }
            Stage::Render => self.key(stage, &self.kept_names()),
        }
    }

    /// The fingerprint of everything a stage depends on, for the given frames.
    fn key(&self, stage: Stage, frames: &BTreeSet<String>) -> String {
        let mut parts: Vec<Vec<u8>> = vec![stage.to_string().into_bytes()];
        match stage {
            Stage::Blink | Stage::Align => {
                if stage == Stage::Align {
                    parts.push(format!("{:?}", self.rules.aligner).into_bytes());
                    if let Some(m) = self.averages() {
                        parts.push(format!("averaged {m} {:?}", self.turning).into_bytes());
                    }
                }
                for f in self.frames.iter().filter(|f| frames.contains(&f.name)) {
                    parts.push(format!("{} {} {:.6e}", f.name, f.rotate, self.light.gain(&f.quality)).into_bytes());
                    parts.extend(f.more.iter().map(|e| format!("with {:?} {:?}", e.source.file_name(), e.times).into_bytes()));
                    parts.extend(f.way.iter().map(|w| format!("stacked {w}").into_bytes()));
                    parts.extend(f.part.iter().map(|p| format!("part {} {} {} {}", p.x, p.y, f.size.w, f.size.h).into_bytes()));
                    if stage == Stage::Align && self.turns() {
                        parts.push(format!("turned {:.3}", f.roll).into_bytes());
                    }
                    if stage == Stage::Align && f.apart.is_some() && self.rules.join_colors {
                        parts.push(format!("colors {:.3?}", self.apart(f)).into_bytes());
                    }
                }
            }
            Stage::Calibrate | Stage::Finish => return self.wanted(stage),
            Stage::Render => {
                parts.push(self.wanted(Stage::Finish).into_bytes());
                parts.extend(frames.iter().map(|f| f.clone().into_bytes()));
                // the second word is from when the full video could be left out; it keeps the videos made since up to date
                parts.push(format!("{} true", self.video.fps).into_bytes());
            }
        }
        fingerprint(parts.iter().map(Vec::as_slice))
    }

    /// The kept frames that a run has to make in this stage, as far as the stages before it do not change.
    pub fn lacking(&self, stage: Stage) -> Vec<&Frame> {
        match stage {
            Stage::Calibrate | Stage::Finish => {
                let key = self.wanted(stage);
                self.kept().filter(|f| self.made(stage, &f.name) != Some(key.as_str()) || !self.path(stage, &f.name).is_file()).collect()
            }
            _ if self.is_current(stage) => vec![],
            Stage::Blink if self.is_current_for(stage) => self
                .kept()
                .filter(|f| !self.done(stage).is_some_and(|d| d.frames.contains(&f.name)) || !self.path(stage, &f.name).is_file())
                .collect(),
            _ => self.kept().collect(),
        }
    }

    /// Whether a stage's result can be used as it is. Discarding a frame leaves the earlier stages valid: they simply have one frame more
    /// than needed. Only the video must have exactly the frames that are kept.
    pub fn is_current(&self, stage: Stage) -> bool {
        if matches!(stage, Stage::Calibrate | Stage::Finish) {
            return self.lacking(stage).is_empty();
        }
        let Some(d) = self.done(stage) else { return false };
        let kept = self.kept_names();
        // with averages, a frame that was left out since is still in its neighbors
        let exactly = stage == Stage::Render || stage == Stage::Align && self.averages().is_some();
        let enough = if exactly { d.frames == kept } else { kept.is_subset(&d.frames) };
        enough && d.key == self.key(stage, &d.frames) && (stage == Stage::Render || kept.iter().all(|f| self.path(stage, f).is_file()))
    }

    /// Whether a stage's record matches the present settings, whatever became of its files and of the frames it lacks.
    pub fn is_current_for(&self, stage: Stage) -> bool {
        self.done(stage).is_some_and(|d| d.key == self.key(stage, &d.frames))
    }

    /// The first stage to run again, or `None` when the video is up to date. The files of an early stage are not missed when a later one
    /// is current: they may have been dropped to save space.
    pub fn first_stale(&self) -> Option<Stage> {
        if self.is_current(Stage::Render) && self.valid_upstream(Stage::Render) {
            return None;
        }
        let mut stale = Stage::Render;
        for s in [Stage::Finish, Stage::Calibrate, Stage::Align, Stage::Blink] {
            if self.is_current(s) && self.valid_upstream(s) {
                return Some(stale);
            }
            stale = s;
        }
        Some(Stage::Blink)
    }

    /// The alignment still matches the present settings (its files may be gone). The later stages have what they depend on in their keys.
    fn valid_upstream(&self, stage: Stage) -> bool {
        stage <= Stage::Align || self.is_current_for(Stage::Align)
    }

    /// What the time of a stage is kept under: with PixInsight, coloring takes much longer.
    pub fn pace_name(&self, stage: Stage) -> String {
        if stage == Stage::Finish && self.process().is_some() {
            return format!("{stage} in PixInsight");
        }
        stage.to_string()
    }

    /// The time a stage takes for a frame: as the last time, or as measured on an M-series Mac.
    pub fn seconds_each(&self, stage: Stage) -> f64 {
        self.pace.get(&self.pace_name(stage)).copied().unwrap_or(match stage {
            Stage::Finish if self.process().is_some() => 2.6,
            Stage::Blink => 0.04,
            Stage::Align => 0.03,
            Stage::Calibrate | Stage::Render => 0.25,
            Stage::Finish => 0.13,
        })
    }

    /// The work ahead, with the time it will take if it goes as fast as the last time.
    pub fn plan(&self) -> Vec<Step> {
        self.first_stale().map_or(vec![], |first| self.plan_from(first))
    }

    /// The same when everything from this stage on is made again.
    pub fn plan_from(&self, first: Stage) -> Vec<Step> {
        let all = self.kept().count();
        Stage::ALL
            .into_iter()
            .filter(|s| *s >= first)
            .map(|stage| {
                // everything is sharpened again after a new alignment
                let frames = if first <= Stage::Align && stage > Stage::Blink { all } else { self.lacking(stage).len() };
                let frames = if stage == Stage::Render { all } else { frames };
                Step { stage, frames, seconds: frames as f64 * self.seconds_each(stage) }
            })
            .filter(|s| s.frames > 0)
            .collect()
    }

    /// The picture size after alignment for the kept frames, and for those of the last alignment.
    pub fn crop(&self) -> (Size, Option<Size>) {
        let of = |keep: &dyn Fn(&Frame) -> bool| {
            let frames = || self.frames.iter().enumerate().filter(|(_, f)| keep(f));
            if self.turns() {
                self.turned(frames()).size
            } else {
                crop::common(&crate::scan::points(frames()))
            }
        };
        let then = self.done(Stage::Align).map(|d| self.aligned.unwrap_or_else(|| of(&|f| d.frames.contains(&f.name))));
        (of(&|f| f.verdict.keep), then)
    }

    /// Whether some frames are made from several exposures.
    pub fn is_hdr(&self) -> bool {
        self.frames.iter().any(|f| !f.more.is_empty())
    }

    /// Where the Sun's disc is in the aligned pictures: in all of them at the same place.
    pub fn round(&self) -> Option<Round> {
        let d = self.done(Stage::Align).filter(|_| self.subject == Subject::Sun)?;
        self.disc_of(&|f| d.frames.contains(&f.name))
    }

    /// Where the disc is when these frames are aligned with each other.
    pub fn disc_of(&self, used: &dyn Fn(&Frame) -> bool) -> Option<Round> {
        let frames = || self.frames.iter().enumerate().filter(|(_, f)| used(f));
        let points = crate::scan::points(frames());
        let first = points.first()?;
        let r = self.frames[first.index].disc?.r;
        if self.turns() {
            let t = self.turned(frames());
            return Some(Round { x: -t.corner.0, y: -t.corner.1, r });
        }
        let (left, top, ..) = limb_align::common(&crop::moves(&points));
        Some(Round { x: first.x - left, y: first.y - top, r })
    }

    /// The same in one frame's stack, before the alignment.
    pub fn round_in_stack(&self, f: &Frame) -> Option<Round> {
        let r = f.disc.filter(|_| self.subject == Subject::Sun)?.r;
        crate::scan::points([(0, f)].into_iter()).first().map(|p| Round { x: p.x, y: p.y, r })
    }

    /// By how much red, green and blue of a frame's prepared picture are moved onto each other, to the right and down.
    pub fn apart(&self, f: &Frame) -> [(f64, f64); 3] {
        let k = if f.rotate { -1.0 } else { 1.0 };
        let [red, blue] = f.apart.filter(|_| self.rules.join_colors).unwrap_or_default().map(|(x, y)| (k * x, k * y));
        [red, (0.0, 0.0), blue]
    }

    /// Whether what suits the pictures of this day also suits those of `other`: they show the same, and a planet about as large.
    pub fn is_like(&self, other: &Session) -> bool {
        let size = |s: &Session| median(s.kept().filter_map(|f| f.disc).map(|d| d.r).collect());
        let (a, b) = (size(self), size(other));
        (self.subject, self.colored) == (other.subject, other.colored) && (self.subject != Subject::Planet || a.max(b) <= 1.5 * a.min(b))
    }

    /// How bright the sky around a planet is in the prepared pictures, in red, green and blue.
    pub fn prepared_sky(&self) -> Option<[f32; 3]> {
        let gain = median(self.kept().map(|f| self.light.gain(&f.quality)).collect());
        self.sky.map(|s| s.map(|v| ((v * gain).clamp(0.0, 0.5) * 1e4).round() as f32 / 1e4))
    }

    /// How far red and blue lie beside green in the middle of all kept frames, in pixels; `None` when that was not measured.
    pub fn colors_apart(&self) -> Option<[f64; 2]> {
        let of = |c: usize| -> Vec<f64> { self.kept().filter_map(|f| f.apart).map(|a| a[c].0.hypot(a[c].1)).collect() };
        let all = [of(0), of(1)];
        (!all[0].is_empty()).then(|| all.map(median))
    }

    /// Up to how many minutes away the pictures are that each one is averaged with. Only a planet's: on the Sun and the Moon, one wants to see
    /// what changes.
    pub fn averages(&self) -> Option<f64> {
        self.rules.average.filter(|m| *m > 0.0 && self.subject == Subject::Planet)
    }

    /// Changes that, for the next alignment.
    pub fn set_average(&mut self, minutes: f64) -> Result<()> {
        ensure!(self.subject == Subject::Planet, "only pictures of a planet are averaged");
        ensure!((0.0..=30.0).contains(&minutes), "0 to 30 minutes");
        self.rules.average = Some(minutes);
        // days from before did not write down how the planet turns
        if self.turning.is_none() {
            let name = |p: &Path| p.file_name().unwrap_or_default().to_string_lossy().to_string();
            let first = self.frames.first().map(|f| f.name.clone()).unwrap_or_default();
            self.turning = crate::subject::turning_of(&[name(&self.stacks), name(&self.source), self.date.clone(), first]);
        }
        Ok(())
    }

    /// Averages the pictures of a new day of a planet, if one on each side lies within a minute. Longer blurs the shadow of a moon and small
    /// spots, and sharpening does not bring them back.
    pub fn average_if_dense(&mut self) {
        let times: Vec<f64> = self.kept().map(|f| f.time).collect();
        let apart = median(times.windows(2).map(|t| t[1] - t[0]).collect());
        let told = self.rules.minutes.is_some() || !self.is_numbered();
        if self.subject == Subject::Planet && self.rules.average.is_none() && told && times.len() > 4 && (1.0..=50.0).contains(&apart) {
            self.rules.average = Some(1.0);
        }
    }

    /// Uses the pictures as they were recorded, or only the part around a small disc.
    pub fn use_whole(&mut self, on: bool) {
        self.rules.whole = on;
        if on {
            crate::part::whole(&mut self.frames);
        } else {
            crate::part::around_the_disc(&mut self.frames);
        }
    }

    /// Whether the alignment also turns the pictures back.
    pub fn turns(&self) -> bool {
        crate::scan::turns(&self.frames, self.rules.derotate)
    }

    /// How these frames lie on each other when they are turned back.
    pub fn turned<'a>(&'a self, frames: impl Iterator<Item = (usize, &'a Frame)>) -> crop::Turned {
        let points = crate::scan::points(frames);
        let r = points.first().and_then(|p| self.frames[p.index].disc).map_or(0.0, |d| d.r);
        let all: Vec<_> = points.into_iter().map(|p| (p, self.frames[p.index].roll)).collect();
        crop::turned(r, &all)
    }

    /// How much larger the picture would be if it was aligned again without the frames discarded since.
    pub fn realign_gain(&self) -> f64 {
        match self.crop() {
            (now, Some(then)) if then.area() > 0.0 => now.area() / then.area() - 1.0,
            _ => 0.0,
        }
    }

    /// Finds frames by local time (`134159`), a range of times (`134159-135100`) or a part of the file name (`b193`). Frames without times
    /// are found by their number.
    pub fn find(&self, what: &str) -> Result<Vec<usize>> {
        let is_clock = |s: &str| (4..=6).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit());
        let pick = |f: &dyn Fn(&Frame) -> bool| self.frames.iter().enumerate().filter(|(_, x)| f(x)).map(|(i, _)| i).collect::<Vec<_>>();
        let number = |s: &str| s.parse::<u32>().ok().filter(|_| self.is_numbered());
        let within = |a: u32, b: u32| pick(&|f| f.clock.parse().is_ok_and(|n: u32| (a..=b).contains(&n)));
        let hit = match what.split_once('-') {
            None if number(what).is_some() => number(what).map_or(vec![], |n| within(n, n)),
            Some((a, b)) if number(a).is_some() && number(b).is_some() => number(a).zip(number(b)).map_or(vec![], |(a, b)| within(a, b)),
            Some((a, b)) if is_clock(a) && is_clock(b) => {
                let (a, b) = (format!("{a:0<6}"), format!("{b:9<6}"));
                ensure!(a <= b, "the range {what} ends before it starts");
                pick(&|f| f.clock >= a && f.clock <= b)
            }
            _ if is_clock(what) => pick(&|f| f.clock.starts_with(what)),
            _ => pick(&|f| f.name.ends_with(what) || f.name == what.trim_end_matches(".fits")),
        };
        if hit.is_empty() {
            bail!("no frame matches \"{what}\"");
        }
        Ok(hit)
    }

    /// The user's own word on some frames. Returns how many changed.
    pub fn decide(&mut self, frames: &[usize], keep: bool, reason: &str) -> usize {
        let mut n = 0;
        for i in frames {
            let v = &mut self.frames[*i].verdict;
            n += (v.keep != keep) as usize;
            *v = Verdict { keep, by_user: true, reason: reason.into() };
        }
        n
    }

    /// The files of a stage that sunlapse itself made and that are there.
    pub fn files(&self, stage: Stage) -> Vec<PathBuf> {
        if stage == Stage::Render {
            return vec![];
        }
        self.frames.iter().map(|f| self.path(stage, &f.name)).filter(|p| p.is_file()).collect()
    }

    /// Removes a stage's old files before it runs again. These are rebuilt at once, so they do not go to the Trash.
    pub fn clear(&mut self, stage: Stage) -> Result<PathBuf> {
        self.forget(stage);
        for f in self.files(stage) {
            std::fs::remove_file(&f).with_context(|| format!("cannot remove {}", f.display()))?;
        }
        let d = self.dir.join(stage.folder().unwrap_or(""));
        std::fs::create_dir_all(&d)?;
        Ok(d)
    }

    /// Moves the given stages' files to the Trash. Only files that sunlapse made: anything else in the folders stays, and the original
    /// stacks are never touched. `session.json`, the looks and the videos stay, so the session can be built again.
    pub fn drop_files(&mut self, stages: &[Stage]) -> Result<(usize, u64)> {
        let files: Vec<PathBuf> = stages.iter().flat_map(|s| self.files(*s)).collect();
        ensure!(
            files.iter().all(|f| f.starts_with(&self.dir) && (self.pictures.is_some() || !f.starts_with(&self.source))),
            "refusing to remove files outside the session"
        );
        let bytes = files.iter().filter_map(|f| f.metadata().ok()).map(|m| m.len()).sum();
        let _ = std::fs::remove_dir_all(self.dir.join(TRIES));
        if !files.is_empty() {
            crate::space::trash(&files)?;
        }
        for s in stages {
            if let Some(d) = s.folder() {
                let _ = std::fs::remove_dir(self.dir.join(d)); // only when it is empty
            }
        }
        Ok((files.len(), bytes))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::Scan;

    fn frame(i: usize) -> Frame {
        Frame {
            name: format!("stack_burst_{:06}_Sun_b{i:03}", 90000 + i),
            clock: format!("{:06}", 90000 + i),
            source: "/nowhere".into(),
            more: vec![],
            obs: String::new(),
            time: i as f64 * 45.0,
            size: Size { w: 1000, h: 800 },
            quality: Quality { level: 40000.0, peak: 50000.0, ..Quality::default() },
            disc: Some(Disc { x: 500.0 + i as f64, y: 700.0, r: 600.0, fitted: true }),
            segment: 0,
            rotate: false,
            roll: 0.0,
            apart: None,
            way: None,
            part: None,
            verdict: Verdict::keep(),
        }
    }

    fn session(name: &str) -> Session {
        let dir = std::env::temp_dir().join(format!("sunlapse-s-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let scan = Scan { frames: (0..6).map(frame).collect(), ..Scan::default() };
        Session::new(&dir, "2026-01-01", Path::new("/src"), Path::new("/src/stacks"), Rules::default(), scan)
    }

    /// As if every stage had run.
    fn built(s: &mut Session) {
        for st in Stage::ALL {
            let names = s.kept_names();
            if let Some(d) = st.folder() {
                std::fs::create_dir_all(s.dir.join(d)).unwrap();
                names.iter().for_each(|n| std::fs::write(s.path(st, n), b"x").unwrap());
            }
            s.set_done(st, names);
        }
    }

    #[test]
    fn the_frames_to_tune_on_are_sharp_and_from_the_middle_of_the_day() {
        let mut s = session("sharp");
        for (i, v) in [9.0, 3.0, 4.0, 5.0, 8.0, 7.0].into_iter().enumerate() {
            s.frames[i].quality.sharp = v;
        }
        s.frames[4].quality.grade = "noisy".into(); // its sharpness is noise
        assert_eq!(s.by_sharpness(), [0, 5, 3, 2, 1]);
        assert_eq!(s.to_tune_on(), [3, 2, 1]);
        s.decide(&[1, 2, 3, 4, 5], false, "");
        assert_eq!(s.to_tune_on(), [0]);
        s.decide(&[0], false, "");
        assert!(s.to_tune_on().is_empty());
        std::fs::remove_dir_all(&s.dir).unwrap();
    }

    #[test]
    fn a_new_session_starts_at_the_first_stage_and_a_built_one_is_current() {
        let mut s = session("new");
        assert_eq!(s.first_stale(), Some(Stage::Blink));
        built(&mut s);
        assert_eq!(s.first_stale(), None);
    }

    #[test]
    fn discarding_renders_again_and_restoring_goes_back() {
        let mut s = session("discard");
        built(&mut s);
        s.decide(&[2], false, "smudge");
        assert_eq!(s.first_stale(), Some(Stage::Render));
        s.decide(&[2], true, "");
        assert_eq!(s.first_stale(), None);
    }

    #[test]
    fn a_frame_that_was_never_aligned_starts_from_the_beginning_when_restored() {
        let mut s = session("restore");
        s.frames[3].verdict = Verdict::auto("patchy".into());
        built(&mut s);
        assert_eq!(s.first_stale(), None);
        s.decide(&[3], true, "");
        assert_eq!(s.first_stale(), Some(Stage::Blink));
    }

    #[test]
    fn a_new_look_repeats_only_its_own_stage_and_the_later_ones() {
        let mut s = session("look");
        std::fs::write(s.dir.join("a.xml"), "one").unwrap();
        std::fs::write(s.dir.join("b.xpsm"), "one").unwrap();
        s.looks.sharpening = Some("a.xml".into());
        s.looks.color = Some("b.xpsm".into());
        built(&mut s);
        std::fs::write(s.dir.join("b.xpsm"), "two").unwrap();
        assert_eq!(s.first_stale(), Some(Stage::Finish));
        std::fs::write(s.dir.join("a.xml"), "two").unwrap();
        assert_eq!(s.first_stale(), Some(Stage::Calibrate));
    }

    #[test]
    fn a_run_that_was_stopped_goes_on_and_going_back_repeats_only_what_was_replaced() {
        let mut s = session("stopped");
        std::fs::write(s.dir.join("a.xml"), "one").unwrap();
        std::fs::write(s.dir.join("b.xml"), "two").unwrap();
        s.looks.sharpening = Some("a.xml".into());
        built(&mut s);
        let names: Vec<String> = s.kept_names().into_iter().collect();
        s.looks.sharpening = Some("b.xml".into());
        let new = s.wanted(Stage::Calibrate);
        assert_eq!(s.lacking(Stage::Calibrate).len(), 6);
        s.set_made(Stage::Calibrate, &new, names[..2].to_vec());
        assert_eq!((s.first_stale(), s.lacking(Stage::Calibrate).len()), (Some(Stage::Calibrate), 4));
        assert_eq!(s.plan().iter().map(|p| (p.stage, p.frames)).collect::<Vec<_>>(), [(Stage::Calibrate, 4), (Stage::Finish, 6), (Stage::Render, 6)]);
        // the video still has the old settings, so with these it is up to date although two sharpened files were replaced
        s.looks.sharpening = Some("a.xml".into());
        assert_eq!(s.first_stale(), None);
        assert_eq!(s.lacking(Stage::Calibrate).len(), 2);
        std::fs::remove_dir_all(&s.dir).unwrap();
    }

    #[test]
    fn a_session_follows_its_stacks_to_another_folder() {
        let mut s = session("follow");
        let (old, copy, part) = (s.dir.join("old"), s.dir.join("copy"), s.dir.join("part"));
        (s.source, s.stacks) = (old.clone(), old.join("stacks/day/Sun"));
        for (i, f) in s.frames.iter_mut().enumerate() {
            f.source = old.join(format!("stacks/day/Sun/{i}.fits"));
            f.more = vec![Exposure { source: old.join(format!("stacks/day/Sun/long/{i}.fits")), times: Some(8.0) }];
        }
        built(&mut s);
        for d in [&copy, &part] {
            std::fs::create_dir_all(d.join("stacks/day/Sun/long")).unwrap();
            for i in 0..s.frames.len() {
                std::fs::write(d.join(format!("stacks/day/Sun/{i}.fits")), "").unwrap();
                std::fs::write(d.join(format!("stacks/day/Sun/long/{i}.fits")), "").unwrap();
            }
        }
        std::fs::remove_file(part.join("stacks/day/Sun/long/2.fits")).unwrap();
        assert!(!s.follow(&[old.clone(), part.clone()]), "a copy that lacks a stack is not taken");
        assert_eq!(s.source, old);
        assert!(s.follow(&[old, part, copy.clone()]));
        assert_eq!((&s.source, &s.stacks), (&copy, &copy.join("stacks/day/Sun")));
        assert_eq!(
            (&s.frames[1].source, &s.frames[1].more[0].source),
            (&copy.join("stacks/day/Sun/1.fits"), &copy.join("stacks/day/Sun/long/1.fits"))
        );
        assert_eq!(s.first_stale(), None, "nothing is made again");
        assert!(!s.follow(&[s.dir.join("none")]), "the stacks are there");
        std::fs::remove_dir_all(&s.dir).unwrap();
    }

    #[test]
    fn a_picture_is_found_by_its_settings() {
        let mut s = session("found");
        std::fs::write(s.dir.join("a.xml"), "one").unwrap();
        s.looks.sharpening = Some("a.xml".into());
        built(&mut s);
        let (old, name) = (s.wanted(Stage::Calibrate), s.frames[0].name.clone());
        std::fs::write(s.dir.join("b.xml"), "two").unwrap();
        let new = s.wanted_with(Stage::Calibrate, &Used { sharpening: Some("b.xml".into()), ..Used::default() });
        assert_eq!(s.find_made(Stage::Calibrate, &name, &old), Some(s.path(Stage::Calibrate, &name)));
        assert_eq!(s.find_made(Stage::Calibrate, &name, &new), None);
        std::fs::remove_dir_all(&s.dir).unwrap();
    }

    #[test]
    fn a_run_does_not_undo_what_was_decided_meanwhile() {
        let mut s = session("meanwhile");
        s.save().unwrap();
        Session::update(&s.dir, |d| Ok(d.decide(&[1], false, "smudge"))).unwrap();
        built(&mut s);
        s.save_work().unwrap();
        let t = Session::load(&s.dir).unwrap();
        assert!(!t.frames[1].verdict.keep && t.done == s.done);
        assert_eq!(t.first_stale(), Some(Stage::Render));
        std::fs::remove_dir_all(&s.dir).unwrap();
    }

    #[test]
    fn dropped_early_files_are_not_missed_until_they_are_needed() {
        let mut s = session("dropped");
        built(&mut s);
        for f in s.files(Stage::Blink).into_iter().chain(s.files(Stage::Align)) {
            std::fs::remove_file(f).unwrap();
        }
        assert_eq!(s.first_stale(), None);
        s.decide(&[0], false, "");
        assert_eq!(s.first_stale(), Some(Stage::Render));
        std::fs::write(s.dir.join("a.xml"), "new").unwrap();
        s.looks.sharpening = Some("a.xml".into());
        assert_eq!(s.first_stale(), Some(Stage::Blink));
    }

    #[test]
    fn frames_are_found_by_time_range_and_number() {
        let s = session("find");
        assert_eq!(s.find("090002").unwrap(), vec![2]);
        assert_eq!(s.find("090001-090003").unwrap(), vec![1, 2, 3]);
        assert_eq!(s.find("b004").unwrap(), vec![4]);
        assert!(s.find("b099").is_err());
        assert!(s.find("090003-090001").is_err());
    }

    #[test]
    fn the_users_word_survives_a_new_scan() {
        let mut s = session("rescan");
        s.decide(&[1], false, "smudge");
        let mut again: Vec<Frame> = (0..8).map(frame).collect();
        again[4].verdict = Verdict::auto("dim".into());
        s.rescan(Scan { frames: again, ..Scan::default() });
        assert_eq!(s.frames.len(), 8);
        assert!(!s.frames[1].verdict.keep && s.frames[1].verdict.by_user);
        assert!(!s.frames[4].verdict.keep);
    }

    #[test]
    fn it_reads_back_what_it_saved() {
        let mut s = session("save");
        s.decide(&[1], false, "smudge");
        s.save().unwrap();
        let t = Session::load(&s.dir).unwrap();
        assert_eq!(t.frames, s.frames);
        assert_eq!(t.dir, s.dir);
    }

    #[test]
    fn an_outlier_costs_picture_and_dropping_it_brings_it_back() {
        let mut s = session("crop");
        s.frames[5].disc.as_mut().unwrap().x = 900.0;
        built(&mut s);
        assert_eq!(s.realign_gain(), 0.0);
        s.decide(&[5], false, "bump");
        assert!(s.realign_gain() > 0.5);
    }

    #[test]
    fn a_planet_begins_averaged_if_its_pictures_are_close_together() {
        let begins = |subject, apart: f64| {
            let mut s = session("average");
            s.subject = subject;
            s.frames.iter_mut().enumerate().for_each(|(i, f)| f.time = i as f64 * apart);
            s.average_if_dense();
            s.averages()
        };
        assert_eq!(begins(Subject::Planet, 40.0), Some(1.0));
        // no neighbor within a minute; no times; not a planet
        assert_eq!((begins(Subject::Planet, 70.0), begins(Subject::Planet, 0.0), begins(Subject::Sun, 40.0)), (None, None, None));
    }

    #[test]
    fn leaving_a_frame_out_makes_the_averages_again() {
        for (minutes, still_good) in [(0.0, true), (1.0, false)] {
            let mut s = session("averaged");
            s.subject = Subject::Planet;
            s.set_average(minutes).unwrap();
            built(&mut s);
            s.decide(&[5], false, "smudge");
            assert_eq!(s.is_current(Stage::Align), still_good, "{minutes}");
        }
    }

    #[test]
    fn light_is_made_even() {
        let l = Light { level: 40000.0, peak: 50000.0, even: true };
        let q = Quality { level: 20000.0, ..Quality::default() };
        assert!((l.gain(&q) * 20000.0 - 0.8).abs() < 1e-9);
    }

    #[test]
    fn the_full_sun_is_not_cut_off_when_most_frames_have_only_its_edge() {
        // more than half of the frames are a crescent, which has only the darker edge
        let peak = |i: usize| {
            if i == 7 {
                65535.0
            } else if i % 5 < 2 {
                53000.0
            } else {
                38000.0
            }
        };
        let with = |i: usize| Frame { quality: Quality { level: 25000.0, peak: peak(i), ..Quality::default() }, ..frame(i) };
        let frames: Vec<Frame> = (0..50).map(with).collect();
        let most = |eclipse: bool| 53000.0 * Light::of(&frames, Subject::Sun, eclipse).gain(&frames[0].quality);
        assert!((most(true) - 1.0).abs() < 1e-9 && most(false) > 1.3);
    }
}
