//! The review of a session, as plain calls with JSON in and out: what a window needs and nothing about windows (ADR 0010, 0014).

mod live;
pub mod picture;

use anyhow::{bail, ensure, Context, Result};
use live::Live;
use picture::{Picture, Show, Size};
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Instant;
use sunlapse_core::looks::{self, Settings};
use sunlapse_core::session::{Session, Stage, Step, Verdict};
use sunlapse_core::space;
use sunlapse_develop::{Colour, Kind, Sharpening, Tone};
use sunlapse_tools::{config, Config, Event, Pipeline, Stopped};

/// What a run is doing, for the window's progress line.
#[derive(Clone, Default)]
struct Work {
    running: bool,
    /// Only the stacks are read, so that the day can be adjusted; nothing is made of it yet.
    opening: bool,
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
            "running": self.running, "opening": self.opening, "stopped": self.stopped, "date": self.date, "stage": self.stage.map(|s| s.to_string()), "part": self.part,
            "frames": self.frames, "step": step, "steps": self.plan.len(), "left": self.left(), "looks": { "sharpening": self.looks.0, "colour": self.looks.1 }, "notes": self.notes, "error": self.error, "runs": self.runs,
        })
    }
}

pub struct Review {
    config: Mutex<Config>,
    /// Where the settings are kept.
    file: PathBuf,
    work: Arc<Mutex<Work>>,
    stop: Arc<AtomicBool>,
    live: Live,
    /// The session last used, so that a picture does not need `session.json` to be read again.
    open: Mutex<Option<Arc<Session>>>,
}

#[derive(Deserialize)]
struct Change {
    frame: String,
    verdict: Verdict,
}

fn stage(name: &str) -> Result<Stage> {
    Stage::ALL.into_iter().find(|s| s.to_string() == name).with_context(|| format!("there is no stage \"{name}\""))
}

