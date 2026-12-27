//! The review of a session, as plain calls with JSON in and out: what a window needs and nothing about windows (ADR 0010, 0014).

mod days;
mod draft;
mod live;
mod overlay;
pub mod picture;
mod work;

use anyhow::{bail, ensure, Context, Result};
use days::day_of;
use disc_measure::Words;
use draft::Drafts;
use live::Live;
use picture::{Picture, Show, Size};
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Instant;
use sunlapse_core::folder::{self, is_day, is_name, Sort};
use sunlapse_core::looks::{self, Settings};
use sunlapse_core::overlay::Laid;
use sunlapse_core::part;
use sunlapse_core::scan::{self, Derotate};
use sunlapse_core::session::{Frame, Session, Stage, Verdict};
use sunlapse_core::space;
use sunlapse_core::start::{self, Pair, Start};
use sunlapse_core::subject::Subject;
use sunlapse_develop::{Color, Dials, Kind, Sharpening, Tone};
use sunlapse_tools::export::{self, Export};
use sunlapse_tools::extras::{Extras, Made};
use sunlapse_tools::pictures::{self, Pictures};
use sunlapse_tools::videos::{self, How};
use sunlapse_tools::{config, state, Config, Event, Pipeline, Stopped};
use work::{events, Job, Work};

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The version as people say it: "1.0 beta 1" for 1.0.0-beta.1.
pub fn version_name(v: &str) -> String {
    let (number, more) = v.split_once('-').unwrap_or((v, ""));
    let number = number.strip_suffix(".0").unwrap_or(number);
    format!("{number} {}", more.replace('.', " ")).trim_end().into()
}

