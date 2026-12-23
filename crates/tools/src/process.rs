//! Starting another program, following what it prints, and ending it when the user stops the work.

use anyhow::{bail, Context, Result};
use std::ffi::OsStr;
use std::io::{BufRead, BufReader, Read};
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
    c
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
