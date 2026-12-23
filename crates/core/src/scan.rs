//! Reading a day of stacks and deciding, without asking, which frames to use and which way up they go.

use crate::crop::{self, Point, Size};
use crate::folder::{self, Pictures, Sort};
use crate::orient::{self, Small, Verdict as Match};
use crate::picture;
use crate::session::{Disc, Frame, Quality, Verdict};
use anyhow::{ensure, Context, Result};
use limb_align::Circle;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use sunlapse_stacks::measure::{self, GradeInput, Measure};

/// Which orientation the whole day gets.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Orient {
    /// As before the meridian flip: the later frames are turned.
    #[default]
    Before,
    /// As after it: the earlier frames are turned.
    After,
    /// Nothing is turned.
    Off,
}

/// Whether the pictures of a whole disc are turned back, as an alt-azimuth mount needs it (ADR 0016).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Derotate {
    /// When the field was seen to turn.
    #[default]
    Auto,
    On,
    Off,
}

/// What aligned the frames. Now it is always the limb fit; version 0.1 could also use ImPPG.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Aligner {
    /// Our own limb fit (ADR 0007).
    #[default]
    Limb,
    Imppg,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Rules {
    pub aligner: Aligner,
    pub orient: Orient,
    /// Turn every frame from this local time (HHMMSS) on, instead of looking for the flip.
    pub rotate_after: Option<String>,
    pub derotate: Derotate,
    /// Grades that are discarded; the others are only marked.
    pub discard: Vec<String>,
    /// The most frames dropped for the crop (a fraction of all), and the least area a dropped group has to gain.
    pub crop_budget: f64,
    pub crop_min_gain: f64,
    /// For a folder of pictures: what the order comes from, instead of the best that all of them have.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sort: Option<Sort>,
    /// The minutes between two pictures that do not tell their time.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub minutes: Option<f64>,
}

impl Default for Rules {
    fn default() -> Rules {
        Rules {
            aligner: Aligner::Limb,
            orient: Orient::Before,
            rotate_after: None,
            derotate: Derotate::Auto,
            discard: ["dark", "dim", "patchy"].map(String::from).to_vec(),
            crop_budget: 0.01,
            crop_min_gain: 0.05,
            sort: None,
            minutes: None,
        }
    }
}

/// The folder of a day's solar stacks. With several (two cameras, the Moon in the evening), the solar one with the most stacks.
pub fn find_target(source: &Path, date: &str, target: Option<&str>) -> Result<PathBuf> {
    let day = source.join("stacks").join(date);
    crate::space::check_mounted(&day)?;
    ensure!(day.is_dir(), "no stacks for {date}: {} does not exist", day.display());
    let mut found: Vec<(usize, PathBuf)> = std::fs::read_dir(&day)?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .filter(|p| {
            let n = p.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
            target.map_or(n.starts_with("sun"), |t| n.contains(&t.to_lowercase()))
        })
        .map(|p| (stacks_in(&p).len(), p))
        .filter(|(n, _)| *n > 0)
        .collect();
    found.sort();
    found.pop().map(|(_, p)| p).with_context(|| format!("no {} stacks in {}", target.unwrap_or("solar"), day.display()))
}

/// The burst stacks of a folder, by name. Test pictures and single sequences (`stack_seq_...`) are left out.
pub fn stacks_in(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir).map(|d| d.flatten().map(|e| e.path()).collect()).unwrap_or_default();
    v.retain(|p| {
        let n = p.file_name().unwrap_or_default().to_string_lossy();
        n.starts_with("stack_burst_") && (n.ends_with(".fits") || n.ends_with(".fit"))
    });
    v.sort();
    v
}

