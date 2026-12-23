//! The review of a session, as plain calls with JSON in and out: what a window needs and nothing about windows (ADR 0010, 0011).

pub mod picture;

use anyhow::{bail, ensure, Context, Result};
use picture::{Picture, Show, Size};
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Instant;
use sunlapse_core::looks::{self, Program};
use sunlapse_core::session::{Session, Stage, Step, Verdict};
use sunlapse_core::space;
use sunlapse_tools::imppg::Imppg;
use sunlapse_tools::{config, settings, Config, Event, Pipeline, Stopped};

/// What a run is doing, for the window's progress line.
#[derive(Clone, Default)]
struct Work {
    running: bool,
    /// The last run was ended by the user.
    stopped: bool,
    date: String,
    stage: Option<Stage>,
    frames: usize,
    part: f64,
    since: Option<Instant>,
    plan: Vec<Step>,
    /// The versions of the settings that this run uses; others may have been chosen since.
    looks: (Option<u32>, Option<u32>),
    notes: Vec<String>,
    error: Option<String>,
    /// Counts finished runs, so that the window knows when to load the session again.
    runs: u32,
}

impl Work {
    /// Seconds to the end: this stage by its own speed as soon as that is known, the later ones by their usual speed.
    fn left(&self) -> Option<f64> {
        let at = self.plan.iter().position(|p| Some(p.stage) == self.stage)?;
        let (later, gone) = (self.plan[at + 1..].iter().map(|p| p.seconds).sum::<f64>(), self.since?.elapsed().as_secs_f64());
        let measured = gone > 8.0 && self.part > 0.01;
        Some(later + if measured { gone * (1.0 - self.part) / self.part } else { (self.plan[at].seconds - gone).max(0.0) })
    }

    fn json(&self) -> Value {
        let step = self.plan.iter().position(|p| Some(p.stage) == self.stage).map(|n| n + 1);
        json!({
            "running": self.running, "stopped": self.stopped, "date": self.date, "stage": self.stage.map(|s| s.to_string()), "part": self.part,
            "frames": self.frames, "step": step, "steps": self.plan.len(), "left": self.left(), "looks": { "imppg": self.looks.0, "pixinsight": self.looks.1 }, "notes": self.notes, "error": self.error, "runs": self.runs,
        })
    }
}

/// One frame that is made with new settings, to look at.
#[derive(Clone, Default)]
struct Try {
    running: bool,
    date: String,
    frame: String,
    stage: Option<Stage>,
    error: Option<String>,
    /// Counts finished tries.
    tries: u32,
}

pub struct Review {
    config: Mutex<Config>,
    /// Where the settings are kept.
    file: PathBuf,
    work: Arc<Mutex<Work>>,
    stop: Arc<AtomicBool>,
    tried: Arc<Mutex<Try>>,
    /// Ends the present try: only the frame on the screen matters.
    stop_try: Mutex<Arc<AtomicBool>>,
    /// Held by the try that works, so that the next one waits until its programs are gone.
    turn: Arc<Mutex<()>>,
    /// The session last used, so that a picture does not need `session.json` to be read again.
    open: Mutex<Option<Arc<Session>>>,
}

#[derive(Deserialize)]
struct Change {
    frame: String,
    verdict: Verdict,
}

/// A program and what to open in it.
pub struct ToTune {
    /// What to open; on a Mac the bundle.
    pub program: PathBuf,
    /// Whether it opens a picture it is given. Otherwise the user opens it there.
    pub takes_files: bool,
    pub picture: PathBuf,
    pub settings: Option<PathBuf>,
}

fn stage(name: &str) -> Result<Stage> {
    Stage::ALL.into_iter().find(|s| s.to_string() == name).with_context(|| format!("there is no stage \"{name}\""))
}

