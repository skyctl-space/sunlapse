//! PixInsight, unattended: an instance of our own is started with the user's process icons, a script applies one of them to every frame, and
//! the instance is ended again. A PixInsight that the user has open is not touched (ADR 0005, 0019).

use crate::process::{command, go_on};
use anyhow::{bail, Context, Result};
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const SCRIPT: &str = include_str!("../assets/finish.js");
/// The application slots tried; far from 1, 2, ... that PixInsight gives to windows opened by hand.
const SLOTS: std::ops::Range<u32> = 201..216;
const START: Duration = Duration::from_secs(120);
/// Without any sign of progress for this long, the instance is taken for stuck (a licence question, a dialog).
const SILENCE: Duration = Duration::from_secs(300);

/// Pictures that are made for PixInsight before it asks for them.
const AHEAD: usize = 6;

pub struct PixInsight(pub PathBuf);

/// What PixInsight has to do.
pub struct Task<'a> {
    /// The file with the process icons, and the one to run.
    pub icons: &'a Path,
    pub icon: &'a str,
    /// Writes the picture for a target, by its number, to this file.
    pub make: &'a (dyn Fn(usize, &Path) -> Result<()> + Sync),
    /// The finished pictures: JPEG, or all of them TIFF with 16 bits.
    pub targets: &'a [PathBuf],
    /// A folder for the pictures in between, the script and its log.
    pub work: &'a Path,
}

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

/// What went wrong, and what to do about the mistake that is easy to make: an icon made on a grey picture gets a color one, or the other way round.
fn told(error: &str) -> String {
    let e = error.to_lowercase();
    if e.contains("on color images") {
        format!("PixInsight: {error} The icon was made on a gray picture: choose PixInsight alone, or make one on a frame that has its color.")
    } else if e.contains("on grayscale images") {
        format!("PixInsight: {error} The icon was made on a color picture: choose Both, or make one on a gray frame.")
    } else {
        format!("PixInsight: {error}")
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

    fn start(&self, icons: &Path, stop: &AtomicBool) -> Result<Instance<'_>> {
        let used = self.slots()?;
        let slot = SLOTS.into_iter().find(|s| used.iter().all(|u| u.0 != *s)).context("every PixInsight slot is in use")?;
        let child = command(&self.0)
            .args([format!("-n={slot}"), "--automation-mode".into(), "--no-focus-stealing".into()])
            .arg(icons)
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

    /// Runs the icon on every picture. `done` gets the number of each finished target.
    pub fn finish(&self, t: &Task, stop: &AtomicBool, done: &dyn Fn(usize) -> Result<()>) -> Result<()> {
        go_on(stop)?;
        let (script, log) = (t.work.join(".finish.js"), t.work.join(".finish.log"));
        let _ = std::fs::remove_file(&log);
        let input = |n: usize| t.work.join(format!("for-pixinsight-{n}.tif"));
        let frames: Vec<_> = t.targets.iter().enumerate().map(|(n, to)| (slashes(&input(n)), slashes(to))).collect();
        let job = serde_json::json!({ "icon": t.icon, "frames": frames, "log": slashes(&log) });
        std::fs::write(&script, format!("let job = {job};\n{SCRIPT}"))?;
        let (finished, over, failed) = (AtomicUsize::new(0), AtomicBool::new(false), Mutex::new(None));
        let feed = || {
            for n in 0..t.targets.len() {
                while n >= finished.load(Ordering::Relaxed) + AHEAD && !over.load(Ordering::Relaxed) {
                    std::thread::sleep(Duration::from_millis(50));
                }
                if over.load(Ordering::Relaxed) {
                    return;
                }
                if let Err(e) = (t.make)(n, &input(n)) {
                    *failed.lock().unwrap_or_else(|e| e.into_inner()) = Some(e);
                    return;
                }
            }
        };
        let r = std::thread::scope(|s| {
            s.spawn(feed);
            let trouble = || failed.lock().unwrap_or_else(|e| e.into_inner()).take().map_or(Ok(()), Err);
            let one = |n: usize| {
                let _ = std::fs::remove_file(input(n));
                finished.fetch_add(1, Ordering::Relaxed);
                done(n)
            };
            let r = self.watch(t.icons, &script, &log, stop, &trouble, &one);
            over.store(true, Ordering::Relaxed);
            r
        });
        (0..t.targets.len()).for_each(|n| drop(std::fs::remove_file(input(n))));
        let _ = std::fs::remove_file(&script);
        let _ = std::fs::remove_file(&log);
        r
    }

    /// Starts the instance, gives it the script and follows its log. `trouble` tells what went wrong meanwhile on our side.
    fn watch(
        &self,
        icons: &Path,
        script: &Path,
        log: &Path,
        stop: &AtomicBool,
        trouble: &dyn Fn() -> Result<()>,
        done: &dyn Fn(usize) -> Result<()>,
    ) -> Result<()> {
        let mut inst = self.start(icons, stop)?;
        // an instance that is listed may not take scripts yet, or not have loaded the icons, so the script is sent again until it answers
        let mut sent = Instant::now();
        let send = |slot: u32| self.output(&[format!("-x={slot}:{}", slashes(script))]).map(|_| ());
        std::thread::sleep(Duration::from_secs(3));
        send(inst.slot)?;
        let (mut seen, mut heard) = (0, Instant::now());
        loop {
            go_on(stop)?;
            trouble()?;
            std::thread::sleep(Duration::from_millis(200));
            let text = std::fs::read_to_string(log).unwrap_or_default();
            // the last line may be half written
            let lines: Vec<&str> = text.split_inclusive('\n').filter(|l| l.ends_with('\n')).map(str::trim_end).collect();
            for l in &lines[seen.min(lines.len())..] {
                heard = Instant::now();
                match l.split_once(' ').unwrap_or((l, "")) {
                    ("done", n) => done(n.parse::<usize>().context("PixInsight's log is damaged")?.saturating_sub(1))?,
                    ("error", e) => bail!("{}", told(e)),
                    ("end", _) => return Ok(()),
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
                bail!("PixInsight did not load the process icons of {} in {} seconds", icons.display(), START.as_secs());
            }
            if heard.elapsed() > SILENCE {
                bail!("PixInsight has not answered for {} minutes", SILENCE.as_secs() / 60);
            }
        }
    }
}

#[cfg(test)]
#[cfg(unix)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    /// Stands in for PixInsight. As the program, it is listed with `-e` once it runs, gets the script with `-x`, and ends with `--terminate`.
    const FAKE: &str = r#"#!/bin/sh
d="$(dirname "$0")"
case "$1" in
-e) cat "$d/slots" 2>/dev/null; exit 0;;
-x=*) echo "${1#-x=*:}" > "$d/script"; exit 0;;
--terminate=*) kill $(cat "$d/pid"); rm "$d/slots"; exit 0;;
-n=*) echo $$ > "$d/pid"; echo "${1#-n=} $$" > "$d/slots";;
esac
while [ ! -s "$d/script" ]; do sleep 0.05; done
w="$(dirname "$(cat "$d/script")")"
echo begin > "$w/.finish.log"
for n in 0 1 2 3 4 5 6 7 8 9 10 11; do
  while [ ! -f "$w/for-pixinsight-$n.tif" ]; do sleep 0.01; done
  ls "$w" | grep -c for-pixinsight >> "$d/waiting"
  if [ $n = "$(cat "$d/fail" 2>/dev/null)" ]; then echo "error it broke" >> "$w/.finish.log"; exec sleep 20; fi
  cp "$w/for-pixinsight-$n.tif" "$w/$n.jpg"
  echo "done $((n + 1))" >> "$w/.finish.log"
