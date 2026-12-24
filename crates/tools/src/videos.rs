//! Stacks from a folder of videos, for a day that has no stacks or should get better ones (ADR 0023).

use crate::Config;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use sunlapse_core::folder;
pub use sunlapse_restack::{best, ways, How, Score};

/// Beside the stacks: what they were made from, and why in this way.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Made {
    pub videos: PathBuf,
    pub how: How,
    /// What was tried; empty if the settings were chosen without that.
    #[serde(default)]
    pub scores: Vec<Score>,
}

const FILE: &str = "sunlapse.json";

/// SkyCtl has the videos in `DAY/TARGET` and its own stacks of them in `stacks/DAY/TARGET`.
#[cfg(any(unix, test))]
fn stacks_beside(videos: &Path) -> Option<PathBuf> {
    let (target, day) = (videos.file_name()?, videos.parent()?.file_name()?);
    Some(videos.parent()?.parent()?.join("stacks").join(day).join(target)).filter(|d| d.is_dir())
}

fn videos_beside(stacks: &Path) -> Option<PathBuf> {
    let (target, day) = (stacks.file_name()?, stacks.parent()?.file_name()?);
    let all = stacks.parent()?.parent()?;
    let there = || Some(all.parent()?.join(day).join(target)).filter(|d| d.is_dir());
    (all.file_name()? == "stacks").then(there)?
}

/// The folder with the videos of these stacks, as far as one can know.
pub fn videos_of(stacks: &Path) -> Option<PathBuf> {
    made(stacks).map(|m| m.videos).or_else(|| videos_beside(stacks))
}

/// How the stacks of a folder were made, if SunLapse made them.
pub fn made(stacks: &Path) -> Option<Made> {
    serde_json::from_slice(&std::fs::read(stacks.join(FILE)).ok()?).ok()
}

/// The stacks that were made last from the videos of a folder.
pub fn last_made(config: &Config, folder: &Path) -> Option<(PathBuf, Made)> {
    let all = std::fs::read_dir(config.stacks_dir().ok()?).ok()?.flatten().map(|e| e.path());
    let mine = all.filter_map(|d| made(&d).filter(|m| m.videos == folder).map(|m| (d, m)));
    mine.max_by_key(|(d, _)| d.join(FILE).metadata().and_then(|m| m.modified()).ok())
}

/// What is going on, and how much of it is done.
pub type Say<'a> = &'a (dyn Fn(&str, f64) + Sync);

/// `40 %`, or `40 % in patches`
pub fn name_of(how: How) -> String {
    format!("{:.0} %{}", how.keep * 100.0, if how.patches { " in patches" } else { "" })
}

/// The name for the stacks. It is short enough that the name of the day still has all of it, also with a number behind it.
#[cfg(any(unix, test))]
fn folder_for(videos: &Path, how: How) -> String {
    let how = name_of(how).replace(" %", " percent");
    let short: String = folder::name_of(videos).chars().take(folder::LONGEST - 4 - how.len()).collect();
    format!("{} {how}", short.trim_end_matches([' ', '-', '_']))
}

/// Whether a folder has videos, but no pictures that could be used as they are.
pub fn has_only_videos(folder: &Path) -> bool {
    folder::list(folder).0.is_empty() && !videos(folder).is_empty()
}

#[cfg(unix)]
mod here {
    use super::*;
    use crate::process::go_on;
    use anyhow::{ensure, Context};
    use sunlapse_core::space;

    pub fn videos(folder: &Path) -> Vec<PathBuf> {
        sunlapse_restack::videos(folder)
    }

    /// Tries the settings on a few of the videos.
    pub fn analyze(folder: &Path, stop: &AtomicBool, say: Say) -> Result<Vec<Score>> {
        let all = some_videos(folder)?;
        let progress = |f: f64| {
            say("Trying settings", f);
            go_on(stop)
        };
        sunlapse_restack::analyze(&all, &|v, how| sunlapse_restack::trial(v, how), &progress)
    }