fn is_day(d: &str) -> bool {
    d.len() == 10 && chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").is_ok()
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn index(s: &Session, name: &str) -> Result<usize> {
    s.frames.iter().position(|f| f.name == name).context("there is no such frame")
}

fn names_in(dir: &Path) -> HashSet<String> {
    std::fs::read_dir(dir).map(|d| d.flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect()).unwrap_or_default()
}

/// A part of an address with its `%20` and the like turned back.
fn unescape(s: &str) -> String {
    let (b, mut out, mut i) = (s.as_bytes(), vec![], 0);
    while i < b.len() {
        let hex = (b[i] == b'%').then(|| s.get(i + 1..i + 3)).flatten().and_then(|h| u8::from_str_radix(h, 16).ok());
        out.push(hex.unwrap_or(b[i]));
        i += if hex.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&out).to_string()
}

fn size_of(p: &Path) -> Option<u64> {
    p.metadata().ok().map(|m| m.len())
}

impl Review {
    pub fn new(config: Config) -> Review {
        Review {
            config: Mutex::new(config),
            file: Config::path(),
            work: Arc::default(),
            stop: Arc::default(),
            tried: Arc::default(),
            stop_try: Mutex::default(),
            turn: Arc::default(),
            open: Mutex::default(),
        }
    }

    /// Every call of the window. An error is a sentence to show.
    pub fn call(&self, name: &str, a: &Value) -> Result<Value> {
        let date = || a["date"].as_str().filter(|d| is_day(d)).context("which day? (YYYY-MM-DD)");
        let number = |k: &str| a[k].as_u64().map(|n| n as u32);
        match name {
            "settings" => Ok(self.settings()),
            "set" => self.set(a["key"].as_str().unwrap_or(""), &a["value"]),
            "sessions" => self.sessions(),
            "days" => self.days(),
            "session" => self.view(&*self.session(date()?)?),
            "decide" => {
                let frames: Vec<String> = serde_json::from_value(a["frames"].clone())?;
                let (keep, reason) = (a["keep"].as_bool().context("keep or not?")?, a["reason"].as_str().unwrap_or(""));
                self.change(date()?, |s| {
                    let at = frames.iter().map(|f| index(s, f)).collect::<Result<Vec<_>>>()?;
                    s.decide(&at, keep, reason);
                    Ok(())
                })
            }
            "restore_verdicts" => {
                let old: Vec<Change> = serde_json::from_value(a["verdicts"].clone())?;
                self.change(date()?, |s| {
                    let at = old.iter().map(|c| index(s, &c.frame)).collect::<Result<Vec<_>>>()?;
                    at.into_iter().zip(old).for_each(|(i, c)| s.frames[i].verdict = c.verdict);
                    Ok(())
                })
            }
            // a file the user has chosen
            "look" => {
                let file = PathBuf::from(a["file"].as_str().context("which file?")?);
                self.change(date()?, |s| Pipeline::load_look(s, &file, None).map(|_| ()))
            }
            // the user's file once more, because it was saved again; or another icon of it
            "reload" => {
                let program = a["program"].as_str().and_then(Program::parse).context("which program?")?;
                let icon = a["icon"].as_str().map(String::from);
                self.change(date()?, |s| {
                    let f = s.watched(program).context("the settings file is not there any more; choose another one")?;
                    let icon = icon
                        .or_else(|| s.looks.versions(program).last().and_then(|v| v.icon.clone()))
                        .filter(|i| settings::icons(&f).is_ok_and(|all| all.iter().any(|x| x.name == *i)));
                    let (found, _) = Pipeline::load_look(s, &f, icon)?;
                    ensure!(found == program, "{} has settings of another program", f.display());
                    Ok(())
                })
            }
            // settings that were loaded before
            "use" => {
                let (sharp, colour) = (number("imppg"), number("pixinsight"));
                self.change(date()?, |s| {
                    sharp.map(|n| s.use_version(Program::Imppg, n)).transpose()?;
                    colour.map(|n| s.use_version(Program::PixInsight, n)).transpose()?;
                    Ok(())
                })
            }
            "watch" => {
                let s = self.session(date()?)?;
                Ok(json!({ "imppg": s.look_changed(Program::Imppg), "pixinsight": s.look_changed(Program::PixInsight) }))
            }
            "try" => self.try_frame(date()?, a["frame"].as_str().context("which frame?")?),
            "stop_try" => {
                self.end_try();
                Ok(json!({}))
            }
            "drop" => {
                let stages =
                    a["stages"].as_array().context("which stages?")?.iter().map(|s| stage(s.as_str().unwrap_or(""))).collect::<Result<Vec<_>>>()?;
                ensure!(!lock(&self.work).running, "Wait until the video is made: it needs these files");
                self.end_try();
                let _turn = lock(&self.turn);
                self.change(date()?, |s| {
                    ensure!(!stages.contains(&Stage::Render), "the videos are kept");
                    s.drop_files(&stages)?;
                    // these are only small copies, made again when they are looked at
                    let _ = std::fs::remove_dir_all(s.dir.join(picture::FOLDER));
                    Ok(())
                })
            }
            "run" => self.run(date()?, a["from"].as_str()),
            "stop" => {
                self.stop.store(true, Ordering::Relaxed);
                Ok(json!({}))
            }
            "work" => {
                let t = lock(&self.tried).clone();
                let mut w = lock(&self.work).json();
                w["try"] = json!({ "running": t.running, "date": t.date, "frame": t.frame, "stage": t.stage.map(|s| s.to_string()), "error": t.error, "tries": t.tries });
                Ok(w)
            }
            _ => bail!("there is no call \"{name}\""),
        }
    }

    fn config(&self) -> Config {
        lock(&self.config).clone()
    }

    /// The settings a user has to make, what was found for each, and whether a video can be made with them.
    fn settings(&self) -> Value {
        let c = self.config();
        let stacks: Vec<Value> = c
            .sources()
            .iter()
            .map(|s| {
                let days = config::days_of(s);
                json!({ "path": s, "there": s.join("stacks").is_dir(), "days": days.len(), "last": days.iter().map(|d| &d.0).max() })
            })
            .collect();
        let sessions = match &c.sessions {
            None => "unset",
            Some(p) if space::check_mounted(p).is_err() => "offline",
            Some(p) if !c.allow_internal_disk && space::on_internal_disk(p).unwrap_or(false) => "internal",
            Some(_) => "ok",
        };
        let imppg = c.imppg_program();
        let sharpens = match &imppg {
            None => "missing",
            Some(p) if Imppg::new(Some(p.clone())).is_err() => "old",
            Some(_) => "ok",
        };
        let (pixinsight, ffmpeg) = (c.pixinsight_program(), c.ffmpeg_program());
        let there = |p: &Option<PathBuf>| if p.is_some() { "ok" } else { "missing" };
        json!({
            "file": self.file, "ready": sessions == "ok" && sharpens == "ok" && ffmpeg.is_some(),
            "stacks": { "chosen": c.source, "found": stacks },
            "sessions": { "path": c.sessions, "state": sessions, "free": c.sessions.as_ref().and_then(|p| config::free(p)) },
            "imppg": { "chosen": c.imppg, "path": imppg, "state": sharpens },
            "pixinsight": { "chosen": c.pixinsight, "path": pixinsight, "state": there(&pixinsight) },
            "ffmpeg": { "chosen": c.ffmpeg, "path": ffmpeg, "state": there(&ffmpeg), "own": ffmpeg.is_some() && ffmpeg == Config::own_ffmpeg() },
        })
    }

    /// Changes one setting (`null` goes back to what is found by itself) and writes it to the settings file.
    fn set(&self, key: &str, value: &Value) -> Result<Value> {
        ensure!(!lock(&self.work).running, "Wait until the video is made: it uses these settings");
        self.end_try();
        let path = |p: &Path| p.to_string_lossy().to_string().into();
        let new = match (key, value) {
            ("source" | "imppg" | "pixinsight" | "ffmpeg", Value::Null) => None,
            ("allow_internal_disk", Value::Bool(b)) => Some((*b).into()),
            (_, Value::String(p)) if Path::new(p).is_absolute() => {
                let p = Path::new(p);
                match key {
                    "source" => Some(path(&Config::data_folder(p)?)),
                    "sessions" => {
                        ensure!(p.is_dir(), "there is no folder {}", p.display());
                        Some(path(p))
                    }
                    "imppg" | "pixinsight" | "ffmpeg" => {
                        config::executable(p).with_context(|| format!("{} is not a program", p.display()))?;
                        Some(path(p))
                    }
                    _ => bail!("there is no setting \"{key}\""),
                }
            }
            _ => bail!("\"{key}\" cannot be set to {value}"),
        };
        *lock(&self.config) = Config::change(&self.file, key, new)?;
        *lock(&self.open) = None;
        Ok(self.settings())
    }

    fn dir(&self, date: &str) -> Result<PathBuf> {
        self.config().session_dir(date)
    }

    /// Ends everything that was started, and waits a moment for it: the window is closing.
    pub fn close(&self) {
        self.stop.store(true, Ordering::Relaxed);
        self.end_try();
        let t = Instant::now();
        while (lock(&self.work).running || self.turn.try_lock().is_err()) && t.elapsed().as_secs() < 8 {
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }

    /// The finished video of a day, to open it in a player.
    pub fn video(&self, date: &str, full: bool) -> Result<PathBuf> {
        ensure!(is_day(date), "which day?");
        let (small, large) = Pipeline::videos(&*self.session(date)?);
        let v = if full { large } else { small };
        ensure!(v.is_file(), "there is no video yet");
        Ok(v)
    }

    /// The user's settings file of a program, to show it in the Finder.
    pub fn settings_file(&self, date: &str, program: &str) -> Result<PathBuf> {
        ensure!(is_day(date), "which day?");
        let p = Program::parse(program).context("which program?")?;
        self.session(date)?.watched(p).context("the settings file is not there any more")
    }

    /// The program and the files to open in it for tuning on a frame: the aligned picture and the user's settings in ImPPG, the picture
    /// sharpened with the present settings in PixInsight.
    pub fn to_tune(&self, date: &str, frame: &str, program: &str) -> Result<ToTune> {
        ensure!(is_day(date), "which day?");
        let s = self.session(date)?;
        let f = &s.frames[index(&s, frame)?];
        let which = Program::parse(program).with_context(|| format!("there is no program \"{program}\""))?;
        let found = match which {
            Program::Imppg => self.config().imppg_program(),
            Program::PixInsight => self.config().pixinsight_program(),
        };
        let p = found.with_context(|| format!("{program} was not found; choose it in the settings"))?;
        let picture = match which {
            Program::Imppg => s.path(Stage::Align, &f.name),
            Program::PixInsight => {
                s.find_made(Stage::Calibrate, &f.name, &s.wanted(Stage::Calibrate)).unwrap_or_else(|| s.path(Stage::Calibrate, &f.name))
            }
        };
        ensure!(picture.is_file(), "this frame has no picture for it: it was left out, or the files were removed to free space");
        let settings = s.watched(which);
        // on a Mac it is the bundle that is opened
        let takes_files = which == Program::PixInsight || Imppg::takes_files(&p);
        let bundle = p.ancestors().find(|a| a.extension().is_some_and(|e| e == "app")).map(Path::to_path_buf);
        Ok(ToTune { program: bundle.unwrap_or(p), takes_files, picture, settings })
    }

    fn session(&self, date: &str) -> Result<Arc<Session>> {
        let dir = self.dir(date)?;
        space::check_mounted(&dir)?;
        let s = Arc::new(Session::load(&dir)?);
        *lock(&self.open) = Some(s.clone());
        Ok(s)
    }

    /// A picture of a frame. `key` tells with which settings it was made (see `view`).
    pub fn picture(&self, date: &str, frame: &str, show: &str, key: &str, size: Size, contrast: bool) -> Result<Vec<u8>> {
        ensure!(is_day(date), "which day?");
        ensure!(key == "-" || key.bytes().all(|b| b.is_ascii_hexdigit()), "which settings?");
        let show = Show::parse(show)?;
        let get = |s: &Session| Picture { session: s, frame: &s.frames[index(s, frame)?], show, key, size, contrast }.jpeg();
        let open = lock(&self.open).clone().filter(|s| s.date == date);
        match open {
            // a run may have made it since the session was read
            Some(s) => get(&s).or_else(|_| get(&*self.session(date)?)),
            None => get(&*self.session(date)?),
        }
    }

    /// The same from the words of an address: `thumb`, `full` and `contrast` may follow the question mark.
    pub fn picture_at(&self, date: &str, frame: &str, show: &str, key: &str, how: &str) -> Result<Vec<u8>> {
        let has = |w: &str| how.split('&').any(|x| x == w);
        let size = if has("thumb") {
            Size::Thumb
        } else if has("full") {
            Size::Full
        } else {
            Size::Preview
        };
        self.picture(date, &unescape(frame), show, key, size, has("contrast"))
    }

    fn sessions(&self) -> Result<Value> {
        // nothing is chosen yet: the window shows the settings
        if self.config().sessions.is_none() {
            return Ok(json!({ "days": [], "today": null }));
        }
        let mut days: Vec<String> = self.made_days()?.into_iter().map(|s| s.date).collect();
        days.sort();
        days.reverse();
        Ok(json!({ "days": days, "today": chrono::Local::now().format("%Y-%m-%d").to_string() }))
    }

    fn made_days(&self) -> Result<Vec<Session>> {
        let Some(root) = &self.config().sessions else { return Ok(vec![]) };
        space::check_mounted(root)?;
        Ok(std::fs::read_dir(root)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| Session::exists(&e.path()))
            .filter_map(|e| Session::load(&e.path()).ok())
            .filter(|s| self.dir(&s.date).is_ok_and(|d| d == s.dir))
            .collect())
    }

    /// The days that have a session or stacks on a connected drive, the latest first.
    fn days(&self) -> Result<Value> {
        let mut days: BTreeMap<String, Value> = BTreeMap::new();
        for s in self.made_days()? {
            let video = s.in_video.as_ref().map(|v| v.at).filter(|_| Pipeline::videos(&s).0.is_file());
            days.insert(s.date.clone(), json!({ "session": true, "stacks": s.frames.len(), "video": video }));
        }
        for (d, n) in self.config().recorded_days() {
            days.entry(d).or_insert(json!({ "session": false, "stacks": n, "video": null }))["stacks"] = json!(n);
        }
        let days: Vec<Value> = days
            .into_iter()
            .rev()
            .map(|(d, mut v)| {
                v["date"] = json!(d);
                v
            })
            .collect();
        Ok(json!(days))
    }

    fn view(&self, s: &Session) -> Result<Value> {
        let (now, then) = s.crop();
        let there: BTreeMap<Stage, HashSet<String>> =
            [Stage::Align, Stage::Calibrate, Stage::Finish].into_iter().map(|t| (t, names_in(&s.dir.join(t.folder().unwrap_or(""))))).collect();
        let key = |t: Stage, name: &str| s.made(t, name).filter(|_| there[&t].contains(&t.file(name)));
        let video = s.in_video.clone().unwrap_or_default();
        let frames: Vec<Value> = s
            .frames
            .iter()
            .map(|f| {
                json!({
                    "name": f.name, "clock": f.clock, "grade": f.quality.grade, "note": f.quality.reason, "sharp": f.quality.sharp, "verdict": f.verdict,
                    "aligned": key(Stage::Align, &f.name), "calibrated": key(Stage::Calibrate, &f.name), "processed": key(Stage::Finish, &f.name),
                    "in_video": video.frames.contains(&f.name),
                })
            })
            .collect();
        // frames that have a picture with these settings besides the one in the stage's folder: tried, or kept as a preview
        let mut also = Map::new();
        for t in [Stage::Calibrate, Stage::Finish] {
            for k in [s.wanted(t), if t == Stage::Calibrate { video.calibrate.clone() } else { video.finish.clone() }] {
                let (tried, seen) = (names_in(&s.tries(&k)), names_in(&picture::kept(s, Show::Stage(t), &k)));
                let has = |n: &str| tried.contains(&t.file(n)) || seen.contains(&format!("{n}.jpg"));
                let list: Vec<usize> = s.frames.iter().enumerate().filter(|(_, f)| has(&f.name)).map(|(i, _)| i).collect();
                also.insert(k, json!(list));
            }
        }
        let bytes = |t: Stage| s.files(t).iter().filter_map(|f| size_of(f)).sum::<u64>();
        let disk: Vec<Value> = [Stage::Blink, Stage::Align, Stage::Calibrate, Stage::Finish]
            .into_iter()
            .map(|t| json!({ "stage": t.to_string(), "folder": t.folder(), "bytes": bytes(t) }))
            .collect();
        let (small, full) = Pipeline::videos(s);
        let made = s.in_video.as_ref().filter(|_| small.is_file());
        let kept: HashSet<&String> = s.kept().map(|f| &f.name).collect();
        let used = s.looks.used();
        let differs = |p: Program, t: Stage, was: &str| match (s.looks.number(p, &video.looks), s.looks.number(p, &used)) {
            (Some(a), Some(b)) => a != b,
            _ => s.wanted(t) != was,
        };
        let plan = s.plan();
        let again: f64 = [Stage::Blink, Stage::Align, Stage::Calibrate].into_iter().map(|t| s.seconds_each(t) * kept.len() as f64).sum();
        let config = self.config();
        let videos = size_of(&small).unwrap_or(0) + size_of(&full).unwrap_or(0);
        Ok(json!({
            "date": s.date, "dir": s.dir, "fps": s.video.fps, "frames": frames,
            "flips": s.cuts.iter().filter(|c| c.flip == Some(true)).map(|c| &c.after).collect::<Vec<_>>(),
            "size": { "now": now, "aligned": then, "stack": s.frames.first().map(|f| f.size) }, "realign_gain": s.realign_gain(),
            "sharpest": s.by_sharpness(), "tune_on": s.to_tune_on(),
            "keys": {
                "new": { "calibrated": s.wanted(Stage::Calibrate), "processed": s.wanted(Stage::Finish) },
                "video": made.map(|v| json!({ "calibrated": v.calibrate, "processed": v.finish })),
            },
            "also": also,
            "video": made.map(|v| json!({ "at": v.at, "small": size_of(&small), "full": size_of(&full) })),
            "next": {
                "stale": s.first_stale().map(|t| t.to_string()),
                "sharpening": made.is_some() && differs(Program::Imppg, Stage::Calibrate, &video.calibrate),
                "colour": made.is_some() && differs(Program::PixInsight, Stage::Finish, &video.finish),
                "left_out": video.frames.iter().filter(|f| !kept.contains(f)).count(),
                "taken_back": if made.is_some() { kept.iter().filter(|f| !video.frames.contains(**f)).count() } else { 0 },
                "seconds": plan.iter().map(|p| p.seconds).sum::<f64>(),
            },
            "disk": { "stages": disk, "again": again, "videos": videos },
            "looks": {
                "imppg": self.look(s, Program::Imppg, &video.looks), "pixinsight": self.look(s, Program::PixInsight, &video.looks),
                "finished_with": s.finished_with, "imppg_there": config.imppg_program().is_some(), "pixinsight_there": config.pixinsight_program().is_some(),
            },
        }))
    }

    /// One program's settings: the user's file, the versions, what is in them, and what the video has.
    fn look(&self, s: &Session, p: Program, video: &looks::Used) -> Value {
        let used = s.looks.used();
        let (now, was) = (s.looks.number(p, &used), s.looks.number(p, video));
        let file = |n: Option<u32>| s.looks.versions(p).iter().find(|v| Some(v.number) == n).map(|v| s.dir.join(&v.file));
        let versions: Vec<Value> = s.looks.versions(p).iter().map(|v| json!({ "number": v.number, "loaded": v.loaded, "icon": v.icon })).collect();
        let mut v = json!({ "file": s.watched(p), "versions": versions, "now": now, "video": was, "changed": s.look_changed(p) });
        match p {
            Program::Imppg => {
                let read = |n| file(n).and_then(|f| settings::imppg(&f).ok());
                (v["settings"], v["settings_of_video"]) = (json!(read(now)), json!(read(was)));
            }
            Program::PixInsight => {
                // with the built-in colour in use, the icons of the last file can still be looked at
                let f = file(now).or_else(|| file(s.looks.versions(p).last().map(|v| v.number)));
                let icons = f.and_then(|f| settings::icons(&f).ok()).unwrap_or_default();
                v["icon"] = json!(used.pixinsight_icon.clone().or_else(|| settings::usual_icon(&icons).map(|i| i.name.clone())));
                v["icons"] = json!(icons);
            }
        }
        v
    }

    /// Writes what the user decided. While a video is made this is for the next one.
    fn change(&self, date: &str, f: impl FnOnce(&mut Session) -> Result<()>) -> Result<Value> {
        let dir = self.dir(date)?;
        space::check_mounted(&dir)?;
        let (s, _) = Session::update(&dir, f)?;
        let s = Arc::new(s);
        *lock(&self.open) = Some(s.clone());
        self.view(&s)
    }

    fn end_try(&self) {
        lock(&self.stop_try).store(true, Ordering::Relaxed);
        lock(&self.tried).running = false;
    }

    /// Makes one frame with the present settings in the background, in place of any other try; `work` tells how it goes.
    fn try_frame(&self, date: &str, frame: &str) -> Result<Value> {
        let s = self.session(date)?;
        index(&s, frame)?;
        self.end_try();
        let stop = Arc::new(AtomicBool::new(false));
        *lock(&self.stop_try) = stop.clone();
        {
            let mut t = lock(&self.tried);
            *t = Try { running: true, date: date.into(), frame: frame.into(), tries: t.tries, ..Try::default() };
        }
        let (tried, turn, config, frame) = (self.tried.clone(), self.turn.clone(), self.config(), frame.to_string());
        std::thread::spawn(move || {
            let _turn = lock(&turn);
            let events = |e: Event| {
                if let (Event::Start(s, _), false) = (e, stop.load(Ordering::Relaxed)) {
                    lock(&tried).stage = Some(s);
                }
            };
            let p = Pipeline { config: &config, events: &events, stop: &stop };
            let r = guarded(|| p.try_frame(&s, &frame));
            let mut t = lock(&tried);
            // otherwise somebody else's try is on by now
            if !stop.load(Ordering::Relaxed) {
                (t.running, t.error) = (false, r.err().map(|e| format!("{e:#}")));
                t.tries += 1;
            }
        });
        Ok(json!({}))
    }

    /// Starts a run in the background; `work` tells how it goes.
    fn run(&self, date: &str, from: Option<&str>) -> Result<Value> {
        let from = from.map(stage).transpose()?;
        let dir = self.dir(date)?;
        {
            let mut w = lock(&self.work);
            ensure!(!w.running, "a video is already being made");
            *w = Work { running: true, date: date.into(), runs: w.runs, ..Work::default() };
        }
        self.stop.store(false, Ordering::Relaxed);
        let (work, stop, config, date) = (self.work.clone(), self.stop.clone(), self.config(), date.to_string());
        std::thread::spawn(move || {
            let r = guarded(|| run(&config, &date, &dir, from, &work, &stop));
            let mut w = lock(&work);
            let stopped = r.as_ref().is_err_and(|e| e.is::<Stopped>());
            (w.stopped, w.error) = (stopped, r.err().filter(|_| !stopped).map(|e| format!("{e:#}")));
            w.running = false;
            w.runs += 1;
        });
        Ok(json!({}))
    }
}

/// A mistake of ours in one of the threads must not leave the window waiting for ever.
fn guarded(f: impl FnOnce() -> Result<()>) -> Result<()> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or_else(|_| Err(anyhow::anyhow!("SunLapse failed unexpectedly")))
}