/// What is read from one stack and its notes, before anything is decided.
struct Read {
    frame: Frame,
    /// When it was recorded, by its header.
    header: Option<f64>,
    measure: Option<Measure>,
    exposure_us: Option<f64>,
    gain: Option<f64>,
    already_turned: bool,
    /// The limb's points and the circle they were looked for near.
    edge: Vec<(f64, f64)>,
    near: Option<Circle>,
    free_radius: Option<f64>,
    /// A small copy when the whole disc is in the picture, to see how the field turns.
    small: Option<Reduced>,
}

/// A picture made smaller by averaging `k` x `k` pixels.
struct Reduced {
    k: usize,
    w: usize,
    h: usize,
    data: Vec<f32>,
}

impl Reduced {
    fn new(w: usize, h: usize, d: &[f32], k: usize) -> Reduced {
        let (sw, sh) = (w / k, h / k);
        let mean = |i: usize| (0..k).map(|y| d[(i / sw * k + y) * w + i % sw * k..][..k].iter().sum::<f32>()).sum::<f32>() / (k * k) as f32;
        Reduced { k, w: sw, h: sh, data: (0..sw * sh).map(mean).collect() }
    }

    /// The features of the disc at this place of the large picture.
    fn disc(&self, d: Disc) -> disc_roll::Disc {
        let at = |v: f64| (v - (self.k - 1) as f64 / 2.0) / self.k as f64;
        disc_roll::Disc::new(self.w, self.h, &self.data, at(d.x), at(d.y), d.r / self.k as f64)
    }
}

/// The part of the recorder's notes file that matters here.
#[derive(Default)]
struct Notes {
    disc: Option<Disc>,
    turned: bool,
}

fn notes(source: &Path, stack: &Path) -> Notes {
    let parts: Vec<_> = stack.components().rev().take(3).map(|c| c.as_os_str().to_string_lossy().to_string()).collect();
    let [name, target, date] = &parts[..] else { return Notes::default() };
    let file = source.join(date).join(target).join(name.trim_start_matches("stack_")).with_extension("json");
    let Some(v) = std::fs::read(file).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok()) else { return Notes::default() };
    let t = &v["tracking"];
    let disc = match (t["x"].as_f64(), t["y"].as_f64(), t["radius"].as_f64(), t["lost"].as_bool()) {
        (Some(x), Some(y), Some(r), Some(false)) => Some(Disc { x, y, r, fitted: false }),
        _ => None,
    };
    Notes { disc, turned: v["details"]["flip_rotation"]["rotated180"].as_bool() == Some(true) }
}

/// The disc in the finished stack. The recorder's position is that of a live frame, a few pixels away.
fn fit_disc(w: usize, h: usize, data: &[f32], peak: f32, noted: Option<Disc>) -> Option<Disc> {
    let k = 60000.0 / peak.max(1e-9);
    let bytes: Vec<u8> = data.iter().flat_map(|v| ((v * k).clamp(0.0, 65535.0) as u16).to_le_bytes()).collect();
    let f = skyctl_core::frame::Frame::new(w as u32, h as u32, skyctl_core::frame::PixelFormat::Mono16, bytes);
    let fit = skyctl_tracking::tracker::fit_limb_auto(&f, noted.map(|n| n.r))?;
    // a cloud's edge can pass for a limb: far from where the tracker held the disc, the tracker is right
    let near = noted.is_none_or(|n| (fit.pos.x - n.x).hypot(fit.pos.y - n.y) < 0.08 * n.r && (fit.radius / n.r - 1.0).abs() < 0.05);
    (near && fit.rms < 6.0).then_some(Disc { x: fit.pos.x, y: fit.pos.y, r: fit.radius, fitted: true })
}

/// The least side of a picture that can be judged and aligned.
const LEAST: usize = 200;

