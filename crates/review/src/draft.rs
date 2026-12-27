//! A small picture of every frame of a day, aligned and with any adjustments, made in memory in some seconds: to see the whole day before the
//! work begins (ADR 0026).

use crate::live::Input;
use crate::picture::encode;
use anyhow::{Context, Result};
use image::RgbImage;
use rayon::prelude::*;
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant, UNIX_EPOCH};
use sunlapse_core::canvas::{shrink, Canvas};
use sunlapse_core::fits;
use sunlapse_core::session::{fingerprint, Frame, Session, Stage};
use sunlapse_core::subject::{self, Subject};
use sunlapse_develop::{scaled, Color, Round, Sharpening};
use sunlapse_tools::frame::{is_of_day, mean, neighbors};

/// About how wide the pictures are.
const WIDTH: f64 = 640.0;
/// So many sets of pictures stay, the one asked for last first.
const SETS: usize = 4;
const QUALITY: u8 = 82;

/// A frame's stack, made small and kept with 16 bits: the square root, because the faint light outside the disc needs the finest steps.
struct Small {
    w: usize,
    h: usize,
    top: f32,
    d: Vec<u16>,
    /// It is from an aligned file: the stack is gone.
    laid: bool,
}

/// Noise around a black sky goes a little below zero.
const BELOW: f32 = 0.02;

impl Small {
    fn new((w, h, d): (usize, usize, Vec<f32>), laid: bool) -> Small {
        let top = d.iter().copied().fold(0f32, f32::max) + BELOW;
        Small { w, h, top, d: d.iter().map(|v| (((v + BELOW) / top).clamp(0.0, 1.0).sqrt() * 65535.0).round() as u16).collect(), laid }
    }

    fn pixels(&self) -> Vec<f32> {
        self.d.iter().map(|v| (*v as f32 / 65535.0).powi(2) * self.top - BELOW).collect()
    }
}

/// How far the pictures of a set are made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Far {
    Aligned,
    Sharpened,
    Finished,
}

impl Far {
    pub fn parse(show: Option<&str>) -> Result<Far> {
        Ok(match show {
            Some("aligned") => Far::Aligned,
            Some("calibrated") => Far::Sharpened,
            None | Some("processed") => Far::Finished,
            Some(x) => anyhow::bail!("there is no draft of \"{x}\""),
        })
    }
}

/// What to make of the frames.
#[derive(Clone)]
pub struct Wanted {
    pub sharpening: Sharpening,
    pub color: Color,
    pub far: Far,
}

struct Set {
    /// From the settings alone.
    key: String,
    how: Arc<Wanted>,
    made: Vec<Option<Arc<Vec<u8>>>>,
}

/// A frame as it is read, or why that is not possible.
type Read = Option<Result<Arc<Small>, String>>;

struct Day {
    date: String,
    session: Arc<Session>,
    canvas: Option<Canvas>,
    /// What the canvas was made from: it changes with a new alignment, but not with every frame that is left out.
    canvas_of: String,
    /// The pictures have 1/k of the size.
    k: usize,
    /// What each frame's picture is made from.
    keys: Vec<String>,
    small: Vec<Read>,
    sets: VecDeque<Set>,
    /// Counts what was exchanged in the sets, so that the window does not go on showing the old one.
    edition: usize,
    /// Counts every change of what the pictures are made from.
    state: usize,
    /// The set that is being made, and from which state.
    working: Option<(String, usize)>,
}

#[derive(Default)]
pub struct Drafts {
    day: Mutex<Option<Day>>,
    /// Which work is the last that was asked for. The others end.
    turn: AtomicUsize,
    pool: OnceLock<Option<rayon::ThreadPool>>,
    looks: Mutex<Looks>,
}

/// Single frames that someone is looking at: they come first.
#[derive(Default)]
struct Looks {
    now: usize,
    last: Option<Instant>,
    /// When an adjustment moved the last time.
    tried: Option<Instant>,
}

/// So long after the last look the draft goes on, and it never waits longer than the second time for its next frame.
const PAUSE: Duration = Duration::from_millis(300);
const LONGEST: Duration = Duration::from_millis(1500);
/// While an adjustment moves it always waits, and so long after that: when the hand lets go, another draft is wanted anyway.
const HELD: Duration = Duration::from_millis(700);

/// While it is there, the draft waits.
pub struct Look<'a>(&'a Drafts);

impl Drop for Look<'_> {
    fn drop(&mut self) {
        let mut l = crate::lock(&self.0.looks);
        l.now -= 1;
        l.last = Some(Instant::now());
    }
}

