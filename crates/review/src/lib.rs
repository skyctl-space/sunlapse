//! The review of a session, as plain calls with JSON in and out: what a window needs and nothing about windows (ADR 0010).

pub mod picture;

use anyhow::{bail, ensure, Context, Result};
use picture::Show;
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use sunlapse_core::session::{Session, Stage, Verdict};
use sunlapse_core::space;
use sunlapse_tools::{imppg, pixinsight, Config, Event, Pipeline};

/// What a run is doing, for the window's progress line.
#[derive(Clone, Default)]
struct Work {
    running: bool,
    date: String,
    stage: Option<Stage>,
    part: f64,
    notes: Vec<String>,
    error: Option<String>,
    /// Counts finished runs, so that the window knows when to load the session again.
    runs: u32,
}

pub struct Review {
    config: Config,
    work: Arc<Mutex<Work>>,
    /// The session last used, so that a picture does not need `session.json` to be read again.
    open: Mutex<Option<Arc<Session>>>,
}

#[derive(Deserialize)]
struct Change {
    frame: usize,
    verdict: Verdict,
}

fn stage(name: &str) -> Result<Stage> {
    Stage::ALL.into_iter().find(|s| s.to_string() == name).with_context(|| format!("there is no stage \"{name}\""))
}

fn is_day(d: &str) -> bool {
    d.len() == 10 && chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").is_ok()
}

impl Review {
    pub fn new(config: Config) -> Review {
        Review { config, work: Arc::default(), open: Mutex::default() }
    }

    /// Every call of the window. An error is a sentence to show.
    pub fn call(&self, name: &str, a: &Value) -> Result<Value> {
        let date = || a["date"].as_str().filter(|d| is_day(d)).context("which day? (YYYY-MM-DD)");
        match name {
            "sessions" => self.sessions(),
            "session" => self.view(&*self.session(date()?)?),
            "decide" => {
                let frames: Vec<usize> = serde_json::from_value(a["frames"].clone())?;
                let (keep, reason) = (a["keep"].as_bool().context("keep or not?")?, a["reason"].as_str().unwrap_or(""));
                self.change(date()?, |s| {
                    ensure!(frames.iter().all(|i| *i < s.frames.len()), "there is no such frame");
                    s.decide(&frames, keep, reason);
                    Ok(())
                })
            }
            "restore_verdicts" => {
                let old: Vec<Change> = serde_json::from_value(a["verdicts"].clone())?;
                self.change(date()?, |s| {
                    ensure!(old.iter().all(|c| c.frame < s.frames.len()), "there is no such frame");
                    old.into_iter().for_each(|c| s.frames[c.frame].verdict = c.verdict);
                    Ok(())
                })
            }
            "look" => {
                let file = PathBuf::from(a["file"].as_str().context("which file?")?);
                self.change(date()?, |s| {
                    let p = Pipeline { config: &self.config, events: &|_| {} };
                    if imppg::is_look(&file) {
                        p.set_imppg_look(s, &file)
                    } else if pixinsight::is_look(&file) {
                        p.set_pixinsight_look(s, &file, None)
                    } else {
                        bail!("{} is neither ImPPG settings nor PixInsight process icons", file.display())
                    }
                })
            }
            "drop" => {
                let stages =
                    a["stages"].as_array().context("which stages?")?.iter().map(|s| stage(s.as_str().unwrap_or(""))).collect::<Result<Vec<_>>>()?;
                self.change(date()?, |s| {
                    ensure!(!stages.contains(&Stage::Render), "the videos are kept");
                    s.drop_files(&stages)?;
                    // these are only small copies, made again when they are looked at
                    let _ = std::fs::remove_dir_all(s.dir.join(picture::FOLDER));
                    Ok(())
                })
            }
            "run" => self.run(date()?, a["from"].as_str()),
            "work" => {
                let w = self.work.lock().unwrap().clone();
                Ok(
                    json!({ "running": w.running, "date": w.date, "stage": w.stage.map(|s| s.to_string()), "part": w.part, "notes": w.notes, "error": w.error, "runs": w.runs }),
                )
            }
            _ => bail!("there is no call \"{name}\""),
        }
    }

    fn dir(&self, date: &str) -> Result<PathBuf> {
        self.config.session_dir(date)
    }

    /// The finished video of a day, to open it in a player.
    pub fn video(&self, date: &str) -> Result<PathBuf> {
        ensure!(is_day(date), "which day?");
        let v = Pipeline::videos(&*self.session(date)?).0;
        ensure!(v.is_file(), "there is no video yet");
        Ok(v)
    }