fn run(config: &Config, date: &str, dir: &Path, from: Option<Stage>, work: &Mutex<Work>, stop: &AtomicBool) -> Result<()> {
    let events = |e: Event| {
        let mut w = lock(work);
        match e {
            Event::Start(s, n) => (w.stage, w.part, w.frames, w.since) = (Some(s), 0.0, n, Some(Instant::now())),
            Event::Progress(s, x) => (w.stage, w.part) = (Some(s), x),
            Event::Note(n) => w.notes.push(n),
        }
    };
    let p = Pipeline { config, events: &events, stop };
    let mut s = p.open(date, dir, None, None)?;
    if let Some(from) = from {
        Stage::ALL.into_iter().filter(|x| *x >= from).for_each(|x| s.forget(x));
        s.save_work()?;
    }
    {
        let (mut w, u) = (lock(work), s.looks.used());
        w.plan = s.plan();
        w.looks = (s.looks.number(Program::Imppg, &u), s.looks.number(Program::PixInsight, &u));
    }
    p.run(&mut s)?;
    picture::clean(&s);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use sunlapse_core::crop;
    use sunlapse_core::scan::{Rules, Scan};
    use sunlapse_core::session::{Frame, Quality};

    const FIRST: &str = "stack_burst_100000_b0";

    fn review(name: &str) -> (Review, PathBuf) {
        let root = std::env::temp_dir().join(format!("sunlapse-review-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let frame = |i: usize| Frame {
            name: format!("stack_burst_10000{i}_b{i}"),
            clock: format!("10000{i}"),
            source: root.join("none.fits"),
            obs: String::new(),
            time: i as f64,
            size: crop::Size { w: 100, h: 80 },
            quality: Quality::default(),
            disc: None,
            segment: 0,
            rotate: false,
            verdict: if i == 1 { Verdict::auto("dark: level 10 %".into()) } else { Verdict::keep() },
        };
        let scan = Scan { frames: (0..4).map(frame).collect(), cuts: vec![], skipped: vec![] };
        Session::new(&root.join("261222"), "2026-12-22", &root, &root, Rules::default(), scan).save().unwrap();
        let mut r = Review::new(Config { sessions: Some(root.clone()), allow_internal_disk: true, ..Config::default() });
        r.file = root.join("config.toml");
        (r, root)
    }

    #[test]
    fn a_verdict_can_be_undone_exactly() {
        let (r, root) = review("undo");
        let day = "2026-12-22";
        assert_eq!(r.call("sessions", &json!({})).unwrap()["days"], json!([day]));
        let before = r.call("session", &json!({ "date": day })).unwrap();
        let v = r.call("decide", &json!({ "date": day, "frames": ["stack_burst_100001_b1"], "keep": true })).unwrap();
        assert_eq!(v["frames"][1]["verdict"], json!({ "keep": true, "by_user": true, "reason": "" }));
        let old = json!([{ "frame": "stack_burst_100001_b1", "verdict": before["frames"][1]["verdict"] }]);
        let v = r.call("restore_verdicts", &json!({ "date": day, "verdicts": old })).unwrap();
        assert_eq!(v, before);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn settings_are_changed_from_the_window() {
        let (r, root) = review("settings");
        let set = |key: &str, value: Value| r.call("set", &json!({ "key": key, "value": value }));
        assert_eq!(r.call("settings", &json!({})).unwrap()["sessions"]["state"], "ok");
        std::fs::create_dir_all(root.join("drive/skyctl/stacks/2026-12-22/Sun")).unwrap();
        std::fs::write(root.join("drive/skyctl/stacks/2026-12-22/Sun/stack_burst_1_b1.fits"), "").unwrap();
        let v = set("source", json!(root.join("drive"))).unwrap();
        assert_eq!(v["stacks"]["found"], json!([{ "path": root.join("drive").join("skyctl"), "there": true, "days": 1, "last": "2026-12-22" }]));
        std::fs::write(root.join("old-imppg"), "no window").unwrap();
        std::fs::write(root.join("new-imppg"), "it has --run-script").unwrap();
        assert_eq!(set("imppg", json!(root.join("old-imppg"))).unwrap()["imppg"]["state"], "old");
        assert_eq!(set("imppg", json!(root.join("new-imppg"))).unwrap()["imppg"]["state"], "ok");
        for (key, value) in [
            ("source", json!(root.join("261222"))),
            ("sessions", json!(root.join("nowhere"))),
            ("sessions", json!("relative")),
            ("sessions", Value::Null),
            ("imppg", json!(root.join("nothing"))),
            ("rules", json!("x")),
            ("allow_internal_disk", json!("yes")),
        ] {
            assert!(set(key, value.clone()).is_err(), "{key} {value}");
        }
        std::fs::create_dir(root.join("other")).unwrap();
        set("sessions", json!(root.join("other"))).unwrap();
        assert_eq!(r.call("sessions", &json!({})).unwrap()["days"], json!([]));
        assert!(set("source", Value::Null).unwrap()["stacks"]["chosen"].is_null());
        lock(&r.work).running = true;
        assert!(set("source", Value::Null).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn addresses_are_read() {
        assert_eq!((unescape("a%20b%C3%B1"), unescape("a%"), unescape("a%zz")), ("a bñ".into(), "a%".into(), "a%zz".into()));
    }

    #[test]
    fn nonsense_is_refused_with_a_sentence() {
        let (r, root) = review("bad");
        for (name, a) in [
            ("session", json!({ "date": "../../etc" })),
            ("session", json!({ "date": "2026-12-23" })),
            ("decide", json!({ "date": "2026-12-22", "frames": ["stack_burst_100009_b9"], "keep": false })),
            ("try", json!({ "date": "2026-12-22", "frame": "../x" })),
            ("use", json!({ "date": "2026-12-22", "imppg": 7 })),
            ("reload", json!({ "date": "2026-12-22", "program": "imppg" })),
            ("drop", json!({ "date": "2026-12-22", "stages": ["render"] })),
            ("look", json!({ "date": "2026-12-22", "file": "/etc/hosts" })),
            ("format", json!({})),
        ] {
            assert!(r.call(name, &a).is_err(), "{name} {a}");
        }
        let picture = |frame: &str, key: &str| r.picture("2026-12-22", frame, "processed", key, Size::Preview, false);
        assert!(picture(FIRST, "00ff").is_err() && picture("../x", "00ff").is_err() && picture(FIRST, "../..").is_err());
        assert!(r.to_tune("2026-12-22", FIRST, "imppg").is_err() && r.to_tune("2026-12-22", FIRST, "/bin/sh").is_err());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn frames_can_be_left_out_while_a_video_is_made_but_no_files_removed() {
        let (r, root) = review("busy");
        lock(&r.work).running = true;
        let v = r.call("decide", &json!({ "date": "2026-12-22", "frames": [FIRST], "keep": false })).unwrap();
        assert_eq!(v["frames"][0]["verdict"]["keep"], json!(false));
        assert!(r.call("drop", &json!({ "date": "2026-12-22", "stages": ["align"] })).is_err());
        assert!(r.call("run", &json!({ "date": "2026-12-22" })).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_saved_settings_file_is_noticed_and_loaded_only_when_asked() {
        let (r, root) = review("look");
        let (day, f) = (json!({ "date": "2026-12-22" }), root.join("mine.xml"));
        let xml = include_str!("../../tools/assets/default-imppg.xml");
        std::fs::write(&f, xml).unwrap();
        let v = r.call("look", &json!({ "date": "2026-12-22", "file": f })).unwrap();
        assert_eq!((&v["looks"]["imppg"]["now"], &v["looks"]["imppg"]["settings"]["values"][0]), (&json!(1), &json!(["L–R sigma", "1.70"])));
        assert_eq!(r.call("watch", &day).unwrap()["imppg"], json!(null));
        std::fs::write(&f, xml.replace("1.70000", "1.57000")).unwrap();
        assert!(r.call("watch", &day).unwrap()["imppg"].is_i64());
        assert_eq!(r.call("session", &day).unwrap()["looks"]["imppg"]["now"], json!(1));
        let v = r.call("reload", &json!({ "date": "2026-12-22", "program": "imppg" })).unwrap();
        assert_eq!((&v["looks"]["imppg"]["now"], &v["looks"]["imppg"]["settings"]["values"][0]), (&json!(2), &json!(["L–R sigma", "1.57"])));
        let v = r.call("use", &json!({ "date": "2026-12-22", "imppg": 1 })).unwrap();
        assert_eq!((&v["looks"]["imppg"]["now"], &v["looks"]["imppg"]["changed"]), (&json!(1), &json!(null)));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_try_without_an_aligned_picture_says_why() {
        let (r, root) = review("try");
        r.call("try", &json!({ "date": "2026-12-22", "frame": FIRST })).unwrap();
        let t = Instant::now();
        while r.call("work", &json!({})).unwrap()["try"]["running"] == json!(true) && t.elapsed().as_secs() < 10 {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let w = r.call("work", &json!({})).unwrap();
        assert!(w["try"]["error"].as_str().unwrap().contains("no aligned picture"), "{w}");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn the_time_left_counts_this_stage_and_the_later_ones() {
        let step = |stage, seconds| Step { stage, frames: 10, seconds };
        let mut w = Work { plan: vec![step(Stage::Calibrate, 100.0), step(Stage::Finish, 20.0), step(Stage::Render, 5.0)], ..Work::default() };
        assert_eq!(w.left(), None);
        (w.stage, w.since, w.part) = (Some(Stage::Finish), Some(Instant::now()), 0.5);
        assert!((w.left().unwrap() - 25.0).abs() < 0.5);
        assert_eq!((w.json()["step"].clone(), w.json()["steps"].clone()), (json!(2), json!(3)));
    }
}