/// `loose`: a picture from any program, in any folder.
fn read_one(source: &Path, path: &Path, loose: bool) -> Result<Read> {
    let (w, h, data) = picture::read(path)?;
    ensure!(w.min(h) >= LEAST, "only {w} x {h} pixels");
    let cards = picture::cards(path);
    let card = |k: &str| cards.iter().find(|c| c.0 == k).map(|c| c.1.as_str());
    let obs = card("DATE-OBS").unwrap_or("").to_string();
    let header = folder::header_time(&cards);
    ensure!(loose || header.is_some(), "no DATE-OBS in the header");
    let kept = card("KEPTBRIT").and_then(|v| v.parse().ok());
    let told = measure::from_cards(&cards);
    let guess = loose && told.is_none();
    let mut measure = told.or_else(|| measure::measure(w, h, &data, kept, false));
    let peak = data.iter().copied().filter(|v| v.is_finite()).fold(0.0f32, f32::max);
    let n = if loose { Notes::default() } else { notes(source, path) };
    let disc = fit_disc(w, h, &data, peak, n.disc).or(n.disc);
    let near = disc.map(|d| Circle { x: d.x, y: d.y, r: d.r });
    let edge = near.map(|c| limb_align::edge(w, h, &data, c)).unwrap_or_default();
    let free_radius = near.and_then(|c| limb_align::fit(&edge, c, None)).map(|f| f.circle.r);
    let whole = near.filter(|c| crop::room(Size { w: w as u32, h: h as u32 }, c.x, c.y) > c.r * 0.99);
    // guessed from a whole disc, a band along the tiles' edge is mostly the Sun's own structure moving over that place; the recorder's own
    // number for the band still counts
    if let Some(m) = measure.as_mut().filter(|_| whole.is_some()) {
        m.border_img = None;
    }
    // these look for the tiles of SkyCtl's stacker, which pictures of other programs do not have
    if let Some(m) = measure.as_mut().filter(|_| guess) {
        (m.border_img, m.quilt_img) = (None, None);
    }
    let small = whole.map(|c| Reduced::new(w, h, &data, ((c.r / 150.0) as usize).max(1)));
    let name = path.file_stem().unwrap_or_default().to_string_lossy().to_string();
    let clock = name.split('_').find(|p| p.len() == 6 && p.bytes().all(|b| b.is_ascii_digit())).unwrap_or("").to_string();
    Ok(Read {
        frame: Frame {
            clock,
            source: path.to_path_buf(),
            obs,
            time: header.unwrap_or(0.0),
            size: Size { w: w as u32, h: h as u32 },
            quality: Quality {
                level: measure.map_or(0.0, |m| m.level),
                sharp: measure.map_or(0.0, |m| m.sharp),
                peak: peak as f64,
                ..Quality::default()
            },
            disc: disc.map(|d| Disc { fitted: false, ..d }),
            segment: 0,
            rotate: false,
            roll: 0.0,
            verdict: Verdict::keep(),
            name,
        },
        header,
        measure,
        exposure_us: card("EXPTIME").and_then(|v| v.parse::<f64>().ok()).map(|s| s * 1e6),
        gain: card("GAIN").and_then(|v| v.parse().ok()),
        already_turned: n.turned,
        edge,
        near,
        free_radius,
        small,
    })
}

/// A cut between two segments and what the pictures said about it, for the report.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Cut {
    pub before: String,
    pub after: String,
    pub same: f32,
    pub turned: f32,
    /// `None`: the pictures did not tell, so the segment keeps the orientation of the one before.
    pub flip: Option<bool>,
}

#[derive(Clone)]
pub struct Scan {
    pub frames: Vec<Frame>,
    pub cuts: Vec<Cut>,
    /// Files that could not be used, with the reason.
    pub skipped: Vec<(String, String)>,
    /// How they were put in order, when they are a folder of pictures and not a day of SkyCtl's.
    pub pictures: Option<Pictures>,
}

/// The files that `scan` looks at, and those that it leaves out by their names. SkyCtl's data folder is `source`; a folder of pictures is
/// its own.
pub fn files(source: &Path, dir: &Path) -> (Vec<PathBuf>, Vec<(String, String)>) {
    if source == dir {
        folder::list(dir)
    } else {
        (stacks_in(dir), vec![])
    }
}

