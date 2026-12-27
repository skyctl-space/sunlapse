//! From stacks to video without a question. Every choice has a default and leaves a reason in the session.

use crate::develop::{self, Job};
use crate::export::{self, Export};
use crate::pixinsight::{PixInsight, Task};
use crate::process::{go_on, Stopped};
use crate::{average, overlay, page, pictures, render, videos, Config};
use anyhow::{bail, ensure, Context, Result};
use rayon::prelude::*;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use sunlapse_core::crop::{self, Size};
use sunlapse_core::looks::{self, Settings};
use sunlapse_core::scan::Aligner;
use sunlapse_core::session::{self, Frame, InVideo, Session, Stage, TRIES};
use sunlapse_core::start::{self, Pair, Start, LAST, OWN};
use sunlapse_core::{fits, folder, many, scan, space};
use sunlapse_develop::{Color, Kind};

/// How often a long stage writes down which frames are finished, for the case that the program ends without a word.
const SAVE_EVERY: Duration = Duration::from_secs(10);
/// A stage writes here, in its own folder, until a file is complete.
const PART: &str = ".part";

#[derive(Clone, Debug)]
pub enum Event {
    /// A stage begins, with this many frames to do.
    Start(Stage, usize),
    /// The part done, 0 to 1.
    Progress(Stage, f64),
    /// Videos are stacked, before all stages: how many, and the part done.
    Stacking(usize, f64),
    /// Copies and files are made, after all stages: the part done.
    Extras(f64),
    Note(String),
}

pub struct Pipeline<'a> {
    pub config: &'a Config,
    pub events: &'a (dyn Fn(Event) + Sync),
    /// Set by somebody else to end the work. What is finished by then is kept.
    pub stop: &'a AtomicBool,
}

/// The frames that a stage has to make one by one. Finished files are moved into place and counted.
struct Batch<'a> {
    names: Vec<String>,
    jobs: Vec<Job>,
    /// The folder that the jobs write in.
    part: PathBuf,
    targets: Vec<PathBuf>,
    pipeline: &'a Pipeline<'a>,
    dir: PathBuf,
    stage: Stage,
    key: String,
    of: usize,
    state: Mutex<(Vec<String>, usize, Instant)>,
}

impl Batch<'_> {
    /// A job has written its file.
    fn done(&self, n: usize) -> Result<()> {
        self.add(&self.names[n], &self.jobs[n].1, &self.targets[n])
    }

    fn add(&self, name: &str, part: &Path, to: &Path) -> Result<()> {
        std::fs::rename(part, to).with_context(|| format!("cannot write {}", to.display()))?;
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        s.0.push(name.to_string());
        (self.pipeline.events)(Event::Progress(self.stage, s.0.len() as f64 / self.of as f64));
        if s.2.elapsed() > SAVE_EVERY {
            let new = s.0[s.1..].to_vec();
            Session::update(&self.dir, |d| {
                d.set_made(self.stage, &self.key, new);
                Ok(())
            })?;
            (s.1, s.2) = (s.0.len(), Instant::now());
        }
        Ok(())
    }

    /// Writes the finished frames down, whether or not they are all.
    fn end(self, s: &mut Session) {
        let _ = std::fs::remove_dir_all(&self.part);
        s.set_made(self.stage, &self.key, self.state.into_inner().unwrap_or_else(|e| e.into_inner()).0);
    }
}

