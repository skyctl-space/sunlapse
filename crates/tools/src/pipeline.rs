//! From stacks to video without a question. Every choice has a default and leaves a reason in the session; what cannot be done is replaced
//! by something simpler where that still gives a video, and told.

use crate::imppg::{self, Imppg};
use crate::pixinsight::{self, PixInsight};
use crate::process::go_on;
use crate::{colour, config, render, Config, Stopped};
use anyhow::{bail, ensure, Context, Result};
use rayon::prelude::*;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use sunlapse_core::looks::{self, Program};
use sunlapse_core::scan::Aligner;
use sunlapse_core::session::{InVideo, Session, Stage, Verdict, TRIES};
use sunlapse_core::{fits, scan, space};

/// More frames than this without a limb means that something else is wrong.
const MAX_LIMBLESS: usize = 10;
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
    Note(String),
}

pub struct Pipeline<'a> {
    pub config: &'a Config,
    pub events: &'a (dyn Fn(Event) + Sync),
    /// Set by somebody else to end the work. What is finished by then is kept.
    pub stop: &'a AtomicBool,
}

/// A file to read and one to write.
type Job = (PathBuf, PathBuf);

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
        (self.events)(Event::Start(Stage::Blink, scan::stacks_in(stacks).len()));
        let r = scan::scan(source, stacks, rules, &|n, all| {
            (self.events)(Event::Progress(Stage::Blink, n as f64 / all as f64 * 0.5));
            !self.stop.load(Ordering::Relaxed)
        });
        go_on(self.stop).and(r)
    }

    /// Judges the frames again, after new stacks or a change of the rules.
    pub fn rescan(&self, s: &mut Session) -> Result<()> {
        let found = self.scan(&s.source, &s.stacks, &s.rules)?;
        s.rescan(found.clone());
        if Session::exists(&s.dir) {
            Session::update(&s.dir, |d| {
                d.rules = s.rules.clone();
                d.rescan(found);
                Ok(())
            })?;
        }
        Ok(())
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
        // what the last session used, or a settings file somebody put in a day's folder
        let used = |d: &PathBuf, p: Program| {
            let s = Session::load(d).ok()?;
            let (file, icon) = match p {
                Program::Imppg => (s.looks.imppg.clone()?, None),
                Program::PixInsight => (s.looks.pixinsight.clone()?, s.looks.pixinsight_icon.clone()),
            };
            Some((d.join(file), icon)).filter(|f| f.0.is_file())
        };
        let last = |p: Program, ext: &str, is: fn(&Path) -> bool| {
            days.iter().rev().find_map(|d| used(d, p).or_else(|| newest(d, ext, is).map(|f| (f, None)))).filter(|f| is(&f.0))
        };
        // the user gets a copy to tune, so that the other day keeps its own
        std::fs::create_dir_all(&s.dir)?;
        let own = s.dir.join(Program::Imppg.working_copy());
        match last(Program::Imppg, "xml", imppg::is_look) {
            Some((p, _)) => std::fs::write(&own, std::fs::read(p)?)?,
            None => std::fs::write(&own, imppg::DEFAULT_LOOK)?,
        }
        s.load_look(Program::Imppg, &own, None)?;
        if let Some((p, icon)) = last(Program::PixInsight, "xpsm", pixinsight::is_look) {
            let own = s.dir.join(Program::PixInsight.working_copy());
            std::fs::write(&own, std::fs::read(p)?)?;
            s.load_look(Program::PixInsight, &own, icon)?;
        }
        Ok(())
    }

    /// Takes a settings file into use: ImPPG's or PixInsight's, whichever it is. Returns its version.
    pub fn load_look(s: &mut Session, from: &Path, icon: Option<String>) -> Result<(Program, u32)> {
        let program = if imppg::is_look(from) {
            Program::Imppg
        } else if pixinsight::is_look(from) {
            Program::PixInsight
        } else {
            bail!("{} is neither ImPPG settings nor PixInsight process icons (Process > Process Icons > Save Process Icons)", from.display())
        };
        Ok((program, s.load_look(program, from, icon.filter(|_| program == Program::PixInsight))?))
    }

    /// Runs what is out of date, and only that. `s` is what was decided when it began; what the user changes meanwhile is for the next run.
    pub fn run(&self, s: &mut Session) -> Result<()> {
        ensure!(s.kept().count() >= 2, "only {} frames are kept: nothing to make a video of", s.kept().count());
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
        Ok(())
    }

    /// Makes one frame's sharpened and coloured pictures with the present settings, beside those of the video.
    pub fn try_frame(&self, s: &Session, frame: &str) -> Result<()> {
        let f = s.frames.iter().find(|f| f.name == frame).context("there is no such frame")?;
        let u = s.looks.used();
        let make = |stage: Stage, from: &Path, work: &dyn Fn(&Path, &[Job]) -> Result<()>| -> Result<PathBuf> {
            let key = s.wanted_with(stage, &u);
            if let Some(p) = s.find_made(stage, frame, &key) {
                return Ok(p);
            }
            go_on(self.stop)?;
            (self.events)(Event::Start(stage, 1));
            let (dir, name) = (s.tries(&key), stage.file(frame));
            let part = dir.join(PART);
            std::fs::create_dir_all(&part)?;
            let r = work(&part, &[(from.to_path_buf(), part.join(&name))]).and_then(|_| {
                std::fs::rename(part.join(&name), dir.join(&name)).with_context(|| format!("{} is not there", part.join(&name).display()))
            });
            let _ = std::fs::remove_dir_all(&part);
            r?;
            Ok(dir.join(name))
        };
        let aligned = s.path(Stage::Align, frame);
        let key = s.wanted_with(Stage::Calibrate, &u);
        ensure!(
            aligned.is_file() || s.find_made(Stage::Calibrate, frame, &key).is_some(),
            "{} has no aligned picture: it was left out, or the files were removed to free space",
            f.clock
        );
        let sharp = make(Stage::Calibrate, &aligned, &|part, jobs| {
            let look = s.dir.join(u.imppg.as_ref().context("the session has no ImPPG settings")?);
            self.imppg()?.process(jobs, &look, part, self.stop, &|_| Ok(()))
        })?;
        make(Stage::Finish, &sharp, &|part, jobs| match &u.pixinsight {
            Some(look) => {
                let p = self.config.pixinsight_program().context("PixInsight was not found")?;
                PixInsight(p).finish(jobs, &s.dir.join(look), u.pixinsight_icon.as_deref(), part, self.stop, &|_| Ok(())).map(|_| ())
            }
            None => colour::colour(jobs, self.stop, &|_| Ok(())),
        })?;
        Ok(())
    }

    /// What a stage that works frame by frame has to do. Frames that were tried with these settings are taken as they are.
    fn begin(&self, s: &Session, from: Stage, to: Stage) -> Result<Batch<'_>> {
        let part = s.dir.join(to.folder().unwrap_or("")).join(PART);
        let _ = std::fs::remove_dir_all(&part);
        std::fs::create_dir_all(&part)?;
        let (key, all) = (s.wanted(to), s.lacking(to));
        let tried = |n: &str| s.tries(&key).join(to.file(n));
        let (have, todo): (Vec<&str>, Vec<&str>) = all.iter().map(|f| f.name.as_str()).partition(|n| tried(n).is_file());
        let b = Batch {
            names: todo.iter().map(|n| n.to_string()).collect(),
            jobs: todo.iter().map(|n| (s.path(from, n), part.join(to.file(n)))).collect(),
            targets: todo.iter().map(|n| s.path(to, n)).collect(),
            part,
            pipeline: self,
            dir: s.dir.clone(),
            stage: to,
            key: key.clone(),
            of: all.len(),
            state: Mutex::new((vec![], 0, Instant::now())),
        };
        have.iter().try_for_each(|n| b.add(n, &tried(n), &s.path(to, n)))?;
        Ok(b)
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
        let written = Mutex::new(before.clone());
        let r = todo.par_iter().try_for_each(|f| {
            go_on(self.stop)?;
            fits::write_prepared(&f.source, &s.path(Stage::Blink, &f.name), f.rotate, s.light.gain(&f.quality))?;
            (self.events)(Event::Progress(Stage::Blink, 0.5 + 0.5 * (done.fetch_add(1, Ordering::Relaxed) + 1) as f64 / todo.len() as f64));
            written.lock().unwrap_or_else(|e| e.into_inner()).insert(f.name.clone());
            anyhow::Ok(())
        });
        s.set_done(Stage::Blink, written.into_inner().unwrap_or_else(|e| e.into_inner()));
        r
    }

    fn imppg(&self) -> Result<Imppg> {
        Imppg::new(self.config.imppg_program())
    }

    /// The new pictures are made beside the old ones and take their place at once, because all have the same cut.
    fn align(&self, s: &mut Session) -> Result<()> {
        let folder = s.dir.join(Stage::Align.folder().unwrap_or(""));
        let part = folder.join(PART);
        let _ = std::fs::remove_dir_all(&part);
        std::fs::create_dir_all(&part)?;
        let r = match s.rules.aligner {
            Aligner::Limb => self.align_on_limb(s, &part),
            Aligner::Imppg => self.align_with_imppg(s, &part),
        };
        if let Err(e) = r {
            let _ = std::fs::remove_dir_all(&part);
            return Err(e);
        }
        s.clear(Stage::Align)?;
        s.save_work()?; // from here on the old alignment is gone
        for f in s.kept() {
            let name = Stage::Align.file(&f.name);
            std::fs::rename(part.join(&name), folder.join(&name)).with_context(|| format!("the alignment left out {}", f.clock))?;
        }
        let _ = std::fs::remove_dir_all(&part);
        let _ = std::fs::remove_dir_all(s.dir.join(TRIES)); // they have the old cut
        s.set_done(Stage::Align, self.names(s));
        Ok(())
    }

    fn align_on_limb(&self, s: &Session, out: &Path) -> Result<()> {
        // a frame that was brought back although its limb was not found
        let lost: Vec<String> = s.kept().filter(|f| !f.disc.is_some_and(|d| d.fitted)).map(|f| f.clock.clone()).collect();
        ensure!(
            lost.is_empty(),
            "the Sun's edge was not found in {}: discard these frames, or align with ImPPG (aligner = \"imppg\" under [rules])",
            lost.join(", ")
        );
        let frames: Vec<_> = s.kept().enumerate().collect();
        let centres = scan::points(frames.iter().copied());
        let first = centres.first().context("no frames to align")?;
        let moves: Vec<(f64, f64)> = centres.iter().map(|c| (first.x - c.x, first.y - c.y)).collect();
        let size = frames[0].1.size;
        let (left, top, w, h) = limb_align::common(size.w as usize, size.h as usize, &moves);
        ensure!(w >= 64 && h >= 64, "the frames share only {w} x {h} pixels; discard the ones where the Sun was elsewhere (sunlapse status)");
        let done = AtomicUsize::new(0);
        frames.par_iter().zip(&moves).try_for_each(|((_, f), m)| {
            go_on(self.stop)?;
            fits::write_window(&s.path(Stage::Blink, &f.name), &out.join(Stage::Align.file(&f.name)), left - m.0, top - m.1, w, h)?;
            (self.events)(Event::Progress(Stage::Align, (done.fetch_add(1, Ordering::Relaxed) + 1) as f64 / frames.len() as f64));
            anyhow::Ok(())
        })?;
        self.note(format!("picture after alignment: {w} x {h}"));
        Ok(())
    }

    fn align_with_imppg(&self, s: &mut Session, out: &Path) -> Result<()> {
        let p = self.imppg()?;
        for _ in 0..=MAX_LIMBLESS {
            let files: Vec<PathBuf> = s.kept().map(|f| s.path(Stage::Blink, &f.name)).collect();
            ensure!(files.len() >= 2, "too few frames are left to align");
            let Err(e) = p.align(&files, out, self.stop, &|f| (self.events)(Event::Progress(Stage::Align, f))) else {
                return Ok(());
            };
            if e.is::<Stopped>() {
                return Err(e);
            }
            // ImPPG gives up on the whole day for one frame: leave that frame out and go on
            let Some(bad) = imppg::frame_without_limb(&format!("{e:#}")) else { return Err(e.context("the alignment failed")) };
            let i = s.frames.iter().position(|f| s.path(Stage::Blink, &f.name) == bad).with_context(|| format!("the alignment failed: {e:#}"))?;
            self.note(format!("{}: ImPPG could not find the limb; the frame is discarded and the alignment starts again", s.frames[i].clock));
            let (name, v) = (s.frames[i].name.clone(), Verdict::auto("no limb: ImPPG could not find the Sun's edge".into()));
            s.frames[i].verdict = v.clone();
            Session::update(&s.dir, |d| {
                d.frames.iter_mut().filter(|f| f.name == name).for_each(|f| f.verdict = v.clone());
                Ok(())
            })?;
        }
        bail!("ImPPG found no limb in more than {MAX_LIMBLESS} frames; is this a picture of the Sun's edge?")
    }

    fn calibrate(&self, s: &mut Session) -> Result<()> {
        let look = s.dir.join(s.looks.imppg.as_ref().context("the session has no ImPPG settings")?);
        ensure!(look.is_file(), "{} is missing", look.display());
        let b = self.begin(s, Stage::Align, Stage::Calibrate)?;
        let number = s.looks.number(Program::Imppg, &s.looks.used()).unwrap_or(0);
        self.note(format!("ImPPG settings {number}, of {}", s.looks.imppg_from));
        let r = match b.jobs.is_empty() {
            true => Ok(()),
            false => self.imppg().and_then(|p| p.process(&b.jobs, &look, &b.part, self.stop, &|n| b.done(n))),
        };
        b.end(s);
        r
    }

    fn finish(&self, s: &mut Session) -> Result<()> {
        let b = self.begin(s, Stage::Calibrate, Stage::Finish)?;
        let look = s.looks.pixinsight.as_ref().map(|l| s.dir.join(l));
        let r = match look {
            _ if b.jobs.is_empty() => Ok(()),
            None => colour::colour(&b.jobs, self.stop, &|n| b.done(n)).map(|_| s.finished_with = "built-in".into()),
            Some(look) => {
                let icon = s.looks.pixinsight_icon.as_deref();
                let p = self.config.pixinsight_program().context("PixInsight was not found");
                match p.and_then(|p| PixInsight(p).finish(&b.jobs, &look, icon, &b.part, self.stop, &|n| b.done(n))) {
                    Ok(icon) => {
                        self.note(format!("PixInsight look: icon \"{icon}\" of {}", s.looks.pixinsight_from));
                        s.finished_with = "pixinsight".into();
                        Ok(())
                    }
                    Err(e) if e.is::<Stopped>() => Err(e),
                    Err(e) => {
                        // This run goes on as if the built-in colour had been chosen, for all frames. The session keeps the user's choice, so
                        // the video counts as out of date and the next run tries again.
                        self.note(format!("{e:#}: the draft gets the built-in colouring"));
                        b.end(s);
                        (s.looks.pixinsight, s.looks.pixinsight_icon) = (None, None);
                        return self.finish(s);
                    }
                }
            }
        };
        b.end(s);
        r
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
        render::render(&ffmpeg, &files, s.video.fps, &small, s.video.full.then_some(full.as_path()), self.stop, &|f| {
            (self.events)(Event::Progress(Stage::Render, f))
        })?;
        s.set_done(Stage::Render, self.names(s));
        s.in_video = Some(InVideo {
            calibrate: s.wanted(Stage::Calibrate),
            finish: s.wanted(Stage::Finish),
            looks: s.looks.used(),
            frames: self.names(s),
            at: looks::now(),
        });
        Ok(())
    }
}