pub struct Review {
    config: Mutex<Config>,
    /// Where the settings are kept.
    file: PathBuf,
    /// The last thing that was started. One that ends by itself for another goes on for a moment, and nobody listens to it any more.
    job: Mutex<Arc<Job>>,
    live: Live,
    covers: days::Covers,
    drafts: Arc<Drafts>,
    /// The session last used, so that a picture does not need `session.json` to be read again.
    open: Mutex<Option<Arc<Session>>>,
    /// The video, the folder or the picture exported last, to open it or to show where it is.
    exported: Arc<Mutex<Option<PathBuf>>>,
    /// What stands in the pictures with measurements.
    words: Mutex<Words>,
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

/// Whether a session can have this name: a day, or a folder of pictures.
fn is_known(d: &str) -> bool {
    is_day(d) || is_name(d)
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// What the window wants to have laid over a picture, or what the day has.
fn laid(s: &Session, v: &Value, words: Words) -> Result<Laid> {
    let mut l: Laid = if v.is_null() { s.laid().unwrap_or_default() } else { serde_json::from_value(v.clone())? };
    l.contents.words = words;
    Ok(l)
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

/// The bytes of a file, or of all files in a folder.
fn all_of(p: &Path) -> Option<u64> {
    if p.is_dir() {
        Some(names_in(p).iter().filter_map(|n| size_of(&p.join(n))).sum())
    } else {
        size_of(p)
    }
}

/// What the system opens for something that was made: of a web page not its folder, but the page.
pub fn to_open(made: PathBuf) -> PathBuf {
    Some(made.join(sunlapse_tools::page::INDEX)).filter(|p| p.is_file()).unwrap_or(made)
}

impl Review {
    pub fn new(config: Config) -> Review {
        Review {
            config: Mutex::new(config),
            file: Config::path(),
            job: Mutex::default(),
            live: Live::default(),
            covers: days::Covers::default(),
            drafts: Arc::default(),
            open: Mutex::default(),
            exported: Arc::default(),
            words: Mutex::default(),
        }
    }

    /// Every call of the window. An error is a sentence to show.
    pub fn call(&self, name: &str, a: &Value) -> Result<Value> {
        let date = || a["date"].as_str().filter(|d| is_known(d)).context("which day? (YYYY-MM-DD, or the name of a folder)");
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
            // whether the pictures of an alt-azimuth mount are turned back
            "derotate" => {
                let on = a["on"].as_bool().context("on or off?")?;
                self.change(date()?, |s| {
                    ensure!(!on || scan::span(&s.frames) > 0.0, "no turning field was measured on this day");
                    ensure!(!on || scan::is_whole(&s.frames), "only pictures with the whole disc can be turned back");
                    s.rules.derotate = if on { Derotate::On } else { Derotate::Off };
                    Ok(())
                })
            }
            // whether the pictures are used as they were recorded, or only the part around a small disc
            "whole" => {
                let on = a["on"].as_bool().context("on or off?")?;
                self.change(date()?, |s| {
                    ensure!(part::is_small(&s.frames), "{} is not small in the pictures of this day", s.subject.called());
                    s.use_whole(on);
                    Ok(())
                })
            }
            // whether red and blue are laid on green
            "colors" => {
                let on = a["on"].as_bool().context("on or off?")?;
                self.change(date()?, |s| {
                    ensure!(s.colors_apart().is_some(), "how far the colors are apart was not measured on this day");
                    s.rules.join_colors = on;
                    Ok(())
                })
            }
            // up to how many minutes away the pictures are that each one of a planet is averaged with; 0 for none
            "average" => {
                let minutes = a["minutes"].as_f64().context("how many minutes?")?;
                self.change(date()?, |s| s.set_average(minutes))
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
                    let (file, _) = s.look_file(Kind::Color).context("there is no file with icons")?;
                    s.load_look(&file, Some(icon)).map(|_| ())
                })
            }
            // a file with process icons of PixInsight, to run one of them instead of our color or after it
            "process" => {
                let (file, alone) = (PathBuf::from(a["file"].as_str().context("which file?")?), a["alone"].as_bool().context("alone or not?")?);
                self.change(date()?, |s| s.use_process(&file, None, alone).map(|_| ()))
            }
            // one frame through PixInsight
            "try" => self.try_one(date()?, a["frame"].as_str().context("which frame?")?),
            // settings as they are in the window now
            "adjust" => {
                let new = [
                    a.get("sharpening").map(|v| serde_json::from_value(v.clone()).map(Settings::Sharpening)).transpose()?,
                    a.get("color").map(|v| serde_json::from_value(v.clone()).map(Settings::Color)).transpose()?,
                ];
                let start: Option<Start> = a.get("start").filter(|v| !v.is_null()).map(|v| serde_json::from_value(v.clone())).transpose()?;
                self.change(date()?, |s| {
                    new.iter().flatten().try_for_each(|n| s.adjust(n).map(|_| ()))?;
                    start.map_or(Ok(()), |x| s.set_start(x))
                })
            }
            // looks to begin with
            "starts" => Ok(json!(self.opened(date()?)?.starts())),
            // what the five sliders make of a look; nothing is saved
            "dial" => {
                let s = self.opened(date()?)?;
                let base: Pair = serde_json::from_value(a["base"].clone())?;
                let dials: Dials = serde_json::from_value(a["dials"].clone())?;
                dials.check()?;
                let (sharpening, color) = dials.apply(&base.sharpening, &base.color, s.colored);
                Ok(json!(Pair { sharpening, color }))
            }
            // the pictures per second; only the video depends on it
            "speed" => {
                let fps = a["fps"].as_f64().filter(|f| (1.0..=60.0).contains(f)).context("1 to 60 frames per second are possible")?;
                self.change(date()?, |s| {
                    s.video.fps = fps;
                    Ok(())
                })
            }
            // copies of the video and its pictures as files, made in every run from now on
            "extras" => {
                let copies: Vec<Export> = serde_json::from_value(a["copies"].clone())?;
                let files: Option<Pictures> = serde_json::from_value(a["files"].clone())?;
                copies.iter().try_for_each(Export::check)?;
                files.as_ref().map_or(Ok(()), Pictures::check)?;
                let s = self.session(date()?)?;
                Extras::update(&s.dir, |e| {
                    e.want(copies, files);
                    e.find_again(&s);
                })?;
                self.view(&s)
            }
            // a version that is there
            "use" => {
                let (sharp, color) = (number("sharpening"), number("color"));
                self.change(date()?, |s| {
                    sharp.map(|n| s.use_version(Kind::Sharpening, n)).transpose()?;
                    color.map(|n| s.use_version(Kind::Color, n)).transpose()?;
                    Ok(())
                })
            }
            // the frame on the screen with settings that need not be saved yet
            "live" => {
                let (sharpening, color): (Sharpening, Color) =
                    (serde_json::from_value(a["sharpening"].clone())?, serde_json::from_value(a["color"].clone())?);
                sharpening.check()?;
                color.check()?;
                let _first = if a["trying"] == true { self.drafts.hold() } else { self.drafts.look() };
                let s = self.opened(date()?)?;
                let i = index(&s, a["frame"].as_str().context("which frame?")?)?;
                let aligned = a["show"] == "aligned";
                let sharpening = if aligned { Sharpening::none() } else { sharpening };
                let shown = a.get("shown").map(|v| serde_json::from_value(v.clone())).transpose()?.unwrap_or_default();
                // PixInsight takes its time: here is our own color in its place
                let grey = aligned || a["show"] == "calibrated";
                let how = live::Wanted {
                    sharpening: &sharpening,
                    color: (!grey).then_some(&color),
                    shown,
                    full: a["full"] == true,
                    trying: a["trying"] == true,
                    area: serde_json::from_value(a["area"].clone())?,
                };
                // the draft may not have read this frame yet: then it is made from the stack itself
                let small = if a["small"] == true { self.drafts.input(&s, i) } else { None };
                let (f, rough) = self.best(&s, &s.frames[i], how_of(&a["how"])?)?;
                let mut made = self.live.make(&s, &f, self.drafts.canvas(&s).as_ref(), small, &how)?;
                made["rough"] = json!(rough);
                Ok(made)
            }
            // a small picture of every frame with settings that need not be saved yet
            "draft" => {
                let s = self.session(date()?)?;
                let how = draft::Wanted {
                    sharpening: a
                        .get("sharpening")
                        .map_or_else(|| Ok(s.sharpening()?.settings), |v| anyhow::Ok(serde_json::from_value(v.clone())?))?,
                    color: a.get("color").map_or_else(|| Ok(s.color()?.settings), |v| anyhow::Ok(serde_json::from_value(v.clone())?))?,
                    far: draft::Far::parse(a["show"].as_str())?,
                };
                how.sharpening.check()?;
                how.color.check()?;
                Ok(self.drafts.begin(s, how, number("at").unwrap_or(0) as usize))
            }
            "draft_work" => Ok(self.drafts.state(date()?)),
            "curve" => {
                let tone: Tone = serde_json::from_value(a["tone"].clone())?;
                Ok(json!(live::curve(&tone, a["wide"] == true, number("n").unwrap_or(100) as usize)))
            }
            // settings to begin with
            "usual" => {
                let s = self.session(date()?)?;
                let (sharpening, color) = looks::usual(&s);
                Ok(json!({ "sharpening": sharpening, "color": color }))
            }
            "drop" => {
                let stages =
                    a["stages"].as_array().context("which stages?")?.iter().map(|s| stage(s.as_str().unwrap_or(""))).collect::<Result<Vec<_>>>()?;
                ensure!(!self.is_busy(), "Wait until the video is made: it needs these files");
                self.live.clear();
                self.change(date()?, |s| {
                    ensure!(!stages.contains(&Stage::Render), "the videos are kept");
                    s.drop_files(&stages)?;
                    // these are only small copies, made again when they are looked at
                    let _ = std::fs::remove_dir_all(s.dir.join(picture::FOLDER));
                    Ok(())
                })
            }
            "run" => self.run(date()?, a["from"].as_str(), false, None),
            // a new day: its stacks are read and judged, and then it waits for its adjustments
            "prepare" => self.run(date()?, None, true, None),
            // how the view turned on a day of an earlier version, for marks that follow the Sun; it takes some seconds
            "field" => {
                let (dir, config) = (self.dir(date()?)?, self.config());
                ensure!(self.session(date()?)?.lacks_field(), "there is nothing to find out");
                self.start(trying("Looking how the view turned", date()?), move |work, stop| {
                    Pipeline { config: &config, events: &events(work), stop }.measure_field(&dir)
                })
            }
            // the same for a folder of pictures; one that is known already is only named
            "folder" => {
                let folder = PathBuf::from(a["folder"].as_str().context("which folder?")?);
                if videos::has_only_videos(&folder) {
                    return self.videos(&folder, true);
                }
                self.folder(folder)
            }
            // the way in which all videos of the day are to be stacked; the next run does it
            "stacking" => {
                let (s, how) = (self.session(date()?)?, how_of(&a["how"])?.context("in which way?")?);
                videos::update(&s.stacks, |m| {
                    m.how = how;
                    Ok(())
                })?;
                self.view(&s)
            }
            // one video stacked in some way, to look at it
            "trial" => {
                let (s, how) = (self.session(date()?)?, how_of(&a["how"])?.context("in which way?")?);
                let frame = s.frames[index(&s, a["frame"].as_str().context("which frame?")?)?].name.clone();
                self.start(trying("Stacking one video", &s.date), move |work, stop| {
                    lock(work).since = Some(Instant::now());
                    videos::try_one(&s.stacks, &frame, how, stop)
                })
            }
            // which way is the best for these videos
            "ways" => {
                let s = self.session(date()?)?;
                let folder = videos::made(&s.stacks).filter(|m| m.rough_first).context("this day is not from videos")?.videos;
                space::check_mounted(&folder)?;
                self.start(trying("Trying settings", &s.date), move |work, stop| {
                    lock(work).since = Some(Instant::now());
                    // not on those with clouds
                    let kept = s.kept().map(|f| f.name.clone()).collect();
                    let scores = videos::analyze(&folder, Some(&kept), stop, &|_, part| lock(work).part = part)?;
                    videos::update(&s.stacks, |m| {
                        m.scores = scores;
                        Ok(())
                    })
                })
            }
            // the videos of a day that has other stacks of them: they make another day
            "restack" => {
                let folder = videos::videos_of(&self.session(date()?)?.stacks).context("it is not known where the videos of this day are")?;
                self.videos(&folder, false)
            }
            // the videos of a day are not the same as they were
            "reread" => {
                let folder = videos::made(&self.session(date()?)?.stacks).context("this day is not from videos")?.videos;
                space::check_mounted(&folder)?;
                self.videos(&folder, true)
            }
            "remains" => self.remains(date()?),
            "remove" => self.remove(date()?),
            // another order of the pictures of a folder, the time between them, or what they show
            "order" => {
                let by: Option<Sort> = serde_json::from_value(a["by"].clone())?;
                let minutes = a["minutes"].as_f64();
                ensure!(minutes.is_none_or(|m| (0.01..=1440.0).contains(&m)), "the time between two pictures is 0.01 to 1440 minutes");
                let subject = a["subject"].as_str().map(Subject::parse).transpose()?;
                self.order(date()?, by, minutes, subject)
            }
            // what stands in the pictures with measurements, in the language of the window
            "words" => {
                *lock(&self.words) = serde_json::from_value(a["words"].clone())?;
                Ok(Value::Null)
            }
            // what is measured, drawn over the part of a picture that is shown; without `laid` what the day has
            "overlay" => {
                let s = self.opened(date()?)?;
                let f = &s.frames[index(&s, a["frame"].as_str().context("which frame?")?)?];
                overlay::draw(&s, self.drafts.canvas(&s), f, &laid(&s, &a["laid"], lock(&self.words).clone())?, serde_json::from_value(a.clone())?)
            }
            "measure" => {
                let s = self.opened(date()?)?;
                let f = &s.frames[index(&s, a["frame"].as_str().context("which frame?")?)?];
                overlay::measure(
                    &s,
                    self.drafts.canvas(&s),
                    f,
                    &laid(&s, &a["laid"], lock(&self.words).clone())?,
                    &serde_json::from_value(a["what"].clone())?,
                )
            }
            "overlay_save" => {
                let laid: Option<Laid> = serde_json::from_value(a["laid"].clone())?;
                self.change(date()?, |s| {
                    ensure!(s.body().is_some(), "only the Sun and the Moon can be measured");
                    s.lay_over(laid);
                    Ok(())
                })
            }
            // a copy of the finished video for showing it somewhere
            "export" => {
                let how: Export = serde_json::from_value(a["how"].clone())?;
                self.export(date()?, how, Path::new(a["to"].as_str().context("where should the video go?")?))
            }
            // the pictures of the video as files with their full depth: all in a new folder in `to`, or that of one frame in the file `to`
            "pictures" => {
                let how: Pictures = serde_json::from_value(a["how"].clone())?;
                let to = Path::new(a["to"].as_str().context("where should the pictures go?")?);
                self.pictures(date()?, how, a["still"].as_str(), to, a["replace"] == true)
            }
            // the picture of one frame as a file of our own, for the program that opens pictures
            "still" => {
                let (how, s): (Pictures, _) = (serde_json::from_value(a["how"].clone())?, self.session(date()?)?);
                how.check()?;
                let frame = s.frames[index(&s, a["frame"].as_str().context("which frame?")?)?].clone();
                let dir = s.dir.join(picture::FOLDER).join(picture::HANDED);
                std::fs::create_dir_all(&dir)?;
                // it is the name of the window there
                let to = dir.join(format!("SunLapse_{}_{}.{}", frame.clock, how.stage, how.ends()[0]));
                let (config, exported) = (self.config(), self.exported.clone());
                let start = Work { export: Some(to.clone()), exports: "still", date: s.date.clone(), frames: 1, ..Work::default() };
                self.start(start, move |work, stop| {
                    lock(work).since = Some(Instant::now());
                    let _ = std::fs::remove_file(&to);
                    Pipeline { config: &config, events: &|_| {}, stop }.still(&s, &how, &frame.name, &to)?;
                    *lock(&exported) = Some(to);
                    Ok(())
                })
            }
            // the folder that is taken when nobody chose one
            "begin" => self.begin(),
            // what the window looked like, for the next time
            "remember" => state::remember(&self.file, a["changes"].as_object()),
            "about" => Ok(json!({ "version": VERSION, "name": version_name(VERSION) })),
            // everything, or only a stack for trying if there is one
            "stop" => {
                let job = self.job();
                if a["trying"] != true || lock(&job.work).doing.as_deref() == Some("Stacking one video") {
                    job.stop.store(true, Ordering::Relaxed);
                }
                Ok(json!({}))
            }
            "work" => Ok(lock(&self.job().work).json()),
            _ => bail!("there is no call \"{name}\""),
        }
    }