fn stamp(p: &Path) -> String {
    let m = p.metadata().ok();
    let at = m.as_ref().and_then(|m| m.modified().ok()?.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos());
    format!("{} {at} {}", p.display(), m.map_or(0, |m| m.len()))
}

fn key_of(s: &Session, f: &Frame) -> String {
    let more: Vec<String> = f.more.iter().map(|e| stamp(&e.source)).collect();
    // where it lies and its colors do not matter for the small stack, but for all that is made of it
    let place = format!("{:?} {} {:.4} {:?} {:.6e}", f.disc, f.rotate, if s.turns() { f.roll } else { 0.0 }, s.apart(f), s.light.gain(&f.quality));
    fingerprint([stamp(&f.source).as_bytes(), more.join(" ").as_bytes(), place.as_bytes()])
}

/// What a frame's aligned picture is made from, with its neighbors.
pub fn made_from(s: &Session, f: &Frame) -> String {
    if !is_of_day(s, f) {
        return format!("alone {}", key_of(s, f));
    }
    let of = s.frames.iter().position(|x| x.name == f.name).unwrap_or(0);
    let all: Vec<String> = neighbors(s, of).into_iter().map(|(j, k)| format!("{} {k}", key_of(s, &s.frames[j]))).collect();
    format!("{} {}", all.join(" "), stamp(&s.path(Stage::Align, &f.name)))
}

fn canvas_of(s: &Session) -> String {
    let aligned = s.done(Stage::Align).filter(|_| s.is_current_for(Stage::Align)).map(|d| d.key.clone());
    format!("{} {}", aligned.unwrap_or_default(), s.turns())
}

/// Every 8th frame first, then those in the middle between them, and so on; the kept ones before the others, the ones near `at` first.
fn order(s: &Session, at: usize) -> Vec<usize> {
    let turn = |i: usize| [8, 4, 2, 1].iter().position(|n| i.is_multiple_of(*n)).unwrap_or(3);
    let mut all: Vec<usize> = (0..s.frames.len()).collect();
    all.sort_by_key(|i| (!s.frames[*i].verdict.keep, turn(*i), i.abs_diff(at)));
    all
}

fn read(s: &Session, f: &Frame, canvas: Option<&Canvas>, k: usize) -> Result<Small> {
    if f.source.is_file() {
        let (w, h, d) = fits::read_frame(f, s.light.gain(&f.quality))?;
        return Ok(Small::new(shrink((w, h, &d), k), false));
    }
    let file = s.path(Stage::Align, &f.name);
    let fits_in = canvas.filter(|_| s.is_current_for(Stage::Align) && file.is_file()).context("its stack is not there")?;
    let (w, h, d) = fits::read(&file)?;
    anyhow::ensure!((w, h) == fits_in.small(1), "its stack is not there");
    Ok(Small::new(shrink((w, h, &d), k), true))
}

/// The aligned small picture of a frame, averaged as the video will be.
fn aligned(s: &Session, c: &Canvas, k: usize, of: usize, small: &dyn Fn(usize) -> Option<Arc<Small>>) -> Option<Vec<f32>> {
    let one = |i: usize| -> Option<Vec<f32>> {
        let p = small(i)?;
        let d = p.pixels();
        if p.laid {
            return Some(d);
        }
        c.lay(s, &s.frames[i], k, (p.w, p.h, &d))
    };
    let own = small(of)?;
    if own.laid {
        return Some(own.pixels());
    }
    let all = neighbors(s, of).into_iter().map(|(j, k)| Some((one(j)?, k))).collect::<Option<Vec<_>>>();
    // without all of its neighbors it stands alone
    Some(mean(all.unwrap_or(vec![(one(of)?, 1.0)])))
}

pub fn develop(d: &[f32], (w, h): (usize, usize), how: &Wanted, k: usize, disc: Option<Round>) -> Vec<u8> {
    let (s, c) = scaled(&how.sharpening, &how.color, k);
    match how.far {
        Far::Aligned => Color::natural().apply(d, w, h),
        Far::Sharpened => Color::natural().apply(&s.apply_at(d, w, h, disc), w, h),
        Far::Finished => c.apply(&s.apply_at(d, w, h, disc), w, h),
    }
}

fn jpeg(rgb: Vec<u8>, w: usize, quality: u8) -> Result<Vec<u8>> {
    let h = rgb.len() / 3 / w.max(1);
    encode(&RgbImage::from_raw(w as u32, h as u32, rgb).context("the picture has a wrong size")?, quality)
}

