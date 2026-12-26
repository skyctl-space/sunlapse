//! A copy of the finished video for showing it somewhere: another size, a part of the picture, and a logo (ADR 0015); a GIF (ADR 0036); or a web page
//! (ADR 0040).

use crate::encoder::{Encoding, WEB};
use crate::process;
use crate::render::{list, part, put_in_place, TAGS};
use anyhow::{bail, ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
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
    /// A GIF instead of a video, of at most so many megabytes; with 0 it may have any size. To fit, it gets fewer colors, pictures and pixels.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gif: Option<u32>,
    /// A web page with the video and a line of the day, in a folder of its own.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page: Option<Page>,
}

/// What is told on a web page.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Page {
    /// Without one it is called after what was recorded, and the date.
    pub title: String,
    /// In which time zone its times are: "UTC", a name like "Europe/Madrid", or "viewer" for that of whoever looks at it. Without one they are as they
    /// were where it was recorded, and so they are if the day does not know its time in UTC.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub zone: Option<String>,
}

/// What a copy is, whatever its size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Video,
    Gif,
    Page,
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
        Export { width: 1920, height: 1080, zoom: 1.0, x: 0.5, y: 0.5, fps: None, mark: None, overlay: false, gif: None, page: None }
    }
}

impl Default for Mark {
    fn default() -> Mark {
        Mark { file: PathBuf::new(), size: 0.15, margin: 0.02, x: 1.0, y: 1.0, opacity: 1.0 }
    }
}

/// The fewest pictures per second in a file.
const SMOOTH: f64 = 24.0;

/// The most pictures per second in a GIF, and the fewest that it gets for having more pixels.
const GIF_PACE: [f64; 2] = [15.0, 7.5];
/// A GIF with fewer pixels than this on its longer side gets fewer pictures first, and one with less than this is refused.
const GIF_SIDE: [f64; 2] = [480.0, 120.0];
/// The colors of a GIF, and of one that would be too large with them. The Sun has few colors, and more than these are hardly seen.
const GIF_COLORS: [u32; 2] = [256, 64];

/// How a GIF is made: every so many pictures of the video, its colors, and its size as a part of the one that was asked for.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Gif {
    step: u32,
    colors: u32,
    scale: f64,
}

impl Gif {
    fn first(fps: f64) -> Gif {
        // a little slower than the limit is no reason to skip pictures
        Gif { step: (fps / GIF_PACE[0] - 0.01).ceil().max(1.0) as u32, colors: GIF_COLORS[0], scale: 1.0 }
    }

