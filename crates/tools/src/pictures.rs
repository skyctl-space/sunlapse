//! The pictures of a finished video as files, with all the depth there is, to go on with them in another program (ADR 0025).

use crate::develop;
use crate::export::{Export, Mark};
use crate::overlay::{self, Sheet};
use crate::process::{self, go_on};
use crate::{frame, Event, Pipeline};
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicUsize, Ordering};
use sunlapse_core::canvas::Canvas;
use sunlapse_core::scan::Aligner;
use sunlapse_core::session::{Frame, Session, Stage};
use sunlapse_core::subject::Subject;
use sunlapse_core::{fits, picture};
use sunlapse_develop::{Kind, Round};

/// How far the pictures are made.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Far {
    /// Linear: the exposures of a round put together, aligned, a planet averaged with its neighbors, and nothing else.
    Aligned,
    /// With the sharpening and its tone curve. Only the color is left to do.
    #[default]
    Sharpened,
    /// With the color, as in the video.
    Finished,
}

impl std::fmt::Display for Far {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(match self {
            Far::Aligned => "aligned",
            Far::Sharpened => "sharpened",
            Far::Finished => "finished",
        })
    }
}

/// A kind of file for showing a picture, with 8 bits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Shown {
    Png,
    Jpeg,
}

/// What is written of each frame.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Pictures {
    pub stage: Far,
    /// TIFF with 16 bits instead of FITS with 32. Finished pictures are always TIFF.
    pub tiff: bool,
    /// Finished pictures for showing them instead of going on with them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shown: Option<Shown>,
    /// Only what the frame of an exported video has, pixel for pixel. Without it the whole picture.
    pub part: Option<Export>,
    /// Only on finished pictures.
    pub mark: Option<Mark>,
    /// With the measurements of the day, only on finished pictures as well.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub overlay: bool,
}

/// Room that is left on the drive.
const SPARE: u64 = 200 << 20;

impl Pictures {
    pub fn check(&self) -> Result<()> {
        ensure!(self.mark.is_none() || self.stage == Far::Finished, "a logo goes only on finished pictures");
        ensure!(!self.overlay || self.stage == Far::Finished, "measurements go only on finished pictures");
        ensure!(self.shown.is_none() || self.stage == Far::Finished, "PNG and JPEG are for finished pictures");
        // the zoom of a video with bars is not one for a picture: see `cut`
        let part = self.part.clone().unwrap_or_default();
        Export { mark: self.mark.clone(), fps: None, ..part }.check()
    }

    pub fn is_tiff(&self) -> bool {
        self.shown.is_none() && (self.tiff || self.stage == Far::Finished)
    }

    /// What the kind of file is called.
    pub fn kind(&self) -> &'static str {
        match self.shown {
            Some(Shown::Png) => "PNG",
            Some(Shown::Jpeg) => "JPEG",
            None if self.is_tiff() => "TIFF",
            None => "FITS",
        }
    }

    /// The ends of file names that fit, the usual one first.
    pub fn ends(&self) -> &'static [&'static str] {
        match self.shown {
            Some(Shown::Png) => &["png"],
            Some(Shown::Jpeg) => &["jpg", "jpeg"],
            None if self.is_tiff() => &["tif", "tiff"],
            None => &["fits", "fit", "fts"],
        }
    }

    /// The part of a picture of this size that is written: left, top, width, height. There are no bars: a frame that is larger than the picture
    /// is the largest one that fits.
    fn cut(&self, w: usize, h: usize) -> [usize; 4] {
        let Some(p) = &self.part else { return [0, 0, w, h] };
        let [x, y, cw, ch] = Export { zoom: p.zoom.max(1.0), ..p.clone() }.frame(w as f64, h as f64);
        let one = |at: f64, part: f64, all: usize| {
            let from = (at.max(0.0).round() as usize).min(all - 1);
            (from, ((at + part).round() as usize).clamp(from + 1, all) - from)
        };
        let ((x, w), (y, h)) = (one(x, cw, w), one(y, ch, h));
        [x, y, w, h]
    }

    /// About how many bytes one picture of the day has.
    pub fn bytes(&self, s: &Session) -> u64 {
        let size = s.aligned.unwrap_or_else(|| s.crop().0);
        let [_, _, w, h] = self.cut((size.w as usize).max(1), (size.h as usize).max(1));
        let planes = if s.colored || self.stage == Far::Finished { 3 } else { 1 };
        let each = match self.shown {
            Some(_) => 1,
            None if self.is_tiff() => 2,
            None => 4,
        };
        (w * h * planes * each) as u64 + 8000
    }
}

/// The frames that the video has and that are still kept, in their order.
pub fn frames(s: &Session) -> Vec<&Frame> {
    s.in_video.as_ref().map_or(vec![], |v| s.kept().filter(|f| v.frames.contains(&f.name)).collect())
}

/// The name for a folder of pictures of the day, or for the picture of one frame, without the end of a file.
pub fn name(s: &Session, stage: Far, still: Option<&Frame>) -> String {
    match still {
        Some(f) if s.is_numbered() => format!("SunLapse {} No. {} {stage}", s.date, f.clock),
        Some(f) => format!("SunLapse {} {} {stage}", s.date, f.clock),
        None => format!("SunLapse {} {stage}", s.date),
    }
}

