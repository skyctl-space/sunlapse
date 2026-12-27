//! Reading a day of stacks and deciding, without asking, which frames to use and which way up they go.

use crate::crop::{self, Point, Size};
use crate::folder::{self, Pictures, Sort};
use crate::many;
use crate::orient::{self, Halves, Small, Verdict as Match};
use crate::part;
use crate::picture;
use crate::session::{Disc, Exposure, Frame, Quality, Verdict};
use crate::subject::{self, Part, Subject, Turning};
use anyhow::{ensure, Result};
use limb_align::{Circle, Outline};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;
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
    /// Lay red and blue on green, which the air pulls apart (ADR 0022).
    pub join_colors: bool,
    /// Use the pictures as they were recorded, also when the disc is small in them (see `part`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub whole: bool,
    /// Average each picture with those taken up to so many minutes before and after it, with a planet's rotation taken out (ADR 0024).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub average: Option<f64>,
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
    /// What the pictures show, when it was not guessed right.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subject: Option<Subject>,
}

impl Default for Rules {
    fn default() -> Rules {
        Rules {
            aligner: Aligner::Limb,
            orient: Orient::Before,
            rotate_after: None,
            derotate: Derotate::Auto,
            join_colors: true,
            whole: false,
            average: None,
            discard: ["dark", "dim", "patchy"].map(String::from).to_vec(),
            crop_budget: 0.01,
            crop_min_gain: 0.05,
            sort: None,
            minutes: None,
            subject: None,
        }
    }
}

/// Everything that was recorded on a date and can be a day: the folders of its targets that have stacks, and how many.
pub fn targets(source: &Path, date: &str) -> Vec<(PathBuf, usize)> {
    let mut all = inside(&source.join("stacks").join(date));
    all.retain(|p| p.is_dir() && subject::title_in(&name_of(p)).is_some());
    all.sort();
    all.into_iter().map(|p| (stacks_in(&p).len(), p)).filter(|(n, _)| *n > 0).map(|(n, p)| (p, n)).collect()
}

/// The burst stacks of a folder, by name, and those of the shortest exposure of its sessions with several (see `lanes`). Test pictures and
/// single sequences (`stack_seq_...`) are left out.
pub fn stacks_in(dir: &Path) -> Vec<PathBuf> {
    let (folders, mut v): (Vec<PathBuf>, Vec<PathBuf>) = inside(dir).into_iter().partition(|p| p.is_dir());
    v.retain(|p| is_fits(p) && name_of(p).starts_with("stack_burst_"));
    v.sort();
    let base = |d: &Path| lanes(d).into_iter().next().map(|l| l.1).unwrap_or_default();
    let mut more: Vec<PathBuf> = folders.iter().map(PathBuf::as_path).chain([dir]).flat_map(base).collect();
    more.sort();
    v.extend(more);
    v
}

fn inside(dir: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(dir).map(|d| d.flatten().map(|e| e.path()).collect()).unwrap_or_default()
}

fn name_of(p: &Path) -> String {
    p.file_name().unwrap_or_default().to_string_lossy().to_string()
}

fn is_fits(p: &Path) -> bool {
    let n = name_of(p);
    // files that begin with a dot are notes of macOS on drives of other systems
    !n.starts_with('.') && (n.ends_with(".fits") || n.ends_with(".fit"))
}

/// Which round of the exposures a stack is from: `..._c012`.
fn cycle(p: &Path) -> Option<u32> {
    p.file_stem()?.to_str()?.rsplit_once("_c")?.1.parse().ok()
}

/// The recorder's folder of a session with several exposures, from the one with its stacks: `.../stacks/2026-12-24/...` is `.../2026-12-24/...`.
fn recorded(stacks: &Path) -> Option<PathBuf> {
    let parts: Vec<_> = stacks.components().collect();
    let k = parts.iter().rposition(|c| c.as_os_str() == "stacks")?;
    Some(parts[..k].iter().chain(&parts[k + 1..]).collect())
}

/// The exposures of a session of SkyCtl's that takes several in turn, the shortest first: seconds, and the stacks. A folder without
/// `lane-...` folders has none. The times are from the recorder's notes: the headers of the stacks can have that of another lane.
fn lanes(dir: &Path) -> Vec<(Option<f64>, Vec<PathBuf>)> {
    let folders: Vec<PathBuf> = inside(dir).into_iter().filter(|p| p.is_dir() && name_of(p).starts_with("lane-")).collect();
    if folders.is_empty() {
        return vec![];
    }
    let notes =
        recorded(dir).and_then(|d| std::fs::read(d.join("session.json")).ok()).and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok());
    let told = |folder: &Path| {
        let lane = name_of(folder);
        // the folder's name has only letters that are safe in one
        let plain = |s: &str| s.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_lowercase();
        let all = notes.as_ref()?["details"]["lanes"].as_array()?;
        let l = all.iter().find(|l| l["name"].as_str().is_some_and(|n| plain(n) == plain(lane.trim_start_matches("lane-"))))?;
        l["exposure_us"].as_f64().map(|v| v / 1e6)
    };
    let stacks = |folder: &Path| {
        let mut v: Vec<PathBuf> =
            inside(folder).into_iter().filter(|p| is_fits(p) && name_of(p).starts_with("stack_") && cycle(p).is_some()).collect();
        v.sort();
        v
    };
    let mut all: Vec<_> = folders.iter().map(|f| (told(f), stacks(f), f)).filter(|l| !l.1.is_empty()).collect();
    if all.iter().any(|l| l.0.is_none()) {
        // without notes the brightness has to tell
        let light = brightness(&all.iter().map(|l| l.1[0].as_path()).collect::<Vec<_>>());
        let mut order: Vec<_> = light.into_iter().zip(all).collect();
        order.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1 .2.cmp(b.1 .2)));
        all = order.into_iter().map(|l| l.1).collect();
        return all.into_iter().map(|l| (None, l.1)).collect();
    }
    all.sort_by(|a, b| a.0.unwrap_or(0.0).total_cmp(&b.0.unwrap_or(0.0)).then_with(|| a.2.cmp(b.2)));
    all.into_iter().map(|l| (l.0, l.1)).collect()
}

/// How bright stacks of one round are beside each other. The recorder writes 0 where a long exposure is too bright, which is most of the
/// Sun: only what all of them have is compared.
fn brightness(stacks: &[&Path]) -> Vec<f64> {
    const FEWEST: usize = 500;
    let all: Vec<Vec<f32>> = stacks.iter().map(|p| picture::read(p).map_or(vec![], |p| p.2)).collect();
    let n = all.iter().map(Vec::len).min().unwrap_or(0);
    let step = (n / 200_000).max(1);
    let shared: Vec<usize> = (0..n).step_by(step).filter(|i| all.iter().all(|d| d[*i] > 0.0 && d[*i].is_finite())).collect();
    let sum = |d: &Vec<f32>| -> f64 {
        let valid = |v: &f32| if v.is_finite() { *v as f64 } else { 0.0 };
        match (d.is_empty(), shared.len() >= FEWEST && all.iter().all(|x| x.len() == n)) {
            (true, _) => f64::MAX,
            (_, true) => shared.iter().map(|i| valid(&d[*i])).sum(),
            _ => d.iter().map(valid).sum::<f64>() / d.len() as f64,
        }
    };
    all.iter().map(sum).collect()
}