    /// The next one to try after this one had `bytes`, for `most` of them. `side` is the longer one that was asked for.
    fn smaller(self, bytes: u64, most: u64, fps: f64, side: f64) -> Option<Gif> {
        // a little less than what fits: smaller pictures have more detail in each pixel
        let (mut next, mut fits) = (self, most as f64 / bytes.max(1) as f64 * 0.95);
        if self.colors > GIF_COLORS[1] {
            next.colors = GIF_COLORS[1];
            fits *= 1.4;
        }
        while side * self.scale * fits.sqrt() < GIF_SIDE[0] && fits < 1.0 && fps / (next.step + 1) as f64 >= GIF_PACE[1] {
            fits *= (next.step + 1) as f64 / next.step as f64;
            next.step += 1;
        }
        next.scale *= fits.sqrt().min(1.0);
        (side * next.scale >= GIF_SIDE[1]).then_some(next)
    }
}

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
        ensure!(self.gif.is_none_or(|m| m <= 1000), "a GIF can have at most 1000 MB, or any size with 0");
        ensure!(self.gif.is_none() || self.page.is_none(), "a copy is a GIF or a web page, not both");
        if let Some(p) = &self.page {
            ensure!(p.title.chars().count() <= 200, "the title of the page is too long");
            // the browser knows the zones; here it only has to look like one
            let good = |z: &String| (1..=64).contains(&z.len()) && z.chars().all(|c| c.is_ascii_alphanumeric() || "/_+-".contains(c));
            ensure!(p.zone.as_ref().is_none_or(good), "a time zone is UTC, viewer, or a name like Europe/Madrid");
        }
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

    /// How often every picture is in the file. Some players and web sites refuse a video with fewer than 24 pictures per second, so a slow one repeats
    /// them. A GIF only would become larger.
    fn repeats(&self) -> f64 {
        self.fps.filter(|_| self.gif.is_none()).map_or(1.0, |f| (SMOOTH / f).ceil().max(1.0))
    }

    pub fn kind(&self) -> Kind {
        match (&self.gif, &self.page) {
            (Some(_), _) => Kind::Gif,
            (_, Some(_)) => Kind::Page,
            _ => Kind::Video,
        }
    }

    /// The end of the file's name, with its dot. A web page is a folder, and has none.
    pub fn end(&self) -> &'static str {
        match self.kind() {
            Kind::Video => ".mp4",
            Kind::Gif => ".gif",
            Kind::Page => "",
        }
    }

    /// The name that it gets, without the end. The size of a GIF is only known when it is made.
    pub fn name(&self, date: &str) -> String {
        match self.kind() {
            Kind::Video => format!("SunLapse {date} {}x{}", self.width, self.height),
            Kind::Gif => format!("SunLapse {date}"),
            Kind::Page => format!("SunLapse {date} web page"),
        }
    }

    /// What is seen in the copy, up to where a video and a GIF part.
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
        f
    }

    /// The pictures of a GIF, before they get its few colors.
    fn for_gif(&self, picture: String, g: Gif) -> String {
        let size = |n: u32| ((n as f64 * g.scale / 2.0).round() * 2.0).max(2.0);
        let (w, h) = (size(self.width), size(self.height));
        format!("{picture},framestep={},scale={w}:{h}:flags=lanczos:in_color_matrix=bt709:in_range=tv,setsar=1,format=rgb24", g.step)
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
    /// How many of its pictures are shown in a second, if the copy has no speed of its own.
    pub fps: f64,
    pub frames: usize,
    pub layers: Option<Layers>,
    pub encoding: Encoding,
}