/// A place in this folder that is not taken: the name, or the name with a number.
pub fn free_place(folder: &Path, name: &str, end: &str) -> PathBuf {
    let with = |n: usize| folder.join(if n == 1 { format!("{name}{end}") } else { format!("{name} {n}{end}") });
    (1..).map(with).find(|p| p.symlink_metadata().is_err()).expect("there are names enough")
}

/// The name of a frame in the folder. The number comes first: a night goes over midnight, and some days have no times.
fn file(s: &Session, how: &Pictures, n: usize, f: &Frame) -> String {
    let clock = if s.is_numbered() { String::new() } else { format!("_{}", f.clock) };
    format!("SunLapse_{:04}{clock}_{}.{}", n + 1, how.stage, how.ends()[0])
}

/// Nothing of the user's is where a session or its stacks keep their files, where it would be deleted or taken for a new stack.
fn check_place(s: &Session, to: &Path) -> Result<()> {
    ensure!(to.is_absolute() && to.file_name().is_some(), "{} is not a full path", to.display());
    let folder = to.parent().and_then(|p| p.canonicalize().ok()).filter(|p| p.is_dir()).context("there is no such folder to export to")?;
    let inside = |d: &Path| d.canonicalize().is_ok_and(|d| folder.starts_with(d));
    ensure!(!inside(&s.stacks) && !inside(&s.source.join("stacks")), "{} is for the stacks; choose another folder", folder.display());
    // of the day's own folder only the top is free: the folders in it are emptied when their pictures are made again
    let own = s.dir.canonicalize().unwrap_or_else(|_| s.dir.clone());
    let ours = |p: &Path| {
        let first = p.components().next().map(|c| c.as_os_str().to_string_lossy().to_string()).unwrap_or_default();
        first.starts_with('.') || first == sunlapse_core::looks::FOLDER || Stage::ALL.iter().any(|t| t.folder() == Some(first.as_str()))
    };
    let whole = folder.join(to.file_name().unwrap_or_default());
    ensure!(!whole.strip_prefix(&own).is_ok_and(ours), "{} is a folder of the day itself; choose another one", folder.display());
    Ok(())
}

/// A hidden folder beside the target. It goes away with everything in it, whatever happens.
pub(crate) struct Work(pub PathBuf);

impl Work {
    pub fn beside(to: &Path) -> Result<Work> {
        let w = Work(to.with_file_name(format!(".{}.part", to.file_name().unwrap_or_default().to_string_lossy())));
        let _ = std::fs::remove_dir_all(&w.0);
        std::fs::create_dir(&w.0).with_context(|| format!("cannot write in {}", to.parent().unwrap_or(to).display()))?;
        Ok(w)
    }
}

impl Drop for Work {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A part of rows that have `per` values for each pixel.
fn cut<T: Copy>(d: &[T], w: usize, per: usize, [x, y, cw, ch]: [usize; 4]) -> Vec<T> {
    d.chunks_exact(w * per).skip(y).take(ch).flat_map(|r| &r[x * per..(x + cw) * per]).copied().collect()
}

fn to_16(v: f32) -> u16 {
    (v.clamp(0.0, 1.0) * 65535.0).round() as u16
}

/// A logo in the size it has on a picture, with 16 bits, and how strong each of its pixels is.
struct Logo {
    w: usize,
    h: usize,
    at: (i64, i64),
    pixels: Vec<u16>,
    opacity: f32,
}

impl Logo {
    /// On a picture of this size. ffmpeg reads and resizes it, as it does for a video.
    fn new(ffmpeg: &Path, m: &Mark, (w, h): (usize, usize)) -> Result<Logo> {
        let (size, edge) = (((m.size * w as f64).round() as usize).max(1), (m.margin * w as f64).round());
        let mut c = process::command(ffmpeg);
        c.args(["-hide_banner", "-loglevel", "error", "-nostdin", "-i"]).arg(&m.file);
        c.args(["-frames:v", "1", "-vf", &format!("format=rgba,scale={size}:-1:flags=lanczos,format=rgba64le"), "-f", "rawvideo", "pipe:1"]);
        let o = c.stdin(Stdio::null()).output().context("ffmpeg could not be started")?;
        let pixels: Vec<u16> = o.stdout.as_chunks().0.iter().map(|b| u16::from_le_bytes(*b)).collect();
        let tall = pixels.len() / (4 * size);
        let failed = || format!("the logo {} could not be read: {}", m.file.display(), String::from_utf8_lossy(&o.stderr).trim());
        ensure!(o.status.success() && tall > 0 && pixels.len() == 4 * size * tall, failed());
        let at = |all: usize, own: usize, k: f64| (edge + (all as f64 - own as f64 - 2.0 * edge) * k).floor() as i64;
        Ok(Logo { w: size, h: tall, at: (at(w, size, m.x), at(h, tall, m.y)), pixels, opacity: m.opacity as f32 })
    }