impl Day {
    fn new(s: Arc<Session>) -> Day {
        let mut d = Day {
            date: s.date.clone(),
            session: s,
            canvas: None,
            canvas_of: String::new(),
            k: 1,
            keys: vec![],
            small: vec![],
            sets: VecDeque::new(),
            edition: 0,
            state: 0,
            working: None,
        };
        d.follow(d.session.clone());
        d
    }

    /// Takes over what changed in the session. What is still good stays.
    fn follow(&mut self, s: Arc<Session>) {
        let of = canvas_of(&s);
        let keys: Vec<String> = s.frames.par_iter().map(|f| key_of(&s, f)).collect();
        if self.canvas.is_none() || of != self.canvas_of || keys.len() != self.keys.len() {
            let canvas = Canvas::of(&s);
            if canvas != self.canvas || keys.len() != self.keys.len() {
                let k = canvas.map_or(1, |c| (c.size.w as f64 / WIDTH).round().max(1.0) as usize);
                if k != self.k || keys.len() != self.keys.len() {
                    self.small = vec![None; keys.len()];
                }
                // pictures from aligned files have the old cut
                self.small.iter_mut().filter(|x| matches!(x, Some(Ok(p)) if p.laid)).for_each(|x| *x = None);
                (self.k, self.canvas) = (k, canvas);
                self.state += 1;
                // the window keeps pictures by their address, and these have another cut
                self.edition += 1;
                self.sets.clear();
            }
            self.canvas_of = of;
        }
        let averaged = |s: &Session, i: usize| neighbors(s, i);
        let mut changed = false;
        for i in 0..keys.len() {
            let other = self.keys.get(i).is_some_and(|k| *k != keys[i]);
            if other {
                self.small[i] = None;
            }
            // a planet's picture also has its neighbors
            let around = s.averages().is_some() || self.session.averages().is_some();
            let others = around
                && self.keys.len() == keys.len()
                && (averaged(&s, i) != averaged(&self.session, i) || averaged(&s, i).iter().any(|(j, _)| self.keys[*j] != keys[*j]));
            if other || others {
                self.state += 1;
                changed |= self.sets.iter().any(|x| x.made[i].is_some());
                self.sets.iter_mut().for_each(|x| x.made[i] = None);
            }
        }
        self.edition += changed as usize;
        (self.keys, self.session) = (keys, s);
    }

    fn id(&self) -> Option<String> {
        Some(format!("{}{:04x}", self.sets.front()?.key, self.edition & 0xffff))
    }

    fn json(&self) -> Value {
        let (s, n) = (&self.session, self.small.len());
        let set = self.sets.front();
        let can = |i: &usize| s.frames[*i].disc.is_some_and(|d| d.fitted) && !matches!(self.small[*i], Some(Err(_)));
        let ready: Vec<usize> = set.map_or(vec![], |x| (0..n).filter(|i| x.made[*i].is_some()).collect());
        let (read, all) = (self.small.iter().flatten().count(), (0..n).filter(can).count());
        let missing: Vec<usize> = (0..n).filter(|i| matches!(self.small[*i], Some(Err(_)))).collect();
        let (w, h) = self.canvas.map_or((0, 0), |c| c.small(self.k));
        let error = match self.canvas {
            None => Some(format!("{}'s edge was not found in any frame that is kept", s.subject.called())),
            _ if n > 0 && missing.len() == n => Some("The stacks of this day are not there. Is their drive connected?".into()),
            _ => None,
        };
        json!({
            "id": self.id(), "w": w, "h": h, "running": self.working.is_some(), "part": (read + ready.len()) as f64 / (n + all).max(1) as f64,
            "reading": self.working.is_some() && read < n, "ready": ready, "small": read, "missing": missing,
            "area": self.canvas.map_or([0.0, 0.0, 1.0, 1.0], |c| c.shared(s)), "error": error,
        })
    }
}

/// What a job needs of the day, so that the day is free while it works.
struct Job {
    session: Arc<Session>,
    canvas: Option<Canvas>,
    k: usize,
    disc: Option<Round>,
    how: Arc<Wanted>,
    key: String,
    keys: Vec<String>,
}

impl Drafts {
    fn lock(&self) -> MutexGuard<'_, Option<Day>> {
        self.day.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn state(&self, date: &str) -> Value {
        let day = self.lock();
        day.as_ref().filter(|d| d.date == date).map_or_else(
            || json!({ "id": null, "running": false, "part": 0, "ready": [], "small": 0, "missing": [], "area": [0, 0, 1, 1] }),
            Day::json,
        )
    }

