//! A copy of the finished video for showing it somewhere: another size, a part of the picture, and a logo (ADR 0015).

use crate::process;
use crate::render::{list, part, put_in_place, TAGS};
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

/// What the exported video shows. Places are parts of the whole, 0 to 1, so that they fit every day whatever the size of its picture.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Export {
    pub width: u32,
    pub height: u32,
    /// 1 is the largest part of the picture that fills the frame, 2 half of that. With less than 1 there are black bars.
    pub zoom: f64,
    /// The middle of the frame, on the picture.
    pub x: f64,
    pub y: f64,
    /// Pictures of the day per second. Without it the copy is as fast as the full video.
    pub fps: Option<f64>,
    pub mark: Option<Mark>,
    /// With what the day has laid over its pictures: the Earth for scale, rulers and marks.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub overlay: bool,
}

/// Pictures with transparency in the size of the copy, to be laid over it: one for all of it, or one for each picture of the video.
#[derive(Debug)]
pub struct Layers {
    pub files: Vec<PathBuf>,
    /// The speed of the copy.
    pub fps: f64,
}

/// A picture that is laid over the video.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Mark {
    pub file: PathBuf,
    /// Its width, and its distance from the edges, as parts of the video's width.
    pub size: f64,
    pub margin: f64,
    /// 0 is at the left and at the top, 1 at the right and at the bottom.
    pub x: f64,
    pub y: f64,
    pub opacity: f64,
}

impl Default for Export {
    fn default() -> Export {
        Export { width: 1920, height: 1080, zoom: 1.0, x: 0.5, y: 0.5, fps: None, mark: None, overlay: false }
    }
}

impl Default for Mark {
    fn default() -> Mark {
        Mark { file: PathBuf::new(), size: 0.15, margin: 0.02, x: 1.0, y: 1.0, opacity: 1.0 }
    }
}

/// The fewest pictures per second in a file.
const SMOOTH: f64 = 24.0;

/// The kinds of pictures that can be a logo, and what a browser calls them.
pub const MARKS: [(&str, &str); 4] = [("png", "image/png"), ("jpg", "image/jpeg"), ("jpeg", "image/jpeg"), ("webp", "image/webp")];

pub fn mark_type(file: &Path) -> Result<&'static str> {
    let end = file.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    MARKS.iter().find(|m| m.0 == end).map(|m| m.1).with_context(|| format!("{} is not a PNG, JPEG or WebP picture", file.display()))
}

/// A part of the picture and where it goes in the video, in pixels: left, top, width, height.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Cut {
    from: [u32; 4],
    to: [u32; 4],
}

impl Export {
    pub fn check(&self) -> Result<()> {
        for n in [self.width, self.height] {
            ensure!((64..=8192).contains(&n) && n % 2 == 0, "{n} pixels is not possible: an even number from 64 to 8192 is");
        }
        ensure!((0.02..=50.0).contains(&self.zoom), "the zoom is out of range");
        ensure!(self.fps.is_none_or(|f| (1.0..=60.0).contains(&f)), "the speed is out of range: 1 to 60 frames per second are possible");
        let part = |v: f64| (0.0..=1.0).contains(&v);
        ensure!(part(self.x) && part(self.y), "the frame is outside of the picture");
        if let Some(m) = &self.mark {
            ensure!((0.005..=1.0).contains(&m.size) && (0.0..=0.5).contains(&m.margin), "the size of the logo is out of range");
            ensure!(part(m.x) && part(m.y) && part(m.opacity), "the place of the logo is out of range");
            mark_type(&m.file)?;
            ensure!(m.file.is_file(), "the logo {} is not there; choose it again, or export without it", m.file.display());
        }
        Ok(())
    }

