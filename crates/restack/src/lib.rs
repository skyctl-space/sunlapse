//! Makes the stacks of a day again from its videos (SER files), and finds out how many frames to keep and how to align them (ADR 0023).
//!
//! The stacker is SkyCtl's. To judge its settings, the even and the odd frames of a video are stacked apart: see `alike`.

pub mod alike;
#[cfg(unix)]
mod stacker;
#[cfg(unix)]
pub use stacker::{stack, trial, videos};

use anyhow::Result;
use std::path::PathBuf;

/// How a video is stacked.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct How {
    /// The part of the frames that is used, the best first.
    pub keep: f64,
    /// Many small patches are aligned, each by itself, instead of the whole picture.
    pub patches: bool,
}

/// What is tried: from few sharp frames to most of them.
pub const KEEPS: [f64; 6] = [0.05, 0.1, 0.2, 0.4, 0.6, 0.8];
/// So many videos are looked at, spread over the day.
const VIDEOS: usize = 5;
/// What is within this of the best is as good.
const EQUAL: f64 = 0.03;

/// How well a setting did in all the videos that were tried: 1 is the best there was.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Score {
    pub how: How,
    pub score: f64,
}

/// The setting to take: of those that are as good as the best the one with the fewest frames, which are the sharpest, and rather the whole
/// picture than patches.
pub fn best(scores: &[Score]) -> Option<How> {
    let most = scores.iter().map(|s| s.score).fold(0.0, f64::max);
    let good = scores.iter().filter(|s| s.score >= most * (1.0 - EQUAL));
    good.min_by(|a, b| a.how.keep.total_cmp(&b.how.keep).then(a.how.patches.cmp(&b.how.patches))).map(|s| s.how)
}

/// Tries every setting on a few videos of the day. `test` tells how much a setting's stack says about the picture, `progress` gets the part
/// that is done and says whether to go on.
pub fn analyze(videos: &[PathBuf], test: &dyn Fn(&PathBuf, How) -> Result<f64>, progress: &dyn Fn(f64) -> Result<()>) -> Result<Vec<Score>> {
    let n = VIDEOS.min(videos.len());
    let some: Vec<&PathBuf> = (0..n).map(|i| &videos[(2 * i + 1) * videos.len() / (2 * n)]).collect();
    let ways: Vec<How> = [false, true].into_iter().flat_map(|patches| KEEPS.map(|keep| How { keep, patches })).collect();
    let mut sums = vec![0.0; ways.len()];
    let mut used = 0;
    for (i, v) in some.iter().enumerate() {
        let mut bits = vec![];
        for (k, how) in ways.iter().enumerate() {
            progress((i * ways.len() + k) as f64 / (n * ways.len()) as f64)?;
            bits.push(test(v, *how)?);
        }
        // a clear and a poor video count the same
        let most = bits.iter().copied().fold(0.0, f64::max);
        if most > 0.0 {
            used += 1;
            sums.iter_mut().zip(&bits).for_each(|(s, b)| *s += b / most);
        }
    }
    anyhow::ensure!(used > 0, "the videos show too little to compare settings; choose how many frames to keep yourself");
    Ok(ways.into_iter().zip(sums).map(|(how, s)| Score { how, score: s / used as f64 }).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fewest_frames_that_are_as_good_as_the_best() {
        let s = |keep, patches, score| Score { how: How { keep, patches }, score };
        let all = [s(0.1, false, 0.8), s(0.4, false, 0.96), s(0.6, false, 0.98), s(0.4, true, 0.96), s(0.8, true, 0.97)];
        assert_eq!(best(&all), Some(How { keep: 0.4, patches: false }));
        assert_eq!(best(&[]), None);
    }

    #[test]
    fn a_few_videos_of_the_whole_day_are_tried() {
        let day: Vec<PathBuf> = (0..100).map(|i| PathBuf::from(i.to_string())).collect();
        let seen = std::cell::RefCell::new(vec![]);
        let test = |p: &PathBuf, h: How| {
            seen.borrow_mut().push(p.display().to_string());
            // the last one shows nothing
            Ok(if p.ends_with("90") { 0.0 } else { 100.0 * h.keep })
        };
        let s = analyze(&day, &test, &|_| Ok(())).unwrap();
        seen.borrow_mut().dedup();
        assert_eq!(*seen.borrow(), ["10", "30", "50", "70", "90"]);
        assert!(best(&s).unwrap() == How { keep: 0.8, patches: false } && (s[0].score - 0.0625).abs() < 1e-9);
        assert!(analyze(&day, &|_, _| Ok(0.0), &|_| Ok(())).is_err());
    }
}