    fn put(&self, rgb: &mut [u16], w: usize, h: usize) {
        for (i, p) in self.pixels.as_chunks::<4>().0.iter().enumerate() {
            let (x, y) = (self.at.0 + (i % self.w) as i64, self.at.1 + (i / self.w) as i64);
            if (0..w as i64).contains(&x) && (0..h as i64).contains(&y) && i / self.w < self.h {
                let (k, to) = (p[3] as f32 / 65535.0 * self.opacity, 3 * (y as usize * w + x as usize));
                rgb[to..to + 3].iter_mut().zip(p).for_each(|(o, v)| *o = (*o as f32 + (*v as f32 - *o as f32) * k).round() as u16);
            }
        }
    }
}

/// Header lines that only describe how the numbers are stored.
const STORED: [&str; 13] =
    ["SIMPLE", "BITPIX", "NAXIS", "NAXIS1", "NAXIS2", "NAXIS3", "BZERO", "BSCALE", "EXTEND", "ROWORDER", "END", "CHECKSUM", "DATASUM"];

/// What is the same for all pictures of an export. `s` has the adjustments of the video.
struct Maker<'a> {
    s: &'a Session,
    how: &'a Pictures,
    disc: Option<Round>,
    logo: Option<Logo>,
    sheet: Option<Sheet>,
    history: Vec<String>,
}

impl Maker<'_> {
    /// The picture of an aligned file before the color.
    fn read(&self, from: &Path) -> Result<(usize, usize, Vec<f32>)> {
        if self.how.stage == Far::Aligned {
            return fits::read_with(from, |d, _, _, _| d.to_vec());
        }
        let sharpening = self.s.sharpening()?.settings;
        fits::read_with(from, |d, w, h, bottom_up| sharpening.apply_at(d, w, h, develop::seen(self.disc, h, bottom_up)))
    }

    /// The headers of the frame as text, for a kind of file that has none.
    fn about(&self, from: &Path, f: &Frame) -> String {
        let mut t = vec![format!("SunLapse {} {}, {}", self.s.date, f.clock, self.how.stage)];
        let own = picture::cards(from).into_iter().filter(|c| !STORED.contains(&c.0.as_str()) && !c.1.is_empty());
        t.extend(own.map(|(k, v)| if k == "HISTORY" || k == "COMMENT" { format!("{k} {v}") } else { format!("{k} = {v}") }));
        t.extend(self.history.iter().map(|h| format!("HISTORY sunlapse: {h}")));
        t.join("\n")
    }

    fn write(&self, from: &Path, to: &Path, f: &Frame) -> Result<()> {
        let (w, h, d) = self.read(from)?;
        if self.how.stage == Far::Finished {
            let rgb = self.s.color()?.settings.for_pixinsight(&d, w, h, false);
            return self.finished(from, to, f, (w, h), &rgb);
        }
        let part = self.how.cut(w, h);
        let planes: Vec<Vec<f32>> = d.chunks_exact(w * h).map(|p| cut(p, w, 1, part)).collect();
        let [_, _, cw, ch] = part;
        if !self.how.tiff {
            return fits::write_for_others(from, to, (cw, ch), &planes.concat(), &self.history);
        }
        let mixed: Vec<u16> = (0..cw * ch).flat_map(|i| planes.iter().map(move |p| to_16(p[i]))).collect();
        picture::write_tiff(to, cw, ch, &mixed, &self.about(from, f))
    }

    /// Writes a colored picture, with three values for each pixel.
    fn finished(&self, from: &Path, to: &Path, f: &Frame, (w, h): (usize, usize), rgb: &[u16]) -> Result<()> {
        let part = self.how.cut(w, h);
        let mut rgb = cut(rgb, w, 3, part);
        if let Some(o) = &self.sheet {
            let [x, y, w, h] = part;
            overlay::put(&o.draw(self.s, f, [x as f64, y as f64, 1.0], (w as u32, h as u32))?, &mut rgb);
        }
        if let Some(l) = &self.logo {
            l.put(&mut rgb, part[2], part[3]);
        }
        let (w, h) = (part[2], part[3]);
        let Some(kind) = self.how.shown else { return picture::write_tiff(to, w, h, &rgb, &self.about(from, f)) };
        let rgb: Vec<u8> = rgb.iter().map(|v| ((*v as u32 * 255 + 32767) / 65535) as u8).collect();
        match kind {
            Shown::Png => picture::write_png(to, w as u32, h as u32, &rgb),
            Shown::Jpeg => develop::write_jpeg(to, w, h, &rgb),
        }
    }
}