/// Puts the pictures of a folder in the order of their recording, as far as that can be told, and gives each a time and a short name.
fn arrange(reads: &mut [Read], dir: &Path, rules: &Rules) -> Pictures {
    let names: Vec<&str> = reads.iter().map(|r| r.frame.name.as_str()).collect();
    let header = folder::usable(&reads.iter().map(|r| r.header).collect::<Vec<_>>());
    let clocks = folder::times_in(&names, dir);
    let changed = |r: &Read| r.frame.source.metadata().and_then(|m| m.modified()).ok()?.duration_since(std::time::UNIX_EPOCH).ok();
    let mut can = vec![];
    can.extend(header.is_some().then_some(Sort::Header));
    can.extend(clocks.is_some().then_some(Sort::Clock));
    can.extend([Sort::Name, Sort::File]);
    let by = rules.sort.filter(|s| can.contains(s)).unwrap_or(can[0]);
    let (times, dated) = match (by, header, &clocks) {
        (Sort::Header, Some(t), _) => (t, true),
        (Sort::Clock, _, Some((t, dated))) => (t.clone(), *dated),
        (Sort::File, ..) => (reads.iter().map(|r| changed(r).map_or(0.0, |t| t.as_secs_f64())).collect(), false),
        _ => (vec![0.0; reads.len()], false),
    };
    // the time in a name is that of the clock on the wall; the one in a header is not
    let wall: Vec<f64> = clocks.map_or_else(|| times.clone(), |c| c.0);
    for (r, (t, w)) in reads.iter_mut().zip(times.iter().zip(&wall)) {
        (r.frame.time, r.frame.clock) = (*t, folder::clock(*w));
    }
    reads.sort_by(|a, b| a.frame.time.total_cmp(&b.frame.time).then_with(|| folder::natural(&a.frame.name, &b.frame.name)));
    if !by.has_times() {
        let step = 60.0 * rules.minutes.unwrap_or(1.0);
        for (i, r) in reads.iter_mut().enumerate() {
            (r.frame.time, r.frame.clock) = (i as f64 * step, (i + 1).to_string());
        }
    }
    let day = reads.first().filter(|_| dated).and_then(|r| folder::day(r.frame.time));
    Pictures { by, can, day }
}

/// Reads and judges every stack of a folder. `progress` gets the number of files read so far, and says whether to go on.
pub fn scan(source: &Path, dir: &Path, rules: &Rules, progress: &(dyn Fn(usize, usize) -> bool + Sync)) -> Result<Scan> {
    let loose = source == dir;
    let (files, left_out) = files(source, dir);
    ensure!(!files.is_empty(), "no stacks in {}", dir.display());
    let (done, stopped) = (AtomicUsize::new(0), AtomicBool::new(false));
    let results: Vec<_> = files
        .par_iter()
        .map(|p| {
            if stopped.load(Ordering::Relaxed) {
                return Err((String::new(), String::new()));
            }
            let r = read_one(source, p, loose);
            if !progress(done.fetch_add(1, Ordering::Relaxed) + 1, files.len()) {
                stopped.store(true, Ordering::Relaxed);
            }
            r.map_err(|e| (p.file_name().unwrap_or_default().to_string_lossy().to_string(), format!("{e:#}")))
        })
        .collect();
    ensure!(!stopped.load(Ordering::Relaxed), "stopped");
    let (mut reads, mut skipped) = (vec![], left_out);
    for r in results {
        match r {
            Ok(r) => reads.push(r),
            Err(e) => skipped.push(e),
        }
    }
    ensure!(!reads.is_empty(), "none of the {} stacks could be read; the last one: {}", files.len(), skipped.last().map_or("", |s| &s.1));
    // a frame of another size cannot be aligned with the rest: the most common size is the session's
    let usual = {
        let mut sizes: Vec<_> = reads.iter().map(|r| (r.frame.size.w, r.frame.size.h)).collect();
        sizes.sort();
        let count = |s: &(u32, u32)| sizes.iter().filter(|x| *x == s).count();
        *sizes.iter().max_by_key(|s| count(s)).expect("at least one frame")
    };
    reads.retain(|r| {
        let same = (r.frame.size.w, r.frame.size.h) == usual;
        if !same {
            skipped
                .push((r.frame.name.clone(), format!("{} x {} pixels, the others have {} x {}", r.frame.size.w, r.frame.size.h, usual.0, usual.1)));
        }
        same
    });
    let pictures = loose.then(|| arrange(&mut reads, dir, rules));
    if !loose {
        reads.sort_by(|a, b| a.frame.time.total_cmp(&b.frame.time));
    }
    grade(&mut reads, rules);
    fit_limbs(&mut reads);
    let cuts = orientation(&mut reads, rules)?;
    // without times, the Sun's own rotation cannot be told from the field's
    if pictures.as_ref().is_none_or(|p| p.by.has_times()) || rules.minutes.is_some() {
        field_rotation(&mut reads);
    }
    let mut frames: Vec<Frame> = reads.into_iter().map(|r| r.frame).collect();
    drop_bumps(&mut frames, rules);
    Ok(Scan { frames, cuts, skipped, pictures })
}

