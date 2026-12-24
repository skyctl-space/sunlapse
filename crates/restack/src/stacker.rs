//! The part that works with SkyCtl's stacker.

use crate::{alike, How};
use anyhow::{anyhow, ensure, Context, Result};
use skyctl_stack::calib::{CalSet, Calibration};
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

/// Stacks one video into `out`, with the dark and the flat that SkyCtl chose for it, if there are any. The video is only read. Returns false
/// if the stack was there already.
pub fn stack(video: &Path, out: &Path, how: How) -> Result<bool> {
    let root = video.parent().context("the video is in no folder")?;
    if session::is_stacked(root, out, video) {
        return Ok(false);
    }
    // under its own name only when it is complete
    let part = out.join(".part");
    let none = CalSet::load(&[], None).map_err(|e| anyhow!(e))?;
    session::stack_one(root, &part, video, &options(how), &none, true).map_err(|e| anyhow!("{}: {e}", video.display()))?;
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

        let out = d.join("out");
        std::fs::create_dir_all(&out).unwrap();
        let how = How { keep: 0.4, patches: false };
        assert!(stack(&v[0], &out, how).unwrap() && !stack(&v[0], &out, how).unwrap());
        let names: Vec<String> = std::fs::read_dir(&out).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into()).collect();
        assert_eq!(names, ["stack_a_calm.fits"]);
        std::fs::remove_dir_all(d).unwrap();
    }
}
