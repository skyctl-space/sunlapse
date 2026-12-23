//! A session: one day's timelapse, in one folder, described by `session.json`. It remembers every decision and what each stage was made
//! from, so a change re-runs only what depends on it.

use crate::crop::{self, Size};
use crate::scan::{Cut, Rules};
use anyhow::{bail, ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub const FILE: &str = "session.json";
const VERSION: u32 = 1;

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

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Frame {
    /// The stack's file name without its extension.
    pub name: String,
    /// The local time in the file name, HHMMSS: how frames are named to people.
    pub clock: String,
    pub source: PathBuf,
    pub obs: String,
    pub time: f64,
    pub size: Size,
    pub quality: Quality,
    pub disc: Option<Disc>,
    pub segment: usize,
    pub rotate: bool,
    pub verdict: Verdict,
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

/// What a stage was made from, and for which frames.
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

#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Looks {
    /// The settings file of ImPPG, relative to the session's folder.
    pub imppg: Option<String>,
    pub imppg_from: String,
    /// The PixInsight process icons (.xpsm), and which icon to use when there are several.
    pub pixinsight: Option<String>,
    pub pixinsight_icon: Option<String>,
    pub pixinsight_from: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Video {
    pub fps: f64,
    /// Also a video of the full picture size, in HEVC.
    pub full: bool,
}

impl Default for Video {
    fn default() -> Video {
        Video { fps: 24.0, full: true }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Session {
    pub version: u32,
    pub date: String,
    /// The recorder's data folder and the folder of this session's stacks in it.
    pub source: PathBuf,
    pub stacks: PathBuf,
    pub rules: Rules,
    pub light: Light,
    pub looks: Looks,
    pub video: Video,
    pub frames: Vec<Frame>,
    pub cuts: Vec<Cut>,
    pub skipped: Vec<(String, String)>,
    pub done: Vec<Done>,
    /// How the last `processed` pictures were coloured: `pixinsight` or `built-in`.
    pub finished_with: String,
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

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v.get(v.len() / 2).copied().unwrap_or(0.0)
}

impl Light {
    pub fn of(frames: &[Frame]) -> Light {
        let good = |f: fn(&Quality) -> f64| median(frames.iter().filter(|x| x.verdict.keep).map(|x| f(&x.quality)).filter(|v| *v > 0.0).collect());
        Light { level: good(|q| q.level), peak: good(|q| q.peak), even: true }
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
            light: Light::of(&scan.frames),
            looks: Looks::default(),
            video: Video::default(),
            frames: scan.frames,
            cuts: scan.cuts,
            skipped: scan.skipped,
            done: vec![],
            finished_with: String::new(),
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
        Ok(s)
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
            if let Some(o) = old.iter().find(|o| o.name == f.name && o.verdict.by_user) {
                f.verdict = o.verdict.clone();
            }
        }
        self.cuts = scan.cuts;
        self.skipped = scan.skipped;
        let even = self.light.even;
        self.light = Light { even, ..Light::of(&self.frames) };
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

    /// The fingerprint of everything a stage depends on, for the given frames.
    fn key(&self, stage: Stage, frames: &BTreeSet<String>) -> String {
        let before = |s: Stage| self.done(s).map(|d| d.key.clone()).unwrap_or_default();
        let mut parts: Vec<Vec<u8>> = vec![stage.to_string().into_bytes()];
        match stage {
            Stage::Blink | Stage::Align => {
                if stage == Stage::Align {
                    parts.push(format!("{:?}", self.rules.aligner).into_bytes());
                }
                for f in self.frames.iter().filter(|f| frames.contains(&f.name)) {
                    parts.push(format!("{} {} {:.6e}", f.name, f.rotate, self.light.gain(&f.quality)).into_bytes());
                }
            }
            Stage::Calibrate => {
                parts.push(before(Stage::Align).into_bytes());
                parts.push(self.look_bytes(&self.looks.imppg));
            }
            Stage::Finish => {
                parts.push(before(Stage::Calibrate).into_bytes());
                parts.push(self.look_bytes(&self.looks.pixinsight));
                parts.push(self.looks.pixinsight_icon.clone().unwrap_or_default().into_bytes());
            }
            Stage::Render => {
                parts.push(before(Stage::Finish).into_bytes());
                parts.extend(frames.iter().map(|f| f.clone().into_bytes()));
                parts.push(format!("{} {}", self.video.fps, self.video.full).into_bytes());
            }
        }
        fingerprint(parts.iter().map(Vec::as_slice))
    }

    /// Whether a stage's result can be used as it is. Discarding a frame leaves the earlier stages valid: they simply have one frame more
    /// than needed. Only the video must have exactly the frames that are kept.
    pub fn is_current(&self, stage: Stage) -> bool {
        let Some(d) = self.done(stage) else { return false };
        let kept = self.kept_names();
        let enough = if stage == Stage::Render { d.frames == kept } else { kept.is_subset(&d.frames) };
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

    /// The records of the stages before `stage` still match the present settings (their files may be gone).
    fn valid_upstream(&self, stage: Stage) -> bool {
        Stage::ALL.iter().filter(|s| **s < stage && **s != Stage::Blink).all(|s| self.is_current_for(*s))
    }

    /// The picture size after alignment for the kept frames, and for those of the last alignment.
    pub fn crop(&self) -> (Size, Option<Size>) {
        let size = self.frames.first().map_or(Size { w: 0, h: 0 }, |f| f.size);
        let of = |keep: &dyn Fn(&Frame) -> bool| crop::common(size, &crate::scan::points(self.frames.iter().enumerate().filter(|(_, f)| keep(f))));
        (of(&|f| f.verdict.keep), self.done(Stage::Align).map(|d| of(&|f| d.frames.contains(&f.name))))
    }

    /// How much larger the picture would be if it was aligned again without the frames discarded since.
    pub fn realign_gain(&self) -> f64 {
        match self.crop() {
            (now, Some(then)) if then.area() > 0.0 => now.area() / then.area() - 1.0,
            _ => 0.0,
        }
    }

    /// Finds frames by local time (`134159`), a range of times (`134159-135100`) or a part of the file name (`b193`).
    pub fn find(&self, what: &str) -> Result<Vec<usize>> {
        let is_clock = |s: &str| (4..=6).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit());
        let pick = |f: &dyn Fn(&Frame) -> bool| self.frames.iter().enumerate().filter(|(_, x)| f(x)).map(|(i, _)| i).collect::<Vec<_>>();
        let hit = match what.split_once('-') {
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
        ensure!(files.iter().all(|f| f.starts_with(&self.dir) && !f.starts_with(&self.source)), "refusing to remove files outside the session");
        let bytes = files.iter().filter_map(|f| f.metadata().ok()).map(|m| m.len()).sum();
        if !files.is_empty() {
            #[allow(unused_mut)]
            let mut t = trash::TrashContext::default();
            #[cfg(target_os = "macos")]
            {
                use trash::macos::{DeleteMethod, TrashContextExtMacos};
                t.set_delete_method(DeleteMethod::NsFileManager);
            }
            t.delete_all(&files).context("could not move the files to the Trash")?;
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
            obs: String::new(),
            time: i as f64 * 45.0,
            size: Size { w: 1000, h: 800 },
            quality: Quality { level: 40000.0, peak: 50000.0, ..Quality::default() },
            disc: Some(Disc { x: 500.0 + i as f64, y: 700.0, r: 600.0, fitted: true }),
            segment: 0,
            rotate: false,
            verdict: Verdict::keep(),
        }
    }

    fn session(name: &str) -> Session {
        let dir = std::env::temp_dir().join(format!("sunlapse-s-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let scan = Scan { frames: (0..6).map(frame).collect(), cuts: vec![], skipped: vec![] };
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
        s.looks.imppg = Some("a.xml".into());
        s.looks.pixinsight = Some("b.xpsm".into());
        built(&mut s);
        std::fs::write(s.dir.join("b.xpsm"), "two").unwrap();
        assert_eq!(s.first_stale(), Some(Stage::Finish));
        std::fs::write(s.dir.join("a.xml"), "two").unwrap();
        assert_eq!(s.first_stale(), Some(Stage::Calibrate));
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
        s.looks.imppg = Some("a.xml".into());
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
        s.rescan(Scan { frames: again, cuts: vec![], skipped: vec![] });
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
    fn light_is_made_even() {
        let l = Light { level: 40000.0, peak: 50000.0, even: true };
        let q = Quality { level: 20000.0, ..Quality::default() };
        assert!((l.gain(&q) * 20000.0 - 0.8).abs() < 1e-9);
    }
}
