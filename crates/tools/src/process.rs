//! Starting another program and following what it prints.

use anyhow::{bail, Context, Result};
use std::io::{BufRead, BufReader, Read};
use std::process::{Command, Stdio};

/// Runs a program to its end, giving every line of its output to `line`. Fails with what it wrote as errors.
pub fn run(cmd: &mut Command, mut line: impl FnMut(&str)) -> Result<()> {
    let name = cmd.get_program().to_string_lossy().to_string();
    let mut child = cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().with_context(|| format!("cannot start {name}"))?;
    let mut err = child.stderr.take().expect("piped");
    // read on its own thread: a program that fills one pipe while we wait on the other would never end
    let errors = std::thread::spawn(move || {
        let mut s = Vec::new();
        let _ = err.read_to_end(&mut s);
        String::from_utf8_lossy(&s).to_string()
    });
    for l in BufReader::new(child.stdout.take().expect("piped")).split(b'\n') {
        line(String::from_utf8_lossy(&l?).trim_end());
    }
    let status = child.wait()?;
    let errors = errors.join().unwrap_or_default();
    if !status.success() {
        let tail: Vec<&str> = errors.lines().filter(|l| !l.trim().is_empty()).collect();
        bail!("{}", if tail.is_empty() { format!("{name} ended with {status}") } else { tail[tail.len().saturating_sub(8)..].join("\n") });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn output_is_followed_and_errors_are_told() {
        let mut seen = vec![];
        run(Command::new("sh").args(["-c", "echo a; echo b"]), |l| seen.push(l.to_string())).unwrap();
        assert_eq!(seen, ["a", "b"]);
        let e = run(Command::new("sh").args(["-c", "echo broken >&2; exit 3"]), |_| {}).unwrap_err();
        assert_eq!(e.to_string(), "broken");
    }

    #[test]
    fn a_flood_of_errors_does_not_block() {
        run(Command::new("sh").args(["-c", "i=0; while [ $i -lt 20000 ]; do echo xxxxxxxxxx >&2; i=$((i+1)); done; echo ok"]), |_| {}).unwrap();
    }
}