impl Pipeline<'_> {
    /// Writes the pictures of the video as files, with its adjustments, whatever was changed since: all of them into a new folder. Or that of the
    /// frame `still` into a file, with the adjustments in use now: that needs no video. Nothing of the day is changed, and nothing is left of an
    /// export that did not get to its end.
    pub fn pictures(&self, s: &Session, how: &Pictures, still: Option<&str>, to: &Path, replace: bool) -> Result<()> {
        ensure!(still.is_some() || s.in_video.is_some(), "there is no video yet: the pictures are made as they are in it");
        check_place(s, to)?;
        self.write_pictures(s, how, still, to, replace)
    }

    /// The picture of one frame, also in a folder of the day itself.
    pub fn still(&self, s: &Session, how: &Pictures, frame: &str, to: &Path) -> Result<()> {
        self.write_pictures(s, how, Some(frame), to, true)
    }

    fn write_pictures(&self, s: &Session, how: &Pictures, still: Option<&str>, to: &Path, replace: bool) -> Result<()> {
        how.check()?;
        let video = s.in_video.as_ref();
        let free = || {
            let taken = to.symlink_metadata();
            let may = taken.is_err() || replace && still.is_some() && taken.is_ok_and(|m| m.is_file());
            ensure!(may, "{} is there already; choose another name", to.display());
            Ok(())
        };
        free()?;
        ensure!(!how.mark.as_ref().is_some_and(|m| m.file == to), "this is the logo itself; choose another name");
        let (todo, looks, canvas) = match (still, video) {
            (None, Some(video)) => {
                let same = s.wanted_with(Stage::Calibrate, &video.looks) == video.calibrate;
                ensure!(same, "the day was aligned in another way since the video was made; update the video first");
                (frames(s), video.looks.clone(), None)
            }
            _ => {
                let f = s.frames.iter().find(|f| Some(f.name.as_str()) == still).context("there is no such frame")?;
                (vec![f], s.looks.used(), Canvas::of(s))
            }
        };
        ensure!(!todo.is_empty(), "every frame of the video was left out since");
        let (need, room) =
            (how.bytes(s) * todo.len() as u64 + SPARE, fs4::available_space(to.parent().unwrap_or(to)).context("cannot read the free space")?);
        ensure!(
            room > need,
            "the pictures need about {:.1} GB, and the drive has {:.1} GB free; choose another drive, or a smaller part",
            need as f64 / 1e9,
            room as f64 / 1e9
        );

        let work = Work::beside(to)?;
        let mut then = s.clone();
        (then.looks.sharpening, then.looks.color, then.looks.color_icon) = (looks.sharpening, looks.color, looks.color_icon);
        let mut aligned = s.dir.join(Stage::Align.folder().unwrap_or(""));
        let mut begin = 0.0;
        if still.is_some() {
            aligned = work.0.join("aligned");
            std::fs::create_dir(&aligned)?;
            frame::write(s, todo[0], canvas.as_ref(), &work.0, &aligned.join(Stage::Align.file(&todo[0].name)))?;
        } else if !todo.iter().all(|f| aligned.join(Stage::Align.file(&f.name)).is_file()) {
            begin = 0.5;
            aligned = self.align_again(s, &work.0, begin)?;
        }
        let from = |f: &Frame| aligned.join(Stage::Align.file(&f.name));
        let of = |k: Kind| then.looks.number(k, &then.looks.used()).unwrap_or(0);
        let mut history = vec![match how.stage {
            Far::Aligned => "aligned, linear".to_string(),
            Far::Sharpened => format!("sharpened (settings {}), with its tone curve", of(Kind::Sharpening)),
            Far::Finished => format!("sharpened (settings {}) and colored (settings {})", of(Kind::Sharpening), of(Kind::Color)),
        }];
        let (w, h, _) = fits::read(&from(todo[0]))?;
        let [x, y, cw, ch] = how.cut(w, h);
        if (cw, ch) != (w, h) {
            history.push(format!("cut to {cw} x {ch} pixels at {x}, {y} from the upper left"));
        }
        let logo = how.mark.as_ref().map(|m| Logo::new(&self.ffmpeg()?, m, (cw, ch))).transpose()?;
        let disc = canvas.filter(|_| s.subject == Subject::Sun).map_or_else(|| s.round(), |c| Some(c.round(1)));
        let sheet = match canvas {
            _ if !how.overlay => None,
            _ if still.is_some() => Sheet::new(s, canvas, &self.config.words)?,
            _ => Sheet::of_video(s, (w as u32, h as u32), &self.config.words)?,
        };
        let maker = Maker { s: &then, how, disc, logo, sheet, history };

        let folder = work.0.join("pictures");
        std::fs::create_dir(&folder)?;
        let jobs: Vec<develop::Job> = todo.iter().enumerate().map(|(n, f)| (from(f), folder.join(file(s, how, n, f)))).collect();
        let ready = AtomicUsize::new(0);
        let done = |_: usize| {
            let part = (ready.fetch_add(1, Ordering::Relaxed) + 1) as f64 / jobs.len() as f64;
            (self.events)(Event::Progress(Stage::Render, begin + (1.0 - begin) * part));
            Ok(())
        };
        if how.stage == Far::Finished && then.process().is_some() {
            let colored: Vec<PathBuf> = (0..jobs.len()).map(|n| work.0.join(format!("colored-{n}.tif"))).collect();
            self.in_pixinsight(&then, &work.0, &colored, &|n| maker.read(&jobs[n].0), &|n| {
                let (w, h, d) = picture::read_all(&colored[n])?;
                let at = |i: usize, p: usize| if d.len() == w * h { d[i] } else { d[p * w * h + i] };
                let rgb: Vec<u16> = (0..w * h).flat_map(|i| [0, 1, 2].map(|p| at(i, p).round() as u16)).collect();
                std::fs::remove_file(&colored[n])?;
                maker.finished(&jobs[n].0, &jobs[n].1, todo[n], (w, h), &rgb)?;
                done(n)
            })?;
        } else {
            let of: std::collections::HashMap<&Path, &Frame> = jobs.iter().zip(&todo).map(|(j, f)| (j.1.as_path(), *f)).collect();
            develop::each(&jobs, self.stop, &done, |from, to| maker.write(from, to, of[to]))?;
        }
        go_on(self.stop)?;
        // somebody else may have made one meanwhile
        free()?;
        let made = if still.is_some() { &jobs[0].1 } else { &folder };
        std::fs::rename(made, to).with_context(|| format!("cannot write {}", to.display()))
    }

    /// The aligned pictures of the day once more, beside the export: the user freed their space. They are the same as those of the video, because
    /// everything that they depend on is the same.
    fn align_again(&self, s: &Session, work: &Path, up_to: f64) -> Result<PathBuf> {
        let changed = "the aligned pictures of the day were deleted, and the day was changed since; update the video first";
        let of = &s.done(Stage::Align).filter(|_| s.is_current_for(Stage::Align) && s.rules.aligner == Aligner::Limb).context(changed)?.frames;
        (self.events)(Event::Note("the aligned pictures were deleted to free their space, so they are made again for this".into()));
        let mut t = s.clone();
        (t.dir, t.done) = (work.join("day"), vec![]);
        t.frames.iter_mut().for_each(|f| f.verdict.keep = of.contains(&f.name));
        let folder = work.join("aligned");
        std::fs::create_dir(&t.dir)?;
        std::fs::create_dir(&folder)?;
        let events = |e: Event| match e {
            Event::Progress(Stage::Blink, x) => (self.events)(Event::Progress(Stage::Render, up_to * 0.5 * x)),
            Event::Progress(_, x) => (self.events)(Event::Progress(Stage::Render, up_to * (0.5 + 0.5 * x))),
            _ => {}
        };
        let p = Pipeline { config: self.config, events: &events, stop: self.stop };
        p.blink(&mut t)?;
        p.align_on_limb(&t, &folder)?;
        p.average(&t, &folder)?;
        std::fs::remove_dir_all(&t.dir)?;
        Ok(folder)
    }
}