fn kind(name: &str) -> Result<Kind> {
    looks::KINDS.into_iter().find(|k| looks::name(*k) == name).with_context(|| format!("there are no settings called \"{name}\""))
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
            live: Live::default(),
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
                let (file, icon) = (PathBuf::from(a["file"].as_str().context("which file?")?), a["icon"].as_str().map(String::from));
                self.change(date()?, |s| s.load_look(&file, icon).map(|_| ()))
            }
            // another process icon of the PixInsight file in use
            "icon" => {
                let icon = a["icon"].as_str().context("which icon?")?.to_string();
                self.change(date()?, |s| {
                    let (file, _) = s.look_file(Kind::Colour).context("there is no file with icons")?;
                    s.load_look(&file, Some(icon)).map(|_| ())
                })
            }
            // settings as they are in the window now
            "adjust" => {
                let new = [
                    a.get("sharpening").map(|v| serde_json::from_value(v.clone()).map(Settings::Sharpening)).transpose()?,
                    a.get("colour").map(|v| serde_json::from_value(v.clone()).map(Settings::Colour)).transpose()?,
                ];
                self.change(date()?, |s| new.iter().flatten().try_for_each(|n| s.adjust(n).map(|_| ())))
            }
            // a version that is there
            "use" => {
                let (sharp, colour) = (number("sharpening"), number("colour"));
                self.change(date()?, |s| {
                    sharp.map(|n| s.use_version(Kind::Sharpening, n)).transpose()?;
                    colour.map(|n| s.use_version(Kind::Colour, n)).transpose()?;
                    Ok(())
                })
            }
            // the frame on the screen with settings that need not be saved yet
            "live" => {
                let (sharpening, colour): (Sharpening, Colour) =
                    (serde_json::from_value(a["sharpening"].clone())?, serde_json::from_value(a["colour"].clone())?);
                sharpening.check()?;
                colour.check()?;
                let date = date()?;
                // the lock has to be free again before the session is read
                let open = lock(&self.open).clone().filter(|s| s.date == date);
                let s = open.map_or_else(|| self.session(date), Ok)?;
                let f = &s.frames[index(&s, a["frame"].as_str().context("which frame?")?)?];
                let how = live::Wanted { sharpening: &sharpening, colour: (a["show"] != "calibrated").then_some(&colour), full: a["full"] == true };
                self.live.make(&s, f, &how)
            }
            "curve" => {
                let tone: Tone = serde_json::from_value(a["tone"].clone())?;
                Ok(json!(live::curve(&tone, a["wide"] == true, number("n").unwrap_or(100) as usize)))
            }
            // settings to begin with
            "usual" => Ok(json!({ "sharpening": Sharpening::default(), "colour": Colour::default() })),
            "drop" => {
                let stages =
                    a["stages"].as_array().context("which stages?")?.iter().map(|s| stage(s.as_str().unwrap_or(""))).collect::<Result<Vec<_>>>()?;
                ensure!(!lock(&self.work).running, "Wait until the video is made: it needs these files");
                self.live.clear();
                self.change(date()?, |s| {
                    ensure!(!stages.contains(&Stage::Render), "the videos are kept");
                    s.drop_files(&stages)?;
                    // these are only small copies, made again when they are looked at
                    let _ = std::fs::remove_dir_all(s.dir.join(picture::FOLDER));
                    Ok(())
                })
            }
            "run" => self.run(date()?, a["from"].as_str(), false),
            // a new day: its stacks are read and judged, and then it waits for its adjustments
            "prepare" => self.run(date()?, None, true),
            "stop" => {
                self.stop.store(true, Ordering::Relaxed);
                Ok(json!({}))
            }
            "work" => Ok(lock(&self.work).json()),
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
        let ffmpeg = c.ffmpeg_program();
        json!({
            "file": self.file, "ready": sessions == "ok" && ffmpeg.is_some(),
            "stacks": { "chosen": c.source, "found": stacks },
            "sessions": { "path": c.sessions, "state": sessions, "free": c.sessions.as_ref().and_then(|p| config::free(p)) },
            "ffmpeg": { "chosen": c.ffmpeg, "path": ffmpeg, "state": if ffmpeg.is_some() { "ok" } else { "missing" }, "own": ffmpeg.is_some() && ffmpeg == Config::own_ffmpeg() },
        })
    }

    /// Changes one setting (`null` goes back to what is found by itself) and writes it to the settings file.
    fn set(&self, key: &str, value: &Value) -> Result<Value> {
        ensure!(!lock(&self.work).running, "Wait until the video is made: it uses these settings");
        let path = |p: &Path| p.to_string_lossy().to_string().into();
        let new = match (key, value) {
            ("source" | "ffmpeg", Value::Null) => None,
            ("allow_internal_disk", Value::Bool(b)) => Some((*b).into()),
            (_, Value::String(p)) if Path::new(p).is_absolute() => {
                let p = Path::new(p);
                match key {
                    "source" => Some(path(&Config::data_folder(p)?)),
                    "sessions" => {
                        ensure!(p.is_dir(), "there is no folder {}", p.display());
                        Some(path(p))
                    }
                    "ffmpeg" => {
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
        let t = Instant::now();
        while lock(&self.work).running && t.elapsed().as_secs() < 8 {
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

    /// The file of the settings in use, to show it in the Finder.
    pub fn settings_file(&self, date: &str, what: &str) -> Result<PathBuf> {
        ensure!(is_day(date), "which day?");
        Ok(self.session(date)?.look_file(kind(what)?).context("these settings have no file")?.0)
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
        if show == "live" {
            return self.live.picture(key);
        }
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
        // frames that have a picture with these settings besides the one in the stage's folder: kept as a preview
        let mut also = Map::new();
        for t in [Stage::Calibrate, Stage::Finish] {
            for k in [s.wanted(t), if t == Stage::Calibrate { video.calibrate.clone() } else { video.finish.clone() }] {
                let seen = names_in(&picture::kept(s, Show::Stage(t), &k));
                let list: Vec<usize> =
                    s.frames.iter().enumerate().filter(|(_, f)| seen.contains(&format!("{}.jpg", f.name))).map(|(i, _)| i).collect();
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
        let differs = |p: Kind, t: Stage, was: &str| match (s.looks.number(p, &video.looks), s.looks.number(p, &used)) {
            (Some(a), Some(b)) => a != b,
            _ => s.wanted(t) != was,
        };
        let plan = s.plan();
        let again: f64 = [Stage::Blink, Stage::Align, Stage::Calibrate].into_iter().map(|t| s.seconds_each(t) * kept.len() as f64).sum();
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
                "sharpening": made.is_some() && differs(Kind::Sharpening, Stage::Calibrate, &video.calibrate),
                "colour": made.is_some() && differs(Kind::Colour, Stage::Finish, &video.finish),
                "left_out": video.frames.iter().filter(|f| !kept.contains(f)).count(),
                "taken_back": if made.is_some() { kept.iter().filter(|f| !video.frames.contains(**f)).count() } else { 0 },
                "seconds": plan.iter().map(|p| p.seconds).sum::<f64>(),
            },
            "disk": { "stages": disk, "again": again, "videos": videos },
            "looks": { "sharpening": self.look(s, Kind::Sharpening, made.map(|v| &v.looks)), "colour": self.look(s, Kind::Colour, made.map(|v| &v.looks)) },
        }))
    }

    /// The versions of one kind of settings, what is in the one in use, and what the video has.
    fn look(&self, s: &Session, k: Kind, video: Option<&looks::Used>) -> Value {
        let (now, was) = (s.looks.number(k, &s.looks.used()), video.and_then(|u| s.looks.number(k, u)));
        let versions: Vec<Value> = s
            .looks
            .versions(k)
            .iter()
            .map(|v| {
                let from = Path::new(&v.from).file_name().map(|n| n.to_string_lossy().to_string());
                json!({ "number": v.number, "loaded": v.loaded, "icon": v.icon, "open": v.open, "from": from })
            })
            .collect();
        let mut v = json!({ "versions": versions, "now": now, "video": was });
        let read = |n: Option<u32>| s.version(k, n.context("there are no settings yet")?);
        let plain = |x: &Settings| match x {
            Settings::Sharpening(x) => json!(x),
            Settings::Colour(x) => json!(x),
        };
        match read(now) {
            Ok(r) => (v["settings"], v["left_out"]) = (plain(&r.settings), json!(r.left_out)),
            // the window shows the usual ones, and why
            Err(e) => {
                v["settings"] = if k == Kind::Sharpening { json!(Sharpening::default()) } else { json!(Colour::default()) };
                v["error"] = json!(format!("{e:#}"));
            }
        }
        // to draw the curves of the video behind the ones in use
        v["of_video"] = json!(was.filter(|n| now != Some(*n)).and_then(|n| read(Some(n)).ok()).map(|r| plain(&r.settings)));
        let text = s.look_file(k).filter(|f| f.0.extension().is_some_and(|e| e == "xpsm")).and_then(|f| std::fs::read_to_string(f.0).ok());
        let icons = text.and_then(|t| sunlapse_develop::icons(&t).ok()).unwrap_or_default();
        v["icon"] = json!(s.looks.colour_icon.clone().or_else(|| icons.first().cloned()));
        v["icons"] = json!(icons);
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

    /// Starts a run in the background; `work` tells how it goes.
    fn run(&self, date: &str, from: Option<&str>, only_open: bool) -> Result<Value> {
        let from = from.map(stage).transpose()?;
        let dir = self.dir(date)?;
        {
            let mut w = lock(&self.work);
            ensure!(!w.running, "a video is already being made");
            *w = Work { running: true, opening: only_open, date: date.into(), runs: w.runs, ..Work::default() };
        }
        self.stop.store(false, Ordering::Relaxed);
        let (work, stop, config, date) = (self.work.clone(), self.stop.clone(), self.config(), date.to_string());
        std::thread::spawn(move || {
            let r = guarded(|| run(&config, &date, &dir, from, only_open, &work, &stop));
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

fn run(config: &Config, date: &str, dir: &Path, from: Option<Stage>, only_open: bool, work: &Mutex<Work>, stop: &AtomicBool) -> Result<()> {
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
    if only_open {
        return Ok(());
    }
    if let Some(from) = from {
        Stage::ALL.into_iter().filter(|x| *x >= from).for_each(|x| s.forget(x));
        s.save_work()?;
    }
    {
        let (mut w, u) = (lock(work), s.looks.used());
        w.plan = s.plan();
        w.looks = (s.looks.number(Kind::Sharpening, &u), s.looks.number(Kind::Colour, &u));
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
        std::fs::write(root.join("own-ffmpeg"), "").unwrap();
        assert_eq!(set("ffmpeg", json!(root.join("own-ffmpeg"))).unwrap()["ffmpeg"]["path"], json!(root.join("own-ffmpeg")));
        for (key, value) in [
            ("source", json!(root.join("261222"))),
            ("sessions", json!(root.join("nowhere"))),
            ("sessions", json!("relative")),
            ("sessions", Value::Null),
            ("ffmpeg", json!(root.join("nothing"))),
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
            ("live", json!({ "date": "2026-12-22", "frame": "../x", "sharpening": {}, "colour": {} })),
            ("live", json!({ "date": "2026-12-22", "frame": FIRST, "sharpening": { "iterations": 1e6 }, "colour": {} })),
            ("use", json!({ "date": "2026-12-22", "sharpening": 7 })),
            ("adjust", json!({ "date": "2026-12-22", "sharpening": { "sigma": -1 } })),
            ("icon", json!({ "date": "2026-12-22", "icon": "x" })),
            ("drop", json!({ "date": "2026-12-22", "stages": ["render"] })),
            ("look", json!({ "date": "2026-12-22", "file": "/etc/hosts" })),
            ("format", json!({})),
        ] {
            assert!(r.call(name, &a).is_err(), "{name} {a}");
        }
        let picture = |frame: &str, key: &str| r.picture("2026-12-22", frame, "processed", key, Size::Preview, false);
        assert!(picture(FIRST, "00ff").is_err() && picture("../x", "00ff").is_err() && picture(FIRST, "../..").is_err());
        assert!(picture(FIRST, "7").is_err() && r.settings_file("2026-12-22", "/etc/hosts").is_err());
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
    fn a_new_day_is_adjusted_on_its_stacks_before_anything_is_made() {
        let (r, root) = review("live");
        let d: Vec<f32> = (0..100 * 80).map(|i| if (i % 100) > 40 { 0.6 + ((i * 7) % 5) as f32 * 0.02 } else { 0.01 }).collect();
        sunlapse_stacks::fits::write(&root.join("none.fits"), 100, 80, &d, true, &[]).unwrap();
        let live = |sharpening: Value, show: &str| {
            let a = json!({ "date": "2026-12-22", "frame": FIRST, "sharpening": sharpening, "colour": Colour::default(), "show": show });
            let v = r.call("live", &a).unwrap();
            (r.picture("2026-12-22", FIRST, "live", &v["id"].to_string(), Size::Preview, false).unwrap(), v)
        };
        let (one, v) = live(json!(Sharpening::default()), "processed");
        assert_eq!(
            (v["stack"].clone(), v["before_tone"]["wide"].as_array().unwrap().len()),
            (json!(true), v["before_colour"]["even"].as_array().unwrap().len())
        );
        let i = image::load_from_memory(&one).unwrap();
        assert_eq!((i.width(), i.height()), (100, 80));
        let (two, _) = live(json!({ "iterations": 5 }), "processed");
        assert!(one != two && one != live(json!(Sharpening::default()), "calibrated").0);
        // saved: it is the session's version 1, and nothing was made
        let v = r.call("adjust", &json!({ "date": "2026-12-22", "sharpening": { "iterations": 5 }, "colour": Colour::default() })).unwrap();
        assert_eq!((&v["looks"]["sharpening"]["now"], &v["looks"]["sharpening"]["settings"]["iterations"]), (&json!(1), &json!(5)));
        assert_eq!((&v["looks"]["colour"]["now"], &v["next"]["stale"], &v["video"]), (&json!(1), &json!("blink"), &Value::Null));
        assert_eq!(r.settings_file("2026-12-22", "sharpening").unwrap(), root.join("261222/looks/sharpening-1.json"));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_settings_file_is_loaded_and_older_versions_can_be_used_again() {
        let (r, root) = review("look");
        let f = root.join("mine.xml");
        std::fs::write(&f, "<imppg><lucy-richardson sigma=\"1.7\" iterations=\"40\" deringing=\"true\"/></imppg>").unwrap();
        let v = r.call("look", &json!({ "date": "2026-12-22", "file": f })).unwrap();
        let sharp = &v["looks"]["sharpening"];
        assert_eq!((&sharp["now"], &sharp["versions"][0]["from"], &sharp["settings"]["iterations"]), (&json!(1), &json!("mine.xml"), &json!(40)));
        let v = r.call("adjust", &json!({ "date": "2026-12-22", "sharpening": { "iterations": 9 } })).unwrap();
        assert_eq!((&v["looks"]["sharpening"]["now"], &v["looks"]["sharpening"]["versions"][1]["open"]), (&json!(2), &json!(true)));
        let v = r.call("use", &json!({ "date": "2026-12-22", "sharpening": 1 })).unwrap();
        assert_eq!(v["looks"]["sharpening"]["settings"]["iterations"], json!(40));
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
