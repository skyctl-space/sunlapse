//! Pictures of a frame at each stage, for the window. Those of the usual size are kept in the session's `.previews` folder, by the settings
//! the frame was made with, and made again when the file they show has changed.

use anyhow::{anyhow, Context, Result};
use image::{codecs::jpeg::JpegEncoder, imageops, GrayImage, ImageReader, RgbImage};
use std::path::{Path, PathBuf};
use sunlapse_core::session::{Frame, Session, Stage};

pub const FOLDER: &str = ".previews";
/// Changes when the pictures are made in another way.
const EDITION: &str = "2";
/// In the folder of the previews: pictures that were given to PixInsight.
pub const HANDED: &str = "for-pixinsight";
pub const WIDTH: usize = 1100;
const THUMB: u32 = 112;

/// What can be looked at: the stack as it was recorded (turned if the session turns it), or the result of a stage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Show {
    Stack,
    Stage(Stage),
}

impl Show {
    pub fn parse(s: &str) -> Result<Show> {
        Ok(match s {
            "stack" => Show::Stack,
            "aligned" => Show::Stage(Stage::Align),
            "calibrated" => Show::Stage(Stage::Calibrate),
            "processed" => Show::Stage(Stage::Finish),
            _ => return Err(anyhow!("there are no pictures called \"{s}\"")),
        })
    }

    fn name(self) -> &'static str {
        match self {
            Show::Stack => "stack",
            Show::Stage(s) => s.folder().unwrap_or("video"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Size {
    Thumb,
    /// Small enough to play.
    Preview,
    /// Every pixel.
    Full,
}

/// A picture to be made. `contrast` shows only the differences from the surroundings, strongly: tile patterns and smudges that are hard to
/// see otherwise.
pub struct Picture<'a> {
    pub session: &'a Session,
    pub frame: &'a Frame,
    pub show: Show,
    pub key: &'a str,
    pub size: Size,
    pub contrast: bool,
}

/// Where the previews of a kind of picture are kept.
pub fn kept(s: &Session, show: Show, key: &str) -> PathBuf {
    s.dir.join(FOLDER).join(EDITION).join(show.name()).join(key)
}

/// Keeps a finished picture that was made for this frame alone, in both sizes.
pub fn keep(s: &Session, frame: &str, key: &str, finished_file: &Path) -> Result<()> {
    let dir = kept(s, Show::Stage(Stage::Finish), key);
    std::fs::create_dir_all(&dir)?;
    std::fs::copy(finished_file, dir.join(whole(frame)))?;
    // the window looks for this one
    let part = dir.join(format!("{frame}.part"));
    std::fs::write(&part, encode(&finished(finished_file, WIDTH as u32)?, 88)?)?;
    std::fs::rename(part, dir.join(format!("{frame}.jpg")))?;
    Ok(())
}

/// What a finished picture with every pixel is called among the previews.
fn whole(frame: &str) -> String {
    format!("{frame}-f.jpg")
}

/// Removes the previews of settings that are neither used nor in the video.
pub fn clean(s: &Session) {
    let old = s.in_video.clone().unwrap_or_default();
    let used = [s.wanted(Stage::Calibrate), s.wanted(Stage::Finish), old.calibrate, old.finish];
    let align = s.done(Stage::Align).map(|d| d.key.clone()).unwrap_or_default();
    for show in [Stage::Align, Stage::Calibrate, Stage::Finish].map(Show::Stage) {
        let dir = s.dir.join(FOLDER).join(EDITION).join(show.name());
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            if n != align && !used.contains(&n) {
                let _ = std::fs::remove_dir_all(e.path());
            }
        }
    }
    let _ = std::fs::remove_dir_all(s.dir.join(FOLDER).join(HANDED));
    // those of the first edition were not sorted by settings
    for n in ["stack", "aligned", "calibrated", "processed"] {
        let _ = std::fs::remove_dir_all(s.dir.join(FOLDER).join(n));
    }
}

impl Picture<'_> {
    fn file(&self) -> Option<PathBuf> {
        let (s, f) = (self.session, self.frame);
        match self.show {
            Show::Stack => Some(f.source.clone()),
            Show::Stage(Stage::Align) => Some(s.path(Stage::Align, &f.name)),
            Show::Stage(t) => s.find_made(t, &f.name, self.key),
        }
        .filter(|p| p.is_file())
    }