fn grade(reads: &mut [Read], rules: &Rules) {
    let input: Vec<GradeInput> = reads.iter().map(|r| GradeInput { measure: r.measure, exposure_us: r.exposure_us, gain: r.gain }).collect();
    let mut levels: Vec<f64> = reads.iter().filter_map(|r| r.measure.as_ref()).map(|m| m.level).collect();
    levels.sort_by(f64::total_cmp);
    let normal = levels.get(levels.len() / 2).copied().unwrap_or(0.0);
    for (r, g) in reads.iter_mut().zip(measure::grade_folder(&input)) {
        let (Some(g), Some(m)) = (g, &r.measure) else { continue };
        let (grade, reason) = really_dark(g.grade, &g.reason, m.level / normal);
        if rules.discard.iter().any(|d| d == grade) {
            r.frame.verdict = Verdict::auto(format!("{grade}: {reason}"));
        }
        r.frame.quality.grade = grade.to_string();
        r.frame.quality.score = g.quality;
        r.frame.quality.reason = reason;
    }
}

/// SkyCtl also calls a stack dark when only its noise is very high. With normal light that is a stack of very few frames, not a cloud: it is
/// grainy but usable.
fn really_dark<'a>(grade: &'a str, reason: &str, level: f64) -> (&'a str, String) {
    if grade == "dark" && level > 0.8 {
        return ("noisy", reason.replace("nearly black", "a stack of few frames?"));
    }
    (grade, reason.to_string())
}

/// Places the disc in every frame with one radius for all (see `limb_align`). A frame whose limb is not found cannot be aligned.
fn fit_limbs(reads: &mut [Read]) {
    let mut radii: Vec<f64> = reads.iter().filter(|r| r.frame.verdict.keep).filter_map(|r| r.free_radius).collect();
    radii.sort_by(f64::total_cmp);
    let radius = radii.get(radii.len() / 2).copied();
    for r in reads.iter_mut() {
        let fit = radius.and(r.near).and_then(|c| limb_align::fit(&r.edge, c, radius));
        match fit {
            Some(f) => r.frame.disc = Some(Disc { x: f.circle.x, y: f.circle.y, r: f.circle.r, fitted: true }),
            None if r.frame.verdict.keep => r.frame.verdict = Verdict::auto("no limb: the Sun's edge was not found".into()),
            None => {}
        }
        r.edge = vec![];
    }
}

fn small(f: &Frame) -> Result<Small> {
    let (w, h, d) = picture::read(&f.source)?;
    Ok(Small::new(w, h, &d))
}