    /// The frame on a picture of this size: left, top, width, height. It stays on the picture, or in its middle where it is larger.
    pub(crate) fn frame(&self, w: f64, h: f64) -> [f64; 4] {
        let shape = self.width as f64 / self.height as f64;
        let cw = w.min(h * shape) / self.zoom;
        let ch = cw / shape;
        let put = |mid: f64, all: f64, part: f64| if part >= all { (all - part) / 2.0 } else { (mid * all - part / 2.0).clamp(0.0, all - part) };
        [put(self.x, w, cw), put(self.y, h, ch), cw, ch]
    }

    /// Where the copy begins in a picture of this size, and how many times larger it is.
    pub fn place(&self, w: u32, h: u32) -> [f64; 3] {
        let Cut { from: [x, y, cw, _], to: [px, py, sw, _] } = self.cut(w, h);
        let k = sw as f64 / cw as f64;
        [x as f64 - px as f64 / k, y as f64 - py as f64 / k, k]
    }

    fn cut(&self, w: u32, h: u32) -> Cut {
        let [x, y, cw, ch] = self.frame(w as f64, h as f64);
        let one = |at: f64, part: f64, all: u32, out: u32| {
            let from = at.max(0.0).round().min(all as f64 - 1.0);
            let to = (at + part).round().clamp(from + 1.0, all as f64);
            // a frame that is on the picture has no bars, whatever the rounding says
            let size = if part < all as f64 + 1.0 { out as f64 } else { ((to - from) * out as f64 / part).round().clamp(1.0, out as f64) };
            (from as u32, (to - from) as u32, ((out as f64 - size) / 2.0) as u32, size as u32)
        };
        let ((fx, fw, tx, tw), (fy, fh, ty, th)) = (one(x, cw, w, self.width), one(y, ch, h, self.height));
        Cut { from: [fx, fy, fw, fh], to: [tx, ty, tw, th] }
    }

    /// How often every picture is in the file. Some players and web sites refuse a video with fewer than 24 pictures per second, so a slow one repeats them.
    fn repeats(&self) -> f64 {
        self.fps.map_or(1.0, |f| (SMOOTH / f).ceil().max(1.0))
    }

    fn filter(&self, w: u32, h: u32, layers: Option<&Layers>) -> String {
        let Cut { from: [x, y, cw, ch], to: [px, py, sw, sh] } = self.cut(w, h);
        let bt709 = "out_color_matrix=bt709:out_range=tv";
        // whole pixels of color as well, so that the frame can begin at an odd one
        let many = layers.filter(|l| l.files.len() > 1);
        // both are counted in the same way, so that no picture gets the layer of its neighbor
        let count = many.map_or(String::new(), |l| format!("settb=1/90000,setpts=round(N*90000/{}),", l.fps));
        let mut f = format!("[0:v]{count}format=yuv444p10le,crop={cw}:{ch}:{x}:{y},scale={sw}:{sh}:flags=lanczos,");
        if (sw, sh) != (self.width, self.height) {
            f += &format!("pad={}:{}:{px}:{py}:black,", self.width, self.height);
        }
        f += "setsar=1";
        if layers.is_some() {
            f += &format!("[v];[1:v]{count}format=rgba,scale={bt709},format=yuva444p[o];[v][o]overlay=0:0:format=yuv444p10");
        }
        let logo = 1 + layers.is_some() as u32;
        if let Some(m) = &self.mark {
            let out = self.width as f64;
            let (size, edge) = ((m.size * out).round().max(1.0), (m.margin * out).round());
            let at = |all: &str, own: &str, k: f64| format!("{edge}+({all}-{own}-{})*{k:.4}", 2.0 * edge);
            f +=
                &format!("[l];[{logo}:v]format=rgba,colorchannelmixer=aa={:.4},scale={size}:-1:flags=lanczos:{bt709},format=yuva444p[m];", m.opacity);
            f += &format!("[l][m]overlay=x={}:y={}:format=yuv444p10", at("W", "w", m.x), at("H", "h", m.y));
        }
        if let Some(fps) = self.fps.or(many.map(|l| l.fps)).filter(|_| self.repeats() > 1.0 || many.is_some()) {
            f += &format!(",fps={}", fps * self.repeats());
        }
        f + ",format=yuv420p[out]"
    }
}

