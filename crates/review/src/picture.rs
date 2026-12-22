//! Small pictures of a frame at each stage, for the window. They are kept in the session's `.previews` folder and made again when the
//! file they show has changed.

use anyhow::{anyhow, Context, Result};
use image::{codecs::jpeg::JpegEncoder, imageops, GrayImage, ImageReader, RgbImage};
use std::path::{Path, PathBuf};
use sunlapse_core::session::{Frame, Session, Stage};

pub const FOLDER: &str = ".previews";
const WIDTH: usize = 1100;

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

    pub fn file(self, s: &Session, f: &Frame) -> PathBuf {
        match self {
            Show::Stack => f.source.clone(),
            Show::Stage(stage) => s.path(stage, &f.name),
        }
    }
}

/// A picture as a JPEG of at most `WIDTH` pixels across. `contrast` shows only the differences from the surroundings, strongly: tile
/// patterns and smudges that are hard to see otherwise.
pub fn jpeg(s: &Session, f: &Frame, show: Show, contrast: bool) -> Result<Vec<u8>> {
    let from = show.file(s, f);
    let changed = |p: &Path| p.metadata().and_then(|m| m.modified());
    let made = changed(&from).with_context(|| format!("{} is not there", from.display()))?;
    let turned = show == Show::Stack && f.rotate;
    let kept =
        s.dir.join(FOLDER).join(show.name()).join(format!("{}{}{}.jpg", f.name, if turned { "-t" } else { "" }, if contrast { "-c" } else { "" }));
    if changed(&kept).is_ok_and(|t| t >= made) {
        return Ok(std::fs::read(&kept)?);
    }
    let small = match show {
        Show::Stage(Stage::Finish) => finished(&from)?,
        _ => Picture::fits(&from, show == Show::Stage(Stage::Calibrate), turned)?.into_rgb(contrast),
    };
    let mut out = vec![];
    JpegEncoder::new_with_quality(&mut out, 88).encode_image(&small)?;
    std::fs::create_dir_all(kept.parent().context("no folder")?)?;
    let part = kept.with_extension(format!("part{:?}", std::thread::current().id()));
    std::fs::write(&part, &out)?;
    std::fs::rename(part, kept)?;
    Ok(out)
}

fn finished(p: &Path) -> Result<RgbImage> {
    let i = ImageReader::open(p)?.with_guessed_format()?.decode()?.into_rgb8();
    let w = (WIDTH as u32).min(i.width());
    let h = (i.height() as f64 * w as f64 / i.width() as f64).round() as u32;
    Ok(imageops::thumbnail(&i, w, h))
}

struct Picture {
    w: usize,
    h: usize,
    v: Vec<f32>,
}

impl Picture {
    /// Read and averaged down. ImPPG's files do not say that their first row is the bottom one, hence `flip`.
    fn fits(p: &Path, flip: bool, turn: bool) -> Result<Picture> {
        let (w, h, v) = skyctl_stack::fits::read(p).map_err(anyhow::Error::msg)?;
        let k = w.div_ceil(WIDTH).max(1);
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
        if flip {
            out = out.chunks_exact(ow).rev().flatten().copied().collect();
        }
        Ok(Picture { w: ow, h: oh, v: out })
    }

    fn into_rgb(mut self, contrast: bool) -> RgbImage {
        let mut sorted: Vec<f32> = self.v.iter().copied().filter(|v| v.is_finite()).collect();
        sorted.sort_by(f32::total_cmp);
        let at = |q: f64| sorted.get(((sorted.len() as f64 - 1.0) * q) as usize).copied().unwrap_or(1.0);
        let top = at(0.997).max(1e-9);
        if contrast {
            // relative to the blurred picture, so that the darkening towards the limb does not matter; +-4 % is black to white
            let base = blur(&self, 24);
            let floor = 0.15 * top;
            self.v = self.v.iter().zip(&base).map(|(v, b)| if *b < floor { 0.0 } else { 0.5 + (v / b - 1.0) * 12.5 }).collect();
        } else {
            self.v.iter_mut().for_each(|v| *v = (*v / top).max(0.0).powf(0.8));
        }
        let g = GrayImage::from_fn(self.w as u32, self.h as u32, |x, y| {
            image::Luma([(self.v[y as usize * self.w + x as usize].clamp(0.0, 1.0) * 255.0) as u8])
        });
        image::DynamicImage::ImageLuma8(g).into_rgb8()
    }
}

/// The mean of the square of `2 r + 1` pixels around each pixel, cut at the borders.
fn blur(p: &Picture, r: usize) -> Vec<f32> {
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
        let p = Picture { w: 20, h: 10, v: vec![3.0; 200] };
        assert!(blur(&p, 4).iter().all(|v| (v - 3.0).abs() < 1e-5));
    }

    #[test]
    fn contrast_shows_a_faint_tile() {
        let v = (0..200 * 200).map(|i| if i % 200 > 100 { 1.0 } else { 0.98 }).collect();
        let g = Picture { w: 200, h: 200, v }.into_rgb(true);
        let (dark, bright) = (g.get_pixel(98, 100)[0] as i32, g.get_pixel(103, 100)[0] as i32);
        assert!(bright - dark > 50, "{dark} {bright}");
    }

    #[test]
    fn only_known_pictures_can_be_asked_for() {
        assert!(Show::parse("../x").is_err());
        assert_eq!(Show::parse("processed").unwrap(), Show::Stage(Stage::Finish));
    }
}
