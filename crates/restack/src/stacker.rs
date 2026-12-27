//! The part that works with SkyCtl's stacker.

use crate::{alike, How};
use anyhow::{anyhow, ensure, Context, Result};
use skyctl_stack::calib::{catalog_choice, CalSet, Calibration, Settings};
use skyctl_stack::{colour::Bayer, disc, ser::Ser, session, source::FrameSource, stack};
use std::borrow::Cow;
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

fn cores() -> usize {
    std::thread::available_parallelism().map_or(4, |n| n.get())
}

fn options(how: How) -> stack::Options {
    stack::Options { keep: how.keep, multipoint: how.patches, threads: cores(), cache_mb: cache(memory()), ..Default::default() }
}

/// The memory of the computer that is free, in MB, or a guess of it.
fn memory() -> Option<usize> {
    if let Ok(t) = std::fs::read_to_string("/proc/meminfo") {
        let line = t.lines().find_map(|l| l.strip_prefix("MemAvailable:"))?;
        return line.split_whitespace().next()?.parse::<usize>().ok().map(|kb| kb / 1024);
    }
    // a Mac gives what other programs do not need at the moment, which is not told in one number
    static ALL: OnceLock<Option<usize>> = OnceLock::new();
    *ALL.get_or_init(|| {
        let o = Command::new("/usr/sbin/sysctl").args(["-n", "hw.memsize"]).output().ok()?;
        String::from_utf8(o.stdout).ok()?.trim().parse::<usize>().ok().map(|b| b / 2 / 1_000_000)
    })
}

/// How many MB of small copies of the frames the stacker may keep. It goes over them several times: those that find no room are read from the
/// video again each time, and thousands of frames then take many times as long (ADR 0042).
fn cache(free: Option<usize>) -> usize {
    (free.unwrap_or(0) / 2).clamp(1024, 12_000)
}

/// The videos in a folder, in the order of their names. Flats and darks are not among them.
pub fn videos(folder: &Path) -> Vec<PathBuf> {
    session::find_recordings(folder).into_iter().filter(|p| p.parent() == Some(folder)).collect()
}

/// Settings are tried on a square of at most this size: it has enough to compare, and a whole sensor would take many times as long. A planet
/// needs less, but not less than the other one.
const PART: usize = 1024;
const LEAST_PART: usize = 384;

/// A part of the frames of a video.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Part {
    left: usize,
    top: usize,
    w: usize,
    h: usize,
}

/// Where the light is in a video, with room around it for a planet that wanders. It begins on an even pixel so that the pattern of a color
/// camera stays the same.
fn part(ser: &Ser) -> Result<Part> {
    let (w, h, n) = (FrameSource::width(ser), FrameSource::height(ser), ser.frames());
    let looks = 9.min(n);
    let mut seen = vec![];
    for i in 0..looks {
        let one: Vec<f32> = ser.read_frame((2 * i + 1) * n / (2 * looks)).map_err(|e| anyhow!("{e}"))?.into_iter().map(f32::from).collect();
        let lit = lit(&one, w);
        seen.push((lit.x, lit.y, (lit.n as f64 / std::f64::consts::PI).sqrt()));
    }
    let r = seen.iter().map(|s| s.2).fold(0.0, f64::max);
    let cut = |at: &dyn Fn(&(usize, usize, f64)) -> usize, all: usize| {
        let (from, to) = seen.iter().map(at).fold((usize::MAX, 0), |(a, b), v| (a.min(v), b.max(v)));
        // the rings of Saturn are not counted in full, and the picture must fade out beside the planet
        let size = (4.0 * r) as usize + (to - from) + 64;
        let size = size.next_multiple_of(128).clamp(LEAST_PART, PART).min(all);
        (((from + to) / 2).saturating_sub(size / 2).min(all - size) & !1, size)
    };
    let ((left, w), (top, h)) = (cut(&|s| s.0, w), cut(&|s| s.1, h));
    Ok(Part { left, top, w, h })
}