    pub fn jpeg(&self) -> Result<Vec<u8>> {
        let (s, f) = (self.session, self.frame);
        let from = self.file();
        let turned = self.show == Show::Stack && f.rotate;
        let name = |size: Size| {
            let (t, c) = (if turned { "-t" } else { "" }, if self.contrast { "-c" } else { "" });
            format!("{}{t}{c}{}.jpg", f.name, if size == Size::Thumb { "-s" } else { "" })
        };
        let changed = |p: &Path| p.metadata().and_then(|m| m.modified()).ok();
        let kept = |size: Size| {
            let p = kept(s, self.show, self.key).join(name(size));
            // a preview may outlive its file: then it is all there is of these settings
            let good = changed(&p).is_some_and(|t| from.as_deref().and_then(changed).is_none_or(|made| t >= made));
            (p, good)
        };
        let lost = || match self.show {
            Show::Stack => format!(
                "the stack is not there: is its drive connected? If the stacks are in another folder now, add it in the settings. ({})",
                f.source.display()
            ),
            _ => format!("{} has no such picture", f.clock),
        };
        match (self.size, &from) {
            (Size::Full, Some(p)) if self.show == Show::Stage(Stage::Finish) => Ok(std::fs::read(p)?),
            (Size::Full, Some(p)) => encode(&self.read(p, false)?, 93),
            (Size::Full, None) if kept(Size::Preview).1 && kept(Size::Preview).0.with_file_name(whole(&f.name)).is_file() => {
                Ok(std::fs::read(kept(Size::Preview).0.with_file_name(whole(&f.name)))?)
            }
            (size, _) => {
                let (own, good) = kept(size);
                if good {
                    return Ok(std::fs::read(own)?);
                }
                let (large, good) = kept(Size::Preview);
                let picture = if good { finished(&large, WIDTH as u32)? } else { self.read(from.as_ref().with_context(lost)?, true)? };
                if size == Size::Full {
                    return encode(&picture, 90);
                }
                let out = if size == Size::Thumb { encode(&narrow(&picture, THUMB), 80)? } else { encode(&picture, 88)? };
                std::fs::create_dir_all(own.parent().context("no folder")?)?;
                let part = own.with_extension(format!("part{:?}", std::thread::current().id()));
                std::fs::write(&part, &out)?;
                std::fs::rename(part, own)?;
                Ok(out)
            }
        }
    }

    fn read(&self, p: &Path, small: bool) -> Result<RgbImage> {
        let light = self.session.light;
        // One brightness for the whole day, so that a dim frame looks dim: the sharpened values are used as they are, the others are
        // measured against the usual brightest part of the disc.
        let top = match self.show {
            Show::Stage(Stage::Finish) => return finished(p, if small { WIDTH as u32 } else { u32::MAX }),
            Show::Stack if light.peak > 0.0 => light.peak as f32,
            Show::Stack => 0.0,
            _ => 1.0,
        };
        let turned = self.show == Show::Stack && self.frame.rotate;
        let (w, h, d) =
            if self.show == Show::Stage(Stage::Calibrate) { sunlapse_core::fits::read_sharpened(p)? } else { sunlapse_core::picture::read_all(p)? };
        if d.len() == w * h || self.contrast {
            return Ok(Grey::new((w, h, sunlapse_core::picture::grey(w * h, d)), turned, small).into_rgb(self.contrast, top));
        }
        // the three colors with the same white
        let planes: Vec<Grey> = d.chunks_exact(w * h).map(|p| Grey::new((w, h, p.to_vec()), turned, small)).collect();
        let top = if top > 0.0 { top } else { planes.iter().map(|p| own_top(&p.v)).fold(0.0, f32::max) };
        let planes: Vec<RgbImage> = planes.into_iter().map(|p| p.into_rgb(false, top)).collect();
        Ok(RgbImage::from_fn(planes[0].width(), planes[0].height(), |x, y| image::Rgb([0, 1, 2].map(|c| planes[c].get_pixel(x, y)[0]))))
    }
}

pub fn encode(i: &RgbImage, quality: u8) -> Result<Vec<u8>> {
    let mut out = vec![];
    JpegEncoder::new_with_quality(&mut out, quality).encode_image(i)?;
    Ok(out)
}

pub fn narrow(i: &RgbImage, width: u32) -> RgbImage {
    let w = width.min(i.width());
    let h = (i.height() as f64 * w as f64 / i.width() as f64).round().max(1.0) as u32;
    imageops::thumbnail(i, w, h)
}