    /// The cut of the pictures of a day. It stays the same while frames are left out.
    pub fn canvas(&self, s: &Session) -> Option<Canvas> {
        let day = self.lock();
        let mine = day.as_ref().filter(|d| d.date == s.date && d.canvas_of == canvas_of(s) && d.keys.len() == s.frames.len());
        mine.map_or_else(|| Canvas::of(s), |d| d.canvas)
    }

    /// Makes the draft of a day, or goes on with it, beginning near the frame `at`.
    pub fn begin(self: &Arc<Self>, s: Arc<Session>, how: Wanted, at: usize) -> Value {
        let mut day = self.lock();
        let d = match day.as_mut().filter(|d| d.date == s.date) {
            Some(d) => {
                d.follow(s);
                d
            }
            None => day.insert(Day::new(s)),
        };
        let far = format!("{:?}", how.far);
        let of = |t: String| if how.far == Far::Aligned { String::new() } else { t };
        let color = if how.far == Far::Finished { how.color.to_text() } else { String::new() };
        let key = fingerprint([far.as_bytes(), of(how.sharpening.to_text()).as_bytes(), color.as_bytes()])[..12].to_string();
        let set = match d.sets.iter().position(|x| x.key == key).and_then(|i| d.sets.remove(i)) {
            Some(x) => x,
            None => Set { key: key.clone(), how: Arc::new(how), made: vec![None; d.small.len()] },
        };
        d.sets.push_front(set);
        d.sets.truncate(SETS);
        let missing = (0..d.small.len()).any(|i| match &d.small[i] {
            None => true,
            Some(Ok(_)) => d.sets[0].made[i].is_none() && d.session.frames[i].disc.is_some_and(|x| x.fitted) && d.canvas.is_some(),
            Some(Err(_)) => false,
        });
        let work = (key.clone(), d.state);
        if missing && d.working.as_ref() != Some(&work) {
            let turn = self.turn.fetch_add(1, Ordering::Relaxed) + 1;
            d.working = Some(work);
            let disc = d.canvas.filter(|_| d.session.subject == Subject::Sun).map(|c| c.round(d.k));
            let job = Job { session: d.session.clone(), canvas: d.canvas, k: d.k, disc, how: d.sets[0].how.clone(), key, keys: d.keys.clone() };
            let me = self.clone();
            std::thread::spawn(move || me.work(turn, &job, at));
        } else if !missing && d.working.take().is_some() {
            // it was for another set
            self.turn.fetch_add(1, Ordering::Relaxed);
        }
        d.json()
    }