impl Pipeline<'_> {
    fn note(&self, s: impl Into<String>) {
        (self.events)(Event::Note(s.into()))
    }

    /// The session of a day: the one that is there (with bursts recorded since taken in), or a new one.
    pub fn open(&self, date: &str, dir: &Path, source: Option<&Path>, target: Option<&str>) -> Result<Session> {
        space::check_target(dir, self.config.allow_internal_disk)?;
        if Session::exists(dir) {
            let mut s = self.config.session(dir)?;
            // the drive with the stacks may be away: everything after the first stage works without it
            if s.new_stacks() > 0 {
                self.note("there are new stacks since the last run");
                self.rescan(&mut s)?;
            }
            return Ok(s);
        }
        self.check_free(dir)?;
        let r = match target {
            Some(t) if folder::is_day(date) => self.config.recorded_target(source, date, t)?,
            _ => self.config.recorded_as(source, date)?,
        };
        self.create(date, dir, &r.source, &r.stacks)
    }

    /// The same for a folder with pictures of any program (ADR 0018).
    pub fn open_folder(&self, name: &str, dir: &Path, pictures: &Path) -> Result<Session> {
        if Session::exists(dir) {
            return self.open(name, dir, None, None);
        }
        space::check_target(dir, self.config.allow_internal_disk)?;
        folder::check(pictures)?;
        self.check_free(dir)?;
        self.create(name, dir, pictures, pictures)
    }

    fn check_free(&self, dir: &Path) -> Result<()> {
        if let Some(d) = Stage::ALL.iter().filter_map(|s| s.folder()).find(|d| dir.join(d).exists()) {
            bail!("{} already has a folder \"{d}\" that sunlapse did not make; choose another folder with --session", dir.display());
        }
        Ok(())
    }

    fn create(&self, date: &str, dir: &Path, source: &Path, stacks: &Path) -> Result<Session> {
        self.note(format!("stacks: {}", stacks.display()));
        let rules = self.config.rules.clone();
        let found = self.scan(source, stacks, &rules)?;
        let mut s = Session::new(dir, date, source, stacks, rules, found);
        s.average_if_dense();
        s.video = self.config.video.clone();
        self.inherit_looks(&mut s)?;
        s.save()?;
        Ok(s)
    }

    fn scan(&self, source: &Path, stacks: &Path, rules: &scan::Rules) -> Result<scan::Scan> {
        (self.events)(Event::Start(Stage::Blink, scan::files(source, stacks).0.len()));
        let r = scan::scan(source, stacks, rules, &|n, all| {
            (self.events)(Event::Progress(Stage::Blink, n as f64 / all as f64 * 0.5));
            !self.stop.load(Ordering::Relaxed)
        });
        go_on(self.stop).and(r)
    }

    /// Judges the frames again, after new stacks or a change of the rules.
    pub fn rescan(&self, s: &mut Session) -> Result<()> {
        let found = self.scan(&s.source, &s.stacks, &s.rules)?;
        if !Session::exists(&s.dir) {
            return self.take_in(s, found);
        }
        *s = Session::update(&s.dir, |d| {
            d.rules = s.rules.clone();
            self.take_in(d, found)
        })?
        .0;
        Ok(())
    }

    /// Looks how the field turns on a day of an earlier version, and changes nothing else.
    pub fn measure_field(&self, dir: &Path) -> Result<()> {
        let s = self.config.session(dir)?;
        let found = scan::scan(&s.source, &s.stacks, &s.rules, &|_, _| !self.stop.load(Ordering::Relaxed));
        let found = go_on(self.stop).and(found)?;
        Session::update(dir, |d| {
            d.take_field(&found);
            Ok(())
        })?;
        Ok(())
    }

    /// Something else in the pictures than was thought also needs other adjustments to begin with.
    fn take_in(&self, s: &mut Session, found: scan::Scan) -> Result<()> {
        let before = (s.subject, s.colored, s.is_hdr());
        s.rescan(found);
        if (s.subject, s.colored, s.is_hdr()) != before {
            self.inherit_looks(s)?;
        }
        Ok(())
    }

    /// Takes the adjustments of the day that was worked on last and has some, of the same kind of pictures, or the usual ones. The user changes the copy; the other day keeps its own.
    fn inherit_looks(&self, s: &mut Session) -> Result<()> {
        let root = s.dir.parent().map(Path::to_path_buf).unwrap_or_default();
        let mut days: Vec<PathBuf> =
            std::fs::read_dir(&root).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir() && *p != s.dir).collect();
        days.retain(|p| Session::exists(p));
        days.sort_by_key(|p| (p.join(session::FILE).metadata().and_then(|m| m.modified()).ok(), p.clone()));
        let days: Vec<Session> = days.iter().rev().filter_map(|d| Session::load(d).ok()).filter(|d| d.is_like(s)).collect();
        if let Some(d) = days.iter().find(|d| s.pace.is_empty() && !d.pace.is_empty()) {
            s.pace = d.pace.clone();
        }
        let (sharpening, color) = looks::usual(s);
        let mut inherited = false;
        for k in looks::KINDS {
            let taken = days.iter().filter_map(|d| d.look_file(k)).any(|(f, icon)| s.load_look(&f, icon).is_ok_and(|l| l.0 == k));
            inherited |= taken;
            if !taken {
                s.adjust(&match k {
                    Kind::Sharpening => Settings::Sharpening(sharpening.clone()),
                    Kind::Color => Settings::Color(color.clone()),
                })?;
            }
        }
        // the sky is another one every night
        if let Some(sky) = s.prepared_sky() {
            let own = s.color()?.settings;
            if own.sky != [0.0; 3] && own.sky != sky {
                s.adjust(&Settings::Color(Color { sky, ..own }))?;
            }
        }
        // the day they are from may have had one exposure only
        if s.is_hdr() {
            let mut own = s.sharpening()?.settings;
            if own.outside.is_none() && own.dark == 0.0 {
                (own.outside, own.dark) = (sharpening.outside, sharpening.dark);
                s.adjust(&Settings::Sharpening(own))?;
            }
        }
        let base: Pair = s.in_use()?;
        s.last = inherited.then(|| base.clone());
        s.start = Some(if inherited { Start { id: LAST.into(), base, dials: Default::default() } } else { s.usual_start() });
        Ok(())
    }

    /// Runs what is out of date, and only that. `s` is what was decided when it began; what the user changes meanwhile is for the next run.
    pub fn run(&self, s: &mut Session) -> Result<()> {
        ensure!(s.kept().count() >= 2, "only {} frames are kept: nothing to make a video of", s.kept().count());
        if s.process().is_some() && s.first_stale().is_some_and(|t| t <= Stage::Finish) {
            // to know it now is better than after the sharpening
            self.pixinsight()?;
        }
        // from here on a change of the settings begins a new version
        let used = s.looks.used();
        s.close_versions(&used);
        Session::update(&s.dir, |d| {
            d.close_versions(&used);
            Ok(())
        })?;
        self.stack(s)?;
        while let Some(stage) = s.first_stale() {
            go_on(self.stop)?;
            let (n, t) = (s.lacking(stage).len(), Instant::now());
            (self.events)(Event::Start(stage, n));
            let r = match stage {
                Stage::Blink => self.blink(s),
                Stage::Align => self.align(s),
                Stage::Calibrate => self.calibrate(s),
                Stage::Finish => self.finish(s),
                Stage::Render => self.render(s),
            };
            if r.is_ok() && n >= 5 {
                s.pace.insert(s.pace_name(stage), t.elapsed().as_secs_f64() / n as f64);
            }
            // also after an error: some frames may be finished
            s.save_work()?;
            r?;
            ensure!(s.is_current(stage), "the stage \"{stage}\" ended without all its files");
        }
        self.extras(s, &|x| (self.events)(Event::Extras(x))).map_err(|e| {
            if e.is::<Stopped>() {
                e
            } else {
                e.context("The video is ready, but not everything besides it")
            }
        })
    }

    /// Stacks the videos of the kept frames that are only rough pictures so far, and measures them again.
    fn stack(&self, s: &mut Session) -> Result<()> {
        let (todo, _) = videos::to_stack(s);
        if !todo.is_empty() {
            (self.events)(Event::Stacking(todo.len(), 0.0));
            videos::stack_these(&s.stacks, &todo, self.stop, &|x| (self.events)(Event::Stacking(todo.len(), x)))?;
        }
        // also those of a run that was stopped right here
        let Some(m) = videos::made(&s.stacks).filter(|m| m.rough_first) else { return Ok(()) };
        let way = |f: &str| m.stacked.get(f).map(|h| videos::name_of(*h));
        if s.frames.iter().all(|f| f.way == way(&f.name)) {
            return Ok(());
        }
        let found = scan::scan(&s.source, &s.stacks, &s.rules, &|_, _| !self.stop.load(Ordering::Relaxed));
        let found = go_on(self.stop).and(found)?;
        s.take_stacks(found.clone(), &way);
        Session::update(&s.dir, |d| {
            d.take_stacks(found, &way);
            Ok(())
        })?;
        let kept = s.kept().count();
        self.note(format!("{} videos stacked with {}", todo.len(), videos::name_of(m.how)));
        ensure!(kept >= 2, "only {kept} frames are kept: nothing to make a video of");
        Ok(())
    }

    /// What a stage that works frame by frame has to do.
    fn begin(&self, s: &Session, from: Stage, to: Stage) -> Result<Batch<'_>> {
        let part = s.dir.join(to.folder().unwrap_or("")).join(PART);
        let _ = std::fs::remove_dir_all(&part);
        std::fs::create_dir_all(&part)?;
        let todo: Vec<&str> = s.lacking(to).iter().map(|f| f.name.as_str()).collect();
        Ok(Batch {
            names: todo.iter().map(|n| n.to_string()).collect(),
            jobs: todo.iter().map(|n| (s.path(from, n), part.join(to.file(n)))).collect(),
            targets: todo.iter().map(|n| s.path(to, n)).collect(),
            part,
            pipeline: self,
            dir: s.dir.clone(),
            stage: to,
            key: s.wanted(to),
            of: todo.len(),
            state: Mutex::new((vec![], 0, Instant::now())),
        })
    }

    fn names(&self, s: &Session) -> BTreeSet<String> {
        s.kept().map(|f| f.name.clone()).collect()
    }

    pub(crate) fn blink(&self, s: &mut Session) -> Result<()> {
        let pixels: f64 = s.kept().map(|f| f.size.area()).sum();
        let pixels = if s.colored { 3.0 * pixels } else { pixels };
        let (need, free) = ((pixels * 11.0) as u64 + (1 << 30), fs4::available_space(&s.dir).context("cannot read the free space")?);
        ensure!(free > need, "{} needs about {} GB and the drive has {} GB free", s.dir.display(), need >> 30, free >> 30);
        // a restored frame needs only its own copy; the others are there already
        let before: BTreeSet<String> = match s.done(Stage::Blink) {
            Some(d) if s.is_current_for(Stage::Blink) => d.frames.clone(),
            _ => {
                s.clear(Stage::Blink)?;
                BTreeSet::new()
            }
        };
        std::fs::create_dir_all(s.dir.join("blinked"))?;
        let todo: Vec<_> = s.kept().filter(|f| !before.contains(&f.name) || !s.path(Stage::Blink, &f.name).is_file()).collect();
        if let Some(f) = todo.first() {
            space::check_mounted(&f.source)?;
        }
        let done = AtomicUsize::new(0);
        let written = Mutex::new(before.clone());
        let at_once = many::at_once(todo.first().map(|f| &f.source));
        let failed = AtomicBool::new(false);
        let r = many::each(&todo, at_once, |f| {
            go_on(self.stop)?;
            if failed.load(Ordering::Relaxed) {
                return Ok(());
            }
            let made = fits::write_frame(f, &s.path(Stage::Blink, &f.name), s.light.gain(&f.quality));
            made.inspect_err(|_| failed.store(true, Ordering::Relaxed))?;
            (self.events)(Event::Progress(Stage::Blink, 0.5 + 0.5 * (done.fetch_add(1, Ordering::Relaxed) + 1) as f64 / todo.len() as f64));
            written.lock().unwrap_or_else(|e| e.into_inner()).insert(f.name.clone());
            anyhow::Ok(())
        });
        let r = r.into_iter().collect();
        s.set_done(Stage::Blink, written.into_inner().unwrap_or_else(|e| e.into_inner()));
        r
    }

    /// The new pictures are made beside the old ones and take their place at once, because all have the same cut.
    fn align(&self, s: &mut Session) -> Result<()> {
        let folder = s.dir.join(Stage::Align.folder().unwrap_or(""));
        let part = folder.join(PART);
        let _ = std::fs::remove_dir_all(&part);
        std::fs::create_dir_all(&part)?;
        if s.rules.aligner != Aligner::Limb {
            s.rules.aligner = Aligner::Limb;
            Session::update(&s.dir, |d| {
                d.rules.aligner = Aligner::Limb;
                Ok(())
            })?;
        }
        let size = match self.align_on_limb(s, &part).and_then(|size| self.average(s, &part).map(|_| size)) {
            Ok(size) => size,
            Err(e) => {
                let _ = std::fs::remove_dir_all(&part);
                return Err(e);
            }
        };
        s.clear(Stage::Align)?;
        s.save_work()?; // from here on the old alignment is gone
        for f in s.kept() {
            let name = Stage::Align.file(&f.name);
            std::fs::rename(part.join(&name), folder.join(&name)).with_context(|| format!("the alignment left out {}", f.clock))?;
        }
        let _ = std::fs::remove_dir_all(&part);
        let _ = std::fs::remove_dir_all(s.dir.join(TRIES));
        s.set_done(Stage::Align, self.names(s));
        s.aligned = Some(size);
        Ok(())
    }

    /// Averages the aligned pictures of a planet with their neighbors, in the same folder.
    pub(crate) fn average(&self, s: &Session, folder: &Path) -> Result<()> {
        let Some(minutes) = s.averages() else { return Ok(()) };
        let new = folder.join("averaged");
        std::fs::create_dir_all(&new)?;
        let (all, done) = (s.kept().count(), AtomicUsize::new(0));
        let told = average::average(s, minutes, folder, &new, &|| {
            // the event of the alignment itself went up to the end already
            (self.events)(Event::Progress(Stage::Align, (done.fetch_add(1, Ordering::Relaxed) + 1) as f64 / all as f64));
            go_on(self.stop)
        })?;
        for f in s.kept() {
            let name = Stage::Align.file(&f.name);
            std::fs::rename(new.join(&name), folder.join(&name))?;
        }
        std::fs::remove_dir(&new)?;
        self.note(told);
        Ok(())
    }

    pub(crate) fn align_on_limb(&self, s: &Session, out: &Path) -> Result<Size> {
        // a frame that was brought back although its limb was not found
        let lost: Vec<String> = s.kept().filter(|f| !f.disc.is_some_and(|d| d.fitted)).map(|f| f.clock.clone()).collect();
        ensure!(lost.is_empty(), "{}'s edge was not found in {}: leave these frames out", s.subject.called(), lost.join(", "));
        let frames: Vec<_> = s.kept().enumerate().collect();
        let centres = scan::points(frames.iter().copied());
        let done = AtomicUsize::new(0);
        let one = |f: &Frame, write: &dyn Fn(&Path, &Path) -> Result<()>| {
            go_on(self.stop)?;
            write(&s.path(Stage::Blink, &f.name), &out.join(Stage::Align.file(&f.name)))?;
            (self.events)(Event::Progress(Stage::Align, (done.fetch_add(1, Ordering::Relaxed) + 1) as f64 / frames.len() as f64));
            anyhow::Ok(())
        };
        if s.turns() {
            let t = s.turned(s.frames.iter().enumerate().filter(|(_, f)| f.verdict.keep));
            ensure!(
                t.size.w >= 64 && t.size.h >= 64,
                "the frames share only {} x {} pixels; leave out the ones where {} was elsewhere",
                t.size.w,
                t.size.h,
                s.subject.called()
            );
            frames
                .par_iter()
                .zip(&centres)
                .try_for_each(|((_, f), c)| one(f, &|from, to| fits::write_turned(from, to, (c.x, c.y), f.roll, &t, s.apart(f))))?;
            self.note(format!("the field turned by {:.1} degrees, which is taken back; picture {} x {}", scan::span(&s.frames), t.size.w, t.size.h));
            return Ok(t.size);
        }
        ensure!(!centres.is_empty(), "no frames to align");
        let moves = crop::moves(&centres);
        let (left, top, w, h) = limb_align::common(&moves);
        ensure!(
            w >= 64 && h >= 64,
            "the frames share only {w} x {h} pixels; discard the ones where {} was elsewhere (sunlapse status)",
            s.subject.called()
        );
        frames
            .par_iter()
            .zip(&moves)
            .try_for_each(|((_, f), (_, m))| one(f, &|from, to| fits::write_window(from, to, (left - m.0, top - m.1), (w, h), s.apart(f))))?;
        self.note(format!("picture after alignment: {w} x {h}"));
        Ok(Size { w: w as u32, h: h as u32 })
    }

    fn note_left_out(&self, what: &str, left_out: &[String]) {
        if !left_out.is_empty() {
            self.note(format!("{what}: not taken over from the file: {}", left_out.join(", ")));
        }
    }

    fn calibrate(&self, s: &mut Session) -> Result<()> {
        let look = s.sharpening()?;
        self.note(format!("sharpening {}", s.looks.number(Kind::Sharpening, &s.looks.used()).unwrap_or(0)));
        self.note_left_out("sharpening", &look.left_out);
        let b = self.begin(s, Stage::Align, Stage::Calibrate)?;
        let r = develop::sharpen(&b.jobs, &look.settings, s.round(), self.stop, &|n| b.done(n));
        b.end(s);
        r
    }

    fn finish(&self, s: &mut Session) -> Result<()> {
        let look = s.color()?;
        self.note(format!("color {}", s.looks.number(Kind::Color, &s.looks.used()).unwrap_or(0)));
        self.note_left_out("color", &look.left_out);
        let b = self.begin(s, Stage::Calibrate, Stage::Finish)?;
        let r = if look.settings.pixinsight.is_some() {
            let targets: Vec<PathBuf> = b.jobs.iter().map(|j| j.1.clone()).collect();
            self.in_pixinsight(s, &b.part, &targets, &|n| fits::read_sharpened(&b.jobs[n].0), &|n| b.done(n))
        } else {
            develop::color(&b.jobs, &look.settings, self.stop, &|n| b.done(n))
        };
        b.end(s);
        r
    }

    fn pixinsight(&self) -> Result<PixInsight> {
        let p = self.config.pixinsight_program();
        p.map(PixInsight).context("The color uses PixInsight, which was not found. Choose it in the settings, or color with SunLapse alone")
    }

    /// Colors sharpened pictures (width, height, pixels) with the process icon that the session uses. `work` is a folder for what is in between.
    pub fn in_pixinsight(
        &self,
        s: &Session,
        work: &Path,
        targets: &[PathBuf],
        sharpened: &(dyn Fn(usize) -> Result<(usize, usize, Vec<f32>)> + Sync),
        done: &dyn Fn(usize) -> Result<()>,
    ) -> Result<()> {
        let color = s.color()?.settings;
        let (p, icons) = s.process().context("no process icon is chosen")?;
        ensure!(icons.is_file(), "the file with the process icon \"{}\" is gone; choose it again", p.icon);
        self.note(format!("PixInsight runs \"{}\" of {}", p.icon, p.from));
        let make = |n: usize, to: &Path| develop::for_pixinsight(&color, p.alone, sharpened(n)?, to);
        self.pixinsight()?.finish(&Task { icons: &icons, icon: &p.icon, make: &make, targets, work }, self.stop, done)
    }

    /// The video of a session. Versions before 1.0 also made a small one, and could leave this one out: then it is that one.
    pub fn video(s: &Session) -> PathBuf {
        let [full, small] = [" full", ""].map(|x| s.dir.join(format!("SunLapse {}{x}.mov", s.date)));
        if !full.is_file() && small.is_file() {
            return small;
        }
        full
    }

    /// Makes a copy of the finished video, cut and sized for where it is shown.
    pub fn export(&self, s: &Session, how: &Export, to: &Path) -> Result<()> {
        how.check()?;
        let (ffmpeg, video, frames) = (self.ffmpeg()?, Self::video(s), s.in_video.as_ref().map_or(1, |v| v.frames.len()));
        let say = |f| (self.events)(Event::Progress(Stage::Render, f));
        let fps = s.in_video.as_ref().and_then(|v| v.fps).unwrap_or(s.video.fps);
        let mut from =
            export::Source { video: &video, size: export::size(&ffmpeg, &video)?, fps, frames, layers: None, encoding: self.config.encoder };
        // beside the copy: there is room, and it goes away with everything in it
        let mut work = None;
        if how.overlay {
            let w = work.insert(pictures::Work::beside(&std::path::absolute(to)?)?);
            from.layers = overlay::layers(s, how, from.size, &self.config.words, &w.0, self.stop, &|f| say(0.3 * f))?;
        }
        let begin = if from.layers.as_ref().is_some_and(|l| l.files.len() > 1) { 0.3 } else { 0.0 };
        let say = |f| say(begin + (1.0 - begin) * f);
        match how.kind() {
            export::Kind::Page => page::make(&ffmpeg, s, &from, how, to, self.stop, &say),
            _ => export::export(&ffmpeg, &from, how, to, self.stop, &say),
        }
    }

    /// The size of a GIF or a web page of this day, if nobody says another one: all of the picture, with at most `side` pixels on the longer side.
    pub fn whole_shape(&self, s: &Session, side: f64) -> Result<(u32, u32)> {
        let (w, h) = export::size(&self.ffmpeg()?, &Self::video(s))?;
        let k = (side / w.max(h) as f64).min(1.0);
        let even = |n: u32| ((n as f64 * k / 2.0).round() as u32 * 2).max(64);
        Ok((even(w), even(h)))
    }

    pub(crate) fn ffmpeg(&self) -> Result<PathBuf> {
        self.config.ffmpeg_program().context("ffmpeg was not found; install it, or name it in the settings (ffmpeg = \"...\")")
    }

    fn render(&self, s: &mut Session) -> Result<()> {
        let ffmpeg = self.ffmpeg()?;
        let files: Vec<PathBuf> = s.kept().map(|f| s.path(Stage::Finish, &f.name)).collect();
        let to = s.dir.join(format!("SunLapse {} full.mov", s.date));
        render::render(&ffmpeg, &files, s.video.fps, self.config.encoder, &to, self.stop, &|f| (self.events)(Event::Progress(Stage::Render, f)))?;
        s.set_done(Stage::Render, self.names(s));
        s.in_video = Some(InVideo {
            calibrate: s.wanted(Stage::Calibrate),
            finish: s.wanted(Stage::Finish),
            looks: s.looks.used(),
            frames: self.names(s),
            at: looks::now(),
            fps: Some(s.video.fps),
        });
        let name = s.start().map_or(OWN.into(), |x| x.id);
        s.note_look(&s.looks.used(), start::name_of(&name).into(), looks::now());
        Ok(())
    }
}