/// The width and height of a video, from what ffmpeg prints about it.
fn size_of(text: &str) -> Option<(u32, u32)> {
    let line = text.lines().find(|l| l.contains("Video:"))?;
    line.split([' ', ',']).find_map(|word| {
        let (w, h) = word.split_once('x')?;
        Some((w.parse().ok()?, h.parse().ok()?)).filter(|s: &(u32, u32)| s.0 > 1 && s.1 > 1)
    })
}

/// How many pixels a video has.
pub fn size(ffmpeg: &Path, video: &Path) -> Result<(u32, u32)> {
    ensure!(video.is_file(), "there is no video to export yet");
    // it ends with a failure, because it is told to do nothing
    let about = process::command(ffmpeg).args(["-hide_banner", "-nostdin", "-i"]).arg(video).output().context("ffmpeg could not be started")?;
    size_of(&String::from_utf8_lossy(&about.stderr)).with_context(|| format!("{} could not be read", video.display()))
}

/// What the copy is made of. `frames` is how many pictures the video has, for the progress.
pub struct Source<'a> {
    pub video: &'a Path,
    pub size: (u32, u32),
    pub frames: usize,
    pub layers: Option<Layers>,
}

/// Makes the copy.
pub fn export(ffmpeg: &Path, from: &Source, how: &Export, to: &Path, stop: &AtomicBool, progress: &dyn Fn(f64)) -> Result<()> {
    how.check()?;
    let Source { video, size: (w, h), frames, layers } = from;
    let same = |a: &Path, b: &Path| a == b || a.canonicalize().ok().zip(b.canonicalize().ok()).is_some_and(|(a, b)| a == b);
    ensure!(!same(video, to), "this is the full video itself; choose another name");
    ensure!(!how.mark.as_ref().is_some_and(|m| same(&m.file, to)), "this is the logo itself; choose another name");
    let mut c = process::command(ffmpeg);
    c.args(["-hide_banner", "-loglevel", "error", "-nostdin", "-y", "-progress", "pipe:1"]);
    if let Some(fps) = how.fps {
        // before the video it means: whatever the file says, this many pictures are one second
        c.args(["-r", &fps.to_string()]);
    }
    c.arg("-i").arg(video);
    let mut names = None;
    match layers.as_ref().map(|l| (l, &l.files[..])) {
        Some((_, [one])) => {
            c.arg("-i").arg(one);
        }
        Some((l, all)) => {
            let file = all.first().context("there are no layers")?.with_file_name("layers.ffconcat");
            std::fs::write(&file, list(all, l.fps))?;
            c.args(["-f", "concat", "-safe", "0", "-i"]).arg(&file);
            names = Some(file);
        }
        None => {}
    }
    if let Some(m) = &how.mark {
        c.arg("-i").arg(&m.file);
    }
    c.args(["-filter_complex", &how.filter(*w, *h, layers.as_ref()), "-map", "[out]", "-c:v", "libx264", "-preset", "slow", "-crf", "17"])
        .args(TAGS)
        .arg(part(to));
    let all = (*frames).max(1) as f64 * how.repeats();
    let r = process::run(&mut c, stop, |line| {
        if let Some(n) = line.strip_prefix("frame=").and_then(|v| v.trim().parse::<f64>().ok()) {
            progress((n / all).min(1.0));
        }
    });
    if let Some(f) = names {
        let _ = std::fs::remove_file(f);
    }
    put_in_place(r, to)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_frame_fills_the_video_or_stands_in_its_middle() {
        let e = |width, height, zoom, x, y| Export { width, height, zoom, x, y, ..Export::default() };
        // the largest part with that shape
        assert_eq!(e(1920, 1080, 1.0, 0.5, 0.5).cut(1600, 1400), Cut { from: [0, 250, 1600, 900], to: [0, 0, 1920, 1080] });
        // it does not leave the picture
        assert_eq!(e(1920, 1080, 1.0, 0.0, 1.0).cut(1600, 1400), Cut { from: [0, 500, 1600, 900], to: [0, 0, 1920, 1080] });
        assert_eq!(e(1080, 1920, 2.0, 1.0, 0.0).cut(1600, 1400).from, [1206, 0, 394, 700]);
        // the whole picture, with bars
        let whole = e(1920, 1080, (1400.0 * 16.0 / 9.0_f64).recip() * 1600.0, 0.5, 0.5).cut(1600, 1400);
        assert_eq!(whole, Cut { from: [0, 0, 1600, 1400], to: [343, 0, 1234, 1080] });
        // rounding makes no bars
        for w in 1500..1560 {
            assert_eq!(e(1080, 1080, 1.37, 0.31, 0.77).cut(w, 1403).to, [0, 0, 1080, 1080], "{w}");
        }
    }

    #[test]
    fn a_layer_lies_where_the_picture_does() {
        let e = Export { width: 1920, height: 1080, zoom: 0.5, ..Export::default() };
        let (Cut { from, to }, [x, y, k]) = (e.cut(1600, 1400), e.place(1600, 1400));
        // the first pixel that is cut out is the first one beside the bars
        assert!(((from[0] as f64 - x) * k - to[0] as f64).abs() < 1e-9 && ((from[1] as f64 - y) * k - to[1] as f64).abs() < 1e-9);
        assert!(to[0] > 0 && k > 0.0);
        let layers = |n| Layers { files: vec![PathBuf::new(); n], fps: 24.0 };
        let mark = Some(Mark::default());
        let of = |n| Export { mark: mark.clone(), ..e.clone() }.filter(1600, 1400, Some(&layers(n)));
        assert!(of(1).contains("[v];[1:v]format=rgba") && of(1).contains("[l];[2:v]format=rgba,colorchannelmixer") && !of(1).contains("setpts"));
        assert_eq!((of(2).matches("setpts=round(N*90000/24)").count(), of(2).contains(",fps=24,")), (2, true));
    }

    #[test]
    fn a_slow_copy_repeats_its_pictures() {
        let of = |fps| {
            let e = Export { fps, ..Export::default() };
            (e.repeats(), e.filter(1600, 1400, None).split(",fps=").nth(1).map(|t| t.split(',').next().unwrap().to_string()))
        };
        assert_eq!(of(None), (1.0, None));
        assert_eq!((of(Some(24.0)), of(Some(30.0))), ((1.0, None), (1.0, None)));
        assert_eq!((of(Some(12.0)), of(Some(15.0)), of(Some(1.0))), ((2.0, Some("24".into())), (2.0, Some("30".into())), (24.0, Some("24".into()))));
    }

    #[test]
    fn a_video_tells_its_size() {
        let t = "  Duration: 00:00:16.00\n  Stream #0:0[0x1]: Video: hevc (Main 10) (hvc1 / 0x31637668), yuv420p10le(tv), 1660x1404 [SAR 1:1 DAR 415:351], 24 fps";
        assert_eq!((size_of(t), size_of("no video")), (Some((1660, 1404)), None));
    }

    #[test]
    fn impossible_exports_are_refused() {
        assert!(Export::default().check().is_ok());
        let mark = |file: &str| Some(Mark { file: file.into(), ..Mark::default() });
        for e in [
            Export { width: 1921, ..Export::default() },
            Export { height: 20000, ..Export::default() },
            Export { zoom: f64::NAN, ..Export::default() },
            Export { x: 1.5, ..Export::default() },
            Export { fps: Some(0.0), ..Export::default() },
            Export { fps: Some(f64::NAN), ..Export::default() },
            Export { mark: mark("/etc/hosts"), ..Export::default() },
            Export { mark: mark("/nowhere/logo.png"), ..Export::default() },
        ] {
            assert!(e.check().is_err(), "{e:?}");
        }
    }
}