/// The best frame of the few nearest to a cut.
fn witness<'a>(frames: impl Iterator<Item = &'a Read>) -> Option<&'a Frame> {
    frames.filter(|r| r.frame.verdict.keep).take(6).map(|r| &r.frame).max_by(|a, b| a.quality.sharp.total_cmp(&b.quality.sharp))
}

fn orientation(reads: &mut [Read], rules: &Rules) -> Result<Vec<Cut>> {
    let size = reads[0].frame.size;
    let pos: Vec<_> = reads.iter().map(|r| r.frame.disc.filter(|_| r.frame.verdict.keep).map(|d| (d.x, d.y))).collect();
    let t: Vec<f64> = reads.iter().map(|r| r.frame.time).collect();
    let segs = orient::segments(&pos, &t, 0.12 * size.w.min(size.h) as f64);
    for (n, s) in segs.iter().enumerate() {
        reads[s.clone()].iter_mut().for_each(|r| r.frame.segment = n);
    }
    let mut cuts = vec![];
    let mut turned = vec![false; segs.len()];
    if rules.orient != Orient::Off && rules.rotate_after.is_none() {
        // compared with the last segment that had a usable picture, not with a neighbour made of clouds
        let mut reference = 0;
        for n in 1..segs.len() {
            turned[n] = turned[reference];
            let (Some(a), Some(b)) = (witness(reads[segs[reference].clone()].iter().rev()), witness(reads[segs[n].clone()].iter())) else { continue };
            let m = Match::compare(&small(a)?, &small(b)?);
            let flip = m.is_turned();
            cuts.push(Cut { before: a.clock.clone(), after: b.clock.clone(), same: m.same, turned: m.turned, flip });
            if let Some(f) = flip {
                turned[n] = turned[reference] ^ f;
                reference = n;
            }
        }
    }
    for r in reads.iter_mut() {
        let t = match (&rules.rotate_after, rules.orient) {
            (_, Orient::Off) => false,
            (Some(at), _) => is_from(&r.frame.clock, at) && !r.already_turned,
            (None, Orient::Before) => turned[r.frame.segment],
            (None, Orient::After) => turned[r.frame.segment] != turned[segs.len() - 1],
        };
        r.frame.rotate = t;
    }
    Ok(cuts)
}

/// Whether a frame is at or after a time, or a number when the frames have those.
fn is_from(clock: &str, at: &str) -> bool {
    match (clock.len() == 6, clock.parse::<u32>(), at.parse::<u32>()) {
        (false, Ok(c), Ok(a)) => c >= a,
        _ => clock >= at,
    }
}

/// Measures how the field turns, on days that show the whole disc. It comes on top of the half turn after a meridian flip.
fn field_rotation(reads: &mut [Read]) {
    if reads.iter().filter(|r| r.small.is_some()).count() * 2 < reads.len() {
        return;
    }
    let frames: Vec<disc_roll::Frame> = reads
        .par_iter()
        .map(|r| {
            let f = &r.frame;
            let good = f.verdict.keep && matches!(f.quality.grade.as_str(), "good" | "");
            let disc = r.small.as_ref().zip(f.disc.filter(|d| d.fitted)).map(|(s, d)| s.disc(d));
            disc_roll::Frame { time: f.time, quality: if good { f.quality.sharp } else { -1.0 }, disc }
        })
        .collect();
    let Some(m) = disc_roll::measure(&frames).filter(|m| m.noise < 1.0) else { return };
    let turned: Vec<f64> = reads.iter().map(|r| if r.frame.rotate { 180.0 } else { 0.0 }).collect();
    // what was turned by half a circle has that much less to go
    let first = m.angles[0] - turned[0];
    let mut last = 0.0;
    for ((r, a), t) in reads.iter_mut().zip(&m.angles).zip(&turned) {
        let a = a - t - first;
        last += (a - last + 180.0).rem_euclid(360.0) - 180.0;
        r.frame.roll = (last * 1e4).round() / 1e4;
    }
}