    fn config(&self) -> Config {
        Config { words: lock(&self.words).clone(), ..lock(&self.config).clone() }
    }

    /// The settings a user has to make, what was found for each, and whether a video can be made with them.
    fn settings(&self) -> Value {
        let c = self.config();
        let stacks: Vec<Value> = c
            .sources()
            .iter()
            .map(|s| {
                let days = sunlapse_tools::recorded::dates(s);
                json!({ "path": s, "there": s.join("stacks").is_dir(), "added": c.archives.contains(s) && c.source.as_ref() != Some(s), "days": days.len(), "last": days.last() })
            })
            .collect();
        let sessions = match &c.sessions {
            None => "unset",
            Some(p) if space::check_mounted(p).is_err() => "offline",
            Some(p) if !c.allow_internal_disk && space::on_internal_disk(p).unwrap_or(false) => "internal",
            Some(_) => "ok",
        };
        let (ffmpeg, pixinsight, editor) = (c.ffmpeg_program(), c.pixinsight_program(), c.editor());
        json!({
            "file": self.file, "ready": sessions == "ok" && ffmpeg.is_some(),
            "stacks": { "chosen": c.source, "found": stacks, "archives": c.archives },
            "sessions": { "path": c.sessions, "state": sessions, "free": c.sessions.as_ref().and_then(|p| config::free(p)) },
            "usual": config::usual_sessions().map(|p| json!({ "path": p, "free": p.ancestors().find(|a| a.is_dir()).and_then(config::free) })),
            "pixinsight": { "chosen": c.pixinsight, "path": pixinsight, "state": if pixinsight.is_some() { "ok" } else { "missing" } },
            "editor": {
                "chosen": c.editor, "name": editor.as_ref().map(|e| &e.name), "path": editor.as_ref().map(|e| &e.program), "state": if editor.is_some() { "ok" } else { "missing" },
                "found": c.editors().iter().map(|e| json!({ "name": e.name, "path": e.program })).collect::<Vec<_>>(),
            },
            "ffmpeg": { "chosen": c.ffmpeg, "path": ffmpeg, "state": if ffmpeg.is_some() { "ok" } else { "missing" }, "own": ffmpeg.is_some() && ffmpeg == Config::own_ffmpeg() },
        })
    }

