//! ImPPG without its window: a Lua script is written and run with `ImPPG --run-script`.

use crate::process;
use anyhow::{bail, Context, Result};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

/// Used when there is no earlier look to start from.
pub const DEFAULT_LOOK: &str = include_str!("../assets/default-imppg.xml");

#[derive(Clone, Debug)]
pub struct Imppg(PathBuf);

/// A Lua string: every character that could end it or be read as an escape is written as a number.
fn lua(p: &Path) -> String {
    let mut s = String::from("\"");
    for c in p.to_string_lossy().chars() {
        match c {
            '"' | '\\' | '\0'..='\x1f' => s.push_str(&format!("\\{:03}", c as u32)),
            _ => s.push(c),
        }
    }
    s + "\""
}

/// Why an alignment failed, when it is the fault of one frame.
pub fn frame_without_limb(error: &str) -> Option<PathBuf> {
    error.lines().find_map(|l| {
        let l = l.trim_start_matches("error: ");
        let rest = l.strip_prefix("Could not find the limb in ").or_else(|| l.strip_prefix("Could not find the limb with forced radius in "))?;
        Some(PathBuf::from(rest.trim_end_matches('.')))
    })
}

impl Imppg {
    /// Fails for a version that cannot run without a window (it would open one and wait for ever).
    pub fn new(program: Option<PathBuf>) -> Result<Imppg> {
        let p = program.context("ImPPG was not found; name it in the settings")?;
        let bytes = std::fs::read(&p).with_context(|| format!("cannot read {}", p.display()))?;
        if !bytes.windows(12).any(|w| w == b"--run-script") {
            bail!("{} cannot run without its window: a version with --run-script is needed (see the installation guide)", p.display());
        }
        Ok(Imppg(p))
    }

    /// Whether it opens a picture handed to it. Released versions only start, also when a file is dropped on their icon.
    pub fn takes_files(program: &Path) -> bool {
        let name = b"c_MyApp12MacOpenFiles";
        cfg!(target_os = "macos") && std::fs::read(program).is_ok_and(|b| b.windows(name.len()).any(|w| w == name))
    }

    fn script(&self, dir: &Path, name: &str, text: &str, stop: &AtomicBool, line: impl FnMut(&str)) -> Result<()> {
        let f = dir.join(format!(".{name}.lua"));
        std::fs::write(&f, text)?;
        let r = process::run(process::command(&self.0).arg("--run-script").arg(&f), stop, line);
        let _ = std::fs::remove_file(f);
        r
    }

    /// Aligns on the Sun's limb and crops to what all the frames share.
    pub fn align(&self, files: &[PathBuf], out: &Path, stop: &AtomicBool, progress: &dyn Fn(f64)) -> Result<()> {
        let list: Vec<String> = files.iter().map(|f| lua(f)).collect();
        let text = format!("imppg.align_images({{\n{}\n}}, imppg.SOLAR_LIMB, imppg.CROP, true, {}, \"_aligned\", nil)\n", list.join(",\n"), lua(out));
        self.script(out, "align", &text, stop, |l| {
            if let Some(f) = l.strip_prefix("progress: ").and_then(|v| v.parse().ok()) {
                progress(f);
            }
        })
    }

    /// Applies the settings to every file, several ImPPGs side by side (each uses one core). `done` gets the number of each finished job.
    pub fn process(
        &self,
        jobs: &[(PathBuf, PathBuf)],
        look: &Path,
        out: &Path,
        stop: &AtomicBool,
        done: &(dyn Fn(usize) -> Result<()> + Sync),
    ) -> Result<()> {
        let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
        let workers = cores.saturating_sub(2).clamp(1, 12).min(jobs.len().max(1));
        std::thread::scope(|s| {
            let handles: Vec<_> = (0..workers)
                .map(|w| {
                    s.spawn(move || {
                        let mut text = String::new();
                        for (from, to) in jobs.iter().skip(w).step_by(workers) {
                            text += &format!(
                                "imppg.process_image_file({}, {}, {}, imppg.FITS_16)\nimppg.print(\"done\")\n",
                                lua(from),
                                lua(look),
                                lua(to)
                            );
                        }
                        let (mut n, mut failed) = (w, Ok(()));
                        self.script(out, &format!("process-{w}"), &text, stop, |l| {
                            if l == "done" && failed.is_ok() {
                                failed = done(n);
                                n += workers;
                            }
                        })?;
                        failed
                    })
                })
                .collect();
            handles.into_iter().map(|h| h.join().expect("an ImPPG worker panicked")).collect::<Result<Vec<()>>>()
        })?;
        Ok(())
    }
}

/// Whether a file holds ImPPG settings.
pub fn is_look(p: &Path) -> bool {
    std::fs::read_to_string(p).is_ok_and(|t| t.contains("<imppg>") && t.contains("<tone_curve"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_survive_as_lua_strings() {
        assert_eq!(lua(Path::new("/a \"b\"/c\\d")), "\"/a \\034b\\034/c\\092d\"");
        assert_eq!(lua(Path::new("/año")), "\"/año\"");
    }

    #[test]
    fn the_frame_at_fault_is_found_in_the_message() {
        assert_eq!(frame_without_limb("error: Could not find the limb in /a b/x.fits."), Some("/a b/x.fits".into()));
        assert_eq!(frame_without_limb("warning: x\nerror: Could not find the limb with forced radius in /y.fits."), Some("/y.fits".into()));
        assert_eq!(frame_without_limb("error: disk full"), None);
    }

    #[test]
    #[cfg(unix)]
    fn a_version_with_no_headless_mode_is_refused() {
        assert!(Imppg::new(Some("/bin/ls".into())).unwrap_err().to_string().contains("--run-script"));
        assert!(Imppg::new(None).is_err());
    }
}