    /// Stacks every video of a folder and returns the folder of the stacks, which is beside the sessions: the videos are only read, and other
    /// settings get another folder. What is there already is not made again.
    pub fn stack(config: &Config, folder: &Path, how: How, scores: &[Score], stop: &AtomicBool, say: Say) -> Result<PathBuf> {
        ensure!((0.01..=1.0).contains(&how.keep), "keep 1 to 100 percent of the frames");
        let all = some_videos(folder)?;
        let made_of = Made { videos: folder.into(), how, scores: scores.to_vec() };
        let name = folder_for(folder, how);
        // the videos of another day can be in a folder with the same name
        let free = |d: &PathBuf| !d.exists() || made(d).is_some_and(|m| (&m.videos, m.how) == (&made_of.videos, how));
        let mut names = std::iter::once(name.clone()).chain((2..).map(|n| format!("{name} {n}")));
        let root = config.stacks_dir()?;
        let out = names.find_map(|n| Some(root.join(n)).filter(free)).context("no name is free")?;
        space::check_target(&out, config.allow_internal_disk)?;
        std::fs::create_dir_all(&out).with_context(|| format!("cannot make {}", out.display()))?;
        // before the first stack, so that one can go on after a stop
        std::fs::write(out.join(FILE), serde_json::to_vec_pretty(&made_of)?)?;
        for (i, v) in all.iter().enumerate() {
            go_on(stop)?;
            say("Stacking", i as f64 / all.len() as f64);
            sunlapse_restack::stack(v, &out, how)?;
        }
        // while SkyCtl had no room for the videos, it kept only its own stacks: they fill the gaps
        for p in stacks_beside(folder).map_or(vec![], |d| folder::list(&d).0) {
            let to = out.join(p.file_name().unwrap_or_default());
            if !to.exists() {
                std::fs::copy(&p, &to).with_context(|| format!("cannot copy {}", p.display()))?;
            }
        }
        say("Stacking", 1.0);
        Ok(out)
    }

    fn some_videos(folder: &Path) -> Result<Vec<PathBuf>> {
        let all = videos(folder);
        ensure!(!all.is_empty(), "there are no videos (.ser) in {}", folder.display());
        Ok(all)
    }
}
#[cfg(unix)]
pub use here::{analyze, stack, videos};

#[cfg(not(unix))]
mod missing {
    use super::*;

    pub fn videos(_: &Path) -> Vec<PathBuf> {
        vec![]
    }

    pub fn analyze(_: &Path, _: &AtomicBool, _: Say) -> Result<Vec<Score>> {
        anyhow::bail!("videos cannot be stacked on Windows yet; stack them with another program and open the folder of its stacks")
    }

    pub fn stack(_: &Config, folder: &Path, _: How, _: &[Score], stop: &AtomicBool, say: Say) -> Result<PathBuf> {
        analyze(folder, stop, say).map(|_| PathBuf::new())
    }
}
#[cfg(not(unix))]
pub use missing::{analyze, stack, videos};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_name_still_tells_the_settings() {
        let name = folder_for(Path::new("/v/jupiter_ASI533MC-Pro_C11-Native-2x-Barlow"), How { keep: 0.2, patches: true });
        assert_eq!(name, "jupiter_ASI533MC-Pro_C11-Native-2x 20 percent in patches");
        assert_eq!(folder::name_of(Path::new(&format!("/s/{name} 12"))), format!("{name} 12"));
        assert_eq!(folder_for(Path::new("/v/Saturn"), How { keep: 0.1, patches: false }), "Saturn 10 percent");
    }

    #[test]
    fn skyctl_has_the_videos_and_the_stacks_apart() {
        let d = std::env::temp_dir().join(format!("sunlapse-beside-{}", std::process::id()));
        let (v, s) = (d.join("2026-12-24/jupiter"), d.join("stacks/2026-12-24/jupiter"));
        std::fs::create_dir_all(&v).unwrap();
        assert_eq!((stacks_beside(&v), videos_of(&d.join("2026-12-24/jupiter"))), (None, None));
        std::fs::create_dir_all(&s).unwrap();
        assert_eq!((stacks_beside(&v), videos_of(&s)), (Some(s.clone()), Some(v.clone())));
        let how = How { keep: 0.6, patches: false };
        std::fs::write(s.join(FILE), serde_json::to_vec(&Made { videos: "/elsewhere".into(), how, scores: vec![] }).unwrap()).unwrap();
        assert_eq!(videos_of(&s), Some("/elsewhere".into()));
        std::fs::remove_dir_all(d).unwrap();
    }
}
