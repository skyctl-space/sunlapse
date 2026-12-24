//! Stacks from a folder of videos, for a day that has no stacks or should get better ones (ADR 0023).

use crate::Config;
use anyhow::Result;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use sunlapse_core::folder;
pub use sunlapse_restack::{best, How, Score};

/// What is going on, and how much of it is done.
pub type Say<'a> = &'a (dyn Fn(&str, f64) + Sync);

/// `40 %`, or `40 % in patches`
pub fn name_of(how: How) -> String {
    format!("{:.0} %{}", how.keep * 100.0, if how.patches { " in patches" } else { "" })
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
    pub fn stack(config: &Config, folder: &Path, how: How, stop: &AtomicBool, say: Say) -> Result<PathBuf> {
        ensure!((0.01..=1.0).contains(&how.keep), "keep 1 to 100 percent of the frames");
        let all = some_videos(folder)?;
        let out = config.stacks_dir()?.join(format!("{} {}", folder::name_of(folder), name_of(how).replace(" %", " percent")));
        space::check_target(&out, config.allow_internal_disk)?;
        std::fs::create_dir_all(&out).with_context(|| format!("cannot make {}", out.display()))?;
        for (i, v) in all.iter().enumerate() {
            go_on(stop)?;
            say("Stacking", i as f64 / all.len() as f64);
            sunlapse_restack::stack(v, &out, how)?;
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

    pub fn stack(_: &Config, folder: &Path, _: How, stop: &AtomicBool, say: Say) -> Result<PathBuf> {
        analyze(folder, stop, say).map(|_| PathBuf::new())
    }
}
#[cfg(not(unix))]
pub use missing::{analyze, stack, videos};
