//! Starting another program, following what it prints, and ending it when the user stops the work.

use anyhow::{bail, Context, Result};
use std::ffi::{OsStr, OsString};
use std::io::{BufRead, BufReader, Read};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;

/// The error of work that the user stopped.
#[derive(Debug)]
pub struct Stopped;

impl std::fmt::Display for Stopped {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("stopped")
    }
}

impl std::error::Error for Stopped {}

/// A program to start. On Windows it does not open a console window of its own.
pub fn command(program: impl AsRef<OsStr>) -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(program);
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000 /* CREATE_NO_WINDOW */);
    outside(&mut c);
    c
}

/// Lets a program start as if it were opened by hand. An AppImage brings its own libraries and tells of them in the environment, and another
/// program that is given them, such as Siril or the browser, finds the wrong ones and may not even start.
pub fn outside(c: &mut Command) {
    let Some(variables) = before_appimage() else { return };
    for (name, value) in variables {
        match value {
            Some(v) => c.env(name, v),
            None => c.env_remove(name),
        };
    }
    c.current_dir(outside_folder());
}

/// The same for this program itself, before a newer AppImage takes its place: it would keep the older one open, and pass its libraries on.
pub fn go_outside() {
    let Some(variables) = before_appimage() else { return };
    for (name, value) in variables {
        match value {
            Some(v) => std::env::set_var(name, v),
            None => std::env::remove_var(name),
        }
    }
    let _ = std::env::set_current_dir(outside_folder());
}

/// In an AppImage, the variables that it has changed, as they were before.
fn before_appimage() -> Option<Vec<(OsString, Option<String>)>> {
    let own = std::env::var_os("APPDIR").filter(|d| cfg!(target_os = "linux") && !d.is_empty())?;
    let changed = std::env::vars_os().filter_map(|(name, value)| {
        let was = without(&own.to_string_lossy(), &name.to_string_lossy(), &value.to_string_lossy());
        (was.as_deref() != Some(&*value.to_string_lossy())).then_some((name, was))
    });
    Some(changed.collect())
}

/// A program in an AppImage begins inside it, and the AppImage cannot be closed as long as another one is in there.
fn outside_folder() -> PathBuf {
    std::env::var_os("HOME").map_or_else(|| "/".into(), PathBuf::from)
}

/// A variable as it was before the AppImage in the folder `own` was started, or `None` if it was not there.
fn without(own: &str, name: &str, value: &str) -> Option<String> {
    // what AppImages set besides paths
    if ["APPDIR", "APPIMAGE", "ARGV0", "OWD", "GTK_THEME", "PYTHONDONTWRITEBYTECODE"].contains(&name) {
        return None;
    }
    if !value.contains(own) {
        return Some(value.into());
    }
    let left: Vec<&str> = value.split(':').filter(|p| !p.is_empty() && !p.starts_with(own)).collect();
    (!left.is_empty()).then(|| left.join(":"))
}

pub fn go_on(stop: &AtomicBool) -> Result<()> {
    if stop.load(Ordering::Relaxed) {
        bail!(Stopped);
    }
    Ok(())
}

