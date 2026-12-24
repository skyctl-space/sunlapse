//! Stacks from a folder of videos, for a day that has no stacks or should get better ones (ADR 0023). A day in the window begins with rough
//! pictures of all videos; how they are stacked is chosen on one of them, and the run stacks only those that are kept (ADR 0028).

use crate::Config;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::Mutex;
#[cfg(unix)]
use sunlapse_core::fits;
use sunlapse_core::folder;
use sunlapse_core::session::{Frame, Session};
pub use sunlapse_restack::{best, ways, How, Score};

/// Beside the stacks: what they were made from, and why in this way.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Made {
    pub videos: PathBuf,
    pub how: How,
    /// What was tried; empty if the settings were chosen without that.
    #[serde(default)]
    pub scores: Vec<Score>,
    /// The pictures were rough at first, and are stacked by the run.
    #[serde(default)]
    pub rough_first: bool,
    /// Those that are stacked by now, and how.
    #[serde(default)]
    pub stacked: BTreeMap<String, How>,
    /// Stacks of the recorder whose video is not there.
    #[serde(default)]
    pub given: BTreeSet<String>,
    #[serde(default)]
    pub trials: Vec<Trial>,
    /// How long one took the last time, in seconds.
    #[serde(default)]
    pub seconds: Option<f64>,
}

/// One video stacked in some way, to look at it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Trial {
    pub frame: String,
    pub how: How,
    /// How far everything in it lies beside the picture of the day, to the right and down, in pixels.
    pub beside: (f64, f64),
}

const FILE: &str = "sunlapse.json";
/// In the folder of the stacks: one folder for each way, with what is stacked and not in its place yet.
const WAYS: &str = ".ways";
/// The way to begin with: right or nearly so on every night that was tried.
#[cfg(unix)]
const USUAL: How = How { keep: 0.2, patches: true };
/// Seconds for a video of a planet with some thousand frames on an M-series Mac.
const EACH: f64 = 4.2;

impl Made {
    /// Whether this frame has to be stacked in the way that is chosen now.
    pub fn lacks(&self, frame: &str) -> bool {
        self.rough_first && !self.given.contains(frame) && self.stacked.get(frame) != Some(&self.how)
    }

    pub fn seconds_each(&self) -> f64 {
        self.seconds.unwrap_or(EACH)
    }

    pub fn trial(&self, frame: &str, how: How) -> Option<&Trial> {
        self.trials.iter().find(|t| t.frame == frame && t.how == how)
    }
}

/// The file with the stack of a frame made in this way, before it takes the place of the rough picture.
fn waiting(stacks: &Path, frame: &str, how: How) -> PathBuf {
    stacks.join(WAYS).join(name_of(how)).join(format!("{frame}.fits"))
}

/// The kept frames that a run has to stack, and the seconds for that.
pub fn to_stack(s: &Session) -> (Vec<String>, f64) {
    let Some(m) = made(&s.stacks).filter(|m| m.rough_first) else { return (vec![], 0.0) };
    let all: Vec<String> = s.kept().filter(|f| m.lacks(&f.name)).map(|f| f.name.clone()).collect();
    let new = all.iter().filter(|f| !waiting(&s.stacks, f, m.how).is_file()).count();
    (all, new as f64 * m.seconds_each())
}

/// A frame as it is with a trial stack, alone: its neighbors are stacked in another way.
pub fn with_trial(s: &Session, f: &Frame, t: &Trial) -> Option<Frame> {
    let source = waiting(&s.stacks, &f.name, t.how);
    let mut f = Frame { way: Some(format!("trial of {}", name_of(t.how))), ..f.clone() };
    f.source = Some(source).filter(|p| p.is_file())?;
    f.verdict.keep = false;
    if let Some(d) = &mut f.disc {
        (d.x, d.y) = (d.x + t.beside.0, d.y + t.beside.1);
    }
    Some(f)
}

fn write(stacks: &Path, m: &Made) -> Result<()> {
    let part = stacks.join(".part.json");
    std::fs::write(&part, serde_json::to_vec_pretty(m)?).with_context(|| format!("cannot write {}", part.display()))?;
    Ok(std::fs::rename(part, stacks.join(FILE))?)
}

/// Changes what is noted beside the stacks.
pub fn update<T>(stacks: &Path, f: impl FnOnce(&mut Made) -> Result<T>) -> Result<T> {
    static WRITING: Mutex<()> = Mutex::new(());
    let _turn = WRITING.lock().unwrap_or_else(|e| e.into_inner());
    let mut m = made(stacks).filter(|m| m.rough_first).context("this day is not from videos that SunLapse can stack")?;
    let r = f(&mut m)?;
    write(stacks, &m)?;
    Ok(r)
}