/// Every second frame of a video, from the first or from the second on, or only `some` of these; and of each the part with the light.
struct Half<'a> {
    ser: &'a Ser,
    first: usize,
    part: Part,
    some: Option<&'a [usize]>,
}

impl FrameSource for Half<'_> {
    fn width(&self) -> usize {
        self.part.w
    }
    fn height(&self) -> usize {
        self.part.h
    }
    fn frames(&self) -> usize {
        self.some.map_or(self.ser.frames().saturating_sub(self.first).div_ceil(2), <[usize]>::len)
    }
    fn bayer(&self) -> Option<Bayer> {
        FrameSource::bayer(self.ser)
    }
    fn read_frame(&self, i: usize) -> Result<Cow<'_, [u16]>, String> {
        let all = FrameSource::read_frame(self.ser, 2 * self.some.map_or(i, |s| s[i]) + self.first)?;
        let (from, w, h) = (FrameSource::width(self.ser), self.width(), self.height());
        if (from, FrameSource::height(self.ser)) == (w, h) {
            return Ok(all);
        }
        Ok(Cow::Owned((0..h).flat_map(|y| &all[(self.part.top + y) * from + self.part.left..][..w]).copied().collect()))
    }
    fn describe(&self) -> String {
        self.ser.describe()
    }
}

/// A video that has no more frames as soon as nobody wants its stack any more: that ends the stacker.
struct Until<'a> {
    ser: &'a Ser,
    stop: &'a AtomicBool,
}

impl FrameSource for Until<'_> {
    fn width(&self) -> usize {
        FrameSource::width(self.ser)
    }
    fn height(&self) -> usize {
        FrameSource::height(self.ser)
    }
    fn frames(&self) -> usize {
        self.ser.frames()
    }
    fn bayer(&self) -> Option<Bayer> {
        FrameSource::bayer(self.ser)
    }
    fn first_timestamp(&self) -> Option<f64> {
        FrameSource::first_timestamp(self.ser)
    }
    fn last_timestamp(&self) -> Option<f64> {
        FrameSource::last_timestamp(self.ser)
    }
    fn stamps_are_exposure_start(&self) -> bool {
        FrameSource::stamps_are_exposure_start(self.ser)
    }
    fn read_frame(&self, i: usize) -> Result<Cow<'_, [u16]>, String> {
        if self.stop.load(Ordering::Relaxed) {
            return Err("stopped".into());
        }
        FrameSource::read_frame(self.ser, i)
    }
    fn describe(&self) -> String {
        self.ser.describe()
    }
}

/// So many frames of a video make a rough picture of it.
const FEW: usize = 12;

/// A few frames of a video, from its whole length.
struct Few<'a>(&'a Ser);

impl FrameSource for Few<'_> {
    fn width(&self) -> usize {
        FrameSource::width(self.0)
    }
    fn height(&self) -> usize {
        FrameSource::height(self.0)
    }
    fn frames(&self) -> usize {
        self.0.frames().min(FEW)
    }
    fn bayer(&self) -> Option<Bayer> {
        FrameSource::bayer(self.0)
    }
    fn read_frame(&self, i: usize) -> Result<Cow<'_, [u16]>, String> {
        let n = self.frames();
        FrameSource::read_frame(self.0, (2 * i + 1) * self.0.frames() / (2 * n))
    }
    fn describe(&self) -> String {
        self.0.describe()
    }
}

/// The name that the stack of a video has, with the end of its file.
pub fn stack_name(video: &Path) -> Option<String> {
    let root = video.parent()?;
    Some(session::output_path(root, Path::new("/out"), video).file_name()?.to_string_lossy().to_string())
}

/// A rough picture of a video in the place of its stack, in a fraction of a second: to look through the day before it is stacked. Returns how
/// many times as many frames the video has.
pub fn rough(video: &Path, out: &Path) -> Result<f64> {
    let root = video.parent().context("the video is in no folder")?;
    let ser = Ser::open(video).map_err(|e| anyhow!("{e}"))?;
    let none = CalSet::load(&[], None).map_err(|e| anyhow!(e))?;
    let options = stack::Options { threads: 2, ..options(How { keep: 1.0, patches: false }) };
    let settings = Settings::from_sidecar(video);
    let made = session::stack_source(root, out, video, &Few(&ser), settings, None, &options, &none, true);
    made.map(|_| ser.frames() as f64 / Few(&ser).frames() as f64).map_err(|e| anyhow!("{}: {e}", video.display()))
}