/// Runs a program to its end or until `stop` is set, giving every line of its output to `line`. Fails with what it wrote as errors.
pub fn run(cmd: &mut Command, stop: &AtomicBool, mut line: impl FnMut(&str)) -> Result<()> {
    go_on(stop)?;
    let name = cmd.get_program().to_string_lossy().to_string();
    let mut child = cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().with_context(|| format!("cannot start {name}"))?;
    let mut err = child.stderr.take().expect("piped");
    // read on its own thread: a program that fills one pipe while we wait on the other would never end
    let errors = std::thread::spawn(move || {
        let mut s = Vec::new();
        let _ = err.read_to_end(&mut s);
        String::from_utf8_lossy(&s).to_string()
    });
    let out = BufReader::new(child.stdout.take().expect("piped"));
    let (child, ended) = (Mutex::new(child), AtomicBool::new(false));
    let status = std::thread::scope(|s| {
        s.spawn(|| {
            while !ended.load(Ordering::Relaxed) {
                if stop.load(Ordering::Relaxed) {
                    let _ = child.lock().unwrap_or_else(|e| e.into_inner()).kill();
                    return;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
        });
        let read = (|| {
            for l in out.split(b'\n') {
                line(String::from_utf8_lossy(&l?).trim_end());
            }
            anyhow::Ok(())
        })();
        // it has closed its output, so it is about to end; it can still be killed while we wait
        let status = loop {
            match child.lock().unwrap_or_else(|e| e.into_inner()).try_wait() {
                Ok(None) => {}
                r => break r,
            }
            std::thread::sleep(Duration::from_millis(5));
        };
        ended.store(true, Ordering::Relaxed);
        read.and(Ok(status?.expect("it has ended")))
    })?;
    if !status.success() {
        go_on(stop)?;
    }
    let errors = errors.join().unwrap_or_default();
    if !status.success() {
        let tail: Vec<&str> = errors.lines().filter(|l| !l.trim().is_empty()).collect();
        bail!("{}", if tail.is_empty() { format!("{name} ended with {status}") } else { tail[tail.len().saturating_sub(8)..].join("\n") });
    }
    Ok(())
}

// the stand-ins are shell scripts
#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn a_program_outside_an_appimage_gets_nothing_of_it() {
        let of = |name: &str, value: &str| without("/tmp/.mount_SunLapAbCdEf", name, value);
        assert_eq!(of("PATH", "/tmp/.mount_SunLapAbCdEf/usr/bin:/usr/local/bin:/usr/bin").as_deref(), Some("/usr/local/bin:/usr/bin"));
        assert_eq!(of("LD_LIBRARY_PATH", "/tmp/.mount_SunLapAbCdEf/usr/lib/:/tmp/.mount_SunLapAbCdEf/usr/lib/x86_64-linux-gnu/:"), None);
        assert_eq!(of("GTK_PATH", "/tmp/.mount_SunLapAbCdEf//usr/lib/x86_64-linux-gnu/gtk-3.0"), None);
        assert_eq!(of("APPIMAGE", "/home/astro/SunLapse.AppImage"), None);
        assert_eq!(of("DISPLAY", ":0").as_deref(), Some(":0"));
        assert_eq!(of("EMPTY", "").as_deref(), Some(""));
    }

    #[test]
    fn output_is_followed_and_errors_are_told() {
        let mut seen = vec![];
        run(Command::new("sh").args(["-c", "echo a; echo b"]), &AtomicBool::new(false), |l| seen.push(l.to_string())).unwrap();
        assert_eq!(seen, ["a", "b"]);
        let e = run(Command::new("sh").args(["-c", "echo broken >&2; exit 3"]), &AtomicBool::new(false), |_| {}).unwrap_err();
        assert_eq!(e.to_string(), "broken");
    }

    #[test]
    fn a_flood_of_errors_does_not_block() {
        run(
            Command::new("sh").args(["-c", "i=0; while [ $i -lt 20000 ]; do echo xxxxxxxxxx >&2; i=$((i+1)); done; echo ok"]),
            &AtomicBool::new(false),
            |_| {},
        )
        .unwrap();
    }

    #[test]
    fn a_program_is_ended_when_the_work_is_stopped() {
        let (stop, t) = (AtomicBool::new(false), std::time::Instant::now());
        let e = run(Command::new("sh").args(["-c", "echo here; exec sleep 60"]), &stop, |_| stop.store(true, Ordering::Relaxed)).unwrap_err();
        assert!(e.is::<Stopped>() && t.elapsed().as_secs() < 10);
        assert!(run(&mut Command::new("true"), &stop, |_| {}).unwrap_err().is::<Stopped>());
    }
}