#[cfg(test)]
#[cfg(unix)]
mod tests {
    use super::*;
    use crate::{Config, Stopped};
    use std::os::unix::fs::PermissionsExt;
    use std::sync::atomic::AtomicBool;
    use sunlapse_core::crop::Size;
    use sunlapse_core::looks::Settings;
    use sunlapse_core::scan::{Rules, Scan};
    use sunlapse_core::session::{InVideo, Quality, Verdict};
    use sunlapse_develop::{Color, Process, Sharpening, Tone};

    const W: usize = 90;
    const H: usize = 70;

    /// Brighter to the right and much brighter further down, so that a picture that is turned or mirrored is another one. Frame by frame a little
    /// brighter.
    fn seen(n: usize, x: usize, y: usize) -> f32 {
        0.1 + 0.001 * n as f32 + 0.002 * x as f32 + 0.008 * y as f32
    }

    /// An aligned picture; every other one is stored with the bottom row first.
    fn aligned(n: usize) -> Vec<u8> {
        let up = n % 2 == 1;
        let mut b = String::new();
        let order = format!("ROWORDER= '{}'", if up { "BOTTOM-UP" } else { "TOP-DOWN" });
        let date = format!("DATE-OBS= '2026-12-24T05:0{n}:00.500'");
        for c in [
            "SIMPLE  = T",
            "BITPIX  = -32",
            "NAXIS   = 2",
            "NAXIS1  = 90",
            "NAXIS2  = 70",
            &order,
            &date,
            "EXPTIME = 0.004",
            "HISTORY sunlapse: aligned",
            "END",
        ] {
            b += &format!("{c:80}");
        }
        let mut b = format!("{b:2880}").into_bytes();
        let at = |i: usize| seen(n, i % W, if up { H - 1 - i / W } else { i / W });
        (0..W * H).for_each(|i| b.extend_from_slice(&at(i).to_be_bytes()));
        b.resize(b.len().div_ceil(2880) * 2880, 0);
        b
    }

    /// A night over midnight with six frames and its video. The second was left out before it, the last one was taken back since.
    fn made(name: &str) -> (Config, Session) {
        let root = std::env::temp_dir().join(format!("sunlapse-pictures-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("out")).unwrap();
        std::fs::create_dir_all(root.join("recorded/stacks/2026-12-23")).unwrap();
        let root = root.canonicalize().unwrap();
        let clocks = ["235800", "235900", "000000", "000100", "000200", "000300"];
        let frame = |i: usize| Frame {
            more: vec![],
            name: format!("f{}", 9 - i),
            clock: clocks[i].into(),
            source: root.join("none"),
            obs: String::new(),
            time: i as f64 * 60.0,
            size: Size { w: 100, h: 80 },
            quality: Quality::default(),
            disc: None,
            segment: 0,
            rotate: false,
            roll: 0.0,
            apart: None,
            way: None,
            part: None,
            verdict: if i == 1 { Verdict::auto("cloud".into()) } else { Verdict::keep() },
        };
        let scan = Scan { frames: (0..6).map(frame).collect(), ..Scan::default() };
        let (source, stacks) = (root.join("recorded"), root.join("recorded/stacks/2026-12-23"));
        let mut s = Session::new(&root.join("261223"), "2026-12-23", &source, &stacks, Rules::default(), scan);
        std::fs::create_dir_all(s.dir.join("aligned")).unwrap();
        (0..6).for_each(|i| std::fs::write(s.path(Stage::Align, &s.frames[i].name), aligned(i)).unwrap());
        s.set_done(Stage::Align, s.frames.iter().map(|f| f.name.clone()).collect());
        s.aligned = Some(Size { w: W as u32, h: H as u32 });
        s.adjust(&Settings::Sharpening(Sharpening { sigma: 1.1, iterations: 5, ..Sharpening::default() })).unwrap();
        s.adjust(&Settings::Color(Color::default())).unwrap();
        s.in_video = Some(InVideo {
            calibrate: s.wanted(Stage::Calibrate),
            finish: s.wanted(Stage::Finish),
            looks: s.looks.used(),
            frames: [0, 2, 3, 4].map(|i| s.frames[i].name.clone()).into(),
            at: 1,
            fps: None,
        });
        let used = s.looks.used();
        s.close_versions(&used);
        s.save().unwrap();
        (Config::default(), s)
    }

    fn out(s: &Session) -> PathBuf {
        s.dir.with_file_name("out")
    }

    fn run(c: &Config, s: &Session, how: &Pictures, still: Option<&str>, to: &Path) -> Result<()> {
        Pipeline { config: c, events: &|_| {}, stop: &AtomicBool::new(false) }.pictures(s, how, still, to, false)
    }

    fn names(folder: &Path) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(folder).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().to_string()).collect();
        v.sort();
        v
    }