/// Tells how much a stack of a video tells about what was recorded, in bits, for one way after the other.
///
/// The stacker finds the best frames each time from all of them, which is most of its work. Here that is done once for each of the two ways of
/// aligning, and then it only gets the frames that it would choose from.
#[derive(Default)]
pub struct Trials(RefCell<Option<Video>>);

struct Video {
    path: PathBuf,
    ser: Ser,
    part: Part,
    /// For the whole picture and for patches: the frames of the two halves, the best first.
    ranks: [Option<[Vec<usize>; 2]>; 2],
}

impl Trials {
    pub fn bits(&self, path: &Path, how: How) -> Result<f64> {
        let mut last = self.0.borrow_mut();
        if last.as_ref().is_none_or(|v| v.path != path) {
            let ser = Ser::open(path).map_err(|e| anyhow!("{e}"))?;
            ensure!(ser.frames() >= 20, "{} has only {} frames", path.display(), ser.frames());
            *last = Some(Video { path: path.into(), part: part(&ser)?, ser, ranks: [None, None] });
        }
        last.as_mut().context("no video")?.bits(how)
    }
}

impl Video {
    fn bits(&mut self, how: How) -> Result<f64> {
        let none = Calibration::load(None, None).map_err(|e| anyhow!(e))?;
        let stack = |first, some, options: &stack::Options| {
            let half = Half { ser: &self.ser, first, part: self.part, some };
            stack::stack_frames(&half, options, &none).map_err(|e| anyhow!(e)).with_context(|| self.path.display().to_string())
        };
        let ranks = &mut self.ranks[how.patches as usize];
        let ranked = match ranks {
            Some(r) => r,
            None => {
                let rank = |first| {
                    Ok::<_, anyhow::Error>(
                        stack(first, None, &stack::Options { rank_only: true, ..options(How { keep: 1.0, ..how }) })?.report.kept_frames,
                    )
                };
                ranks.insert([rank(0)?, rank(1)?])
            }
        };
        let half = |first: usize| {
            let (all, usual) = (&ranked[first], options(how));
            let count = |part: f64| ((all.len() as f64 * part).round() as usize).clamp(1, all.len());
            // each patch has its own best frames, from those that are good as a whole
            let from = if how.patches { count(usual.register).max(count(how.keep)) } else { count(how.keep) };
            // the parts are those of all frames, so that the same ones are taken as without this
            let more = all.len() as f64 / from as f64;
            let options = stack::Options { keep: how.keep * more, register: 1.0, refine: (usual.refine * more).min(1.0), ..usual };
            stack(first, Some(&all[..from]), &options)
        };
        let (a, b) = (half(0)?, half(1)?);
        let w = a.width;
        // each half was aligned on a frame of its own
        let Some(s) = color_align::measure(w, &a.data, &b.data) else { return Ok(0.0) };
        let b = color_align::moved(w, &b.data, s.x, s.y);
        let lit = lit(&a.data, w);
        Ok(alike::compare(&a.data, &b, w, (lit.x, lit.y), w.min(a.height)).bits)
    }
}

/// The light in a picture: its middle and how many pixels it has.
struct Lit {
    x: usize,
    y: usize,
    n: usize,
}

fn lit(d: &[f32], w: usize) -> Lit {
    // not the brightest pixels of all, which may be broken ones
    let mut some: Vec<f32> = d.to_vec();
    let few = (d.len() / 2000).min(d.len() - 1);
    let top = *some.select_nth_unstable_by(few, |a, b| b.total_cmp(a)).1;
    let (mut n, mut x, mut y) = (0, 0, 0);
    for (i, _) in d.iter().enumerate().filter(|(_, v)| **v > 0.4 * top) {
        (n, x, y) = (n + 1, x + i % w, y + i / w);
    }
    Lit { x: x / n.max(1), y: y / n.max(1), n }
}