/// Makes the copy.
pub fn export(ffmpeg: &Path, from: &Source, how: &Export, to: &Path, stop: &AtomicBool, progress: &dyn Fn(f64)) -> Result<()> {
    how.check()?;
    let Source { video, size: (w, h), fps, frames, layers, encoding } = from;
    let same = |a: &Path, b: &Path| a == b || a.canonicalize().ok().zip(b.canonicalize().ok()).is_some_and(|(a, b)| a == b);
    ensure!(!same(video, to), "this is the full video itself; choose another name");
    ensure!(!how.mark.as_ref().is_some_and(|m| same(&m.file, to)), "this is the logo itself; choose another name");
    let mut names = None;
    if let Some((l, first)) = layers.as_ref().filter(|l| l.files.len() != 1).map(|l| (l, l.files.first())) {
        let file = first.context("there are no layers")?.with_file_name("layers.ffconcat");
        std::fs::write(&file, list(&l.files, l.fps))?;
        names = Some(file);
    }
    // ffmpeg with everything that is seen in the copy, but not yet what is made of it, and the number of the next input
    let begin = || {
        let mut c = process::command(ffmpeg);
        c.args(["-hide_banner", "-loglevel", "error", "-nostdin", "-y", "-progress", "pipe:1"]);
        if let Some(fps) = how.fps {
            // before the video it means: whatever the file says, this many pictures are one second
            c.args(["-r", &fps.to_string()]);
        }
        c.arg("-i").arg(video);
        match (&names, layers) {
            (Some(list), _) => drop(c.args(["-f", "concat", "-safe", "0", "-i"]).arg(list)),
            (None, Some(l)) => drop(c.arg("-i").arg(&l.files[0])),
            (None, None) => {}
        }
        if let Some(m) = &how.mark {
            c.arg("-i").arg(&m.file);
        }
        (c, 1 + layers.is_some() as usize + how.mark.is_some() as usize)
    };
    let picture = how.filter(*w, *h, layers.as_ref());
    let run = |c: &mut Command, all: f64, progress: &dyn Fn(f64)| {
        process::run(c, stop, |line| {
            if let Some(n) = line.strip_prefix("frame=").and_then(|v| v.trim().parse::<f64>().ok()) {
                progress((n / all).min(1.0));
            }
        })
    };
    let frames = (*frames).max(1) as f64;
    let r = if let Some(most) = how.gif {
        let palette = part(to).with_extension("palette.png");
        let make = |g: Gif, colored: bool, progress: &dyn Fn(f64)| {
            let small = how.for_gif(picture.clone(), g);
            // in two goes, because in one ffmpeg would keep all pictures in memory until it knows the colors
            if !colored {
                let mut c = begin().0;
                c.args(["-filter_complex", &format!("{small},palettegen=max_colors={}[out]", g.colors), "-map", "[out]", "-frames:v", "1"]);
                run(c.arg(&palette), f64::INFINITY, &|_| {})?;
            }
            let (mut c, n) = begin();
            c.arg("-i").arg(&palette);
            // a regular pattern stays where it is from picture to picture; other ways to mix colors flicker
            c.args(["-filter_complex", &format!("{small}[small];[small][{n}:v]paletteuse=dither=bayer:bayer_scale=4[out]"), "-map", "[out]"]);
            run(c.args(["-loop", "0"]).arg(part(to)), (frames / g.step as f64).ceil(), progress)
        };
        let r = fit(how, most, how.fps.unwrap_or(*fps), &make, &|| Ok(std::fs::metadata(part(to))?.len()), progress);
        let _ = std::fs::remove_file(palette);
        r
    } else {
        let encoding = if how.page.is_some() { Encoding::Software } else { *encoding };
        encoding.with(|encoder| {
            let (mut c, _) = begin();
            c.args(["-filter_complex", &format!("{picture},format=yuv420p[out]"), "-map", "[out]"]);
            c.args(if how.page.is_some() { &WEB } else { encoder.copy() });
            run(c.args(TAGS).arg(part(to)), frames * how.repeats(), progress)
        })
    };
    if let Some(f) = names {
        let _ = std::fs::remove_file(f);
    }
    put_in_place(r, to)
}

/// Makes one GIF. It is told whether the colors were chosen already, and tells the part that is done.
type Make<'a> = dyn Fn(Gif, bool, &dyn Fn(f64)) -> Result<()> + 'a;

/// Makes a GIF, and makes it again smaller until it has at most `most` megabytes. How large one gets depends on what is in it: the Sun takes seven
/// times as much as an eclipse.
fn fit(how: &Export, most: u32, fps: f64, make: &Make, size: &dyn Fn() -> Result<u64>, progress: &dyn Fn(f64)) -> Result<()> {
    let (mut g, mut colors, mut before, mut grown) = (Gif::first(fps), 0, 0.0, false);
    let limit = if most == 0 { u64::MAX } else { most as u64 * 1_000_000 };
    for _ in 0..12 {
        // nobody knows how many tries there will be: each one is half of what is left
        let share = if most == 0 { 1.0 } else { (1.0 - before) / 2.0 };
        make(g, colors == g.colors, &|f| progress(before + share * f))?;
        let bytes = size()?;
        // one that became much smaller than it had to can have more pixels, now that its size is known
        let room = g.scale < 1.0 && !grown && (bytes as f64) < 0.88 * limit as f64;
        if bytes <= limit && !room {
            progress(1.0);
            return Ok(());
        }
        (before, colors) = (before + share, g.colors);
        if room {
            (grown, g.scale) = (true, (g.scale * (0.95 * limit as f64 / bytes as f64).sqrt()).min(1.0));
            continue;
        }
        let next = g.smaller(bytes, limit, fps, how.width.max(how.height) as f64);
        g = next.with_context(|| {
            format!("a GIF with at most {most} MB would be too small to see anything: allow more, let the day go by faster, or make a video instead")
        })?;
    }
    bail!("the GIF did not get smaller than {most} MB")
}