/// How far `other` lies beside `one`: every stack of a video is aligned on another of its frames.
#[cfg(unix)]
fn beside(one: &Path, other: &Path) -> Result<(f64, f64)> {
    let plane = |p: &Path| -> Result<(usize, usize, Vec<f32>)> {
        let (w, h, d) = fits::read(p)?;
        let green = if d.len() == 3 * w * h { d[w * h..2 * w * h].to_vec() } else { d };
        Ok((w, h, green))
    };
    let ((w, h, a), (w2, h2, b)) = (plane(one)?, plane(other)?);
    let found = if (w, h) == (w2, h2) { color_align::measure(w, &a, &b) } else { None };
    Ok(found.map_or((0.0, 0.0), |s| (s.x, s.y)))
}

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
    use anyhow::ensure;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Instant;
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
        let made_of = Made {
            videos: folder.into(),
            how,
            scores: scores.to_vec(),
            rough_first: false,
            stacked: BTreeMap::new(),
            given: BTreeSet::new(),
            trials: vec![],
            seconds: None,
        };
        let name = folder_for(folder, how);
        // the videos of another day can be in a folder with the same name
        let free = |d: &PathBuf| !d.exists() || made(d).is_some_and(|m| (&m.videos, m.how, m.rough_first) == (&made_of.videos, how, false));
        let mut names = std::iter::once(name.clone()).chain((2..).map(|n| format!("{name} {n}")));
        let root = config.stacks_dir()?;
        let out = names.find_map(|n| Some(root.join(n)).filter(free)).context("no name is free")?;
        space::check_target(&out, config.allow_internal_disk)?;
        std::fs::create_dir_all(&out).with_context(|| format!("cannot make {}", out.display()))?;
        // before the first stack, so that one can go on after a stop
        write(&out, &made_of)?;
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

    /// Makes a rough picture of every video of a folder that has none yet, and returns the folder with them.
    pub fn open(config: &Config, folder: &Path, stop: &AtomicBool, say: Say) -> Result<PathBuf> {
        let all = some_videos(folder)?;
        let name: String = folder::name_of(folder).chars().take(folder::LONGEST - 4).collect();
        let name = name.trim_end_matches([' ', '-', '_']).to_string();
        let free = |d: &PathBuf| !d.exists() || made(d).is_some_and(|m| m.videos == folder && m.rough_first);
        let root = config.stacks_dir()?;
        let mut names = std::iter::once(name.clone()).chain((2..).map(|n| format!("{name} {n}")));
        let out = names.find_map(|n| Some(root.join(n)).filter(free)).context("no name is free")?;
        space::check_target(&out, config.allow_internal_disk)?;
        std::fs::create_dir_all(&out).with_context(|| format!("cannot make {}", out.display()))?;
        if made(&out).is_none() {
            write(
                &out,
                &Made {
                    videos: folder.into(),
                    how: USUAL,
                    scores: vec![],
                    rough_first: true,
                    stacked: BTreeMap::new(),
                    given: BTreeSet::new(),
                    trials: vec![],
                    seconds: None,
                },
            )?;
        }
        let part = out.join(".part");
        std::fs::create_dir_all(&part)?;
        let (next, done, failed) = (AtomicUsize::new(0), AtomicUsize::new(0), Mutex::new(vec![]));
        let one = |v: &Path| -> Result<()> {
            let name = sunlapse_restack::stack_name(v).context("a video without a name")?;
            if !out.join(&name).is_file() {
                sunlapse_restack::rough(v, &part)?;
                std::fs::rename(part.join(&name), out.join(&name))?;
            }
            Ok(())
        };
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).div_ceil(2);
        std::thread::scope(|s| {
            for _ in 0..threads {
                s.spawn(|| {
                    while let Some(v) = all.get(next.fetch_add(1, Ordering::Relaxed)).filter(|_| go_on(stop).is_ok()) {
                        if let Err(e) = one(v) {
                            failed.lock().unwrap_or_else(|e| e.into_inner()).push(e);
                        }
                        say("Looking at the videos", (done.fetch_add(1, Ordering::Relaxed) + 1) as f64 / all.len() as f64);
                    }
                });
            }
        });
        let _ = std::fs::remove_dir_all(&part);
        go_on(stop)?;
        // one that was cut off while it was recorded is no reason to have no day
        let mut failed = failed.into_inner().unwrap_or_else(|e| e.into_inner());
        if failed.len() == all.len() {
            return Err(failed.swap_remove(0));
        }
        for p in stacks_beside(folder).map_or(vec![], |d| folder::list(&d).0) {
            let to = out.join(p.file_name().unwrap_or_default());
            if !to.exists() {
                std::fs::copy(&p, &to).with_context(|| format!("cannot copy {}", p.display()))?;
                let name = p.file_stem().unwrap_or_default().to_string_lossy().to_string();
                update(&out, |m| Ok(m.given.insert(name)))?;
            }
        }
        Ok(out)
    }

    /// The video of a frame.
    fn video_of(m: &Made, frame: &str) -> Result<PathBuf> {
        space::check_mounted(&m.videos)?;
        let name = format!("{frame}.fits");
        let v = videos(&m.videos).into_iter().find(|v| sunlapse_restack::stack_name(v).is_some_and(|n| n == name));
        v.with_context(|| format!("the video of {frame} is not in {}", m.videos.display()))
    }

    fn one(stacks: &Path, m: &Made, frame: &str, how: How) -> Result<()> {
        ensure!((0.01..=1.0).contains(&how.keep), "keep 1 to 100 percent of the frames");
        // a trial goes on for a moment when something else was started
        static ONE: Mutex<()> = Mutex::new(());
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        let to = waiting(stacks, frame, how);
        let folder = to.parent().context("no folder")?;
        std::fs::create_dir_all(folder)?;
        let t = Instant::now();
        if sunlapse_restack::stack(&video_of(m, frame)?, folder, how)? {
            let beside = beside(&stacks.join(format!("{frame}.fits")), &to)?;
            update(stacks, |m| {
                m.trials.retain(|t| (t.frame.as_str(), t.how) != (frame, how));
                m.trials.push(Trial { frame: frame.into(), how, beside });
                m.seconds = Some(t.elapsed().as_secs_f64());
                Ok(())
            })?;
        }
        Ok(())
    }

    /// Stacks the video of one frame, to look at it. The run uses it again.
    pub fn try_one(stacks: &Path, frame: &str, how: How) -> Result<()> {
        let m = made(stacks).filter(|m| m.rough_first).context("this day is not from videos that SunLapse can stack")?;
        ensure!(!m.given.contains(frame), "there is no video of this frame, only a stack");
        // the picture of the day is this one already
        if m.stacked.get(frame) == Some(&how) {
            return Ok(());
        }
        one(stacks, &m, frame, how)
    }

    /// Stacks these frames in the way that is chosen. The rough pictures are replaced all at once at the end, so that a stop leaves the day as it is.
    pub fn stack_these(stacks: &Path, frames: &[String], stop: &AtomicBool, progress: &dyn Fn(f64)) -> Result<()> {
        let m = made(stacks).filter(|m| m.rough_first).context("this day is not from videos that SunLapse can stack")?;
        let t = Instant::now();
        let mut new = 0;
        for (i, f) in frames.iter().enumerate() {
            go_on(stop)?;
            if !waiting(stacks, f, m.how).is_file() {
                one(stacks, &m, f, m.how)?;
                new += 1;
            }
            progress((i + 1) as f64 / frames.len() as f64);
        }
        for f in frames {
            std::fs::rename(waiting(stacks, f, m.how), stacks.join(format!("{f}.fits")))?;
        }
        update(stacks, |now| {
            now.stacked.extend(frames.iter().map(|f| (f.clone(), m.how)));
            // they lay beside pictures that are not there any more
            let gone: Vec<Trial> = now.trials.extract_if(.., |t| frames.contains(&t.frame)).collect();
            gone.iter().for_each(|t| drop(std::fs::remove_file(waiting(stacks, &t.frame, t.how))));
            if new > 4 {
                now.seconds = Some(t.elapsed().as_secs_f64() / new as f64);
            }
            Ok(())
        })
    }

    fn some_videos(folder: &Path) -> Result<Vec<PathBuf>> {
        let all = videos(folder);
        ensure!(!all.is_empty(), "there are no videos (.ser) in {}", folder.display());
        Ok(all)
    }
}
#[cfg(unix)]
pub use here::{analyze, open, stack, stack_these, try_one, videos};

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

    pub fn open(_: &Config, folder: &Path, stop: &AtomicBool, say: Say) -> Result<PathBuf> {
        analyze(folder, stop, say).map(|_| PathBuf::new())
    }

    pub fn try_one(_: &Path, _: &str, _: How) -> Result<()> {
        anyhow::bail!("videos cannot be stacked on Windows yet")
    }

    pub fn stack_these(_: &Path, _: &[String], _: &AtomicBool, _: &dyn Fn(f64)) -> Result<()> {
        anyhow::bail!("videos cannot be stacked on Windows yet")
    }
}
#[cfg(not(unix))]
pub use missing::{analyze, open, stack, stack_these, try_one, videos};

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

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
        std::fs::write(s.join(FILE), json!({ "videos": "/elsewhere", "how": how }).to_string()).unwrap();
        assert_eq!(videos_of(&s), Some("/elsewhere".into()));
        std::fs::remove_dir_all(d).unwrap();
    }
}