    fn end(s: Session) {
        std::fs::remove_dir_all(s.dir.parent().unwrap()).unwrap();
    }

    #[test]
    fn a_folder_has_the_frames_of_the_video_in_order_with_their_headers_and_all_their_depth() {
        let (c, mut s) = made("folder");
        // one more is left out since
        s.frames[3].verdict.keep = false;
        let (to, how) = (out(&s).join("a b"), Pictures { stage: Far::Aligned, ..Pictures::default() });
        run(&c, &s, &how, None, &to).unwrap();
        let files = ["SunLapse_0001_235800_aligned.fits", "SunLapse_0002_000000_aligned.fits", "SunLapse_0003_000200_aligned.fits"];
        assert_eq!((names(&to), names(&out(&s))), (files.map(String::from).to_vec(), vec!["a b".to_string()]));
        for (file, n) in files.iter().zip([0, 2, 4]) {
            let (w, h, d) = fits::read(&to.join(file)).unwrap();
            assert_eq!((w, h), (W, H));
            assert!((0..W * H).all(|i| d[i] == seen(n, i % W, i / W)), "{file}: the very same numbers, the right way up");
            let cards = picture::cards(&to.join(file));
            let of = |k: &str| cards.iter().filter(|c| c.0 == k).map(|c| c.1.trim().to_string()).collect::<Vec<_>>();
            assert_eq!((of("BITPIX"), of("ROWORDER"), of("EXPTIME")), (vec!["-32".into()], vec!["BOTTOM-UP".into()], vec!["0.004".into()]));
            // Siril does not look for the word: the file itself has to begin with the bottom row
            let file = std::fs::read(to.join(file)).unwrap();
            let first = f32::from_be_bytes(file[file.len() - (W * H * 4).div_ceil(2880) * 2880..][..4].try_into().unwrap());
            assert_eq!(first, seen(n, 0, H - 1));
            assert_eq!(of("DATE-OBS"), [format!("2026-12-24T05:0{n}:00.500")]);
            let text = String::from_utf8_lossy(&file[..2880]).to_string();
            assert!(text.contains("HISTORY sunlapse: aligned ") && text.contains("HISTORY sunlapse: aligned, linear"), "{text}");
        }
        end(s);
    }

    #[test]
    fn sharpened_and_finished_pictures_are_those_of_the_video_but_deeper() {
        let (c, mut s) = made("same");
        // what the video was made of
        let (sharp, color) = (s.sharpening().unwrap().settings, s.color().unwrap().settings);
        let calibrated = s.dir.join("calibrated.fit");
        let stop = AtomicBool::new(false);
        // changes since then do not count
        s.adjust(&Settings::Sharpening(Sharpening { sigma: 3.0, iterations: 40, ..sharp.clone() })).unwrap();
        s.adjust(&Settings::Color(Color { red: Tone::default(), green: Tone::default(), blue: Tone::default(), ..color.clone() })).unwrap();
        let (one, two, three) = (out(&s).join("1"), out(&s).join("2"), out(&s).join("3"));
        run(&c, &s, &Pictures::default(), None, &one).unwrap();
        run(&c, &s, &Pictures { stage: Far::Finished, ..Pictures::default() }, None, &two).unwrap();
        run(&c, &s, &Pictures { tiff: true, ..Pictures::default() }, None, &three).unwrap();
        for (k, n) in [0, 2, 3, 4].into_iter().enumerate() {
            let job = [(s.path(Stage::Align, &s.frames[n].name), calibrated.clone())];
            develop::sharpen(&job, &sharp, None, &stop, &|_| Ok(())).unwrap();
            let (w, h, was) = fits::read_sharpened(&calibrated).unwrap();
            let name = |stage: &str, end: &str| format!("SunLapse_{:04}_{}_{stage}.{end}", k + 1, s.frames[n].clock);
            let (_, _, d) = fits::read(&one.join(name("sharpened", "fits"))).unwrap();
            assert!(d.iter().zip(&was).all(|(a, b)| (a - b).abs() <= 0.51 / 65535.0));
            assert!(d.iter().zip(&was).any(|(a, b)| a != b), "it is not rounded to 16 bits");
            let [a, right, below] = [(10, 10), (80, 10), (10, 60)].map(|(x, y)| d[y * W + x]);
            assert!(a > right && right > below, "the right way up, with the curve that turns bright to dark: {a} {right} {below}");
            let (_, _, t) = picture::read(&three.join(name("sharpened", "tif"))).unwrap();
            assert!(t.iter().zip(&was).all(|(a, b)| (a - b * 65535.0).abs() < 1.01));
            let bytes = color.apply(&was, w, h);
            let file = std::fs::read(two.join(name("finished", "tif"))).unwrap();
            let mut t = tiff_of(&file);
            assert!(t.iter().zip(&bytes).all(|(a, b)| (*a as f64 / 257.0 - *b as f64).abs() < 1.5));
            let text = String::from_utf8_lossy(&file);
            assert!(text.contains(&format!("DATE-OBS = 2026-12-24T05:0{n}:00.500")) && text.contains("and colored (settings 1)"));
            t.sort();
            t.dedup();
            assert!(t.len() > 1000, "{} levels", t.len());
        }
        end(s);
    }