/// The width and height of a GIF.
pub fn gif_size(file: &Path) -> Option<(u32, u32)> {
    let mut b = [0; 10];
    std::fs::File::open(file).ok()?.read_exact(&mut b).ok()?;
    let two = |i: usize| u16::from_le_bytes([b[i], b[i + 1]]) as u32;
    b.starts_with(b"GIF8").then(|| (two(6), two(8)))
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
        assert_eq!((of(2).matches("setpts=round(N*90000/24)").count(), of(2).ends_with(",fps=24")), (2, true));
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
    fn a_gif_skips_pictures_and_keeps_the_pace() {
        let step = |fps| Gif::first(fps).step;
        assert_eq!([step(10.0), step(15.0), step(24.0), step(30.0), step(60.0)], [1, 1, 2, 2, 4]);
        let gif = |fps| Export { fps, gif: Some(10), ..Export::default() };
        // a slow one has no picture twice
        assert_eq!((gif(Some(5.0)).repeats(), gif(Some(5.0)).filter(1600, 1400, None).contains("fps=")), (1.0, false));
        let f = gif(None).for_gif(String::new(), Gif { step: 3, colors: 64, scale: 0.3 });
        assert!(f.contains("framestep=3,scale=576:324:"), "{f}");
        // old copies keep their fingerprint
        assert!(!serde_json::to_string(&Export::default()).unwrap().contains("gif"));
    }

    #[test]
    fn a_gif_is_made_smaller_until_it_fits() {
        // as many bytes as real ones of the Sun have
        let tries = |how: &Export, most, fps: f64, per: f64| {
            let (all, last) = (std::cell::RefCell::new(vec![]), std::cell::Cell::new(0.0));
            let make = |g: Gif, colored: bool, _: &dyn Fn(f64)| {
                all.borrow_mut().push((g, colored));
                let area = (how.width * how.height) as f64 * g.scale * g.scale;
                last.set(area * (443.0 / g.step as f64) * per * if g.colors == 64 { 0.62 } else { 1.0 });
                Ok(())
            };
            let r = fit(how, most, fps, &make, &|| Ok(last.get() as u64), &|p| assert!((0.0..=1.0).contains(&p)));
            (r.map_err(|e| e.to_string()), all.into_inner(), last.get())
        };
        let how = Export { width: 640, height: 500, ..Export::default() };
        let (r, all, bytes) = tries(&how, 10, 24.0, 0.9);
        assert!(r.is_ok() && (8.8e6..1e7).contains(&bytes), "{bytes} {all:?}");
        // fewer colors, and fewer pictures so that it does not become tiny; the colors are chosen only once
        let last = all[all.len() - 1];
        assert!(last.0.colors == 64 && last.0.step == 3 && last.0.scale > 0.5 && all.len() <= 4, "{all:?}");
        assert!(!all[0].1 && !all[1].1 && all.iter().skip(2).all(|t| t.1));
        // one that fits stays as it is, and so does one of any size
        assert_eq!(tries(&how, 10, 24.0, 0.1).1, [(Gif { step: 2, colors: 256, scale: 1.0 }, false)]);
        assert_eq!(tries(&how, 0, 24.0, 0.9).1.len(), 1);
        assert!(tries(&how, 1, 5.0, 3.0).0.unwrap_err().contains("too small to see"));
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
            Export { gif: Some(2000), ..Export::default() },
            Export { mark: mark("/etc/hosts"), ..Export::default() },
            Export { mark: mark("/nowhere/logo.png"), ..Export::default() },
        ] {
            assert!(e.check().is_err(), "{e:?}");
        }
    }
}
