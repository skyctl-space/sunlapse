//! The two stages that make a frame look as it should: sharpening and color, for many frames.

use crate::process::go_on;
use anyhow::{Context, Result};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use sunlapse_core::{fits, picture};
use sunlapse_develop::{Color, Round, Sharpening};

/// A file to read and one to write.
pub type Job = (PathBuf, PathBuf);
/// Frames at the same time. Each one's work is divided among all cores, so more would only take memory; the others read and write meanwhile.
const AT_ONCE: usize = 4;

/// `done` gets the number of each finished job.
pub(crate) fn each(
    jobs: &[Job],
    stop: &AtomicBool,
    done: &(dyn Fn(usize) -> Result<()> + Sync),
    work: impl Fn(&Path, &Path) -> Result<()> + Sync,
) -> Result<()> {
    let (next, failed) = (AtomicUsize::new(0), AtomicBool::new(false));
    let worker = || {
        while let Some((n, (from, to))) = Some(next.fetch_add(1, Ordering::Relaxed)).and_then(|n| Some((n, jobs.get(n)?))) {
            if failed.load(Ordering::Relaxed) {
                break;
            }
            let r = go_on(stop).and_then(|_| work(from, to).with_context(|| from.display().to_string())).and_then(|_| done(n));
            if r.is_err() {
                failed.store(true, Ordering::Relaxed);
                return r;
            }
        }
        Ok(())
    };
    std::thread::scope(|s| {
        let threads: Vec<_> = (0..AT_ONCE.min(jobs.len())).map(|_| s.spawn(worker)).collect();
        // every one has ended before the first error is told
        let all: Vec<Result<()>> =
            threads.into_iter().map(|t| t.join().unwrap_or_else(|_| Err(anyhow::anyhow!("a frame failed unexpectedly")))).collect();
        all.into_iter().collect()
    })
}

/// Where the disc is in the order of a file's rows.
pub(crate) fn seen(disc: Option<Round>, h: usize, bottom_up: bool) -> Option<Round> {
    disc.map(|c| if bottom_up { Round { y: h as f64 - 1.0 - c.y, ..c } } else { c })
}

/// `disc`: where the Sun's disc is in all of the pictures.
pub fn sharpen(jobs: &[Job], s: &Sharpening, disc: Option<Round>, stop: &AtomicBool, done: &(dyn Fn(usize) -> Result<()> + Sync)) -> Result<()> {
    each(jobs, stop, done, |from, to| fits::write_sharpened(from, to, |d, w, h, bottom_up| s.apply_at(d, w, h, seen(disc, h, bottom_up))))
}

pub fn color(jobs: &[Job], c: &Color, stop: &AtomicBool, done: &(dyn Fn(usize) -> Result<()> + Sync)) -> Result<()> {
    each(jobs, stop, done, |from, to| {
        let (w, h, d) = fits::read_sharpened(from)?;
        write_jpeg(to, w, h, &c.apply(&d, w, h))
    })
}

/// Writes a sharpened picture (width, height, pixels) the way PixInsight gets it: as it is, or in our color.
pub fn for_pixinsight(c: &Color, alone: bool, (w, h, d): (usize, usize, Vec<f32>), to: &Path) -> Result<()> {
    picture::write_tiff(to, w, h, &c.for_pixinsight(&d, w, h, alone), "")
}

pub(crate) fn write_jpeg(target: &Path, w: usize, h: usize, rgb: &[u8]) -> Result<()> {
    let part = target.with_extension("part");
    let mut e = jpeg_encoder::Encoder::new_file(&part, 100).with_context(|| format!("cannot write {}", part.display()))?;
    e.set_sampling_factor(jpeg_encoder::SamplingFactor::F_1_1);
    e.encode(rgb, w as u16, h as u16, jpeg_encoder::ColorType::Rgb)?;
    std::fs::rename(part, target)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[test]
    fn every_job_is_done_once_and_an_error_ends_the_others() {
        let jobs: Vec<Job> = (0..50).map(|i| (PathBuf::from(format!("{i}")), PathBuf::new())).collect();
        let seen = Mutex::new(vec![]);
        let done = |n| {
            seen.lock().unwrap().push(n);
            Ok(())
        };
        each(&jobs, &AtomicBool::new(false), &done, |_, _| Ok(())).unwrap();
        let mut all = std::mem::take(&mut *seen.lock().unwrap());
        all.sort();
        assert_eq!(all, (0..50).collect::<Vec<_>>());
        // the others take some time, as frames do: otherwise they can all be done before the error is noticed
        let work = |f: &Path, _: &Path| {
            if f == Path::new("3") {
                anyhow::bail!("broken")
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
            Ok(())
        };
        let e = each(&jobs, &AtomicBool::new(false), &done, work).unwrap_err();
        assert_eq!(format!("{e:#}"), "3: broken");
        assert!(seen.lock().unwrap().len() < 40);
    }
}