    /// Changes one setting (`null` goes back to what is found by itself) and writes it to the settings file.
    fn set(&self, key: &str, value: &Value) -> Result<Value> {
        ensure!(!self.is_busy(), "Wait until the video is made: it uses these settings");
        let path = |p: &Path| p.to_string_lossy().to_string().into();
        let new = match (key, value) {
            ("source" | "ffmpeg" | "pixinsight" | "editor", Value::Null) => None,
            ("allow_internal_disk", Value::Bool(b)) => Some((*b).into()),
            // adds a data folder, or takes one out that is there
            ("archives", Value::String(p)) if Path::new(p).is_absolute() => {
                let mut all = self.config().archives;
                if let Some(i) = all.iter().position(|a| a == Path::new(p)) {
                    all.remove(i);
                } else {
                    let p = Config::data_folder(Path::new(p))?;
                    ensure!(!self.config().sources().contains(&p), "{} is looked at already", p.display());
                    all.push(p);
                }
                (!all.is_empty()).then(|| config::list(&all))
            }
            (_, Value::String(p)) if Path::new(p).is_absolute() => {
                let p = Path::new(p);
                match key {
                    "source" => Some(path(&Config::data_folder(p)?)),
                    "sessions" => {
                        ensure!(p.is_dir(), "there is no folder {}", p.display());
                        Some(path(p))
                    }
                    "ffmpeg" | "pixinsight" | "editor" => {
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

    /// Takes the usual folder for the videos and everything they are made of, if none was chosen: nobody has to see the settings first.
    fn begin(&self) -> Result<Value> {
        if self.config().sessions.is_none() {
            let to = config::usual_sessions().context("there is no folder for videos; choose one in the settings")?;
            std::fs::create_dir_all(&to).with_context(|| format!("cannot make the folder {}", to.display()))?;
            if space::on_internal_disk(&to)? {
                self.set("allow_internal_disk", &json!(true))?;
            }
            self.set("sessions", &json!(to))?;
        }
        Ok(self.settings())
    }

    fn dir(&self, date: &str) -> Result<PathBuf> {
        self.config().session_dir(date)
    }

    fn job(&self) -> Arc<Job> {
        lock(&self.job).clone()
    }

    pub fn is_working(&self) -> bool {
        lock(&self.job().work).running
    }

    /// Something goes on that has to come to its end.
    fn is_busy(&self) -> bool {
        let job = self.job();
        let w = lock(&job.work);
        w.running && !w.yields
    }

    /// Ends everything that was started, and waits a moment for it: the window is closing.
    pub fn close(&self) {
        self.job().stop.store(true, Ordering::Relaxed);
        let t = Instant::now();
        while self.is_working() && t.elapsed().as_secs() < 8 {
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }

    /// The finished video of a day, to open it in a player.
    pub fn video(&self, date: &str) -> Result<PathBuf> {
        ensure!(is_known(date), "which day?");
        let v = Pipeline::video(&*self.session(date)?);
        ensure!(v.is_file(), "there is no video yet");
        Ok(v)
    }

    /// What was exported last: a file, or a folder with pictures.
    pub fn exported(&self) -> Result<PathBuf> {
        lock(&self.exported).clone().filter(|f| f.exists()).context("what was exported is not there any more")
    }

    /// The picture that was exported last, and the program to open it with.
    pub fn exported_for_editor(&self) -> Result<(PathBuf, PathBuf)> {
        let file = self.exported()?;
        ensure!(sunlapse_core::picture::rank(&file).is_some() && file.is_file(), "only a single picture can be opened from here");
        Ok((self.config().editor().context("The program for opening pictures was not found; choose it in the settings")?.program, file))
    }

    /// A copy, or the folder with the files, that a run has made: to show it, or to play it.
    pub fn extra(&self, date: &str, file: &str) -> Result<PathBuf> {
        ensure!(is_known(date), "which day?");
        let s = self.session(date)?;
        let e = Extras::load(&s.dir);
        let made = e.copies.iter().map(|c| &c.made).chain(e.files.iter().map(|f| &f.made));
        let mine = made.flatten().map(|m| s.dir.join(&m.file)).find(|p| p == Path::new(file));
        mine.filter(|p| p.exists()).context("it is not there any more")
    }

    /// The name to begin with for the exported picture of a frame, and the folder of the day.
    pub fn still_name(&self, date: &str, how: &Pictures, frame: &str) -> Result<(PathBuf, String)> {
        ensure!(is_known(date), "which day?");
        let s = self.session(date)?;
        Ok((s.dir.clone(), format!("{}.{}", pictures::name(&s, how.stage, Some(&s.frames[index(&s, frame)?])), how.ends()[0])))
    }

    /// The name to begin with for an exported video, and the folder of the day.
    pub fn export_name(&self, date: &str, how: &Export) -> Result<(PathBuf, String)> {
        ensure!(is_known(date), "which day?");
        Ok((self.dir(date)?, format!("{}{}", how.name(date), how.end())))
    }

    /// A picture that the user chose as the logo, as it is in its file: the kind and the content. `file` is the part of an address.
    pub fn logo(&self, file: &str) -> Result<(&'static str, Vec<u8>)> {
        let file = PathBuf::from(unescape(file));
        let kind = export::mark_type(&file)?;
        ensure!(size_of(&file).with_context(|| format!("the logo {} is not there", file.display()))? < 50_000_000, "the logo is too large");
        Ok((kind, std::fs::read(&file)?))
    }

    fn export(&self, date: &str, how: Export, to: &Path) -> Result<Value> {
        how.check()?;
        // a web page gets a folder of its own in the one that was chosen
        let is_page = how.kind() == export::Kind::Page;
        let ends: &[&str] = if how.gif.is_some() { &["gif"] } else { &["mp4", "mov"] };
        let good = to.extension().is_some_and(|e| ends.iter().any(|g| e.eq_ignore_ascii_case(g)));
        // what was typed may have a dot in it, so an end is added and not replaced
        let to = match is_page {
            true => {
                ensure!(to.is_dir(), "there is no such folder to export to");
                pictures::free_place(to, &how.name(date), "")
            }
            false if good => to.to_path_buf(),
            false => PathBuf::from(format!("{}{}", to.display(), how.end())),
        };
        ensure!(to.is_absolute() && to.parent().is_some_and(Path::is_dir), "there is no such folder to export to");
        self.video(date)?;
        let s = self.session(date)?;
        let (config, exported) = (self.config(), self.exported.clone());
        let kind = match how.kind() {
            export::Kind::Video => "video",
            export::Kind::Gif => "gif",
            export::Kind::Page => "page",
        };
        let start = Work { export: Some(to.clone()), exports: kind, date: date.into(), ..Work::default() };
        self.start(start, move |work, stop| {
            let frames = s.in_video.as_ref().map_or(0, |v| v.frames.len());
            {
                let mut w = lock(work);
                (w.frames, w.since) = (frames, Some(Instant::now()));
            }
            let events = |e: Event| {
                if let Event::Progress(_, x) = e {
                    lock(work).part = x;
                }
            };
            Pipeline { config: &config, events: &events, stop }.export(&s, &how, &to)?;
            *lock(&exported) = Some(to);
            Ok(())
        })
    }

    fn pictures(&self, date: &str, how: Pictures, still: Option<&str>, to: &Path, replace: bool) -> Result<Value> {
        how.check()?;
        let s = self.session(date)?;
        let there = |f: &Path| f.is_absolute() && f.is_dir();
        let (to, replace) = if still.is_some() {
            ensure!(to.parent().is_some_and(there), "there is no such folder to export to");
            let good = to.extension().is_some_and(|e| how.ends().iter().any(|g| e.eq_ignore_ascii_case(g)));
            // one was asked about replacing the name that was typed, not the one with an end added to it
            if good {
                (to.to_path_buf(), replace)
            } else {
                (PathBuf::from(format!("{}.{}", to.display(), how.ends()[0])), false)
            }
        } else {
            ensure!(there(to), "there is no such folder to export to");
            (pictures::free_place(to, &pictures::name(&s, how.stage, None), ""), false)
        };
        let (config, exported, still) = (self.config(), self.exported.clone(), still.map(str::to_string));
        let kind = if still.is_some() { "still" } else { "pictures" };
        let start = Work { export: Some(to.clone()), exports: kind, date: date.into(), ..Work::default() };
        self.start(start, move |work, stop| {
            {
                let mut w = lock(work);
                (w.frames, w.since) = (if still.is_some() { 1 } else { pictures::frames(&s).len() }, Some(Instant::now()));
            }
            let events = |e: Event| {
                if let Event::Progress(_, x) = e {
                    lock(work).part = x;
                }
            };
            Pipeline { config: &config, events: &events, stop }.pictures(&s, &how, still.as_deref(), &to, replace)?;
            *lock(&exported) = Some(to);
            Ok(())
        })
    }

    /// The best picture there is of a frame of a day from videos: made in the way `how`, or in the one that is chosen, or the rough one. And
    /// whether it is a rough one.
    fn best(&self, s: &Session, f: &Frame, how: Option<How>) -> Result<(Frame, bool)> {
        let Some(m) = videos::made(&s.stacks).filter(|m| m.rough_first) else { return Ok((f.clone(), false)) };
        let known = |h: How| {
            if m.stacked.get(&f.name) == Some(&h) {
                return Some(f.clone());
            }
            videos::with_trial(s, f, m.trial(&f.name, h)?)
        };
        if let Some(h) = how {
            return Ok((known(h).with_context(|| format!("this video is not stacked with {} yet", videos::name_of(h)))?, false));
        }
        let rough = !m.stacked.contains_key(&f.name) && !m.given.contains(&f.name);
        Ok(known(m.how).map_or((f.clone(), rough), |f| (f, false)))
    }

    /// Colors one frame in PixInsight and keeps it as a preview, for a look at it before all of them are done.
    fn try_one(&self, date: &str, frame: &str) -> Result<Value> {
        let (s, config) = (self.session(date)?, self.config());
        let f = s.frames[index(&s, frame)?].clone();
        ensure!(s.process().is_some(), "no process icon is chosen yet");
        let canvas = self.drafts.canvas(&s);
        let start = Work { trying: true, date: date.into(), ..Work::default() };
        self.start(start, move |work, stop| {
            lock(work).since = Some(Instant::now());
            let to = s.dir.join(picture::FOLDER).join("trying");
            let _ = std::fs::remove_dir_all(&to);
            std::fs::create_dir_all(&to)?;
            let p = Pipeline { config: &config, events: &|_| {}, stop };
            let made = to.join("made.jpg");
            let r = p
                .in_pixinsight(&s, &to, std::slice::from_ref(&made), &|_| live::sharpened(&s, &f, canvas.as_ref()), &|_| Ok(()))
                .and_then(|_| picture::keep(&s, &f.name, &s.wanted(Stage::Finish), &made));
            let _ = std::fs::remove_dir_all(&to);
            r
        })
    }

    /// PixInsight, and a file with the frame as a process icon will get it: sharpened, and in our color unless the icon works `alone`.
    pub fn for_pixinsight(&self, date: &str, frame: &str, alone: bool) -> Result<(PathBuf, PathBuf)> {
        ensure!(is_known(date), "which day?");
        let program = self.config().pixinsight_program().context("PixInsight was not found; choose it in the settings")?;
        let s = self.session(date)?;
        let f = &s.frames[index(&s, frame)?];
        let dir = s.dir.join(picture::FOLDER).join(picture::HANDED);
        std::fs::create_dir_all(&dir)?;
        // it is the name of the window there
        let to = dir.join(format!("SunLapse_{}_{}.tif", f.clock, if alone { "sharpened" } else { "color" }));
        sunlapse_tools::develop::for_pixinsight(&s.color()?.settings, alone, live::sharpened(&s, f, self.drafts.canvas(&s).as_ref())?, &to)?;
        Ok((program, to))
    }

    /// The file of the settings in use, to show it in the Finder.
    pub fn settings_file(&self, date: &str, what: &str) -> Result<PathBuf> {
        ensure!(is_known(date), "which day?");
        Ok(self.session(date)?.look_file(kind(what)?).context("these settings have no file")?.0)
    }

    /// The day that is looked at, without reading it again.
    fn opened(&self, date: &str) -> Result<Arc<Session>> {
        // the lock has to be free again before the session is read
        let open = lock(&self.open).clone().filter(|s| s.date == date);
        open.map_or_else(|| self.session(date), Ok)
    }

    fn session(&self, date: &str) -> Result<Arc<Session>> {
        let dir = self.dir(date)?;
        space::check_mounted(&dir)?;
        let s = Arc::new(self.config().session(&dir)?);
        *lock(&self.open) = Some(s.clone());
        Ok(s)
    }

    /// A picture of a frame. `key` tells with which settings it was made (see `view`).
    pub fn picture(&self, date: &str, frame: &str, show: &str, key: &str, size: Size, contrast: bool) -> Result<Vec<u8>> {
        ensure!(is_known(date), "which day?");
        ensure!(key == "-" || key.bytes().all(|b| b.is_ascii_hexdigit()), "which settings?");
        if show == "live" {
            return self.live.picture(key);
        }
        match show {
            "cover" => return self.cover(date),
            "draft" => return self.drafts.picture(date, frame, key),
            "small" => return self.drafts.small(date, frame),
            _ => {}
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

    /// Everything that the window asks for by an address, besides its own files: the kind and the content.
    pub fn at(&self, path: &str, how: &str) -> Result<(&'static str, Vec<u8>)> {
        match path.trim_matches('/').split('/').collect::<Vec<_>>()[..] {
            ["logo"] => self.logo(how),
            [date, frame, show, key] => Ok(("image/jpeg", self.picture_at(&unescape(date), frame, show, key, how)?)),
            _ => bail!("which picture?"),
        }
    }

    /// The same from the words of an address: `thumb`, `full` and `contrast` may follow the question mark.
    fn picture_at(&self, date: &str, frame: &str, show: &str, key: &str, how: &str) -> Result<Vec<u8>> {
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
        let mut days: Vec<(String, String)> = self.config().made()?.into_iter().map(|s| (day_of(&s), s.date)).collect();
        days.sort();
        let days: Vec<String> = days.into_iter().rev().map(|d| d.1).collect();
        Ok(json!({ "days": days, "today": chrono::Local::now().format("%Y-%m-%d").to_string() }))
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
                    "in_video": video.frames.contains(&f.name), "exposures": 1 + f.more.len(),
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
        let file = Pipeline::video(s);
        let made = s.in_video.as_ref().filter(|_| file.is_file());
        let kept: HashSet<&String> = s.kept().map(|f| &f.name).collect();
        let used = s.looks.used();
        let differs = |p: Kind, t: Stage, was: &str| match (s.looks.number(p, &video.looks), s.looks.number(p, &used)) {
            (Some(a), Some(b)) => a != b,
            _ => s.wanted(t) != was,
        };
        let extras = Extras::load(&s.dir);
        let again: f64 = [Stage::Blink, Stage::Align, Stage::Calibrate].into_iter().map(|t| s.seconds_each(t) * kept.len() as f64).sum();
        let videos: u64 = names_in(&s.dir).iter().filter(|n| n.starts_with("SunLapse ")).filter_map(|n| all_of(&s.dir.join(n))).sum();
        let mut view = json!({
            "date": s.date, "dir": s.dir, "fps": s.video.fps, "frames": frames, "utc": s.knows_utc(),
            "flips": s.cuts.iter().filter(|c| c.flip == Some(true)).filter_map(|c| first_after(s, &c.after)).collect::<Vec<_>>(),
            "skipped": s.skipped, "subject": s.subject, "colored": s.colored, "balance": s.balance, "sky": s.prepared_sky(), "hdr": s.is_hdr(),
            "pictures": s.pictures.as_ref().map(|p| json!({
                "folder": s.stacks, "by": p.by, "can": p.can, "chosen": s.rules.sort, "minutes": s.rules.minutes, "numbered": s.is_numbered(), "whole": scan::is_whole(&s.frames),
            })),
            "videos": videos::videos_of(&s.stacks).map(|f| (videos::videos(&f).len(), videos::made(&s.stacks), f)).filter(|(n, made, _)| *n > 0 || made.is_some())
                .map(|(n, made, f)| json!({ "folder": f, "count": n, "ways": videos::ways(), "how": made.as_ref().map(|m| m.how), "scores": made.map(|m| m.scores) })),
            "size": { "now": now, "aligned": then, "stack": s.frames.first().map(|f| f.size) }, "realign_gain": s.realign_gain(),
            "field": { "turned": (scan::span(&s.frames) * 10.0).round() / 10.0, "back": s.turns(), "can": scan::is_whole(&s.frames), "found": scan::span(&s.frames) > 0.0, "lacks": s.lacks_field() },
            "small": part::is_small(&s.frames).then(|| json!({ "whole": s.rules.whole, "of": s.frames.first().map(|f| f.part.map_or(f.size, |p| p.of)) })),
            "colors": s.colors_apart().map(|a| json!({ "red": a[0], "blue": a[1], "joined": s.rules.join_colors })),
            "average": (s.subject == Subject::Planet).then(|| json!({ "minutes": s.averages().unwrap_or(0.0), "turning": s.turning.is_some() })),
            "sharpest": s.by_sharpness(), "tune_on": s.to_tune_on(),
            "keys": {
                "new": { "calibrated": s.wanted(Stage::Calibrate), "processed": s.wanted(Stage::Finish) },
                "video": made.map(|v| json!({ "calibrated": v.calibrate, "processed": v.finish })),
            },
            "also": also,
            "pixinsight": self.config().pixinsight_program().is_some(),
            "editor": self.config().editor().map(|e| e.name),
            "video": made.map(|v| json!({ "at": v.at, "size": size_of(&file), "seconds": v.frames.len() as f64 / v.fps.unwrap_or(s.video.fps), "fps": v.fps })),
            "next": {
                "stale": s.first_stale().map(|t| t.to_string()),
                "sharpening": made.is_some() && differs(Kind::Sharpening, Stage::Calibrate, &video.calibrate),
                "color": made.is_some() && differs(Kind::Color, Stage::Finish, &video.finish),
                "field": s.done(Stage::Align).is_some() && (scan::span(&s.frames) > 0.0 || s.colors_apart().is_some() || s.subject == Subject::Planet) && !s.is_current_for(Stage::Align),
                "left_out": video.frames.iter().filter(|f| !kept.contains(f)).count(),
                "taken_back": if made.is_some() { kept.iter().filter(|f| !video.frames.contains(**f)).count() } else { 0 },
                "seconds": work::ahead(s, &extras).iter().map(|p| p.seconds).sum::<f64>(),
            },
            "disk": { "stages": disk, "again": again, "videos": videos },
            "looks": {
                "sharpening": self.look(s, Kind::Sharpening, made.map(|v| &v.looks)), "color": self.look(s, Kind::Color, made.map(|v| &v.looks)),
                "earlier": s.earlier.iter().enumerate().map(|(i, e)| {
                    let (sharpening, color) = s.numbers(&e.looks);
                    json!({ "number": i + 1, "at": e.at, "name": e.name, "sharpening": sharpening, "color": color })
                }).collect::<Vec<_>>(),
            },
            "start": s.start().ok().map(|x| json!({ "id": x.id, "name": start::name_of(&x.id), "base": x.base, "dials": x.dials, "can": s.sliders(&x.base) })),
            "plan": work::plan(s, &extras, made.is_none()),
            "extras": extras_json(s, &extras),
            "overlay": overlay::about(s, self.drafts.canvas(s)),
        });
        view.as_object_mut().into_iter().for_each(|v| v.extend(days::about(s).as_object().cloned().unwrap_or_default()));
        // how the days of the list are called is not what is asked for here
        if let Some(m) = videos::made(&s.stacks).filter(|m| m.rough_first) {
            for (f, v) in s.frames.iter().zip(view["frames"].as_array_mut().into_iter().flatten()) {
                v["rough"] = json!(m.lacks(&f.name));
                v["given"] = json!(m.given.contains(&f.name));
            }
            let c = videos::changes(&s.stacks);
            let more = json!({ "new": true, "came": c.new, "gone": c.gone.len(), "alone": c.alone, "rough": videos::to_stack(s).0.len(), "best": videos::best(&m.scores), "trials": m.trials, "seconds_each": m.seconds_each(), "scores": (!m.scores.is_empty()).then_some(&m.scores) });
            view["videos"].as_object_mut().into_iter().for_each(|v| v.extend(more.as_object().cloned().unwrap_or_default()));
        }
        Ok(view)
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
            Settings::Color(x) => json!(x),
        };
        match read(now) {
            Ok(r) => (v["settings"], v["left_out"]) = (plain(&r.settings), json!(r.left_out)),
            // the window shows the usual ones, and why
            Err(e) => {
                let (sharpening, color) = looks::usual(s);
                v["settings"] = if k == Kind::Sharpening { json!(sharpening) } else { json!(color) };
                v["error"] = json!(format!("{e:#}"));
            }
        }
        // to draw the curves of the video behind the ones in use
        v["of_video"] = json!(was.filter(|n| now != Some(*n)).and_then(|n| read(Some(n)).ok()).map(|r| plain(&r.settings)));
        let text = s.look_file(k).filter(|f| f.0.extension().is_some_and(|e| e == "xpsm")).and_then(|f| std::fs::read_to_string(f.0).ok());
        let icons = text.and_then(|t| sunlapse_develop::icons(&t).ok()).unwrap_or_default();
        v["icon"] = json!(s.looks.color_icon.clone().or_else(|| icons.first().cloned()));
        v["icons"] = json!(icons);
        if let Some((_, f)) = s.process().filter(|_| k == Kind::Color) {
            v["process"] = json!({ "icons": std::fs::read_to_string(f).ok().and_then(|t| sunlapse_develop::icons(&t).ok()) });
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

    /// Starts a run in the background; `work` tells how it goes.
    fn run(&self, date: &str, from: Option<&str>, only_open: bool, folder: Option<PathBuf>) -> Result<Value> {
        let from = from.map(stage).transpose()?;
        let (dir, config, day) = (self.dir(date)?, self.config(), date.to_string());
        let start = Work { opening: only_open, date: date.into(), ..Work::default() };
        self.start(start, move |work, stop| {
            let events = events(work);
            let p = Pipeline { config: &config, events: &events, stop };
            let s = match &folder {
                Some(f) => p.open_folder(&day, &dir, f)?,
                None => p.open(&day, &dir, None, None)?,
            };
            if only_open {
                return Ok(());
            }
            run(&p, s, from, work)
        })
    }

    fn folder(&self, folder: PathBuf) -> Result<Value> {
        let name = self.config().name_for(&folder)?;
        let known = Session::exists(&self.dir(&name)?);
        if !known {
            self.run(&name, None, true, Some(folder))?;
        }
        Ok(json!({ "date": name, "session": known }))
    }

    /// Makes a day from the videos of a folder, with a rough picture of each. If there is one already, and `known` ones are good enough, it is that.
    fn videos(&self, folder: &Path, known: bool) -> Result<Value> {
        let (config, folder) = (self.config(), folder.to_path_buf());
        if let Some((stacks, _)) = videos::last_made(&config, &folder).filter(|_| known) {
            if !videos::changes(&stacks).any() {
                return self.folder(stacks);
            }
        }
        ensure!(videos::videos(&folder).len() > 1, "a timelapse needs at least two videos, and {} has only one", folder.display());
        let name = folder::name_of(&folder);
        let start = Work { opening: true, doing: Some("Looking at the videos".into()), date: name.clone(), ..Work::default() };
        self.start(start, move |work, stop| {
            lock(work).since = Some(Instant::now());
            let stacks = videos::open(&config, &folder, stop, &|_, part| lock(work).part = part)?;
            let day = config.name_for(&stacks)?;
            {
                let mut w = lock(work);
                (w.date, w.doing, w.part) = (day.clone(), None, 0.0);
            }
            let (events, dir) = (events(work), config.session_dir(&day)?);
            let p = Pipeline { config: &config, events: &events, stop };
            let mut s = p.open_folder(&day, &dir, &stacks)?;
            // pictures whose video is gone
            if s.frames.iter().any(|f| !f.source.is_file()) {
                p.rescan(&mut s)?;
            }
            Ok(())
        })?;
        Ok(json!({ "date": name, "session": false }))
    }

    /// Reads the pictures of a folder again in another order: which way up they go depends on it.
    fn order(&self, date: &str, by: Option<Sort>, minutes: Option<f64>, subject: Option<Subject>) -> Result<Value> {
        let (mut s, config) = ((*self.session(date)?).clone(), self.config());
        let can = s.pictures.as_ref().context("the frames of this day have their times")?.can.clone();
        ensure!(by.is_none_or(|b| can.contains(&b)), "not all of the pictures have that");
        (s.rules.sort, s.rules.minutes) = (by, minutes);
        s.rules.subject = subject.or(s.rules.subject);
        let start = Work { opening: true, date: date.into(), ..Work::default() };
        self.start(start, move |work, stop| Pipeline { config: &config, events: &events(work), stop }.rescan(&mut s))
    }

    /// Does something long in the background. There is one at a time.
    fn start(&self, how: Work, todo: impl FnOnce(&Mutex<Work>, &AtomicBool) -> Result<()> + Send + 'static) -> Result<Value> {
        let job = {
            let mut last = lock(&self.job);
            let runs = {
                let w = lock(&last.work);
                ensure!(!w.running || w.yields, "a video is already being made");
                w.runs + w.running as u32
            };
            last.stop.store(true, Ordering::Relaxed);
            *last = Arc::new(Job { work: Mutex::new(Work { running: true, runs, ..how }), stop: AtomicBool::new(false) });
            last.clone()
        };
        std::thread::spawn(move || {
            let r = guarded(|| todo(&job.work, &job.stop));
            let mut w = lock(&job.work);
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

fn trying(what: &str, date: &str) -> Work {
    Work { trying: true, yields: true, doing: Some(what.into()), date: date.into(), ..Work::default() }
}

/// A way of stacking, in whole percent.
fn how_of(v: &Value) -> Result<Option<How>> {
    let how: Option<How> = serde_json::from_value(v.clone())?;
    let how = how.map(|h| How { keep: (h.keep * 100.0).round() / 100.0, ..h });
    ensure!(how.is_none_or(|h| (0.01..=1.0).contains(&h.keep)), "keep 1 to 100 percent of the frames");
    Ok(how)
}

fn extras_json(s: &Session, e: &Extras) -> Value {
    let ([one, all], place) = (e.seconds(s), |m: &Option<Made>| m.as_ref().map(|m| s.dir.join(&m.file)).filter(|p| p.exists()));
    let copies: Vec<Value> = e
        .copies
        .iter()
        .enumerate()
        .map(|(n, c)| {
            let file = place(&c.made);
            json!({ "how": c.how, "seconds": one, "current": e.copy_is_current(s, n), "size": file.as_deref().and_then(all_of), "pixels": file.as_deref().and_then(export::gif_size), "file": file })
        })
        .collect();
    let count = s.kept().count();
    let files = e.files.as_ref().map(|f| {
        let (current, folder) = (e.files_are_current(s), place(&f.made));
        // before they are there, as many as they would have without being compressed
        let there = folder.as_ref().filter(|_| current).map(|d| names_in(d).iter().filter_map(|n| size_of(&d.join(n))).sum::<u64>());
        json!({ "how": f.how, "seconds": all, "current": current, "folder": folder, "count": count, "bytes": there.unwrap_or(f.how.bytes(s) * count as u64) })
    });
    json!({ "copies": copies, "files": files })
}

/// The first frame after a cut: the one that was compared is a sharp one a little later.
fn first_after<'a>(s: &'a Session, compared: &str) -> Option<&'a String> {
    let segment = s.frames.iter().find(|f| f.clock == compared)?.segment;
    s.frames.iter().find(|f| f.segment == segment).map(|f| &f.clock)
}

fn run(p: &Pipeline, mut s: Session, from: Option<Stage>, work: &Mutex<Work>) -> Result<()> {
    if let Some(from) = from {
        Stage::ALL.into_iter().filter(|x| *x >= from).for_each(|x| s.forget(x));
        s.save_work()?;
    }
    {
        let (mut w, u) = (lock(work), s.looks.used());
        w.plan = work::ahead(&s, &Extras::load(&s.dir));
        w.looks = (s.looks.number(Kind::Sharpening, &u), s.looks.number(Kind::Color, &u));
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
    use sunlapse_core::session::Quality;

    const FIRST: &str = "stack_burst_100000_b0";

    fn review(name: &str) -> (Review, PathBuf) {
        let root = std::env::temp_dir().join(format!("sunlapse-review-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let frame = |i: usize| Frame {
            name: format!("stack_burst_10000{i}_b{i}"),
            clock: format!("10000{i}"),
            source: root.join("none.fits"),
            more: vec![],
            obs: String::new(),
            time: i as f64,
            size: crop::Size { w: 100, h: 80 },
            quality: Quality::default(),
            disc: None,
            segment: 0,
            rotate: false,
            roll: 0.0,
            apart: None,
            way: None,
            part: None,
            verdict: if i == 1 { Verdict::auto("dark: level 10 %".into()) } else { Verdict::keep() },
        };
        let scan = Scan { frames: (0..4).map(frame).collect(), ..Scan::default() };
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
        assert_eq!(
            v["stacks"]["found"],
            json!([{ "path": root.join("drive").join("skyctl"), "there": true, "added": false, "days": 1, "last": "2026-12-22" }])
        );
        let more = root.join("copy/stacks/2026-12-20/Sun");
        std::fs::create_dir_all(&more).unwrap();
        std::fs::write(more.join("stack_burst_1_b1.fits"), "").unwrap();
        let v = set("archives", json!(root.join("copy"))).unwrap();
        assert_eq!((v["stacks"]["found"][1]["added"].clone(), v["stacks"]["found"][1]["last"].clone()), (json!(true), json!("2026-12-20")));
        assert!(set("archives", json!(root.join("drive"))).is_err(), "it is looked at already");
        assert_eq!(set("archives", json!(root.join("copy"))).unwrap()["stacks"]["archives"], json!([]));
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
        lock(&r.job().work).running = true;
        assert!(set("source", Value::Null).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn the_window_is_found_again_as_it_was() {
        let (r, root) = review("state");
        let remember = |v: Value| r.call("remember", &json!({ "changes": v })).unwrap();
        assert_eq!(remember(json!({ "tab": "color", "export": { "width": 1080 } })), json!({ "tab": "color", "export": { "width": 1080 } }));
        assert_eq!(remember(json!({ "tab": "frames", "export": null })), json!({ "tab": "frames" }));
        assert_eq!(r.call("remember", &json!({})).unwrap(), json!({ "tab": "frames" }));
        // a damaged file is the same as none
        std::fs::write(root.join("state.json"), "{").unwrap();
        assert_eq!(r.call("remember", &json!({})).unwrap(), json!({}));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn an_export_needs_a_video_and_a_place() {
        let (r, root) = review("export");
        let export = |to: PathBuf| r.call("export", &json!({ "date": "2026-12-22", "how": Export::default(), "to": to })).map_err(|e| e.to_string());
        assert_eq!(export(root.join("a.mp4")).unwrap_err(), "there is no video yet");
        assert_eq!(export("a.mp4".into()).unwrap_err(), "there is no such folder to export to");
        assert_eq!(export(root.join("nowhere/a.mp4")).unwrap_err(), "there is no such folder to export to");
        assert!(r.exported().is_err() && r.logo("/etc/hosts").is_err() && r.logo("%2Fnowhere%2Fa.png").is_err());
        std::fs::write(root.join("a b.png"), "x").unwrap();
        assert_eq!(r.at("/logo", &format!("{}/a%20b.png", root.display())).unwrap(), ("image/png", b"x".to_vec()));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn exported_pictures_need_a_place_and_all_of_them_a_video() {
        let (r, root) = review("pictures");
        let day = "2026-12-22";
        let ask = |how: Value, still: Value, to: PathBuf| {
            r.call("pictures", &json!({ "date": day, "how": how, "still": still, "to": to })).map_err(|e| e.to_string())?;
            while r.is_working() {
                std::thread::sleep(std::time::Duration::from_millis(5))
            }
            lock(&r.job().work).error.clone().map_or(Ok(()), Err)
        };
        assert!(ask(json!({}), Value::Null, root.clone()).unwrap_err().contains("no video yet"));
        assert!(ask(json!({}), Value::Null, root.join("nowhere")).unwrap_err().contains("no such folder"));
        assert!(ask(json!({ "stage": "raw" }), Value::Null, root.clone()).is_err());
        let s = Session::update(&root.join("261222"), |s| {
            std::fs::create_dir_all(s.dir.join("aligned"))?;
            let frames: Vec<String> = s.kept().map(|f| f.name.clone()).collect();
            let d: Vec<f32> = (0..100 * 80).map(|i| i as f32 / 8000.0).collect();
            for f in &frames {
                sunlapse_stacks::fits::write(&s.path(Stage::Align, f), 100, 80, &d, true, &[])?;
            }
            s.set_done(Stage::Align, frames.into_iter().collect());
            s.in_video = Some(sunlapse_core::session::InVideo {
                calibrate: s.wanted(Stage::Calibrate),
                frames: s.kept().map(|f| f.name.clone()).collect(),
                ..Default::default()
            });
            Ok(())
        });
        s.unwrap();
        let out = root.with_extension("out");
        std::fs::create_dir_all(&out).unwrap();
        let how = json!({ "stage": "aligned" });
        let first = json!("stack_burst_100000_b0");
        // one that was left out has no aligned file, and its stack is gone
        assert!(ask(how.clone(), json!("stack_burst_100001_b1"), out.join("a.fits")).unwrap_err().contains("stack of this frame is not there"));
        assert!(ask(how.clone(), Value::Null, root.clone()).unwrap_err().contains("is for the stacks"));
        // each export of the folder is another one, and a name without an end gets one
        for name in ["SunLapse 2026-12-22 aligned", "SunLapse 2026-12-22 aligned 2"] {
            ask(how.clone(), Value::Null, out.clone()).unwrap();
            assert_eq!(r.exported().unwrap(), out.join(name));
            assert_eq!(std::fs::read_dir(out.join(name)).unwrap().count(), 3);
            assert!(r.exported_for_editor().is_err());
        }
        ask(how.clone(), first.clone(), out.join("a.b")).unwrap();
        assert_eq!(r.exported().unwrap(), out.join("a.b.fits"));
        assert!(ask(how, first, out.join("a.b")).unwrap_err().contains("is there already"));
        assert_eq!(r.still_name(day, &Pictures::default(), "stack_burst_100000_b0").unwrap().1, "SunLapse 2026-12-22 100000 sharpened.fits");
        std::fs::remove_dir_all(out).unwrap();
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_folder_of_pictures_is_a_day_of_its_own() {
        let (r, root) = review("folder");
        let pictures = root.join("elsewhere/2026-12-20/AS_P25");
        std::fs::create_dir_all(&pictures).unwrap();
        let open = |p: &Path| r.call("folder", &json!({ "folder": p }));
        let wait = || {
            while r.is_working() {
                std::thread::sleep(std::time::Duration::from_millis(5))
            }
        };
        assert!(open(&pictures).unwrap_err().to_string().contains("no FITS, TIFF or PNG"));
        assert!(open(&root.join("261222")).unwrap_err().to_string().contains("made by SunLapse"));
        // a disc with some structure, large enough to be judged
        for (i, clock) in ["14_55_18", "14_56_03", "14_57_10"].iter().enumerate() {
            let sun = |k: u32| {
                let (x, y) = ((k % 400) as f64 - 200.0 - i as f64, (k / 400) as f64 - 190.0);
                if x.hypot(y) < 150.0 {
                    30000.0 + 4000.0 * (x / 7.0).sin() * (y / 9.0).cos()
                } else {
                    300.0
                }
            };
            let v: Vec<u16> = (0..400 * 380).map(|k| sun(k) as u16).collect();
            image::ImageBuffer::<image::Luma<u16>, _>::from_raw(400, 380, v).unwrap().save(pictures.join(format!("{clock}_ap9.png"))).unwrap();
        }
        assert_eq!(open(&pictures).unwrap(), json!({ "date": "2026-12-20 AS_P25", "session": false }));
        wait();
        assert_eq!(lock(&r.job().work).error, None);
        let v = r.call("session", &json!({ "date": "2026-12-20 AS_P25" })).unwrap();
        assert_eq!((&v["frames"][1]["clock"], &v["pictures"]["by"], &v["pictures"]["numbered"]), (&json!("145603"), &json!("clock"), &json!(false)));
        assert!(r.at("/2026-12-20%20AS_P25/14_55_18_ap9/stack/-", "thumb").is_ok());
        assert_eq!(open(&pictures).unwrap()["session"], json!(true));
        // the drives that are connected may have days of their own
        let days = r.call("days", &json!({})).unwrap();
        let days: Vec<&Value> = days.as_array().unwrap().iter().filter(|d| d["session"] == true).collect();
        assert_eq!((&days[0]["date"], &days[1]["date"], &days[1]["day"]), (&json!("2026-12-22"), &json!("2026-12-20 AS_P25"), &json!("2026-12-20")));
        let order = |date: &str, a: Value| r.call("order", &json!({ "date": date, "by": a["by"], "minutes": a["minutes"] }));
        assert!(order("2026-12-20 AS_P25", json!({ "by": "header" })).is_err() && order("2026-12-22", json!({ "by": "name" })).is_err());
        assert!(order("2026-12-20 AS_P25", json!({ "by": "name", "minutes": -1 })).is_err());
        order("2026-12-20 AS_P25", json!({ "by": "name", "minutes": 2 })).unwrap();
        wait();
        let v = r.call("session", &json!({ "date": "2026-12-20 AS_P25" })).unwrap();
        assert_eq!((&v["frames"][1]["clock"], &v["pictures"]["minutes"], &v["pictures"]["chosen"]), (&json!("2"), &json!(2.0), &json!("name")));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn versions_have_names() {
        assert_eq!((version_name("1.0.0-beta.1"), version_name("1.2.3"), version_name("1.1.0")), ("1.0 beta 1".into(), "1.2.3".into(), "1.1".into()));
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
            ("live", json!({ "date": "2026-12-22", "frame": "../x", "sharpening": {}, "color": {} })),
            ("live", json!({ "date": "2026-12-22", "frame": FIRST, "sharpening": { "iterations": 1e6 }, "color": {} })),
            ("use", json!({ "date": "2026-12-22", "sharpening": 7 })),
            ("adjust", json!({ "date": "2026-12-22", "sharpening": { "sigma": -1 } })),
            ("icon", json!({ "date": "2026-12-22", "icon": "x" })),
            ("process", json!({ "date": "2026-12-22", "alone": true })),
            ("process", json!({ "date": "2026-12-22", "alone": true, "file": "/etc/hosts" })),
            ("try", json!({ "date": "2026-12-22", "frame": FIRST })),
            ("adjust", json!({ "date": "2026-12-22", "color": { "pixinsight": { "file": "../x.xpsm", "icon": "a", "alone": true } } })),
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
        lock(&r.job().work).running = true;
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
            let a = json!({ "date": "2026-12-22", "frame": FIRST, "sharpening": sharpening, "color": Color::default(), "show": show });
            let v = r.call("live", &a).unwrap();
            (r.picture("2026-12-22", FIRST, "live", &v["id"].to_string(), Size::Preview, false).unwrap(), v)
        };
        let (one, v) = live(json!(Sharpening::default()), "processed");
        assert_eq!(
            (v["small"].clone(), v["before_tone"]["wide"].as_array().unwrap().len()),
            (json!(false), v["before_color"]["even"].as_array().unwrap().len())
        );
        let i = image::load_from_memory(&one).unwrap();
        assert_eq!((i.width(), i.height()), (100, 80));
        let (two, _) = live(json!({ "iterations": 5 }), "processed");
        assert!(one != two && one != live(json!(Sharpening::default()), "calibrated").0);
        // only what is on the screen: it starts with a block of the JPEG, and the answer tells where it lies
        let a = json!({ "date": "2026-12-22", "frame": FIRST, "sharpening": {}, "color": Color::default(), "show": "processed", "full": true, "area": [0.4, 0.25, 0.8, 0.5] });
        let v = r.call("live", &a).unwrap();
        assert_eq!(v["area"], json!([0.32, 0.2, 0.8, 0.5]));
        let i = r.picture("2026-12-22", FIRST, "live", &v["id"].to_string(), Size::Preview, false).unwrap();
        let i = image::load_from_memory(&i).unwrap();
        assert_eq!((i.width(), i.height()), (48, 24));
        // saved: it is the session's version 1, and nothing was made
        let v = r.call("adjust", &json!({ "date": "2026-12-22", "sharpening": { "iterations": 5 }, "color": Color::default() })).unwrap();
        assert_eq!((&v["looks"]["sharpening"]["now"], &v["looks"]["sharpening"]["settings"]["iterations"]), (&json!(1), &json!(5)));
        assert_eq!((&v["looks"]["color"]["now"], &v["next"]["stale"], &v["video"]), (&json!(1), &json!("blink"), &Value::Null));
        assert_eq!(r.settings_file("2026-12-22", "sharpening").unwrap(), root.join("261222/looks/sharpening-1.json"));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_trial_stack_is_a_picture_of_its_own() {
        let (r, root) = review("trial");
        // a planet in a rough picture, and two stacks of the same video that show other things and lie a little beside it
        let planet = |x0: f32, belt: f32| -> Vec<f32> {
            let at = |i: usize| ((i % 100) as f32 - x0, (i / 100) as f32 - 40.0);
            (0..100 * 80).map(at).map(|(x, y)| if x.hypot(y) < 25.0 { 0.6 + belt * (y / 3.0).sin() } else { 0.01 }).collect()
        };
        let write = |p: &Path, d: &[f32]| sunlapse_stacks::fits::write(p, 100, 80, d, true, &[]).unwrap();
        write(&root.join("none.fits"), &planet(50.0, 0.0));
        let mut s = Session::load(&root.join("261222")).unwrap();
        s.subject = Subject::Planet;
        s.frames.iter_mut().for_each(|f| f.disc = Some(sunlapse_core::session::Disc { x: 50.0, y: 40.0, r: 25.0, fitted: true }));
        s.save().unwrap();
        let ways = [How { keep: 0.2, patches: true }, How { keep: 0.8, patches: true }];
        for (how, belt) in ways.into_iter().zip([0.1, 0.3]) {
            let d = root.join(".ways").join(videos::name_of(how));
            std::fs::create_dir_all(&d).unwrap();
            write(&d.join(format!("{FIRST}.fits")), &planet(53.0, belt));
        }
        let trials = ways.map(|how| json!({ "frame": FIRST, "how": how, "beside": [3.0, 0.0] }));
        std::fs::write(root.join("sunlapse.json"), json!({ "videos": root, "how": ways[0], "rough_first": true, "trials": trials }).to_string())
            .unwrap();
        let live = |how: Option<How>| {
            let a = json!({ "date": "2026-12-22", "frame": FIRST, "sharpening": Sharpening::none(), "color": Color::natural(), "show": "processed", "full": true, "how": how });
            let v = r.call("live", &a).unwrap();
            let p = r.picture("2026-12-22", FIRST, "live", &v["id"].to_string(), Size::Preview, false).unwrap();
            (image::load_from_memory(&p).unwrap().to_luma8(), v["rough"].clone())
        };
        // how much the belts of the planet differ
        let belts = |i: &image::GrayImage| {
            let x = i.width() / 2;
            let c: Vec<u8> = (i.height() / 2 - 12..i.height() / 2 + 12).map(|y| i.get_pixel(x, y).0[0]).collect();
            c.iter().max().unwrap() - c.iter().min().unwrap()
        };
        // the way that is chosen has a stack, so this is what one sees; the frame beside it has none
        let [now, few, many] = [None, Some(ways[0]), Some(ways[1])].map(live);
        assert_eq!((now.1, &now.0), (json!(false), &few.0));
        assert!(belts(&few.0) > 20 && belts(&many.0) > belts(&few.0) + 20, "{} {}", belts(&few.0), belts(&many.0));
        r.call("stacking", &json!({ "date": "2026-12-22", "how": { "keep": 0.4, "patches": true } })).unwrap();
        let rough = live(None);
        assert!(rough.1 == json!(true) && belts(&rough.0) < 5, "{}", belts(&rough.0));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_day_is_removed_with_what_sunlapse_made_and_nothing_else() {
        let (r, root) = review("remains");
        // here the pictures of the day are in the folder beside it
        let v = r.call("remains", &json!({ "date": "2026-12-22" })).unwrap();
        assert_eq!((&v["stacks"], &v["left"], &v["folder"]), (&json!(false), &json!(root), &json!(root.join("261222"))));
        let bytes = v["bytes"].as_u64().unwrap();
        assert!(bytes > 0);
        // the stacks that were made from videos go, too; the videos stay
        let (stacks, films) = (root.join("stacks/Mars"), root.join("films"));
        std::fs::create_dir_all(&stacks).unwrap();
        let of = |videos: &Path| {
            std::fs::write(stacks.join("sunlapse.json"), json!({ "videos": videos, "how": { "keep": 0.2, "patches": true } }).to_string())
        };
        of(&films).unwrap();
        let mut s = Session::load(&root.join("261222")).unwrap();
        s.stacks = stacks.clone();
        s.save().unwrap();
        *lock(&r.open) = None;
        let v = r.call("remains", &json!({ "date": "2026-12-22" })).unwrap();
        assert_eq!((&v["stacks"], &v["left"]), (&json!(true), &json!(films)));
        assert!(v["bytes"].as_u64().unwrap() > bytes);
        // never a folder with somebody's own pictures or videos
        of(&stacks).unwrap();
        assert_eq!(r.call("remains", &json!({ "date": "2026-12-22" })).unwrap()["stacks"], json!(false));
        s.stacks = root.join("261222/mine");
        s.save().unwrap();
        assert!(r.call("remove", &json!({ "date": "2026-12-22" })).is_err() && r.call("remove", &json!({ "date": "../x" })).is_err());
        assert!(root.join("261222").is_dir() && stacks.is_dir());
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
    fn a_process_icon_of_pixinsight_is_part_of_the_color() {
        let (r, root) = review("process");
        let d: Vec<f32> = (0..100 * 80).map(|i| if (i % 100) > 40 { 0.6 } else { 0.01 }).collect();
        sunlapse_stacks::fits::write(&root.join("none.fits"), 100, 80, &d, true, &[]).unwrap();
        std::fs::write(root.join("pi"), "").unwrap();
        for (key, value) in [("sessions", json!(root)), ("allow_internal_disk", json!(true)), ("pixinsight", json!(root.join("pi")))] {
            r.call("set", &json!({ "key": key, "value": value })).unwrap();
        }
        r.call("adjust", &json!({ "date": "2026-12-22", "sharpening": Sharpening::default(), "color": Color::default() })).unwrap();
        let f = root.join("mine.xpsm");
        std::fs::write(&f, "<xpsm><instance class='PixelMath' id='i'/><icon id='P1' instance='i'/><icon id='P2' instance='i'/></xpsm>").unwrap();
        let v = r.call("process", &json!({ "date": "2026-12-22", "file": f, "alone": true })).unwrap();
        let color = &v["looks"]["color"];
        assert_eq!((&color["process"]["icons"], &color["settings"]["pixinsight"]["icon"]), (&json!(["P1", "P2"]), &json!("P1")));
        assert_eq!((&color["settings"]["pixinsight"]["from"], &v["pixinsight"]), (&json!("mine.xpsm"), &json!(true)));
        let mut other = color["settings"].clone();
        (other["pixinsight"]["icon"], other["pixinsight"]["alone"]) = (json!("P2"), json!(false));
        let v = r.call("adjust", &json!({ "date": "2026-12-22", "color": other })).unwrap();
        let p = v["looks"]["color"]["settings"]["pixinsight"].clone();
        assert_eq!((&p["icon"], &p["alone"]), (&json!("P2"), &json!(false)));
        // what is opened in PixInsight: grey for an icon that colors by itself, our color for one that comes after it
        for (alone, planes) in [(true, 1), (false, 3)] {
            let (_, file) = r.for_pixinsight("2026-12-22", FIRST, alone).unwrap();
            assert_eq!(file.metadata().unwrap().len() / (100 * 80 * 2), planes, "{}", file.display());
        }
        // a frame that was tried is found under the settings it was tried with
        let s = r.session("2026-12-22").unwrap();
        image::RgbImage::from_pixel(1300, 90, image::Rgb([200, 90, 10])).save(root.join("made.jpg")).unwrap();
        let key = s.wanted(Stage::Finish);
        picture::keep(&s, FIRST, &key, &root.join("made.jpg")).unwrap();
        let v = r.call("session", &json!({ "date": "2026-12-22" })).unwrap();
        assert_eq!(v["also"][&key], json!([0]));
        let wide = |size| image::load_from_memory(&r.picture("2026-12-22", FIRST, "processed", &key, size, false).unwrap()).unwrap().width();
        assert_eq!((wide(Size::Preview), wide(Size::Full), wide(Size::Thumb)), (1100, 1300, 112));
        std::fs::remove_dir_all(root).unwrap();
    }
}