fn finished(p: &Path, width: u32) -> Result<RgbImage> {
    let i = ImageReader::open(p)?.with_guessed_format()?.decode()?.into_rgb8();
    Ok(if i.width() > width { narrow(&i, width) } else { i })
}

/// What is shown as white when only the picture itself can tell.
fn own_top(v: &[f32]) -> f32 {
    let mut sorted: Vec<f32> = v.iter().copied().filter(|v| v.is_finite()).collect();
    sorted.sort_by(f32::total_cmp);
    sorted.get(((sorted.len() as f64 - 1.0) * 0.997) as usize).copied().unwrap_or(1.0).max(1e-9)
}

struct Grey {
    w: usize,
    h: usize,
    v: Vec<f32>,
}

impl Grey {
    /// Averaged down, and turned by 180 degrees if asked.
    fn new((w, h, v): (usize, usize, Vec<f32>), turn: bool, small: bool) -> Grey {
        let k = if small { w.div_ceil(WIDTH).max(1) } else { 1 };
        let (ow, oh) = (w / k, h / k);
        let mut out = Vec::with_capacity(ow * oh);
        for y in 0..oh {
            for x in 0..ow {
                let sum: f32 = (0..k).map(|r| v[(y * k + r) * w + x * k..][..k].iter().sum::<f32>()).sum();
                out.push(sum / (k * k) as f32);
            }
        }
        if turn {
            out.reverse();
        }
        Grey { w: ow, h: oh, v: out }
    }

    /// `top` is the value shown as white; 0 takes it from the picture.
    fn into_rgb(mut self, contrast: bool, top: f32) -> RgbImage {
        let top = if contrast || top <= 0.0 { own_top(&self.v) } else { top };
        if contrast {
            // relative to the blurred picture, so that the darkening towards the limb does not matter; +-4 % is black to white
            let base = blur(&self, 24 * self.w.div_ceil(WIDTH));
            let floor = 0.15 * top;
            self.v = self.v.iter().zip(&base).map(|(v, b)| if *b < floor { 0.0 } else { 0.5 + (v / b - 1.0) * 12.5 }).collect();
        } else {
            self.v.iter_mut().for_each(|v| *v = (*v / top).max(0.0));
        }
        let g = GrayImage::from_fn(self.w as u32, self.h as u32, |x, y| {
            image::Luma([(self.v[y as usize * self.w + x as usize].clamp(0.0, 1.0) * 255.0) as u8])
        });
        image::DynamicImage::ImageLuma8(g).into_rgb8()
    }
}

/// The mean of the square of `2 r + 1` pixels around each pixel, cut at the borders.
fn blur(p: &Grey, r: usize) -> Vec<f32> {
    let mut sums = vec![0f64; (p.w + 1) * (p.h + 1)];
    for y in 0..p.h {
        let mut row = 0f64;
        for x in 0..p.w {
            row += p.v[y * p.w + x] as f64;
            sums[(y + 1) * (p.w + 1) + x + 1] = sums[y * (p.w + 1) + x + 1] + row;
        }
    }
    let at = |x: usize, y: usize| sums[y * (p.w + 1) + x];
    (0..p.w * p.h)
        .map(|i| {
            let (x, y) = (i % p.w, i / p.w);
            let (x0, x1, y0, y1) = (x.saturating_sub(r), (x + r + 1).min(p.w), y.saturating_sub(r), (y + r + 1).min(p.h));
            ((at(x1, y1) - at(x0, y1) - at(x1, y0) + at(x0, y0)) / ((x1 - x0) * (y1 - y0)) as f64) as f32
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_blurred_even_picture_stays_even_up_to_the_border() {
        let p = Grey { w: 20, h: 10, v: vec![3.0; 200] };
        assert!(blur(&p, 4).iter().all(|v| (v - 3.0).abs() < 1e-5));
    }

    #[test]
    fn contrast_shows_a_faint_tile() {
        let v = (0..200 * 200).map(|i| if i % 200 > 100 { 1.0 } else { 0.98 }).collect();
        let g = Grey { w: 200, h: 200, v }.into_rgb(true, 1.0);
        let (dark, bright) = (g.get_pixel(98, 100)[0] as i32, g.get_pixel(103, 100)[0] as i32);
        assert!(bright - dark > 50, "{dark} {bright}");
    }

    #[test]
    fn only_known_pictures_can_be_asked_for() {
        assert!(Show::parse("../x").is_err());
        assert_eq!(Show::parse("processed").unwrap(), Show::Stage(Stage::Finish));
    }
}