    /// The program and the files to open in it for tuning on a frame: the aligned picture and the present settings in ImPPG, the sharpened
    /// picture in PixInsight.
    pub fn to_tune(&self, date: &str, frame: usize, program: &str) -> Result<(PathBuf, Vec<PathBuf>)> {
        ensure!(is_day(date), "which day?");
        let s = self.session(date)?;
        let f = s.frames.get(frame).context("there is no such frame")?;
        let (found, stage) = match program {
            "imppg" => (self.config.imppg_program(), Stage::Align),
            "pixinsight" => (self.config.pixinsight_program(), Stage::Calibrate),
            _ => bail!("there is no program \"{program}\""),
        };
        let p = found.with_context(|| format!("{program} was not found; name it in {}", Config::path().display()))?;
        let mut files = vec![s.path(stage, &f.name)];
        ensure!(files[0].is_file(), "this frame has no picture for it: it was left out, or the files were removed to free space");
        if let (Stage::Align, Some(l)) = (stage, &s.looks.imppg) {
            files.push(s.dir.join(l));
        }
        // on a Mac it is the bundle that is opened
        let bundle = p.ancestors().find(|a| a.extension().is_some_and(|e| e == "app")).map(Path::to_path_buf);
        Ok((bundle.unwrap_or(p), files))
    }

    fn session(&self, date: &str) -> Result<Arc<Session>> {
        let dir = self.dir(date)?;
        space::check_mounted(&dir)?;
        let s = Arc::new(Session::load(&dir)?);
        *self.open.lock().unwrap() = Some(s.clone());
        Ok(s)
    }

    pub fn picture(&self, date: &str, frame: usize, show: &str, contrast: bool) -> Result<Vec<u8>> {
        ensure!(is_day(date), "which day?");
        let open = self.open.lock().unwrap().clone().filter(|s| s.date == date);
        let s = open.map_or_else(|| self.session(date), Ok)?;
        picture::jpeg(&s, s.frames.get(frame).context("there is no such frame")?, Show::parse(show)?, contrast)
    }

    fn sessions(&self) -> Result<Value> {
        let root = self
            .config
            .sessions
            .as_ref()
            .with_context(|| format!("Where should sessions go? Set  sessions = \"/Volumes/...\"  in {}", Config::path().display()))?;
        space::check_mounted(root)?;
        let mut days: Vec<String> = std::fs::read_dir(root)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| Session::exists(&e.path()))
            .filter_map(|e| Session::load(&e.path()).ok())
            .filter(|s| self.dir(&s.date).is_ok_and(|d| d == s.dir))
            .map(|s| s.date)
            .collect();
        days.sort();
        days.reverse();
        Ok(json!({ "days": days, "today": chrono::Local::now().format("%Y-%m-%d").to_string() }))
    }

    fn view(&self, s: &Session) -> Result<Value> {
        let (now, then) = s.crop();
        let video = Pipeline::videos(s).0;
        let has = |stage: Stage, name: &str| s.path(stage, name).is_file();
        let frames: Vec<Value> = s
            .frames
            .iter()
            .map(|f| {
                json!({
                    "clock": f.clock, "grade": f.quality.grade, "note": f.quality.reason, "score": f.quality.score, "sharp": f.quality.sharp,
                    "verdict": f.verdict, "turned": f.rotate,
                    "has": { "aligned": has(Stage::Align, &f.name), "calibrated": has(Stage::Calibrate, &f.name), "processed": has(Stage::Finish, &f.name) },
                })
            })
            .collect();
        let disk: Vec<Value> = [Stage::Blink, Stage::Align, Stage::Calibrate, Stage::Finish]
            .iter()
            .map(|t| json!({ "stage": t.to_string(), "folder": t.folder(), "bytes": s.files(*t).iter().filter_map(|f| f.metadata().ok()).map(|m| m.len()).sum::<u64>() }))
            .collect();
        Ok(json!({
            "date": s.date, "dir": s.dir, "fps": s.video.fps, "frames": frames,
            "flips": s.cuts.iter().filter(|c| c.flip == Some(true)).map(|c| &c.after).collect::<Vec<_>>(),
            "size": { "now": now, "aligned": then }, "realign_gain": s.realign_gain(),
            "sharpest": s.by_sharpness(), "tune_on": s.to_tune_on(),
            "stale": s.first_stale().map(|t| t.to_string()), "video": video.is_file(), "disk": disk,
            "looks": { "imppg": s.looks.imppg_from, "pixinsight": s.looks.pixinsight.as_ref().map(|_| &s.looks.pixinsight_from), "used": s.finished_with },
        }))
    }

    fn idle(&self) -> Result<()> {
        ensure!(!self.work.lock().unwrap().running, "Wait until the video is made, or change this afterwards");
        Ok(())
    }

    fn change(&self, date: &str, f: impl FnOnce(&mut Session) -> Result<()>) -> Result<Value> {
        self.idle()?;
        let mut s = Session::load(&self.dir(date)?)?;
        f(&mut s)?;
        s.save()?;
        *self.open.lock().unwrap() = None;
        self.view(&*self.session(date)?)
    }

    /// Starts a run in the background; `work` tells how it goes.
    fn run(&self, date: &str, from: Option<&str>) -> Result<Value> {
        let from = from.map(stage).transpose()?;
        let dir = self.dir(date)?;
        {
            let mut w = self.work.lock().unwrap();
            ensure!(!w.running, "a video is already being made");
            *w = Work { running: true, date: date.into(), runs: w.runs, ..Work::default() };
        }
        let (work, config, date) = (self.work.clone(), self.config.clone(), date.to_string());
        std::thread::spawn(move || {
            let go = || run(&config, &date, &dir, from, &work);
            let r =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(go)).unwrap_or_else(|_| Err(anyhow::anyhow!("sunlapse failed unexpectedly")));
            let mut w = work.lock().unwrap_or_else(|e| e.into_inner());
            w.error = r.err().map(|e| format!("{e:#}"));
            w.running = false;
            w.runs += 1;
        });
        Ok(json!({}))
    }
}

