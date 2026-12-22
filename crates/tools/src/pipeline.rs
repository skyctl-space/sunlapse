//! From stacks to video without a question. Every choice has a default and leaves a reason in the session; what cannot be done is replaced
//! by something simpler where that still gives a video, and told.

use crate::imppg::{self, Imppg};
use crate::pixinsight::{self, PixInsight};
use crate::{colour, config, render, Config};
use anyhow::{bail, ensure, Context, Result};
use rayon::prelude::*;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use sunlapse_core::scan::Aligner;
use sunlapse_core::session::{Session, Stage, Verdict};
use sunlapse_core::{fits, scan, space};

/// More frames than this without a limb means that something else is wrong.
const MAX_LIMBLESS: usize = 10;

#[derive(Clone, Debug)]
pub enum Event {
    Start(Stage),
    /// The part done, 0 to 1.
    Progress(Stage, f64),
    Note(String),
}

pub struct Pipeline<'a> {
    pub config: &'a Config,
    pub events: &'a (dyn Fn(Event) + Sync),
}

impl Pipeline<'_> {
    fn note(&self, s: impl Into<String>) {
        (self.events)(Event::Note(s.into()))
    }

    /// The session of a day: the one that is there (with bursts recorded since taken in), or a new one.
    pub fn open(&self, date: &str, dir: &Path, source: Option<&Path>, target: Option<&str>) -> Result<Session> {
        space::check_target(dir, self.config.allow_internal_disk)?;
        if Session::exists(dir) {
            let mut s = Session::load(dir)?;
            // the drive with the stacks may be away: everything after the first stage works without it
            let known = s.frames.len() + s.skipped.len();
            if scan::stacks_in(&s.stacks).len() > known {
                self.note("there are new stacks since the last run");
                self.rescan(&mut s)?;
            }
            return Ok(s);
        }
        if let Some(d) = Stage::ALL.iter().filter_map(|s| s.folder()).find(|d| dir.join(d).exists()) {
            bail!("{} already has a folder \"{d}\" that sunlapse did not make; choose another folder with --session", dir.display());
        }
        let source = source.map(Path::to_path_buf).map_or_else(|| self.config.source_for(date), Ok)?;
        let stacks = scan::find_target(&source, date, target)?;
        self.note(format!("stacks: {}", stacks.display()));
        let rules = self.config.rules.clone();
        let found = self.scan(&source, &stacks, &rules)?;
        let mut s = Session::new(dir, date, &source, &stacks, rules, found);
        s.video = self.config.video.clone();
        self.inherit_looks(&mut s)?;
        s.save()?;
        Ok(s)
    }

    fn scan(&self, source: &Path, stacks: &Path, rules: &scan::Rules) -> Result<scan::Scan> {
        (self.events)(Event::Start(Stage::Blink));
        scan::scan(source, stacks, rules, &|n, all| (self.events)(Event::Progress(Stage::Blink, n as f64 / all as f64 * 0.5)))
    }

    /// Judges the frames again, after new stacks or a change of the rules.
    pub fn rescan(&self, s: &mut Session) -> Result<()> {
        let found = self.scan(&s.source, &s.stacks, &s.rules)?;
        s.rescan(found);
        s.save()
    }

    /// Takes the looks of the most recent session that has one.
    fn inherit_looks(&self, s: &mut Session) -> Result<()> {
        let root = s.dir.parent().map(Path::to_path_buf).unwrap_or_default();
        let mut days: Vec<PathBuf> =
            std::fs::read_dir(&root).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir() && *p != s.dir).collect();
        days.retain(|p| p.file_name().is_some_and(|n| n.len() == 6 && n.to_string_lossy().bytes().all(|b| b.is_ascii_digit())));
        days.sort();
        let newest = |day: &PathBuf, ext: &str, is: fn(&Path) -> bool| {
            let mut f: Vec<_> = std::fs::read_dir(day)
                .into_iter()
                .flatten()
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|e| e == ext) && is(p))
                .collect();
            f.sort_by_key(|p| p.metadata().and_then(|m| m.modified()).ok());
            f.pop()
        };
        match days.iter().rev().find_map(|d| newest(d, "xml", imppg::is_look)) {
            Some(p) => self.set_imppg_look(s, &p)?,
            None => {
                std::fs::create_dir_all(&s.dir)?;
                std::fs::write(s.dir.join("imppg.xml"), imppg::DEFAULT_LOOK)?;
                (s.looks.imppg, s.looks.imppg_from) = (Some("imppg.xml".into()), "a neutral default".into());
            }
        }
        if let Some(p) = days.iter().rev().find_map(|d| newest(d, "xpsm", pixinsight::is_look)) {
            self.set_pixinsight_look(s, &p, None)?;
        }
        Ok(())
    }

    pub fn set_imppg_look(&self, s: &mut Session, from: &Path) -> Result<()> {
        ensure!(imppg::is_look(from), "{} is not a settings file of ImPPG", from.display());
        take(from, &s.dir.join("imppg.xml"))?;
        (s.looks.imppg, s.looks.imppg_from) = (Some("imppg.xml".into()), from.display().to_string());
        Ok(())
    }

    pub fn set_pixinsight_look(&self, s: &mut Session, from: &Path, icon: Option<String>) -> Result<()> {
        ensure!(pixinsight::is_look(from), "{} holds no PixInsight process icons (Process > Process Icons > Save Process Icons)", from.display());
        take(from, &s.dir.join("look.xpsm"))?;
        (s.looks.pixinsight, s.looks.pixinsight_icon, s.looks.pixinsight_from) = (Some("look.xpsm".into()), icon, from.display().to_string());
        Ok(())
    }

    /// Runs what is out of date, and only that.
    pub fn run(&self, s: &mut Session) -> Result<()> {
        ensure!(s.kept().count() >= 2, "only {} frames are kept: nothing to make a video of", s.kept().count());
        while let Some(stage) = s.first_stale() {
            self.stage(s, stage)?;
            s.save()?;
            ensure!(s.is_current(stage), "the stage \"{stage}\" ended without all its files");
        }
        Ok(())
    }

    fn stage(&self, s: &mut Session, stage: Stage) -> Result<()> {
        (self.events)(Event::Start(stage));
        match stage {
            Stage::Blink => self.blink(s),
            Stage::Align => self.align(s),
            Stage::Calibrate => self.calibrate(s),
            Stage::Finish => self.finish(s),
            Stage::Render => self.render(s),
        }
    }

    fn jobs(&self, s: &Session, from: Stage, to: Stage) -> Vec<(PathBuf, PathBuf)> {
        s.kept().map(|f| (s.path(from, &f.name), s.path(to, &f.name))).collect()
    }

    fn names(&self, s: &Session) -> BTreeSet<String> {
        s.kept().map(|f| f.name.clone()).collect()
    }

    fn blink(&self, s: &mut Session) -> Result<()> {
        let pixels: f64 = s.kept().map(|f| f.size.area()).sum();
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
        todo.par_iter().try_for_each(|f| {
            fits::write_prepared(&f.source, &s.path(Stage::Blink, &f.name), f.rotate, s.light.gain(&f.quality))?;
            (self.events)(Event::Progress(Stage::Blink, 0.5 + 0.5 * (done.fetch_add(1, Ordering::Relaxed) + 1) as f64 / todo.len() as f64));
            anyhow::Ok(())
        })?;
        let all = &before | &self.names(s);
        s.set_done(Stage::Blink, all);
        Ok(())
    }

    fn imppg(&self) -> Result<Imppg> {
        Imppg::new(config::program(&self.config.imppg, &["/Applications/ImPPG.app/Contents/MacOS/ImPPG"], "imppg"))
    }

    fn align(&self, s: &mut Session) -> Result<()> {
        match s.rules.aligner {
            Aligner::Limb => self.align_on_limb(s),
            Aligner::Imppg => self.align_with_imppg(s),
        }
    }

    fn align_on_limb(&self, s: &mut Session) -> Result<()> {
        // a frame that was brought back although its limb was not found
        let lost: Vec<String> = s.kept().filter(|f| !f.disc.is_some_and(|d| d.fitted)).map(|f| f.clock.clone()).collect();
        ensure!(
            lost.is_empty(),
            "the Sun's edge was not found in {}: discard these frames, or align with ImPPG (aligner = \"imppg\" under [rules])",
            lost.join(", ")
        );
        s.clear(Stage::Align)?;
        let frames: Vec<_> = s.kept().enumerate().collect();
        let centres = scan::points(frames.iter().copied());
        let first = centres.first().context("no frames to align")?;
        let moves: Vec<(f64, f64)> = centres.iter().map(|c| (first.x - c.x, first.y - c.y)).collect();
        let size = frames[0].1.size;
        let (left, top, w, h) = limb_align::common(size.w as usize, size.h as usize, &moves);
        ensure!(w >= 64 && h >= 64, "the frames share only {w} x {h} pixels; discard the ones where the Sun was elsewhere (sunlapse status)");
        let done = AtomicUsize::new(0);
        frames.par_iter().zip(&moves).try_for_each(|((_, f), m)| {
            fits::write_window(&s.path(Stage::Blink, &f.name), &s.path(Stage::Align, &f.name), left - m.0, top - m.1, w, h)?;
            (self.events)(Event::Progress(Stage::Align, (done.fetch_add(1, Ordering::Relaxed) + 1) as f64 / frames.len() as f64));
            anyhow::Ok(())
        })?;
        self.note(format!("picture after alignment: {w} x {h}"));
        s.set_done(Stage::Align, self.names(s));
        Ok(())
    }

    fn align_with_imppg(&self, s: &mut Session) -> Result<()> {
        let p = self.imppg()?;
        for _ in 0..=MAX_LIMBLESS {
            let out = s.clear(Stage::Align)?;
            let files: Vec<PathBuf> = s.kept().map(|f| s.path(Stage::Blink, &f.name)).collect();
            ensure!(files.len() >= 2, "too few frames are left to align");
            let Err(e) = p.align(&files, &out, &|f| (self.events)(Event::Progress(Stage::Align, f))) else {
                s.set_done(Stage::Align, self.names(s));
                return Ok(());
            };
            // ImPPG gives up on the whole day for one frame: leave that frame out and go on
            let Some(bad) = imppg::frame_without_limb(&format!("{e:#}")) else { return Err(e.context("the alignment failed")) };
            let i = s.frames.iter().position(|f| s.path(Stage::Blink, &f.name) == bad).with_context(|| format!("the alignment failed: {e:#}"))?;
            self.note(format!("{}: ImPPG could not find the limb; the frame is discarded and the alignment starts again", s.frames[i].clock));
            s.frames[i].verdict = Verdict::auto("no limb: ImPPG could not find the Sun's edge".into());
            s.save()?;
        }
        bail!("ImPPG found no limb in more than {MAX_LIMBLESS} frames; is this a picture of the Sun's edge?")
    }

    fn calibrate(&self, s: &mut Session) -> Result<()> {
        let look = s.dir.join(s.looks.imppg.as_ref().context("the session has no ImPPG settings")?);
        ensure!(look.is_file(), "{} is missing", look.display());
        let out = s.clear(Stage::Calibrate)?;
        let jobs = self.jobs(s, Stage::Align, Stage::Calibrate);
        self.note(format!("ImPPG look: {}", s.looks.imppg_from));
        self.imppg()?.process(&jobs, &look, &out, &|n| (self.events)(Event::Progress(Stage::Calibrate, n as f64 / jobs.len() as f64)))?;
        s.set_done(Stage::Calibrate, self.names(s));
        Ok(())
    }

    fn finish(&self, s: &mut Session) -> Result<()> {
        let out = s.clear(Stage::Finish)?;
        let jobs = self.jobs(s, Stage::Calibrate, Stage::Finish);
        let progress = |n: usize| (self.events)(Event::Progress(Stage::Finish, n as f64 / jobs.len() as f64));
        let program = config::program(&self.config.pixinsight, &["/Applications/PixInsight/PixInsight.app/Contents/MacOS/PixInsight"], "PixInsight");
        let look = s.looks.pixinsight.as_ref().map(|l| s.dir.join(l)).filter(|l| l.is_file());
        let why = match (program, look) {
            (Some(p), Some(look)) => match PixInsight(p).finish(&jobs, &look, s.looks.pixinsight_icon.as_deref(), &out, &progress) {
                Ok(icon) => {
                    self.note(format!("PixInsight look: icon \"{icon}\" of {}", s.looks.pixinsight_from));
                    s.finished_with = "pixinsight".into();
                    s.set_done(Stage::Finish, self.names(s));
                    return Ok(());
                }
                Err(e) => format!("{e:#}"),
            },
            (None, _) => "PixInsight was not found".into(),
            (_, None) => "there is no PixInsight look yet".into(),
        };
        self.note(format!("{why}: the draft gets the built-in colouring"));
        colour::colour(&jobs, &progress)?;
        s.finished_with = "built-in".into();
        s.set_done(Stage::Finish, self.names(s));
        Ok(())
    }

    /// The videos of a session: 1080p, and the full picture.
    pub fn videos(s: &Session) -> (PathBuf, PathBuf) {
        (s.dir.join(format!("SunLapse {}.mov", s.date)), s.dir.join(format!("SunLapse {} full.mov", s.date)))
    }

    fn render(&self, s: &mut Session) -> Result<()> {
        let ffmpeg =
            config::program(&self.config.ffmpeg, &[], "ffmpeg").context("ffmpeg was not found; name it in the settings (ffmpeg = \"/...\")")?;
        let files: Vec<PathBuf> = s.kept().map(|f| s.path(Stage::Finish, &f.name)).collect();
        let (small, full) = Self::videos(s);
        render::render(&ffmpeg, &files, s.video.fps, &small, s.video.full.then_some(full.as_path()), &|f| {
            (self.events)(Event::Progress(Stage::Render, f))
        })?;
        s.set_done(Stage::Render, self.names(s));
        Ok(())
    }
}

/// Copies a file unless it is already the one in place.
fn take(from: &Path, to: &Path) -> Result<()> {
    if from.canonicalize().ok() == to.canonicalize().ok() && to.exists() {
        return Ok(());
    }
    if let Some(d) = to.parent() {
        std::fs::create_dir_all(d)?;
    }
    std::fs::write(to, std::fs::read(from)?).with_context(|| format!("cannot write {}", to.display()))
}