/// The longer exposures of the same round, and how many times longer each one is.
fn longer(stack: &Path) -> Vec<Exposure> {
    let Some(session) = stack.parent().filter(|p| name_of(p).starts_with("lane-")).and_then(Path::parent) else { return vec![] };
    let all = lanes(session);
    let Some((first, _)) = all.first() else { return vec![] };
    let round = cycle(stack);
    let same = |l: &(Option<f64>, Vec<PathBuf>)| {
        let times = l.0.zip(*first).map(|(a, b)| a / b).filter(|t| t.is_finite());
        l.1.iter().find(|p| cycle(p) == round).map(|p| Exposure { source: p.clone(), times })
    };
    all[1..].iter().filter_map(same).collect()
}

/// What is read from one stack and its notes, before anything is decided.
#[derive(Clone)]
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
    /// A small copy when the Sun is in the picture, to see how the field turns.
    small: Option<Arc<Reduced>>,
    colored: bool,
    /// Made of a handful of frames: a rough picture of a video that is not stacked yet.
    rough: bool,
    /// Its brightness in red, green and blue.
    tint: Option<[f64; 3]>,
    /// The sky in the three colors.
    dark: Option<[f64; 3]>,
    /// The edge of a planet.
    outline: Option<Outline>,
    /// To see which way up a planet or a whole Moon is.
    halves: Option<Halves>,
    /// The brightness near the Sun's edge, and how many degrees of it are missing.
    rim: Option<(f64, usize)>,
    /// The measures of what is left of the Sun, when a part of its edge is missing.
    left: Option<Measure>,
}

/// A picture made smaller by averaging `k` x `k` pixels. Hundreds of them are kept, so each value has 16 bits, in parts of `most`.
struct Reduced {
    /// Where its first pixel is in the whole picture.
    at: (f64, f64),
    k: usize,
    w: usize,
    h: usize,
    most: f32,
    data: Vec<u16>,
}

impl Reduced {
    fn new(w: usize, h: usize, d: &[f32], k: usize, at: (f64, f64)) -> Reduced {
        let (sw, sh) = (w / k, h / k);
        let mean = |i: usize| (0..k).map(|y| d[(i / sw * k + y) * w + i % sw * k..][..k].iter().sum::<f32>()).sum::<f32>() / (k * k) as f32;
        let data: Vec<f32> = (0..sw * sh).map(mean).collect();
        let most = data.iter().copied().filter(|v| v.is_finite()).fold(f32::MIN_POSITIVE, f32::max);
        Reduced { at, k, w: sw, h: sh, most, data: data.into_iter().map(|v| (v / most * 65535.0).round() as u16).collect() }
    }

    fn data(&self) -> Vec<f32> {
        self.data.iter().map(|v| *v as f32 / 65535.0 * self.most).collect()
    }

    /// The features of the disc at this place of the large picture.
    fn disc(&self, d: Disc) -> disc_roll::Disc {
        let at = |v: f64| (v - (self.k - 1) as f64 / 2.0) / self.k as f64;
        disc_roll::Disc::new(self.w, self.h, &self.data(), at(d.x - self.at.0), at(d.y - self.at.1), d.r / self.k as f64)
    }

    /// The same for a disc that is not in the picture as a whole.
    fn part(&self, d: Disc, turned: bool) -> Option<disc_roll::part::Part> {
        let at = |v: f64| (v - (self.k - 1) as f64 / 2.0) / self.k as f64;
        disc_roll::part::Part::new((self.w, self.h), &self.data(), (at(d.x - self.at.0), at(d.y - self.at.1), d.r / self.k as f64), turned)
    }
}

/// The part of the recorder's notes file that matters here.
#[derive(Default)]
struct Notes {
    disc: Option<Disc>,
    turned: bool,
}

/// Where the recorder's notes about a stack are: the stacks are in "stacks" in its folder, and else where the recordings are.
fn notes_file(source: &Path, stack: &Path) -> Option<PathBuf> {
    let folder = stack.strip_prefix(source.join("stacks")).ok()?.parent()?;
    Some(source.join(folder).join(name_of(stack).trim_start_matches("stack_")).with_extension("json"))
}

fn notes(source: &Path, stack: &Path) -> Notes {
    let Some(v) = notes_file(source, stack).and_then(|f| std::fs::read(f).ok()).and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
    else {
        return Notes::default();
    };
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
    let near = noted.is_none_or(|n| (fit.pos.x - n.x).hypot(fit.pos.y - n.y) < NEAR * n.r && (fit.radius / n.r - 1.0).abs() < 0.05);
    (near && fit.rms < 6.0).then_some(Disc { x: fit.pos.x, y: fit.pos.y, r: fit.radius, fitted: true })
}

/// The least side of a picture that can be judged and aligned. Those of planets are often cut out around them.
const LEAST: usize = 200;
const LEAST_PLANET: usize = 80;
/// An edge of which less was found than this is looked for again without a guess: something may cover the rest.
const SEEN: f64 = 0.7;
/// It is taken when it has so many times the points.
const MORE: f64 = 1.5;
/// How far the disc can be from where the recorder's tracker held it, in radii: a cloud's edge can pass for a limb.
const NEAR: f64 = 0.08;

/// The radii in which a disc is looked for: from a small whole one to the edge of one that is much larger than the picture.
fn radii(w: usize, h: usize, known: Option<f64>) -> (f64, f64) {
    known.map_or((0.08 * w.min(h) as f64, 2.5 * w.max(h) as f64), |r| (0.95 * r, 1.05 * r))
}

/// The disc in a picture where a part of it may be covered or dark, and the points of its edge. `first` was found with a guess, `known` is
/// about its radius, and with `held` it cannot be far from there.
fn look_closer(
    (w, h): (usize, usize),
    d: &[f32],
    first: Option<Circle>,
    known: Option<f64>,
    held: Option<Disc>,
) -> (Option<Circle>, Vec<(f64, f64)>) {
    let edge = first.map(|c| limb_align::edge(w, h, d, c)).unwrap_or_default();
    let fit = first.and_then(|c| limb_align::fit(&edge, c, None));
    if fit.as_ref().is_some_and(|f| limb_align::seen(w, h, f) >= SEEN) {
        return (first, edge);
    }
    let near = |c: &Circle| held.is_none_or(|n| (c.x - n.x).hypot(c.y - n.y) < NEAR * n.r);
    match limb_align::find(w, h, d, radii(w, h, known)) {
        Some((f, points)) if near(&f.circle) && f.used as f64 > MORE * fit.map_or(0, |f| f.used) as f64 => (Some(f.circle), points),
        _ => (first, edge),
    }
}

/// The usual brightness just inside the edge of the Sun, and how many degrees in a row are dark there: the Moon is before them.
fn rim(w: usize, h: usize, d: &[f32], c: Circle) -> Option<(f64, usize)> {
    let at = |a: usize, r: f64| {
        let (s, k) = (a as f64).to_radians().sin_cos();
        let (x, y) = (c.x + r * c.r * k, c.y + r * c.r * s);
        (x >= 0.0 && y >= 0.0 && x < w as f64 - 0.5 && y < h as f64 - 0.5).then(|| d[y.round() as usize * w + x.round() as usize] as f64)
    };
    let mean = |a: usize| -> Option<f64> { (0..4).map(|k| at(a, 0.92 + 0.01 * k as f64)).sum::<Option<f64>>().map(|s| s / 4.0) };
    let mut all: Vec<f64> = (0..360).filter_map(mean).collect();
    if all.len() < 20 {
        return None;
    }
    all.sort_by(f64::total_cmp);
    let floor = 0.3 * all[(all.len() - 1) * 49 / 50];
    let lit = &all[all.partition_point(|v| *v <= floor)..];
    let dark: Vec<bool> = (0..360).map(|a| mean(a).is_some_and(|v| v < floor)).collect();
    let (mut run, mut most) = (0, 0);
    for a in 0..720 {
        run = if dark[a % 360] { run + 1 } else { 0 };
        most = most.max(run.min(360));
    }
    // the upper half: near the ends of a crescent a part of the band is covered
    Some((*lit.get(lit.len() * 3 / 4)?, most))
}