fn run(config: &Config, date: &str, dir: &Path, from: Option<Stage>, work: &Mutex<Work>) -> Result<()> {
    let p = Pipeline {
        config,
        events: &|e| {
            let mut w = work.lock().unwrap();
            match e {
                Event::Start(s) => (w.stage, w.part) = (Some(s), 0.0),
                Event::Progress(s, x) => (w.stage, w.part) = (Some(s), x),
                Event::Note(n) => w.notes.push(n),
            }
        },
    };
    let mut s = p.open(date, dir, None, None)?;
    if let Some(from) = from {
        Stage::ALL.into_iter().filter(|x| *x >= from).for_each(|x| s.forget(x));
        s.save()?;
    }
    p.run(&mut s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sunlapse_core::crop::Size;
    use sunlapse_core::scan::{Rules, Scan};
    use sunlapse_core::session::{Frame, Quality};

    fn review(name: &str) -> (Review, PathBuf) {
        let root = std::env::temp_dir().join(format!("sunlapse-review-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let frame = |i: usize| Frame {
            name: format!("stack_burst_10000{i}_b{i}"),
            clock: format!("10000{i}"),
            source: root.join("none.fits"),
            obs: String::new(),
            time: i as f64,
            size: Size { w: 100, h: 80 },
            quality: Quality::default(),
            disc: None,
            segment: 0,
            rotate: false,
            verdict: if i == 1 { Verdict::auto("dark: level 10 %".into()) } else { Verdict::keep() },
        };
        let scan = Scan { frames: (0..4).map(frame).collect(), cuts: vec![], skipped: vec![] };
        Session::new(&root.join("261222"), "2026-12-22", &root, &root, Rules::default(), scan).save().unwrap();
        (Review::new(Config { sessions: Some(root.clone()), allow_internal_disk: true, ..Config::default() }), root)
    }

    #[test]
    fn a_verdict_can_be_undone_exactly() {
        let (r, root) = review("undo");
        let day = "2026-12-22";
        assert_eq!(r.call("sessions", &json!({})).unwrap()["days"], json!([day]));
        let before = r.call("session", &json!({ "date": day })).unwrap();
        let v = r.call("decide", &json!({ "date": day, "frames": [1], "keep": true })).unwrap();
        assert_eq!(v["frames"][1]["verdict"], json!({ "keep": true, "by_user": true, "reason": "" }));
        let old = json!([{ "frame": 1, "verdict": before["frames"][1]["verdict"] }]);
        let v = r.call("restore_verdicts", &json!({ "date": day, "verdicts": old })).unwrap();
        assert_eq!(v, before);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn nonsense_is_refused_with_a_sentence() {
        let (r, root) = review("bad");
        for (name, a) in [
            ("session", json!({ "date": "../../etc" })),
            ("session", json!({ "date": "2026-12-23" })),
            ("decide", json!({ "date": "2026-12-22", "frames": [9], "keep": false })),
            ("drop", json!({ "date": "2026-12-22", "stages": ["render"] })),
            ("look", json!({ "date": "2026-12-22", "file": "/etc/hosts" })),
            ("format", json!({})),
        ] {
            assert!(r.call(name, &a).is_err(), "{name} {a}");
        }
        assert!(r.picture("2026-12-22", 0, "processed", false).is_err());
        assert!(r.to_tune("2026-12-22", 0, "imppg").is_err() && r.to_tune("2026-12-22", 0, "/bin/sh").is_err());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn nothing_is_changed_while_a_video_is_made() {
        let (r, root) = review("busy");
        r.work.lock().unwrap().running = true;
        assert!(r.call("decide", &json!({ "date": "2026-12-22", "frames": [0], "keep": false })).is_err());
        assert!(r.call("run", &json!({ "date": "2026-12-22" })).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }
}