    /// To be held while a single frame is made.
    pub fn look(&self) -> Look<'_> {
        crate::lock(&self.looks).now += 1;
        Look(self)
    }

    /// The same while an adjustment is being tried.
    pub fn hold(&self) -> Look<'_> {
        crate::lock(&self.looks).tried = Some(Instant::now());
        self.look()
    }

    fn wait(&self, go_on: &dyn Fn() -> bool) {
        let begun = Instant::now();
        let looking = || {
            let l = crate::lock(&self.looks);
            let held = l.tried.is_some_and(|t| t.elapsed() < HELD);
            held || begun.elapsed() < LONGEST && (l.now > 0 || l.last.is_some_and(|t| t.elapsed() < PAUSE))
        };
        while go_on() && looking() {
            std::thread::sleep(Duration::from_millis(15));
        }
    }

    fn work(&self, turn: usize, job: &Job, at: usize) {
        let s = &job.session;
        let mine = || self.turn.load(Ordering::Relaxed) == turn;
        let small = |i: usize| -> Option<Arc<Small>> {
            match self.lock().as_ref()?.small.get(i)?.as_ref()? {
                Ok(p) => Some(p.clone()),
                Err(_) => None,
            }
        };
        // whether the day still has this frame as it was when the work began
        let same = |d: &Day, i: usize| d.date == s.date && d.keys.get(i) == Some(&job.keys[i]) && d.k == job.k;
        let get = |i: usize| {
            if !mine() || self.lock().as_ref().is_some_and(|d| same(d, i) && d.small[i].is_some()) {
                return;
            }
            self.wait(&mine);
            let r = read(s, &s.frames[i], job.canvas.as_ref(), job.k).map(Arc::new).map_err(|e| format!("{e:#}"));
            if let Some(d) = self.lock().as_mut().filter(|d| same(d, i)) {
                d.small[i] = Some(r);
            }
        };
        let make = |i: usize| {
            let there = |d: &Day| d.sets.iter().any(|x| x.key == job.key && x.made.get(i).is_some_and(Option::is_some));
            if !mine() || self.lock().as_ref().is_some_and(there) {
                return;
            }
            self.wait(&mine);
            let Some(c) = &job.canvas else { return };
            let Some(d) = aligned(s, c, job.k, i, &small) else { return };
            let size = c.small(job.k);
            let Ok(j) = jpeg(develop(&d, size, &job.how, job.k, job.disc), size.0, QUALITY) else { return };
            if let Some(d) = self.lock().as_mut().filter(|d| same(d, i) && d.canvas == job.canvas) {
                if let Some(x) = d.sets.iter_mut().find(|x| x.key == job.key) {
                    x.made[i] = Some(Arc::new(j));
                }
            }
        };
        let order = order(s, at);
        let like = sunlapse_core::many::at_once(s.frames.first().map(|f| &f.source));
        if s.averages().is_some() {
            self.each(&order, like, &get);
            self.each(&order, like, &make);
        } else {
            self.each(&order, like, &|i| {
                get(i);
                make(i);
            });
        }
        if let Some(d) = self.lock().as_mut().filter(|_| mine()) {
            d.working = None;
        }
    }

    /// Does something for all frames in this order, on most of the processor: the window and a look at one frame need the rest.
    /// No more than `like` at the same time: large pictures would not all be in the memory.
    fn each(&self, all: &[usize], like: usize, f: &(dyn Fn(usize) + Sync)) {
        let cores = std::thread::available_parallelism().map_or(4, |n| n.get()).saturating_sub(2).max(1);
        let pool = self.pool.get_or_init(|| rayon::ThreadPoolBuilder::new().num_threads(cores).build().ok());
        let threads = cores.min(like);
        let next = AtomicUsize::new(0);
        let go = || {
            while let Some(i) = all.get(next.fetch_add(1, Ordering::Relaxed)) {
                f(*i);
            }
        };
        match pool {
            Some(p) => p.scope(|x| (0..threads).for_each(|_| x.spawn(|_| go()))),
            None => go(),
        }
    }

    /// A picture of the set with this id.
    pub fn picture(&self, date: &str, frame: &str, id: &str) -> Result<Vec<u8>> {
        let day = self.lock();
        let d = day.as_ref().filter(|d| d.date == date).context("this draft is gone")?;
        let i = d.session.frames.iter().position(|f| f.name == frame).context("there is no such frame")?;
        let key = id.get(..12).unwrap_or(id);
        let p = d.sets.iter().find(|x| x.key == key).and_then(|x| x.made[i].clone()).context("this picture is not made yet")?;
        drop(day);
        Ok(p.to_vec())
    }

    /// The whole small stack of a frame, as it was recorded, but without the green of a color camera.
    pub fn small(&self, date: &str, frame: &str) -> Result<Vec<u8>> {
        let (p, balance) = {
            let day = self.lock();
            let d = day.as_ref().filter(|d| d.date == date).context("this draft is gone")?;
            let i = d.session.frames.iter().position(|f| f.name == frame).context("there is no such frame")?;
            match &d.small[i] {
                Some(Ok(p)) => (p.clone(), d.session.balance.unwrap_or([1.0; 3])),
                Some(Err(e)) => anyhow::bail!("{e}"),
                None => anyhow::bail!("this picture is not made yet"),
            }
        };
        let d = p.pixels();
        let mut color = Color { balance: balance.map(|v| v as f32), ..Color::natural() };
        if d.len() == 3 * p.w * p.h {
            // or the balance would give a dark frame a red sky
            color.sky = [0, 1, 2].map(|c| subject::sky(&d[c * p.w * p.h..][..p.w * p.h]));
        }
        jpeg(color.apply(&d, p.w, p.h), p.w, QUALITY)
    }

    /// The small aligned picture of a frame, for trying adjustments on it.
    pub fn input(&self, s: &Session, of: usize) -> Option<Input> {
        let (session, c, k, state) = {
            let day = self.lock();
            let d = day.as_ref().filter(|d| d.date == s.date && d.keys.len() == s.frames.len())?;
            (d.session.clone(), d.canvas?, d.k, d.state)
        };
        let small = |i: usize| self.lock().as_ref()?.small.get(i)?.as_ref()?.as_ref().ok().cloned();
        let d = aligned(&session, &c, k, of, &small)?;
        let (w, h) = c.small(k);
        let disc = (s.subject == Subject::Sun).then_some(c.round(k));
        Some(Input { key: format!("small {} {of} {state}", s.date), k, disc, picture: (w, h, d) })
    }
}
