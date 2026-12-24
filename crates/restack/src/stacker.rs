//! The part that works with SkyCtl's stacker.

use crate::{alike, How};
use anyhow::{anyhow, ensure, Context, Result};
use skyctl_stack::calib::{CalSet, Calibration, Settings};
use skyctl_stack::{colour::Bayer, ser::Ser, session, source::FrameSource, stack};
use std::borrow::Cow;
use std::path::{Path, PathBuf};

fn options(how: How) -> stack::Options {
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    stack::Options { keep: how.keep, multipoint: how.patches, threads, ..Default::default() }
}

/// The videos in a folder, in the order of their names. Flats and darks are not among them.
pub fn videos(folder: &Path) -> Vec<PathBuf> {
    session::find_recordings(folder).into_iter().filter(|p| p.parent() == Some(folder)).collect()
}

/// Settings are tried on a square of this size: it has enough to compare, and a whole sensor would take many times as long.
const PART: usize = 1024;

/// Every second frame of a video, from the first or from the second on, and of these the part with the most light.
struct Half<'a> {
    ser: &'a Ser,
    first: usize,
    left: usize,
    top: usize,
}

/// Where the part begins, on an even pixel so that the pattern of a color camera stays the same.
fn part(ser: &Ser) -> Result<(usize, usize)> {
    let (w, h) = (FrameSource::width(ser), FrameSource::height(ser));
    let one: Vec<f32> = ser.read_frame(0).map_err(|e| anyhow!("{e}"))?.into_iter().map(f32::from).collect();
    let (x, y) = middle(&one, w);
    let from = |middle: usize, all: usize| middle.saturating_sub(PART / 2).min(all.saturating_sub(PART)) & !1;
    Ok((from(x, w), from(y, h)))
}

impl FrameSource for Half<'_> {
    fn width(&self) -> usize {
        FrameSource::width(self.ser).min(PART)
    }
    fn height(&self) -> usize {
        FrameSource::height(self.ser).min(PART)
    }
    fn frames(&self) -> usize {
        self.ser.frames().saturating_sub(self.first).div_ceil(2)
    }
    fn bayer(&self) -> Option<Bayer> {
        FrameSource::bayer(self.ser)
    }
    fn read_frame(&self, i: usize) -> Result<Cow<'_, [u16]>, String> {
        let all = FrameSource::read_frame(self.ser, 2 * i + self.first)?;
        let (from, w, h) = (FrameSource::width(self.ser), self.width(), self.height());
        if (from, FrameSource::height(self.ser)) == (w, h) {
            return Ok(all);
        }
        Ok(Cow::Owned((0..h).flat_map(|y| &all[(self.top + y) * from + self.left..][..w]).copied().collect()))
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

/// A rough picture of a video in the place of its stack, in a fraction of a second: to look through the day before it is stacked.
pub fn rough(video: &Path, out: &Path) -> Result<()> {
    let root = video.parent().context("the video is in no folder")?;
    let ser = Ser::open(video).map_err(|e| anyhow!("{e}"))?;
    let none = CalSet::load(&[], None).map_err(|e| anyhow!(e))?;
    let options = stack::Options { threads: 2, ..options(How { keep: 1.0, patches: false }) };
    let settings = Settings::from_sidecar(video);
    let made = session::stack_source(root, out, video, &Few(&ser), settings, None, &options, &none, true);
    made.map(|_| ()).map_err(|e| anyhow!("{}: {e}", video.display()))
}

/// How much a stack made this way tells about what was recorded, in bits.
pub fn trial(video: &Path, how: How) -> Result<f64> {
    let ser = Ser::open(video).map_err(|e| anyhow!("{e}"))?;
    ensure!(ser.frames() >= 20, "{} has only {} frames", video.display(), ser.frames());
    let none = Calibration::load(None, None).map_err(|e| anyhow!(e))?;
    let (left, top) = part(&ser)?;
    let half = |first| {
        stack::stack_frames(&Half { ser: &ser, first, left, top }, &options(how), &none)
            .map_err(|e| anyhow!(e))
            .with_context(|| video.display().to_string())
    };
    let (a, b) = (half(0)?, half(1)?);
    let w = a.width;
    // each half was aligned on a frame of its own
    let Some(s) = color_align::measure(w, &a.data, &b.data) else { return Ok(0.0) };
    let b = color_align::moved(w, &b.data, s.x, s.y);
    Ok(alike::compare(&a.data, &b, w, middle(&a.data, w), w.min(a.height)).bits)
}

/// The middle of the light.
fn middle(d: &[f32], w: usize) -> (usize, usize) {
    let top = d.iter().copied().fold(0f32, f32::max);
    let (mut n, mut x, mut y) = (0, 0, 0);
    for (i, _) in d.iter().enumerate().filter(|(_, v)| **v > 0.4 * top) {
        (n, x, y) = (n + 1, x + i % w, y + i / w);
    }
    (x / n.max(1), y / n.max(1))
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
/// if the stack was there already.
pub fn stack(video: &Path, out: &Path, how: How) -> Result<bool> {
    let root = video.parent().context("the video is in no folder")?;
    if session::is_stacked(root, out, video) {
        return Ok(false);
    }
    // under its own name only when it is complete
    let part = out.join(".part");
    // what SkyCtl named for the video counts first, if it fits
    let frames = Ser::open(video).map_err(|e| anyhow!("{e}"))?.frames() as f64 * how.keep;
    let darks = CalSet::load(&Vec::from_iter(dark_for(video, frames)), None).map_err(|e| anyhow!(e))?;
    session::stack_one(root, &part, video, &options(how), &darks, true).map_err(|e| anyhow!("{}: {e}", video.display()))?;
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
        let of = |v: &PathBuf| analyze(std::slice::from_ref(v), &|p, how| trial(p, how), &|_| Ok(())).unwrap();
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
        assert!(stack(&v[0], &out, how).unwrap() && !stack(&v[0], &out, how).unwrap());
        let names: Vec<String> = std::fs::read_dir(&out).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into()).collect();
        assert_eq!(names, ["stack_a_calm.fits"]);
        std::fs::remove_dir_all(d).unwrap();
    }
}