/// What the pictures of a folder show, if nobody said it: by their names, or else by the first one.
fn guess(source: &Path, dir: &Path, files: &[PathBuf]) -> Subject {
    let name = |p: Option<&Path>| p.and_then(Path::file_name).unwrap_or_default().to_string_lossy().to_string();
    if source != dir {
        // a day of SkyCtl's is in a folder with the name of what was recorded
        return Subject::named(&[name(Some(dir))]).unwrap_or_default();
    }
    let Some(first) = files.first() else { return Subject::Sun };
    let object = picture::cards(first).into_iter().find(|c| c.0 == "OBJECT").map(|c| c.1).unwrap_or_default();
    let named = Subject::named(&[object, name(Some(dir)), name(dir.parent()), name(Some(first))]);
    let small_and_colored = || {
        let (w, h, d) = picture::read_all(first).ok()?;
        (d.len() > w * h).then(|| picture::grey(w * h, d)).and_then(|d| limb_align::outline(w, h, &d)).filter(|o| o.r < 0.3 * w.min(h) as f64)
    };
    named.unwrap_or_else(|| if small_and_colored().is_some() { Subject::Planet } else { Subject::Sun })
}

/// `loose`: a picture from any program, in any folder.
fn read_one(source: &Path, path: &Path, loose: bool, subject: Subject) -> Result<Read> {
    // most of a large picture may be sky: only what is around the light is looked at
    let full = std::cell::Cell::new((0, 0));
    let ((w, h, all), cut) = picture::read_part(path, &|w, h, d| {
        full.set((w, h));
        part::lit(w, h, d).filter(|_| subject != Subject::Planet)
    })?;
    let full = full.get();
    let corner = cut.map_or((0.0, 0.0), |c| (c.x as f64, c.y as f64));
    ensure!(w.min(h) >= if subject == Subject::Planet { LEAST_PLANET } else { LEAST }, "only {w} x {h} pixels");
    let colored = all.len() > w * h;
    // the brightest color must not be cut off
    let bright = |d: &[f32]| d.iter().copied().filter(|v| v.is_finite()).fold(0.0f32, f32::max);
    let mut top = bright(&all);
    let apart =
        color_align::against_green(w, h, &all).filter(|a| a.iter().any(Option::is_some)).map(|a| a.map(|s| s.map_or((0.0, 0.0), |s| (s.x, s.y))));
    let dark = colored.then(|| [0, 1, 2].map(|c| subject::usual_sky(&all[c * w * h..][..w * h])));
    let (data, over, tint) = if colored {
        let light = sunlapse_develop::grey(&all, w * h);
        let most = bright(&light);
        let tint = subject::tint(&all, &light, most);
        drop(all);
        (light, top / most.max(1e-9), tint)
    } else {
        (all, 1.0, None)
    };
    let cards = picture::cards(path);
    let card = |k: &str| cards.iter().find(|c| c.0 == k).map(|c| c.1.as_str());
    let obs = card("DATE-OBS").unwrap_or("").to_string();
    let header = folder::header_time(&cards);
    ensure!(loose || header.is_some(), "no DATE-OBS in the header");
    let kept = card("KEPTBRIT").and_then(|v| v.parse().ok());
    let told = measure::from_cards(&cards);
    let guess = loose && told.is_none();
    let mut measure = told.filter(|_| subject == Subject::Sun);
    let mut n = if loose { Notes::default() } else { notes(source, path) };
    n.disc = n.disc.map(|d| Disc { x: d.x - corner.0, y: d.y - corner.1, ..d });
    let (mut near, mut edge, mut outline, mut halves, mut sun_rim, mut left) = (None, vec![], None, None, None, None);
    match subject {
        Subject::Sun => {
            let first = fit_disc(w, h, &data, bright(&data), n.disc).or(n.disc);
            (near, edge) = look_closer((w, h), &data, first.map(|d| Circle { x: d.x, y: d.y, r: d.r }), n.disc.map(|d| d.r), n.disc);
            // the first guess can be some pixels away, where the Sun is darker
            sun_rim = near.and_then(|c| rim(w, h, &data, limb_align::fit(&edge, c, None).map_or(c, |f| f.circle)));
            // with much sky around a small disc, the sky would count as the usual brightness
            let small = near.map(|c| Part::around(w, h, c.x, c.y, 1.05 * c.r)).filter(|p| 2 * (p.2 - p.0) * (p.3 - p.1) < w * h);
            measure = measure.or_else(|| match small {
                Some(Part(x, y, right, down)) => {
                    let c = part::Cut { x, y, w: right - x, h: down - y };
                    measure::measure(c.w, c.h, &c.take((w, h), &data), kept, false)
                }
                None => measure::measure(w, h, &data, kept, false),
            });
            left = near.filter(|_| sun_rim.is_some_and(|r| r.1 >= BITE)).and_then(|c| what_is_left(w, h, &data, c));
        }
        Subject::Moon => {
            let sky = subject::sky(&data);
            let above: Vec<f32> = data.iter().map(|v| v - sky).collect();
            (near, edge) = look_closer((w, h), &above, None, n.disc.map(|d| d.r), None);
            let part = near.map_or(Part(0, 0, w, h), |c| Part::around(w, h, c.x, c.y, c.r));
            let m = subject::measure(w, &data, part, sky, near.map_or(w as f64, |c| c.r));
            (measure, top) = (m.map(|m| m.0), m.map_or(top, |m| m.1 * over));
            halves = near.filter(|c| is_within(w, h, *c)).map(|c| Halves::new(w, h, &data, (c.x, c.y), c.r));
        }
        Subject::Planet => {
            outline = limb_align::outline(w, h, &data);
            if let Some(o) = &outline {
                let m = subject::measure(w, &data, Part::around(w, h, o.x, o.y, 2.6 * o.r), subject::sky(&data), o.r);
                (measure, top) = (m.map(|m| m.0), m.map_or(top, |m| m.1 * over));
                halves = Some(Halves::new(w, h, &data, (o.x, o.y), 1.6 * o.r));
            }
        }
    }
    let free_radius = near.and_then(|c| limb_align::fit(&edge, c, None)).map(|f| f.circle.r);
    let whole = near.filter(|c| subject == Subject::Sun && is_within(w, h, *c));
    let small = near.filter(|_| subject == Subject::Sun).map(|c| Arc::new(Reduced::new(w, h, &data, ((c.r / 150.0) as usize).max(1), corner)));
    // from here on places are those in the whole picture
    let near = near.map(|c| Circle { x: c.x + corner.0, y: c.y + corner.1, ..c });
    edge.iter_mut().for_each(|p| *p = (p.0 + corner.0, p.1 + corner.1));
    let disc = near.map(|c| Disc { x: c.x, y: c.y, r: c.r, fitted: false });
    // guessed from a whole disc, a band along the tiles' edge is mostly the Sun's own structure moving over that place; the recorder's own
    // number for the band still counts
    if let Some(m) = measure.as_mut().filter(|_| whole.is_some()) {
        m.border_img = None;
    }
    // these look for the tiles of SkyCtl's stacker, which pictures of other programs do not have
    if let Some(m) = measure.as_mut().filter(|_| guess) {
        (m.border_img, m.quilt_img) = (None, None);
    }
    let more = if loose { vec![] } else { longer(path) };
    let lane = path.parent().filter(|p| name_of(p).starts_with("lane-"));
    let mut name = path.file_stem().unwrap_or_default().to_string_lossy().to_string();
    let mut clock = clock_in(&name).unwrap_or("").to_string();
    if let Some(session) = lane.and_then(Path::parent) {
        // every session has a first round
        name = format!("{}_c{:03}", name_of(session), cycle(path).unwrap_or(0));
        clock.clear();
    }
    if clock.is_empty() && !loose {
        clock = header.map(folder::local_clock).unwrap_or_default();
    }
    Ok(Read {
        frame: Frame {
            clock,
            source: path.to_path_buf(),
            obs,
            time: header.unwrap_or(0.0),
            size: Size { w: full.0 as u32, h: full.1 as u32 },
            quality: Quality {
                level: measure.map_or(0.0, |m| m.level),
                sharp: measure.map_or(0.0, |m| m.sharp),
                peak: top as f64,
                ..Quality::default()
            },
            disc,
            segment: 0,
            rotate: false,
            roll: 0.0,
            apart,
            verdict: Verdict::keep(),
            way: None,
            part: None,
            name,
            more,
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
        colored,
        rough: card("NFRAMES").and_then(|v| v.parse::<usize>().ok()).is_some_and(|n| n <= ROUGH),
        tint,
        dark,
        outline,
        halves,
        rim: sun_rim,
        left,
    })
}

/// Whether the whole disc is in the picture.
/// The size of a file and when it was changed.
type Stamp = Option<(u64, SystemTime)>;
/// By their files: the stamps of the file and of the notes about it, and what was read.
type Reads = HashMap<PathBuf, (Stamp, Stamp, Read)>;

/// What was read from the stacks of one day. While a day is still being recorded
/// it is judged again every time somebody looks at it, but only what is new has to be read, which is what takes long. In memory only, and
/// only for the last day.
struct Before {
    source: PathBuf,
    dir: PathBuf,
    subject: Subject,
    reads: Reads,
}

static BEFORE: Mutex<Option<Before>> = Mutex::new(None);

fn stamp(p: &Path) -> Stamp {
    let m = p.metadata().ok()?;
    Some((m.len(), m.modified().ok()?))
}

/// A stack as `read_one` reads it, or as it was read before when nothing has changed since.
fn read_again(source: &Path, path: &Path, loose: bool, subject: Subject, before: &Reads) -> Result<(Stamp, Stamp, Read)> {
    // from before the reading, so that a file that is still being written is read again
    let now = (stamp(path), notes_file(source, path).filter(|_| !loose).and_then(|f| stamp(&f)));
    if let Some((_, _, r)) = before.get(path).filter(|b| now.0.is_some() && (b.0, b.1) == now) {
        let mut r = r.clone();
        // the longer exposures of a round are stacked later
        r.frame.more = if loose { vec![] } else { longer(path) };
        return Ok((now.0, now.1, r));
    }
    Ok((now.0, now.1, read_one(source, path, loose, subject)?))
}

fn is_within(w: usize, h: usize, c: Circle) -> bool {
    crop::room(Size { w: w as u32, h: h as u32 }, c.x, c.y) > c.r * 0.99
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

#[derive(Clone, Default)]
pub struct Scan {
    pub frames: Vec<Frame>,
    pub cuts: Vec<Cut>,
    /// Files that could not be used, with the reason.
    pub skipped: Vec<(String, String)>,
    /// How they were put in order, when they are a folder of pictures and not a day of SkyCtl's.
    pub pictures: Option<Pictures>,
    pub subject: Subject,
    pub colored: bool,
    /// What red, green and blue have to be multiplied by for a natural color (see `subject::balance`).
    pub balance: Option<[f64; 3]>,
    /// How bright the sky around a planet is in red, green and blue, in the values of the stacks.
    pub sky: Option<[f64; 3]>,
    /// How the planet turns, if it is known which one it is.
    pub turning: Option<Turning>,
    /// The Moon was before the Sun.
    pub eclipse: bool,
    /// Where the Sun's axis points to in the first frame as it is prepared, in degrees from up, clockwise: to its south end, or to the north
    /// end when the picture is mirrored. It is seen by how the Sun turns, to a few degrees.
    pub axis: Option<f64>,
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
    let subject = rules.subject.unwrap_or_else(|| guess(source, dir, &files));
    let lock = || BEFORE.lock().unwrap_or_else(|e| e.into_inner());
    let before = lock().take().filter(|b| (&*b.source, &*b.dir, b.subject) == (source, dir, subject)).map(|b| b.reads).unwrap_or_default();
    let (done, stopped) = (AtomicUsize::new(0), AtomicBool::new(false));
    let results: Vec<_> = many::each(&files, many::at_once(files.first()), |p| {
        if stopped.load(Ordering::Relaxed) {
            return Err((String::new(), String::new()));
        }
        let r = read_again(source, p, loose, subject, &before).map(|r| (p.clone(), r));
        if !progress(done.fetch_add(1, Ordering::Relaxed) + 1, files.len()) {
            stopped.store(true, Ordering::Relaxed);
        }
        r.map_err(|e| (p.file_name().unwrap_or_default().to_string_lossy().to_string(), format!("{e:#}")))
    });
    let reads = results.iter().flatten().cloned().collect();
    *lock() = Some(Before { source: source.into(), dir: dir.into(), subject, reads });
    ensure!(!stopped.load(Ordering::Relaxed), "stopped");
    let (mut reads, mut skipped) = (vec![], left_out);
    for r in results {
        match r {
            Ok((_, (_, _, r))) => reads.push(r),
            Err(e) => skipped.push(e),
        }
    }
    ensure!(!reads.is_empty(), "none of the {} stacks could be read; the last one: {}", files.len(), skipped.last().map_or("", |s| &s.1));
    drop_other_scales(&mut reads, &mut skipped);
    if loose {
        drop_strays(&mut reads, &mut skipped, dir);
    }
    let pictures = loose.then(|| arrange(&mut reads, dir, rules));
    if !loose {
        reads.sort_by(|a, b| a.frame.time.total_cmp(&b.frame.time));
    }
    let eclipse = subject == Subject::Sun && is_eclipse(&reads);
    if eclipse {
        measure_eclipse(&mut reads);
    }
    grade(&mut reads, rules, subject, eclipse);
    if subject != Subject::Planet {
        fit_limbs(&mut reads, subject, eclipse);
    }
    let cuts = orientation(&mut reads, rules)?;
    if subject == Subject::Planet {
        settle_outlines(&mut reads);
    }
    // without times, the Sun's own rotation cannot be told from the field's; in an eclipse the Moon's edge would be taken for a feature
    let timed = pictures.as_ref().is_none_or(|p| p.by.has_times()) || rules.minutes.is_some();
    let axis = if timed && subject == Subject::Sun && !eclipse { field_rotation(&mut reads) } else { None };
    let colored = reads.iter().filter(|r| r.colored).count() * 2 > reads.len();
    let names = files.first().filter(|_| subject == Subject::Planet).map_or(vec![], |f| names_of(source, dir, f));
    let (known, turning) = (subject::color_of(&names), subject::turning_of(&names));
    let balance = natural_color(&reads, subject, known).filter(|_| colored);
    let sky = middle_of(reads.iter().filter(|r| r.frame.verdict.keep).filter_map(|r| r.dark)).filter(|_| colored && subject == Subject::Planet);
    let mut frames: Vec<Frame> = reads.into_iter().map(|r| r.frame).collect();
    if !rules.whole && subject != Subject::Planet {
        part::around_the_disc(&mut frames);
    }
    drop_bumps(&mut frames, rules);
    drop_misfits(&mut frames, rules);
    Ok(Scan { frames, cuts, skipped, pictures, subject, colored, balance, sky, turning, eclipse, axis })
}

/// Pictures without a time, when all others have one.
fn drop_strays(reads: &mut Vec<Read>, skipped: &mut Vec<(String, String)>, dir: &Path) {
    let missing = reads.iter().filter(|r| r.header.is_none()).count();
    let odd = if missing <= reads.len().div_ceil(20) && reads.len() >= 10 {
        // the headers tell the times: those without are the strays
        (0..reads.len()).filter(|i| reads[*i].header.is_none()).collect()
    } else {
        folder::strays(&reads.iter().map(|r| r.frame.name.as_str()).collect::<Vec<_>>(), dir)
    };
    for i in odd.into_iter().rev() {
        skipped.push((reads.remove(i).frame.name, "it does not tell when it was taken, as all others do".to_string()));
    }
}

/// Frames from another part of the sensor are aligned like the rest, but not those where the disc has another size: they are from another
/// camera, or with other optics or binning.
fn drop_other_scales(reads: &mut Vec<Read>, skipped: &mut Vec<(String, String)>) {
    let Some(usual) = crop::usual(reads.iter().map(|r| r.frame.size)) else { return };
    let radius = |r: &Read| r.free_radius.or(r.outline.as_ref().map(|o| o.r));
    let mut all: Vec<f64> = reads.iter().filter(|r| r.frame.size == usual).filter_map(radius).collect();
    all.sort_by(f64::total_cmp);
    let Some(r0) = all.get(all.len() / 2).copied() else { return };
    reads.retain(|r| {
        // a short piece of a large disc's edge does not tell its radius well
        let times = radius(r).filter(|_| r.frame.size != usual).map_or(1.0, |x| x / r0);
        let same = (0.8..1.25).contains(&times);
        if !same {
            let Size { w, h } = r.frame.size;
            skipped.push((r.frame.name.clone(), format!("{w} x {h} pixels, and the disc in it is {times:.2} times as large as in the others")));
        }
        same
    });
}

/// From the brightest frames: an eclipsed Moon is red by itself.
fn natural_color(reads: &[Read], subject: Subject, known: Option<[f64; 3]>) -> Option<[f64; 3]> {
    let kept: Vec<&Read> = reads.iter().filter(|r| r.frame.verdict.keep && r.tint.is_some()).collect();
    let sum = |r: &Read| r.tint.map_or(0.0, |t| t.iter().sum::<f64>());
    let most = kept.iter().map(|r| sum(r)).fold(0.0, f64::max);
    let bright = middle_of(kept.iter().filter(|r| sum(r) > 0.6 * most).filter_map(|r| r.tint))?;
    Some(subject::balance(bright, subject, known))
}

/// The median of each of three values.
fn middle_of(all: impl Iterator<Item = [f64; 3]>) -> Option<[f64; 3]> {
    let all: Vec<[f64; 3]> = all.collect();
    (!all.is_empty()).then(|| {
        [0, 1, 2].map(|c| {
            let mut v: Vec<f64> = all.iter().map(|t| t[c]).collect();
            v.sort_by(f64::total_cmp);
            v[v.len() / 2]
        })
    })
}

/// Where the name of what was recorded can be: the picture's header, its folder, the one around that, and the file.
fn names_of(source: &Path, dir: &Path, first: &Path) -> Vec<String> {
    let name = |p: Option<&Path>| p.and_then(Path::file_name).unwrap_or_default().to_string_lossy().to_string();
    let cards = picture::cards(first);
    let card = |k: &str| cards.iter().find(|c| c.0 == k).map(|c| c.1.clone()).unwrap_or_default();
    vec![card("OBJECT"), name(Some(dir)), name(Some(source)), name(dir.parent()), name(Some(first)), card("ORIGFILE")]
}

/// So many degrees of its edge are missing when the Moon is before the Sun, or a cloud.
const BITE: usize = 15;

/// Whether the Moon covers a part of the Sun's edge in some frames one after the other. A cloud also hides it, but its shade is not as dark.
fn is_eclipse(reads: &[Read]) -> bool {
    const FRAMES: usize = 3;
    // what is left of the Sun is as bright as ever, but through a thick cloud its edge is dark, and in pieces by the noise
    let usual = crate::session::median(reads.iter().filter_map(|r| r.rim).map(|x| x.0).collect());
    let bitten: Vec<bool> = reads.iter().map(|r| r.rim.is_some_and(|x| x.0 > 0.5 * usual && (BITE..350).contains(&x.1))).collect();
    bitten.windows(FRAMES).any(|w| w.iter().all(|b| *b))
}

/// In an eclipse, the usual measures would take the Moon for a cloud: only what is left of the Sun counts, and its light near the edge.
fn measure_eclipse(reads: &mut [Read]) {
    let n = many::at_once(reads.first().map(|r| &r.frame.source));
    many::change(reads, n, |r| {
        let (Some(c), Some((level, _))) = (r.near, r.rim) else { return };
        let left = r.left.or_else(|| {
            let ((w, h, d), at) = read_lit(&r.frame.source).ok()?;
            what_is_left(w, h, &d, Circle { x: c.x - at.0, y: c.y - at.1, ..c })
        });
        r.measure = left.map(|m| Measure { level, ..m });
        (r.frame.quality.level, r.frame.quality.sharp) = r.measure.map_or((0.0, 0.0), |m| (m.level, m.sharp));
    });
}

/// The measures of the part of the Sun that the Moon leaves.
fn what_is_left(w: usize, h: usize, d: &[f32], c: Circle) -> Option<Measure> {
    subject::measure(w, d, Part::around(w, h, c.x, c.y, c.r), subject::sky(d), c.r).map(|m| m.0)
}

/// The part of a picture that has the light, in grey, and where it begins.
fn read_lit(p: &Path) -> Result<(picture::Pixels, (f64, f64))> {
    let ((w, h, d), cut) = picture::read_part(p, &part::lit)?;
    Ok(((w, h, picture::grey(w * h, d)), cut.map_or((0.0, 0.0), |c| (c.x as f64, c.y as f64))))
}

/// Frames before and after one that it is compared with, together.
const NEIGHBOURS: usize = 15;

/// Below this part of the day's usual light a frame of an eclipsed Sun is not made better by its neighbors: they are clouds as well.
const LEAST_LIGHT: f64 = 0.6;

/// In an eclipse of the Moon its light goes down a thousandfold in an hour, and that is what the video is about. So a frame is compared
/// with those around it that have the same exposure: a cloud still stands out. The brightness of the frames is only evened by as much.
///
/// In an eclipse of the Sun its light stays, but the edge of the Moon comes and goes, which counts as sharpness. And nobody can record it
/// again: a long stretch of thin, even haze is used, because its brightness can be evened, while a single cloud is left out.
fn by_neighbours(reads: &mut [Read], subject: Subject) {
    let kind = |r: &Read| (r.exposure_us.map(|e| e.round() as i64), r.gain.map(|g| (g * 10.0).round() as i64));
    let of = |some: &mut dyn Iterator<Item = &Read>, f: fn(&Measure) -> f64| {
        let mut v: Vec<f64> = some.filter_map(|r| r.measure.as_ref()).map(f).collect();
        v.sort_by(f64::total_cmp);
        v.get(v.len() / 2).copied().filter(|v| *v > 0.0)
    };
    let usual: Vec<Option<[f64; 3]>> = (0..reads.len())
        .map(|i| {
            let mut near: Vec<usize> = (0..reads.len()).filter(|k| reads[*k].measure.is_some() && kind(&reads[*k]) == kind(&reads[i])).collect();
            let day = of(&mut near.iter().map(|k| &reads[*k]), |m| m.level)?;
            near.sort_by_key(|k| k.abs_diff(i));
            near.truncate(NEIGHBOURS);
            let mid = |f: fn(&Measure) -> f64| of(&mut near.iter().map(|k| &reads[*k]), f);
            let level = if subject == Subject::Sun { mid(|m| m.level)?.max(LEAST_LIGHT * day) } else { mid(|m| m.level)? };
            Some([level, mid(|m| m.sharp)?, mid(|m| m.noise)?])
        })
        .collect();
    for (r, u) in reads.iter_mut().zip(usual) {
        if let (Some(m), Some([level, sharp, noise])) = (r.measure.as_mut(), u) {
            (m.level, m.sharp, m.noise) = (m.level / level, m.sharp / sharp, m.noise / noise);
            if subject == Subject::Moon {
                r.frame.quality.level = m.level;
            }
        }
    }
}

/// So many of the frames where the disc is at nearly the same place tell what is usual there.
const SAME_PLACE: usize = 61;

/// A band along the edge of the tiles is guessed from the picture, on the grid where the stacker laid them. The edge of the Sun itself gives
/// such a step as well, and how large it is depends on where it lies on that grid: after a meridian flip it is another one for the whole half of
/// a day. So what is usual for frames with the disc at the same place is not held against them.
fn even_bands(reads: &mut [Read]) {
    let bands: Vec<Option<(limb_align::Circle, f64)>> = reads.iter().map(|r| r.near.zip(r.measure.as_ref().and_then(|m| m.border_img))).collect();
    let mid = |mut v: Vec<f64>| {
        v.sort_by(f64::total_cmp);
        v.get(v.len() / 2).copied()
    };
    let Some(all) = mid(bands.iter().flatten().map(|b| b.1).collect()) else { return };
    for (r, own) in reads.iter_mut().zip(&bands) {
        let Some((c, band)) = own else { continue };
        let mut near: Vec<(f64, f64)> = bands.iter().flatten().map(|(o, b)| ((o.x - c.x).hypot(o.y - c.y), *b)).collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        near.truncate(SAME_PLACE);
        let usual = mid(near.into_iter().map(|n| n.1).collect()).unwrap_or(all);
        if let Some(m) = r.measure.as_mut().filter(|_| usual > all && all > 0.0) {
            m.border_img = Some(band * all / usual);
        }
    }
}

/// So many stacks of one kind are enough to be judged among themselves.
const KIND: usize = 5;
/// A stack of no more frames than this is a rough one.
const ROUGH: usize = 12;

fn judge(measures: impl Iterator<Item = Option<Measure>>, reads: &[Read]) -> Vec<Option<measure::Grade>> {
    let input: Vec<GradeInput> = measures.zip(reads).map(|(measure, r)| GradeInput { measure, exposure_us: r.exposure_us, gain: r.gain }).collect();
    measure::grade_folder(&input)
}

fn judge_all(reads: &[Read]) -> Vec<Option<measure::Grade>> {
    // the noise of a rough picture looks sharp: beside it every real stack would be called soft, so each kind is judged among its own
    let rough = reads.iter().filter(|r| r.rough).count();
    if rough.min(reads.len() - rough) < KIND {
        return judge(reads.iter().map(|r| r.measure), reads);
    }
    let of = |rough: bool| judge(reads.iter().map(|r| if r.rough == rough { r.measure } else { None }), reads);
    of(true).into_iter().zip(of(false)).map(|(a, b)| a.or(b)).collect()
}

fn grade(reads: &mut [Read], rules: &Rules, subject: Subject, eclipse: bool) {
    let around = subject == Subject::Moon || eclipse;
    if around {
        by_neighbours(reads, subject);
    }
    let first = judge_all(reads);
    even_bands(reads);
    // it only takes back what was called patchy: nothing is judged harder for it
    let again = judge_all(reads);
    let grades: Vec<_> = first.into_iter().zip(again).map(|(a, b)| if a.as_ref().is_some_and(|g| g.grade == "patchy") { b } else { a }).collect();
    let mut levels: Vec<f64> = reads.iter().filter_map(|r| r.measure.as_ref()).map(|m| m.level).collect();
    levels.sort_by(f64::total_cmp);
    let normal = levels.get(levels.len() / 2).copied().unwrap_or(0.0);
    for (r, g) in reads.iter_mut().zip(grades) {
        let (Some(g), Some(m)) = (g, &r.measure) else { continue };
        let (grade, mut reason) = really_dark(g.grade, &g.reason, m.level / normal);
        if around {
            reason =
                reason.replace("of this folder's median", "of the frames around it").replace("this folder's median", "that of the frames around it");
        }
        if leaves_out(rules, grade, r.rough) {
            r.frame.verdict = Verdict::auto(format!("{grade}: {reason}"));
        }
        r.frame.quality.grade = grade.to_string();
        r.frame.quality.score = g.quality;
        r.frame.quality.reason = reason;
    }
}

/// A few frames of a video are enough to see that it is dark, but not that the stack of all its frames will be bad: such a one stays in, and is
/// marked.
fn leaves_out(rules: &Rules, grade: &str, rough: bool) -> bool {
    rules.discard.iter().any(|d| d == grade) && (!rough || grade == "dark")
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
/// Where a part of the disc is `covered`, or dark as on the Moon, a frame without one gets a second look now that the radius is known.
fn fit_limbs(reads: &mut [Read], subject: Subject, covered: bool) {
    let mut all: Vec<f64> = reads.iter().filter(|r| r.frame.verdict.keep).filter_map(|r| r.free_radius).collect();
    all.sort_by(f64::total_cmp);
    let radius = all.get(all.len() / 2).copied();
    if let Some(r0) = radius.filter(|_| covered || subject == Subject::Moon) {
        // also away from where the tracker held it: it may have followed what is left of the disc
        let n = many::at_once(reads.first().map(|r| &r.frame.source));
        many::change(reads, n, |r| {
            if !r.frame.verdict.keep {
                return;
            }
            let (w, h) = (r.frame.size.w as usize, r.frame.size.h as usize);
            let fit = r.near.and_then(|c| limb_align::fit(&r.edge, c, radius));
            if fit.as_ref().is_some_and(|f| limb_align::seen(w, h, f) >= SEEN) {
                return;
            }
            let Ok(((w, h, mut d), at)) = read_lit(&r.frame.source) else { return };
            let sky = subject::sky(&d);
            d.iter_mut().for_each(|v| *v -= sky);
            match limb_align::find(w, h, &d, radii(w, h, Some(r0))) {
                Some((f, points)) if f.used > fit.map_or(0, |f| f.used) => {
                    let c = f.circle;
                    r.near = Some(Circle { x: c.x + at.0, y: c.y + at.1, ..c });
                    r.edge = points.into_iter().map(|p| (p.0 + at.0, p.1 + at.1)).collect();
                }
                _ => {}
            }
        });
    }
    for r in reads.iter_mut() {
        let fit = radius.and(r.near).and_then(|c| limb_align::fit(&r.edge, c, radius));
        match fit {
            Some(f) => r.frame.disc = Some(Disc { x: f.circle.x, y: f.circle.y, r: f.circle.r, fitted: true }),
            None if r.frame.verdict.keep => r.frame.verdict = Verdict::auto(format!("no limb: {}'s edge was not found", subject.called())),
            None => {}
        }
        r.edge = vec![];
    }
}

/// Places the planet in every frame by its outline, whatever shape that has (see `limb_align::settle`).
fn settle_outlines(reads: &mut [Read]) {
    // farther than this from the common shape, in pixels and in times of what is usual, it is not the planet alone
    const OFF: (f64, f64) = (1.5, 4.0);
    let turned: Vec<Option<Outline>> = reads
        .iter_mut()
        .map(|r| {
            let (f, mut o) = (&r.frame, r.outline.take()?);
            if f.rotate {
                let back = |(x, y): (f64, f64)| (f.size.w as f64 - 1.0 - x, f.size.h as f64 - 1.0 - y);
                (o.x, o.y) = back((o.x, o.y));
                o.points.iter_mut().for_each(|p| *p = back(*p));
            }
            Some(o)
        })
        .collect();
    let places = limb_align::settle(&turned);
    let middle = |mut v: Vec<f64>| {
        v.sort_by(f64::total_cmp);
        v.get(v.len() / 2).copied().unwrap_or(0.0)
    };
    let (r0, usual) = (middle(turned.iter().flatten().map(|o| o.r).collect()), middle(places.iter().flatten().map(|p| p.2).collect()));
    for (r, p) in reads.iter_mut().zip(places) {
        let f = &mut r.frame;
        match p.filter(|p| p.2 < (OFF.1 * usual).max(OFF.0)) {
            Some((x, y, _)) => {
                let (x, y) = if f.rotate { (f.size.w as f64 - 1.0 - x, f.size.h as f64 - 1.0 - y) } else { (x, y) };
                f.disc = Some(Disc { x, y, r: r0, fitted: true });
            }
            None if f.verdict.keep => f.verdict = Verdict::auto("no limb: the planet's outline is not clear, or cut off".into()),
            None => {}
        }
    }
}

fn small(f: &Frame, step: usize) -> Result<Small> {
    let (w, h, d) = picture::read(&f.source)?;
    Ok(Small::new(w, h, &d, step))
}

/// The best frame of the few nearest to a cut.
fn witness<'a>(frames: impl Iterator<Item = &'a Read>) -> Option<&'a Frame> {
    frames.filter(|r| r.frame.verdict.keep).take(6).map(|r| &r.frame).max_by(|a, b| a.quality.sharp.total_cmp(&b.quality.sharp))
}

/// The same for a planet or a whole Moon, whose features tell in every frame which way up it is.
fn orientation_of_small(reads: &mut [Read], rules: &Rules) -> Vec<Cut> {
    let halves: Vec<Option<&Halves>> = reads.iter().map(|r| r.halves.as_ref().filter(|_| r.frame.verdict.keep)).collect();
    let turns = orient::half_turns(&halves);
    let (mut cuts, mut segment) = (vec![], 0);
    for i in 0..reads.len() {
        if i > 0 && turns[i].0 != turns[i - 1].0 {
            segment += 1;
            let (a, b) = (reads[i - 1].frame.clock.clone(), reads[i].frame.clock.clone());
            cuts.push(Cut { before: a, after: b, same: turns[i].1, turned: -turns[i].1, flip: Some(true) });
        }
        reads[i].frame.segment = segment;
    }
    let last = turns.last().is_some_and(|t| t.0);
    for (r, (t, _)) in reads.iter_mut().zip(&turns) {
        r.frame.rotate = match (&rules.rotate_after, rules.orient) {
            (_, Orient::Off) => false,
            (Some(at), _) => is_from(&r.frame.clock, at),
            (None, Orient::Before) => *t,
            (None, Orient::After) => *t != last,
        };
    }
    if rules.rotate_after.is_some() || rules.orient == Orient::Off {
        vec![]
    } else {
        cuts
    }
}

fn orientation(reads: &mut [Read], rules: &Rules) -> Result<Vec<Cut>> {
    if reads.iter().filter(|r| r.halves.is_some()).count() * 2 > reads.len() {
        return Ok(orientation_of_small(reads, rules));
    }
    let size = crop::usual(reads.iter().map(|r| r.frame.size)).expect("at least one frame");
    let step = reads.iter().map(|r| Small::step(r.frame.size.w as usize, r.frame.size.h as usize)).max().unwrap_or(1);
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
            let m = Match::compare(&small(a, step)?, &small(b, step)?);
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
/// The time of day in the name of a stack of SkyCtl's.
fn clock_in(name: &str) -> Option<&str> {
    name.split('_').find(|p| p.len() == 6 && p.bytes().all(|b| b.is_ascii_digit()))
}

/// The time of day of a stack, HHMMSS, without looking at its picture.
pub fn clock_of(p: &Path) -> Option<String> {
    let name = p.file_stem()?.to_string_lossy().to_string();
    let told = || folder::header_time(&picture::cards(p)).map(folder::local_clock).filter(|c| !c.is_empty());
    clock_in(&name).map(String::from).or_else(told)
}

fn is_from(clock: &str, at: &str) -> bool {
    match (clock.len() == 6, clock.parse::<u32>(), at.parse::<u32>()) {
        (false, Ok(c), Ok(a)) => c >= a,
        _ => clock >= at,
    }
}

/// Measures how the field turns. It comes on top of the half turn after a meridian flip. Tells where the Sun's axis points to in the first
/// frame as it is prepared (see `Scan::axis`).
fn field_rotation(reads: &mut [Read]) -> Option<f64> {
    let whole = |r: &Read| r.frame.disc.is_some_and(|d| crop::room(r.frame.size, d.x, d.y) > d.r * 0.99);
    let all = reads.iter().filter(|r| whole(r)).count() * 2 >= reads.len();
    let half = |r: &Read| if r.frame.rotate { 180.0 } else { 0.0 };
    let quality = |f: &Frame| if f.verdict.keep && matches!(f.quality.grade.as_str(), "good" | "") { f.quality.sharp } else { -1.0 };
    let place = |r: &Read| r.frame.disc.filter(|d| d.fitted);
    let (mut angles, axis) = if all {
        let frames: Vec<disc_roll::Frame> = reads
            .par_iter()
            .map(|r| {
                let disc = r.small.as_ref().zip(place(r)).filter(|_| whole(r)).map(|(s, d)| s.disc(d));
                disc_roll::Frame { time: r.frame.time, quality: quality(&r.frame), disc }
            })
            .collect();
        let m = disc_roll::measure(&frames).filter(|m| m.noise < 1.0)?;
        // what was turned by half a circle has that much less to go
        (m.angles.iter().zip(&*reads).map(|(a, r)| a - half(r)).collect::<Vec<_>>(), m.axis.map(|a| a + half(&reads[0])))
    } else {
        let frames: Vec<disc_roll::part::Frame> = reads
            .par_iter()
            .map(|r| {
                let part = r.small.as_ref().zip(place(r)).and_then(|(s, d)| s.part(d, r.frame.rotate));
                disc_roll::part::Frame { time: r.frame.time, quality: quality(&r.frame), flipped: r.frame.rotate, part }
            })
            .collect();
        let m = disc_roll::part::measure(&frames)?;
        (m.angles, m.axis)
    };
    let (first, mut last) = (angles[0], 0.0);
    for (r, a) in reads.iter_mut().zip(&mut angles) {
        last += (*a - first - last + 180.0).rem_euclid(360.0) - 180.0;
        r.frame.roll = (last * 1e4).round() / 1e4;
    }
    axis.map(|a| (a.rem_euclid(360.0) * 100.0).round() / 100.0)
}

/// The disc's centres of the chosen frames in the session's orientation.
pub fn points<'a>(frames: impl Iterator<Item = (usize, &'a Frame)>) -> Vec<Point> {
    frames
        .filter_map(|(index, f)| {
            let d = f.disc?;
            let (w, h) = (f.size.w as f64 - 1.0, f.size.h as f64 - 1.0);
            let (x, y) = if f.rotate { (w - d.x, h - d.y) } else { (d.x, d.y) };
            Some(Point { index, size: f.size, x, y })
        })
        .collect()
}