/// The disc's centres of the chosen frames in the session's orientation.
pub fn points<'a>(frames: impl Iterator<Item = (usize, &'a Frame)>) -> Vec<Point> {
    frames
        .filter_map(|(index, f)| {
            let d = f.disc?;
            let (w, h) = (f.size.w as f64 - 1.0, f.size.h as f64 - 1.0);
            Some(if f.rotate { Point { index, x: w - d.x, y: h - d.y } } else { Point { index, x: d.x, y: d.y } })
        })
        .collect()
}

fn drop_bumps(frames: &mut [Frame], rules: &Rules) {
    let kept: Vec<_> = frames.iter().enumerate().filter(|(_, f)| f.verdict.keep).collect();
    let budget = (kept.len() as f64 * rules.crop_budget).ceil() as usize;
    let pts = points(kept.into_iter());
    if turns(frames, rules.derotate) {
        return drop_cut(frames, &pts, budget, rules.crop_min_gain);
    }
    for d in crop::worst(frames[0].size, &pts, budget, rules.crop_min_gain) {
        for i in &d.indices {
            let with = if d.indices.len() > 1 { format!(" together with {} more", d.indices.len() - 1) } else { String::new() };
            frames[*i].verdict =
                Verdict::auto(format!("bump: dropping it{with} enlarges the picture by {:.0} % to {} x {}", d.gain * 100.0, d.after.w, d.after.h));
        }
    }
}

/// Whether most frames show the whole disc.
pub fn is_whole(frames: &[Frame]) -> bool {
    frames.iter().filter(|f| f.disc.is_some_and(|d| crop::room(f.size, d.x, d.y) > d.r * 0.99)).count() * 2 > frames.len()
}

/// How far the field turned over the day, in degrees.
pub fn span(frames: &[Frame]) -> f64 {
    let (lo, hi) = frames.iter().fold((0.0f64, 0.0f64), |a, f| (a.0.min(f.roll), a.1.max(f.roll)));
    hi - lo
}

/// Less than this is not turned back by itself: it is hardly seen, and a day with only a few spots cannot be measured better.
const WORTH: f64 = 1.0;

pub fn turns(frames: &[Frame], how: Derotate) -> bool {
    match how {
        Derotate::Off => false,
        Derotate::On => span(frames) > 0.0,
        Derotate::Auto => span(frames) >= WORTH,
    }
}

/// With a turning field, the frame in which the disc is closest to an edge decides how much sky all of them have.
fn drop_cut(frames: &mut [Frame], pts: &[Point], budget: usize, min_gain: f64) {
    let mut room: Vec<(f64, usize)> = pts.iter().map(|p| (crop::room(frames[p.index].size, p.x, p.y).max(1.0), p.index)).collect();
    room.sort_by(|a, b| a.0.total_cmp(&b.0));
    let gain = |k: usize| (room[k].0 / room[0].0).powi(2) - 1.0;
    let best = (1..=budget.min(room.len().saturating_sub(2)))
        .filter(|k| gain(*k) >= min_gain)
        .max_by(|a, b| (gain(*a) / *a as f64).total_cmp(&(gain(*b) / *b as f64)));
    let Some(k) = best else { return };
    let size = 2 * room[k].0 as u32;
    for (_, i) in &room[..k] {
        frames[*i].verdict = Verdict::auto(format!("bump: dropping it enlarges the picture by {:.0} % to {size} x {size}", gain(k) * 100.0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_grainy_stack_with_normal_light_is_not_dark() {
        assert_eq!(really_dark("dark", "noise 7.6 times this folder's median (nearly black)", 1.0).0, "noisy");
        assert_eq!(really_dark("dark", "level 20 % of this folder's median", 0.2).0, "dark");
        assert_eq!(really_dark("patchy", "x", 1.0), ("patchy", "x".into()));
    }

    #[test]
    fn a_frame_is_after_a_time_or_a_number() {
        assert!(is_from("120000", "1149") && !is_from("093000", "1149") && is_from("12", "9") && !is_from("9", "12"));
    }
}