/// A dark of SkyCtl's library that was taken like the video: with the same camera and settings, on the same part of the sensor. The one that
/// SkyCtl named while it recorded may be an older one that does not fit, because darks are often taken at the end of the night. A dark of
/// fewer frames than the stack has would add more noise than it takes away.
fn dark_for(video: &Path, frames: f64) -> Option<PathBuf> {
    let read = |p: &Path| serde_json::from_slice::<serde_json::Value>(&std::fs::read(p).ok()?).ok();
    let mine = read(&video.with_extension("json"))?["calibration_key"].clone();
    let number = |k: &serde_json::Value, what: &str| k[what].as_f64().unwrap_or(f64::NAN);
    let fits = |k: &serde_json::Value| {
        ["camera", "roi", "bit16", "binning", "gain", "offset"].iter().all(|w| !mine[*w].is_null() && mine[*w] == k[*w])
            && (number(&mine, "exposure_us") / number(k, "exposure_us") - 1.0).abs() < 0.03
            && (number(&mine, "temp_c") - number(k, "temp_c")).abs() <= 5.0
    };
    let library = video.ancestors().skip(1).take(4).map(|d| d.join("calibration")).find(|d| d.is_dir())?;
    let cameras = std::fs::read_dir(library).ok()?.flatten().map(|e| e.path().join("darks"));
    let mut notes: Vec<PathBuf> = cameras.filter_map(|d| std::fs::read_dir(d).ok()).flatten().flatten().map(|e| e.path()).collect();
    notes.retain(|p| p.extension().is_some_and(|e| e == "json") && !p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("._")));
    notes.sort();
    notes.into_iter().rev().find_map(|p| {
        let v = read(&p).filter(|v| fits(&v["calibration_key"]) && number(&v["details"], "frames") >= frames)?;
        Some(p.with_file_name(v["details"]["master_fits"].as_str()?)).filter(|m| m.is_file())
    })
}