#[cfg(test)]
#[cfg(unix)]
mod tests {
    use super::*;

    use std::os::unix::fs::PermissionsExt;
    use sunlapse_core::scan::{Rules, Scan};
    use sunlapse_core::session::{Quality, Verdict};
    use sunlapse_develop::{Color, Sharpening};

    /// Stands in for ffmpeg: writes the videos.
    const FFMPEG: &str = "#!/bin/sh\nfor a; do case \"$a\" in *.mov) echo x > \"$a\";; esac; done";

    fn picture() -> Vec<u8> {
        let mut b = String::new();
        for c in ["SIMPLE  = T", "BITPIX  = 16", "NAXIS   = 2", "NAXIS1  = 16", "NAXIS2  = 8", "BZERO   = 32768", "BSCALE  = 1", "END"] {
            b += &format!("{c:80}");
        }
        let mut b = format!("{b:2880}").into_bytes();
        b.resize(2880 * 2, 0);
        b
    }

    /// A session of 40 aligned frames, and the settings to run it with.
    fn made(name: &str) -> (Config, Session) {
        let root = std::env::temp_dir().join(format!("sunlapse-p-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let program = |n: &str, text: &str| {
            let p = root.join(n);
            std::fs::write(&p, text).unwrap();
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
            Some(p)
        };
        let c = Config { ffmpeg: program("ffmpeg", FFMPEG), ..Config::default() };
        let frame = |i: usize| Frame {
            more: vec![],
            name: format!("f{i:02}"),
            clock: format!("1000{i:02}"),
            source: root.join("none"),
            obs: String::new(),
            time: i as f64,
            size: Size { w: 16, h: 8 },
            quality: Quality::default(),
            disc: None,
            segment: 0,
            rotate: false,
            roll: 0.0,
            apart: None,
            way: None,
            part: None,
            verdict: Verdict::keep(),
        };
        let scan = Scan { frames: (0..40).map(frame).collect(), ..Scan::default() };
        let mut s = Session::new(&root.join("260101"), "2026-01-01", &root, &root, Rules::default(), scan);
        let names: BTreeSet<String> = s.frames.iter().map(|f| f.name.clone()).collect();
        for st in [Stage::Blink, Stage::Align] {
            std::fs::create_dir_all(s.dir.join(st.folder().unwrap())).unwrap();
            names.iter().for_each(|n| std::fs::write(s.path(st, n), picture()).unwrap());
            s.set_done(st, names.clone());
        }
        s.adjust(&Settings::Sharpening(Sharpening::default())).unwrap();
        s.save().unwrap();
        (c, s)
    }

    #[test]
    fn a_stopped_run_keeps_its_frames_and_the_next_one_goes_on() {
        let (c, mut s) = made("stop");
        let (stop, root) = (AtomicBool::new(false), s.dir.parent().unwrap().to_path_buf());
        let events = |e: Event| {
            if matches!(e, Event::Progress(Stage::Calibrate, _)) {
                stop.store(true, Ordering::Relaxed);
            }
        };
        let e = Pipeline { config: &c, events: &events, stop: &stop }.run(&mut s).unwrap_err();
        assert!(e.is::<Stopped>(), "{e:#}");
        let kept = Session::load(&s.dir).unwrap();
        let left = kept.lacking(Stage::Calibrate).len();
        assert!((30..40).contains(&left), "{left}");
        // meanwhile the user leaves a frame out, and the next run has only the rest to do
        let (mut s, _) = Session::update(&s.dir, |s| Ok(s.decide(&[39], false, ""))).unwrap();
        let first = Mutex::new(None);
        let events = |e: Event| {
            if let Event::Start(Stage::Calibrate, n) = e {
                *first.lock().unwrap() = Some(n);
            }
        };
        Pipeline { config: &c, events: &events, stop: &AtomicBool::new(false) }.run(&mut s).unwrap();
        assert!(first.lock().unwrap().unwrap() <= left);
        let s = Session::load(&s.dir).unwrap();
        assert_eq!((s.first_stale(), s.in_video.as_ref().unwrap().frames.len()), (None, 39));
        assert!(!s.dir.join("calibrated").join(PART).exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_change_after_a_video_is_a_new_version_and_only_its_stages_run() {
        let (c, mut s) = made("versions");
        let stages = Mutex::new(vec![]);
        let events = |e: Event| {
            if let Event::Start(st, n) = e {
                stages.lock().unwrap().push((st, n));
            }
        };
        let p = Pipeline { config: &c, events: &events, stop: &AtomicBool::new(false) };
        p.run(&mut s).unwrap();
        assert_eq!(*stages.lock().unwrap(), [(Stage::Calibrate, 40), (Stage::Finish, 40), (Stage::Render, 40)]);
        // without color settings it is the orange of version 0.1; the change begins version 1
        let (mut s, _) = Session::update(&s.dir, |s| s.adjust(&Settings::Color(Color::default()))).unwrap();
        stages.lock().unwrap().clear();
        p.run(&mut s).unwrap();
        assert_eq!(*stages.lock().unwrap(), [(Stage::Finish, 40), (Stage::Render, 40)]);
        let (s, _) = Session::update(&s.dir, |s| s.adjust(&Settings::Sharpening(Sharpening { iterations: 3, ..Sharpening::default() }))).unwrap();
        assert_eq!((s.looks.number(Kind::Sharpening, &s.looks.used()), s.first_stale()), (Some(2), Some(Stage::Calibrate)));
        std::fs::remove_dir_all(s.dir.parent().unwrap()).unwrap();
    }

    #[test]
    fn a_new_day_begins_with_the_adjustments_of_the_last_one() {
        let (c, mut s) = made("inherit");
        s.adjust(&Settings::Sharpening(Sharpening { sigma: 1.23, ..Sharpening::default() })).unwrap();
        s.save().unwrap();
        let p = Pipeline { config: &c, events: &|_| {}, stop: &AtomicBool::new(false) };
        let scan = Scan::default();
        let mut new = Session::new(&s.dir.with_file_name("260102"), "2026-01-02", &s.source, &s.stacks, Rules::default(), scan);
        p.inherit_looks(&mut new).unwrap();
        assert_eq!((new.sharpening().unwrap().settings.sigma, new.color().unwrap().settings), (1.23, Color::default()));
        assert_ne!(new.look_file(Kind::Sharpening), s.look_file(Kind::Sharpening));
        std::fs::remove_dir_all(s.dir.parent().unwrap()).unwrap();
    }
}