#[cfg(test)]
#[cfg(unix)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use sunlapse_core::crop::Size;
    use sunlapse_core::scan::{Rules, Scan};
    use sunlapse_core::session::{Frame, Quality};

    /// Stands in for ImPPG: copies the picture and says "done". With a file "slow" beside it, it waits after the first one. One process, as
    /// ImPPG is: a pipeline's shells would live on when it is ended.
    const IMPPG: &str = r#"#!/bin/sh
# --run-script
sed -n 's/^imppg.process_image_file("\([^"]*\)", "\([^"]*\)", "\([^"]*\)".*/\1|\3/p' "$2" > "$2.jobs"
while IFS='|' read -r a b; do
  cp "$a" "$b"; echo done; if [ -e "$(dirname "$0")/slow" ]; then exec sleep 60; fi
done < "$2.jobs""#;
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
        let c = Config {
            imppg: program("imppg", IMPPG),
            ffmpeg: program("ffmpeg", FFMPEG),
            pixinsight: program("pi", "#!/bin/sh\nexit 1"),
            ..Config::default()
        };
        let frame = |i: usize| Frame {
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
            verdict: Verdict::keep(),
        };
        let scan = Scan { frames: (0..40).map(frame).collect(), cuts: vec![], skipped: vec![] };
        let mut s = Session::new(&root.join("260101"), "2026-01-01", &root, &root, Rules::default(), scan);
        let names: BTreeSet<String> = s.frames.iter().map(|f| f.name.clone()).collect();
        for st in [Stage::Blink, Stage::Align] {
            std::fs::create_dir_all(s.dir.join(st.folder().unwrap())).unwrap();
            names.iter().for_each(|n| std::fs::write(s.path(st, n), picture()).unwrap());
            s.set_done(st, names.clone());
        }
        std::fs::write(root.join("a.xml"), imppg::DEFAULT_LOOK).unwrap();
        s.load_look(Program::Imppg, &root.join("a.xml"), None).unwrap();
        s.save().unwrap();
        (c, s)
    }

    #[test]
    fn a_stopped_run_keeps_its_frames_and_the_next_one_goes_on() {
        let (c, mut s) = made("stop");
        let (stop, root) = (AtomicBool::new(false), s.dir.parent().unwrap().to_path_buf());
        std::fs::write(root.join("slow"), "").unwrap();
        let events = |e: Event| {
            if matches!(e, Event::Progress(Stage::Calibrate, _)) {
                stop.store(true, Ordering::Relaxed);
            }
        };
        let e = Pipeline { config: &c, events: &events, stop: &stop }.run(&mut s).unwrap_err();
        assert!(e.is::<Stopped>(), "{e:#}");
        let kept = Session::load(&s.dir).unwrap();
        let left = kept.lacking(Stage::Calibrate).len();
        assert!((28..40).contains(&left), "{left}");
        // meanwhile the user leaves a frame out, and the next run has only the rest to do
        std::fs::remove_file(root.join("slow")).unwrap();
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
    fn a_tried_frame_is_taken_by_the_run() {
        let (c, mut s) = made("tried");
        let p = Pipeline { config: &c, events: &|_| {}, stop: &AtomicBool::new(false) };
        p.try_frame(&s, "f07").unwrap();
        let (sharp, colour) = (s.wanted(Stage::Calibrate), s.wanted(Stage::Finish));
        assert!(s.tries(&sharp).join("f07_aligned_out.fit").is_file() && s.tries(&colour).join("f07_aligned_out.jpeg").is_file());
        assert_eq!(s.lacking(Stage::Calibrate).len(), 40);
        p.run(&mut s).unwrap();
        assert!(!s.tries(&sharp).join("f07_aligned_out.fit").exists() && s.path(Stage::Finish, "f07").is_file());
        std::fs::remove_dir_all(s.dir.parent().unwrap()).unwrap();
    }

    #[test]
    fn without_pixinsight_there_is_a_draft_and_the_colour_stays_to_be_done() {
        let (c, mut s) = made("nopi");
        let f = s.dir.join("mine.xpsm");
        std::fs::write(&f, "<xpsm><icon id=\"a\"/></xpsm>").unwrap();
        s.load_look(Program::PixInsight, &f, None).unwrap();
        s.save().unwrap();
        let notes = Mutex::new(vec![]);
        let events = |e: Event| {
            if let Event::Note(n) = e {
                notes.lock().unwrap().push(n);
            }
        };
        Pipeline { config: &c, events: &events, stop: &AtomicBool::new(false) }.run(&mut s).unwrap();
        assert!(notes.lock().unwrap().iter().any(|n| n.contains("the built-in colouring")));
        let s = Session::load(&s.dir).unwrap();
        assert_eq!((s.first_stale(), s.finished_with.as_str()), (Some(Stage::Finish), "built-in"));
        let number = |u| s.looks.number(Program::PixInsight, u);
        assert_eq!((number(&s.looks.used()), number(&s.in_video.as_ref().unwrap().looks)), (Some(1), Some(0)));
        std::fs::remove_dir_all(s.dir.parent().unwrap()).unwrap();
    }
}
