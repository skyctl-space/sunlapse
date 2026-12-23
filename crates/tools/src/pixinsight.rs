//! PixInsight, unattended: an instance of our own is started with the look's process icons, a script applies them to every frame, and the
//! instance is ended again. A PixInsight the user has open is not touched (ADR 0005).

use crate::process::{command, go_on};
use anyhow::{bail, Context, Result};
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

const SCRIPT: &str = include_str!("../assets/finish.js");
/// The application slots tried; far from 1, 2, ... that PixInsight gives to windows opened by hand.
const SLOTS: std::ops::Range<u32> = 201..216;
const START: Duration = Duration::from_secs(120);
/// Without any sign of progress for this long, the instance is taken for stuck (a licence question, a dialog).
const SILENCE: Duration = Duration::from_secs(300);

pub struct PixInsight(pub PathBuf);

/// Our instance; ended whatever happens.
struct Instance<'a> {
    program: &'a Path,
    slot: u32,
    child: Child,
}

impl Drop for Instance<'_> {
    fn drop(&mut self) {
        let _ =
            command(self.program).arg(format!("--terminate={}", self.slot)).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
        for _ in 0..50 {
            if !matches!(self.child.try_wait(), Ok(None)) {
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// A path as PixInsight's scripts write it, also on Windows.
fn slashes(p: &Path) -> String {
    let s = p.to_string_lossy();
    if cfg!(windows) {
        s.replace('\\', "/")
    } else {
        s.to_string()
    }
}

impl PixInsight {
    fn output(&self, args: &[String]) -> Result<String> {
        let o = command(&self.0).args(args).stdin(Stdio::null()).output().with_context(|| format!("cannot start {}", self.0.display()))?;
        Ok(String::from_utf8_lossy(&o.stdout).to_string())
    }

    /// The slots in use, from `PixInsight -e`; `None` for one whose process is gone.
    fn slots(&self) -> Result<Vec<(u32, Option<u32>)>> {
        Ok(self
            .output(&["-e".into()])?
            .lines()
            .filter_map(|l| {
                let mut w = l.split_whitespace();
                Some((w.next()?.parse().ok()?, w.next()?.parse().ok()))
            })
            .collect())
    }

    fn start(&self, look: &Path, stop: &AtomicBool) -> Result<Instance<'_>> {
        let used = self.slots()?;
        let slot = SLOTS.into_iter().find(|s| used.iter().all(|u| u.0 != *s)).context("every PixInsight slot is in use")?;
        let child = command(&self.0)
            .args([format!("-n={slot}"), "--automation-mode".into(), "--no-focus-stealing".into()])
            .arg(look)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .with_context(|| format!("cannot start {}", self.0.display()))?;
        let mut i = Instance { program: &self.0, slot, child };
        let t = Instant::now();
        while !self.slots()?.contains(&(slot, Some(i.child.id()))) {
            if let Some(s) = i.child.try_wait()? {
                bail!("PixInsight ended at once ({s})");
            }
            if t.elapsed() > START {
                bail!("PixInsight did not start in {} seconds", START.as_secs());
            }
            go_on(stop)?;
            std::thread::sleep(Duration::from_millis(500));
        }
        Ok(i)
    }

    /// Applies the look to every file. `work` is a folder for the script and its log. `done` gets the number of each finished job.
    pub fn finish(
        &self,
        jobs: &[(PathBuf, PathBuf)],
        look: &Path,
        icon: Option<&str>,
        work: &Path,
        stop: &AtomicBool,
        done: &dyn Fn(usize) -> Result<()>,
    ) -> Result<String> {
        go_on(stop)?;
        let (script, log) = (work.join(".finish.js"), work.join(".finish.log"));
        let _ = std::fs::remove_file(&log);
        let jobs: Vec<_> = jobs.iter().map(|(from, to)| (slashes(from), slashes(to))).collect();
        let job = serde_json::json!({ "icon": icon, "frames": jobs, "log": slashes(&log) });
        std::fs::write(&script, format!("let job = {job};\n{SCRIPT}"))?;
        let r = self.watch(look, &script, &log, stop, done);
        let _ = std::fs::remove_file(&script);
        let _ = std::fs::remove_file(&log);
        r
    }

    fn watch(&self, look: &Path, script: &Path, log: &Path, stop: &AtomicBool, done: &dyn Fn(usize) -> Result<()>) -> Result<String> {
        let mut inst = self.start(look, stop)?;
        // an instance that is listed may not take scripts yet, or not have loaded the icons, so the script is sent again until it answers
        let mut sent = Instant::now();
        let send = |slot: u32| self.output(&[format!("-x={slot}:{}", slashes(script))]).map(|_| ());
        std::thread::sleep(Duration::from_secs(3));
        send(inst.slot)?;
        let (mut icon, mut seen, mut heard) = (String::new(), 0, Instant::now());
        loop {
            go_on(stop)?;
            std::thread::sleep(Duration::from_millis(300));
            let text = std::fs::read_to_string(log).unwrap_or_default();
            // the last line may be half written
            let lines: Vec<&str> = text.split_inclusive('\n').filter(|l| l.ends_with('\n')).map(str::trim_end).collect();
            for l in &lines[seen.min(lines.len())..] {
                heard = Instant::now();
                match l.split_once(' ').unwrap_or((l, "")) {
                    ("icon", n) => icon = n.to_string(),
                    ("done", n) => done(n.parse::<usize>().context("PixInsight's log is damaged")?.saturating_sub(1))?,
                    ("error", e) => bail!("PixInsight: {e}"),
                    ("end", _) => return Ok(icon),
                    _ => {}
                }
            }
            seen = lines.len();
            if let Some(s) = inst.child.try_wait()? {
                bail!("PixInsight ended before it was finished ({s})");
            }
            if !log.exists() && sent.elapsed() > Duration::from_secs(5) {
                send(inst.slot)?;
                sent = Instant::now();
            }
            if !log.exists() && heard.elapsed() > START {
                bail!("PixInsight did not load the process icons of {} in {} seconds", look.display(), START.as_secs());
            }
            if heard.elapsed() > SILENCE {
                bail!("PixInsight has not answered for {} minutes", SILENCE.as_secs() / 60);
            }
        }
    }
}

/// Whether a file holds PixInsight process icons.
pub fn is_look(p: &Path) -> bool {
    std::fs::read_to_string(p).is_ok_and(|t| t.contains("<xpsm") && t.contains("<icon "))
}