done
echo end >> "$w/.finish.log"
exec sleep 20
"#;

    #[test]
    fn every_frame_goes_through_an_instance_of_our_own() {
        let d = std::env::temp_dir().join(format!("sunlapse-pi-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let work = d.join("a folder");
        std::fs::create_dir_all(&work).unwrap();
        let fake = d.join("pi");
        std::fs::write(&fake, FAKE).unwrap();
        std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
        let targets: Vec<PathBuf> = (0..12).map(|n| work.join(format!("{n}.jpg"))).collect();
        let write = |n: usize, to: &Path| {
            let part = to.with_extension("part");
            std::fs::write(&part, format!("{n}")).and_then(|_| std::fs::rename(part, to)).map_err(Into::into)
        };
        let run = |make: &(dyn Fn(usize, &Path) -> Result<()> + Sync)| {
            let seen = Mutex::new(vec![]);
            let t = Task { icons: Path::new("x.xpsm"), icon: "a", make, targets: &targets, work: &work };
            let r = PixInsight(fake.clone()).finish(&t, &AtomicBool::new(false), &|n| {
                seen.lock().unwrap().push(n);
                Ok(())
            });
            let left = std::fs::read_dir(&work).unwrap().flatten().filter(|e| !e.file_name().to_string_lossy().ends_with(".jpg")).count();
            assert_eq!((left, d.join("slots").exists()), (0, false), "nothing is left, and the instance is ended");
            let _ = std::fs::remove_file(d.join("script"));
            (r.map_err(|e| format!("{e:#}")), seen.into_inner().unwrap())
        };
        assert_eq!(run(&write), (Ok(()), (0..12).collect()));
        assert!((0..12).all(|n| std::fs::read_to_string(&targets[n]).unwrap() == n.to_string()));
        let most = std::fs::read_to_string(d.join("waiting")).unwrap().lines().map(|l| l.parse::<usize>().unwrap()).max();
        assert!(most.unwrap() <= AHEAD + 1, "{most:?}");
        // a mistake on our side, and one on the other
        let broken = |n: usize, to: &Path| if n == 3 { bail!("no such picture") } else { write(n, to) };
        assert_eq!(run(&broken).0, Err("no such picture".into()));
        std::fs::write(d.join("fail"), "5").unwrap();
        assert_eq!(run(&write), (Err("PixInsight: it broke".into()), (0..5).collect()));
        std::fs::remove_dir_all(d).unwrap();
        assert!(told("ConvertToRGBColor cannot be executed on color images.").contains("alone"));
        assert_eq!(told("it broke"), "PixInsight: it broke");
    }
}