    /// The values of a TIFF in the order of its pixels.
    fn tiff_of(bytes: &[u8]) -> Vec<u16> {
        let f = std::env::temp_dir().join(format!("sunlapse-tiff-{}-{:?}.tif", std::process::id(), std::thread::current().id()));
        std::fs::write(&f, bytes).unwrap();
        let (w, h, d) = picture::read_all(&f).unwrap();
        std::fs::remove_file(f).unwrap();
        let (n, planes) = (w * h, d.len() / (w * h));
        (0..n).flat_map(|i| [0, 1, 2].map(|p| d[(p % planes) * n + i] as u16)).collect()
    }

    #[test]
    fn a_still_is_one_frame_and_can_be_the_part_that_the_copy_shows() {
        let (c, s) = made("still");
        let part = Export { width: 640, height: 640, zoom: 2.0, x: 1.0, y: 1.0, ..Export::default() };
        let how = Pictures { stage: Far::Aligned, part: Some(part.clone()), ..Pictures::default() };
        let (to, f) = (out(&s).join("one.fits"), &s.frames[3]);
        run(&c, &s, &how, Some(&f.name), &to).unwrap();
        let (w, h, d) = fits::read(&to).unwrap();
        assert_eq!((w, h), (35, 35));
        assert!((0..w * h).all(|i| d[i] == seen(3, W - 35 + i % w, H - 35 + i / w)), "the lower right corner");
        assert!(how.bytes(&s) >= to.metadata().unwrap().len() - 2880 && how.bytes(&s) < 20_000);
        // a frame that is larger than the picture gives no bars
        let wide = Pictures { part: Some(Export { zoom: 0.1, width: 900, height: 700, ..part }), ..how.clone() };
        assert_eq!(wide.cut(W, H), [0, 0, W, H]);
        // left out, or not in the video yet: a still is only a look at the frame
        for n in [1, 5] {
            run(&c, &s, &how, Some(&s.frames[n].name), &out(&s).join(format!("{n}.fits"))).unwrap();
        }
        assert_eq!(names(&out(&s)), ["1.fits", "5.fits", "one.fits"]);
        // the same without any video; all of them need one
        let bare = Session { in_video: None, ..s.clone() };
        run(&c, &bare, &how, Some(&f.name), &out(&s).join("bare.fits")).unwrap();
        assert_eq!(fits::read(&out(&s).join("bare.fits")).unwrap(), (w, h, d));
        assert!(run(&c, &bare, &how, None, &out(&s).join("all")).unwrap_err().to_string().contains("no video yet"));
        assert!(run(&c, &s, &how, Some("nothing"), &out(&s).join("no.fits")).unwrap_err().to_string().contains("no such frame"));
        end(s);
    }

    #[test]
    fn nothing_is_overwritten_and_nothing_goes_where_the_day_keeps_its_files() {
        let (c, s) = made("place");
        let (how, name) = (Pictures::default(), s.frames[0].name.clone());
        let folder = out(&s).join("taken");
        std::fs::create_dir(&folder).unwrap();
        std::fs::write(out(&s).join("taken.fits"), "mine").unwrap();
        for (still, to) in [(None, &folder), (Some(name.as_str()), &out(&s).join("taken.fits"))] {
            let e = run(&c, &s, &how, still, to).unwrap_err().to_string();
            assert!(e.contains("is there already"), "{e}");
        }
        assert_eq!(std::fs::read_to_string(out(&s).join("taken.fits")).unwrap(), "mine");
        assert_eq!(free_place(&out(&s), "taken", ""), out(&s).join("taken 2"));
        assert_eq!(free_place(&out(&s), "taken", ".fits"), out(&s).join("taken 2.fits"));
        // a file that was agreed to be replaced is; a folder never
        let p = Pipeline { config: &c, events: &|_| {}, stop: &AtomicBool::new(false) };
        assert!(p.pictures(&s, &how, None, &folder, true).is_err());
        p.pictures(&s, &how, Some(&name), &out(&s).join("taken.fits"), true).unwrap();
        assert!(fits::read(&out(&s).join("taken.fits")).is_ok());

        std::fs::create_dir(s.dir.join("processed")).unwrap();
        for bad in [
            s.dir.join("aligned/x"),
            s.dir.join("processed/x"),
            s.dir.join("aligned"),
            s.dir.join(".previews"),
            s.stacks.join("x"),
            s.source.join("stacks/x"),
        ] {
            assert!(run(&c, &s, &how, None, &bad).is_err(), "{}", bad.display());
        }
        assert!(run(&c, &s, &how, None, Path::new("x")).is_err() && run(&c, &s, &how, None, &out(&s).join("nowhere/x")).is_err());
        assert_eq!((names(&s.dir.join("aligned")).len(), names(&s.dir.join("processed")).len()), (6, 0));
        run(&c, &s, &how, None, &s.dir.join("SunLapse 2026-12-23 sharpened")).unwrap();
        end(s);
    }