/// Stacks one video into `out`, with the dark and the flat that fit it, if there are any. The video is only read. Returns false
/// if the stack was there already. `gently` leaves a part of the computer for whoever is working with it; after `stop` it ends with an error.
pub fn stack(video: &Path, out: &Path, how: How, gently: bool, stop: &AtomicBool) -> Result<bool> {
    let root = video.parent().context("the video is in no folder")?;
    if session::is_stacked(root, out, video) {
        return Ok(false);
    }
    // under its own name only when it is complete
    let part = out.join(".part");
    // what SkyCtl named for the video counts first, if it fits
    let ser = Ser::open(video).map_err(|e| anyhow!("{e}"))?;
    let settings = Settings::from_sidecar(video);
    let named = catalog_choice(video).filter(|c| c.dark.is_some() || c.flat.is_some());
    let set = match named.and_then(|c| CalSet::from_catalog(&c, settings).ok()) {
        Some(s) => s,
        None => CalSet::load(&Vec::from_iter(dark_for(video, ser.frames() as f64 * how.keep)), None).map_err(|e| anyhow!(e))?,
    };
    let all = options(how);
    let options = stack::Options { threads: if gently { (all.threads * 2 / 3).max(1) } else { all.threads }, ..all };
    let track = disc::track_from_sidecar(video);
    let made = session::stack_source(root, &part, video, &Until { ser: &ser, stop }, settings, track.as_deref(), &options, &set, true);
    FrameSource::release(&ser);
    made.map_err(|e| anyhow!("{}: {e}", video.display()))?;
    std::fs::rename(session::output_path(root, &part, video), session::output_path(root, out, video))?;
    let _ = std::fs::remove_dir(&part);
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{analyze, best, KEEPS};

    /// A SER file with a planet that wanders, noise, and air that blurs some frames more than others.
    fn video(path: &Path, frames: usize, noise: f32) {
        let (w, h) = (160usize, 140usize);
        let mut b = Vec::from(&b"LUCAM-RECORDER"[..]);
        [0, 0, 0, w as i32, h as i32, 8, frames as i32].iter().for_each(|v| b.extend(v.to_le_bytes()));
        b.resize(178, 0);
        let mut seed = 7u32;
        let mut chance = || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) as f32 / (1u32 << 24) as f32 - 0.5
        };
        for _ in 0..frames {
            let (cx, cy, blur) = (80.0 + 4.0 * chance(), 70.0 + 4.0 * chance(), 1.5 + 2.0 * (chance() + 0.5));
            for i in 0..w * h {
                let (x, y) = ((i % w) as f32 - cx, (i / w) as f32 - cy);
                let disc = 1.0 / (1.0 + ((x.hypot(y) - 34.0) / blur).exp());
                let belts = 1.0 - 0.4 * (-0.5 * (blur / 2.0).powi(2)).exp() * (y / 2.6).sin();
                let v = 12.0 + 130.0 * disc * belts + noise * (chance() + chance() + chance());
                b.push(v.clamp(0.0, 255.0) as u8);
            }
        }
        std::fs::write(path, b).unwrap();
    }

    #[test]
    fn noisy_videos_need_more_frames() {
        let d = std::env::temp_dir().join(format!("sunlapse-restack-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("deeper")).unwrap();
        video(&d.join("a_calm.ser"), 60, 6.0);
        video(&d.join("b_noisy.ser"), 60, 90.0);
        std::fs::write(d.join("dark_1.ser"), b"").unwrap();
        std::fs::write(d.join("deeper/x.ser"), b"").unwrap();
        let v = videos(&d);
        assert_eq!(v, [d.join("a_calm.ser"), d.join("b_noisy.ser")]);
        let of = |v: &PathBuf| analyze(std::slice::from_ref(v), &|p, how| Trials::default().bits(p, how), &|_| Ok(())).unwrap();
        let (calm, noisy) = (of(&v[0]), of(&v[1]));
        // few frames cost the noisy one much more
        assert!(calm[0].score > noisy[0].score + 0.1, "{calm:?}\n{noisy:?}");
        assert!(best(&noisy).unwrap().keep >= KEEPS[3], "{noisy:?}");

        // only a dark of the same part of the sensor fits
        let key = |x: i32| serde_json::json!({ "camera": "c", "roi": [x, 0, 160, 140], "bit16": false, "binning": 1, "gain": 9, "offset": 1, "exposure_us": 9757, "temp_c": 0 });
        let darks = d.join("calibration/c/darks");
        std::fs::create_dir_all(&darks).unwrap();
        for x in [0, 8] {
            let v = serde_json::json!({ "calibration_key": key(x), "details": { "frames": 100, "master_fits": format!("{x}.fits") } });
            std::fs::write(darks.join(format!("{x}.json")), v.to_string()).unwrap();
            std::fs::write(darks.join(format!("{x}.fits")), "").unwrap();
        }
        assert_eq!(dark_for(&v[1], 48.0), None);
        for (x, dark) in [(0, Some(darks.join("0.fits"))), (4, None)] {
            std::fs::write(v[1].with_extension("json"), serde_json::json!({ "calibration_key": key(x) }).to_string()).unwrap();
            assert_eq!((dark_for(&v[1], 48.0), dark_for(&v[1], 101.0)), (dark, None));
        }

        let out = d.join("out");
        std::fs::create_dir_all(&out).unwrap();
        let how = How { keep: 0.4, patches: false };
        // one that nobody wants any more leaves nothing
        assert!(stack(&v[0], &out, how, true, &AtomicBool::new(true)).is_err() && !out.join("stack_a_calm.fits").exists());
        let go = AtomicBool::new(false);
        assert!(stack(&v[0], &out, how, true, &go).unwrap() && !stack(&v[0], &out, how, false, &go).unwrap());
        let names: Vec<String> = std::fs::read_dir(&out).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into()).collect();
        assert_eq!(names, ["stack_a_calm.fits"]);
        std::fs::remove_dir_all(d).unwrap();
    }
}