/// The kept frames of the size that most of them have, and those of other sizes.
fn by_size(frames: &[Frame]) -> (Vec<Point>, Vec<Point>) {
    let kept = || frames.iter().enumerate().filter(|(_, f)| f.verdict.keep);
    let usual = crop::usual(kept().map(|(_, f)| f.size));
    points(kept()).into_iter().partition(|p| Some(p.size) == usual)
}

/// The picture is as large as the frames of the usual size allow. One of another size stays if it covers that, too.
fn drop_misfits(frames: &mut [Frame], rules: &Rules) {
    let (mut pts, others) = by_size(frames);
    let turning = turns(frames, rules.derotate);
    let shared = |pts: &[Point]| {
        if turning {
            let side = 2 * pts.iter().map(|p| crop::room(p.size, p.x, p.y)).fold(f64::MAX, f64::min).max(0.0) as u32;
            Size { w: side, h: side }
        } else {
            crop::common(pts)
        }
    };
    let with = |pts: &[Point], p: Point| shared(&[pts, &[p]].concat());
    let all = shared(&pts);
    let mut others: Vec<(Size, Point)> = others.into_iter().map(|p| (with(&pts, p), p)).collect();
    others.sort_by(|a, b| b.0.area().total_cmp(&a.0.area()));
    for (alone, p) in others {
        if with(&pts, p).area() * (1.0 + rules.crop_min_gain) >= all.area() {
            pts.push(p);
            continue;
        }
        frames[p.index].verdict = Verdict::auto(format!(
            "too small: with this frame of {} x {} pixels the picture would get smaller, {} x {} instead of {} x {}",
            p.size.w, p.size.h, alone.w, alone.h, all.w, all.h
        ));
    }
}