    #[test]
    fn an_export_that_is_stopped_or_fails_leaves_nothing() {
        let (c, mut s) = made("stop");
        let stop = AtomicBool::new(false);
        let events = |e: Event| {
            if matches!(e, Event::Progress(..)) {
                stop.store(true, Ordering::Relaxed);
            }
        };
        let p = Pipeline { config: &c, events: &events, stop: &stop };
        let e = p.pictures(&s, &Pictures::default(), None, &out(&s).join("a"), false).unwrap_err();
        assert!(e.is::<Stopped>(), "{e:#}");
        assert!(names(&out(&s)).is_empty());
        std::fs::write(s.path(Stage::Align, &s.frames[4].name), "broken").unwrap();
        assert!(run(&c, &s, &Pictures::default(), None, &out(&s).join("a")).is_err());
        assert!(names(&out(&s)).is_empty());
        // aligned in another way since
        s.set_done(Stage::Align, [s.frames[0].name.clone()].into());
        let e = run(&c, &s, &Pictures::default(), None, &out(&s).join("a")).unwrap_err().to_string();
        assert!(e.contains("update the video first"), "{e}");
        s.in_video = None;
        assert!(run(&c, &s, &Pictures::default(), None, &out(&s).join("a")).unwrap_err().to_string().contains("no video yet"));
        end(s);
    }

    fn program(p: &Path, text: &str) -> Option<PathBuf> {
        std::fs::write(p, text).unwrap();
        std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755)).unwrap();
        Some(p.to_path_buf())
    }

    #[test]
    fn a_logo_lies_on_the_finished_picture_where_it_is_on_the_video() {
        let (mut c, s) = made("logo");
        let logo = s.dir.with_file_name("logo.png");
        std::fs::write(&logo, "x").unwrap();
        // 9 x 2 pixels: 9 white ones, and 9 that are half transparent
        let raw = s.dir.with_file_name("raw");
        std::fs::write(&raw, [vec![0xff; 72], [[0xff; 6].as_slice(), &[0xff, 0x7f]].concat().repeat(9)].concat()).unwrap();
        c.ffmpeg = program(&s.dir.with_file_name("ffmpeg"), &format!("#!/bin/sh\ncat '{}'\n", raw.display()));
        let mark = Mark { file: logo, size: 0.1, margin: 0.0, x: 1.0, y: 0.0, opacity: 1.0 };
        let how = |mark| Pictures { stage: Far::Finished, mark, ..Pictures::default() };
        let (with, without) = (out(&s).join("a.tif"), out(&s).join("b.tif"));
        run(&c, &s, &how(Some(mark.clone())), Some(&s.frames[0].name), &with).unwrap();
        run(&c, &s, &how(None), Some(&s.frames[0].name), &without).unwrap();
        let [a, b] = [with, without].map(|f| tiff_of(&std::fs::read(f).unwrap()));
        for (i, (a, b)) in a.iter().zip(&b).enumerate() {
            let (x, y) = (i / 3 % W, i / 3 / W);
            let want = if x < W - 9 || y > 1 {
                *b as f32
            } else if y == 0 {
                65535.0
            } else {
                (*b as f32 + 65535.0) / 2.0
            };
            assert!((*a as f32 - want).abs() < 2.0, "{x} {y} {a} {b}");
        }
        let e = run(&c, &s, &Pictures { mark: Some(mark), ..Pictures::default() }, None, &out(&s).join("c")).unwrap_err();
        assert!(e.to_string().contains("only on finished"));
        end(s);
    }

    /// Stands in for PixInsight as in `pixinsight.rs`, for any number of pictures. Its icon does nothing.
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
for n in 0 1 2 3; do
  while [ ! -f "$w/for-pixinsight-$n.tif" ]; do sleep 0.01; done
  cp "$w/for-pixinsight-$n.tif" "$w/colored-$n.tif"
  echo "done $((n + 1))" >> "$w/.finish.log"
done
echo end >> "$w/.finish.log"
exec sleep 20
"#;

    #[test]
    fn a_process_icon_of_pixinsight_colors_the_pictures_too() {
        let (mut c, mut s) = made("pi");
        let how = Pictures { stage: Far::Finished, ..Pictures::default() };
        run(&c, &s, &how, None, &out(&s).join("ours")).unwrap();
        c.pixinsight = program(&s.dir.with_file_name("pi"), FAKE);
        let file = Process::name("0123456789abcdef");
        std::fs::write(s.dir.join("looks").join(&file), "x").unwrap();
        let icon = Process { file, icon: "a".into(), alone: false, from: "icons.xpsm".into() };
        let own = s.color().unwrap().settings;
        s.adjust(&Settings::Color(Color { pixinsight: Some(icon), ..own })).unwrap();
        s.in_video.as_mut().unwrap().looks = s.looks.used();
        run(&c, &s, &how, None, &out(&s).join("theirs")).unwrap();
        let files = names(&out(&s).join("theirs"));
        assert_eq!((names(&out(&s)), files.len()), (vec!["ours".to_string(), "theirs".into()], 4));
        for f in files {
            let [a, b] = ["ours", "theirs"].map(|d| tiff_of(&std::fs::read(out(&s).join(d).join(&f)).unwrap()));
            assert_eq!(a, b, "{f}");
        }
        end(s);
    }
}