fn drop_bumps(frames: &mut [Frame], rules: &Rules) {
    let pts = by_size(frames).0;
    let budget = (pts.len() as f64 * rules.crop_budget).ceil() as usize;
    if turns(frames, rules.derotate) {
        return drop_cut(frames, &pts, budget, rules.crop_min_gain);
    }
    for d in crop::worst(&pts, budget, rules.crop_min_gain) {
        for i in &d.indices {
            let (gain, w, h) = (d.gain * 100.0, d.after.w, d.after.h);
            frames[*i].verdict = Verdict::auto(match d.indices.len() - 1 {
                0 => format!("bump: dropping it enlarges the picture by {gain:.0} % to {w} x {h}"),
                more => format!("bump: dropping it together with {more} more enlarges the picture by {gain:.0} % to {w} x {h}"),
            });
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
    // a picture cut out of a part of the disc has corners that would turn out of what was recorded
    how != Derotate::Off && span(frames) >= if how == Derotate::On { f64::MIN_POSITIVE } else { WORTH } && is_whole(frames)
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
    fn a_rough_picture_is_not_enough_to_leave_a_video_out() {
        let r = Rules::default();
        assert!(["dark", "dim", "patchy"].iter().all(|g| leaves_out(&r, g, false)) && !leaves_out(&r, "soft", false));
        assert!(leaves_out(&r, "dark", true) && !leaves_out(&r, "dim", true) && !leaves_out(&r, "patchy", true));
    }

    #[test]
    fn the_exposures_of_a_round_are_found_together() {
        let d = std::env::temp_dir().join(format!("sunlapse-lanes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let (day, target) = ("2026-12-24", "sun_ha_camera");
        for (session, notes) in [("prominence_120000_Sun", true), ("prominence_130000_Sun", false)] {
            let (rec, st) = (d.join(day).join(target).join(session), d.join("stacks").join(day).join(target).join(session));
            std::fs::create_dir_all(&rec).unwrap();
            if notes {
                let lanes = r#"[{"name":"Long one","exposure_us":54136.0},{"name":"disc","exposure_us":6767.0}]"#;
                std::fs::write(rec.join("session.json"), format!(r#"{{"details":{{"lanes":{lanes}}}}}"#)).unwrap();
            }
            // the recorder writes 0 where the long exposure is too bright: over all it has less light
            let picture = |level: f32, masked: usize| (0..80 * 80).map(|i| if i < masked { 0.0 } else { level }).collect::<Vec<f32>>();
            for (lane, light, rounds) in [("disc", picture(100.0, 0), 1..4), ("Long_one", picture(800.0, 5800), 1..3)] {
                std::fs::create_dir_all(st.join(format!("lane-{lane}"))).unwrap();
                for c in rounds {
                    let p = st.join(format!("lane-{lane}/stack_{lane}_c{c:03}.fits"));
                    sunlapse_stacks::fits::write(&p, 80, 80, &light, true, &[]).unwrap();
                    std::fs::write(p.with_file_name(format!("._stack_{lane}_c{c:03}.fits")), b"x").unwrap();
                }
            }
        }
        let stacks = d.join("stacks").join(day).join(target);
        std::fs::write(stacks.join("stack_burst_110000_Sun_b001.fits"), b"").unwrap();
        std::fs::create_dir_all(d.join("stacks").join(day).join("jupiter_camera")).unwrap();
        assert_eq!(targets(&d, day), [(stacks.clone(), 7)]);
        let all = stacks_in(&stacks);
        assert_eq!(all.len(), 7);
        assert!(all[1..].iter().all(|p| p.to_string_lossy().contains("lane-disc")), "{all:?}");
        assert!(longer(&all[0]).is_empty());
        let one = longer(&all[1]);
        assert_eq!(name_of(&one[0].source), "stack_Long_one_c001.fits");
        assert!((one[0].times.unwrap() - 8.0).abs() < 1e-3);
        // the last round was stopped before the long exposure, and the second session has no notes
        assert!(longer(&all[3]).is_empty());
        assert_eq!(longer(&all[4]).iter().map(|e| e.times).collect::<Vec<_>>(), [None]);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_frame_is_after_a_time_or_a_number() {
        assert!(is_from("120000", "1149") && !is_from("093000", "1149") && is_from("12", "9") && !is_from("9", "12"));
    }
}
