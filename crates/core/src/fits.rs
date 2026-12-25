//! Writing the `blinked` and `aligned` copies of a stack with its header kept.
//! This works in file order, so row order never matters; `picture::read` gives the pixels with the rows from the top.

use crate::part::Cut;
use crate::session::{Exposure, Frame};
use crate::{hdr, mosaic, picture};
use anyhow::{bail, ensure, Context, Result};
use std::path::Path;

const BLOCK: usize = 2880;
const CARD: usize = 80;

/// The pixels turned by 180 degrees: the reversed order in each plane of `n` pixels, no resampling. Twice gives the same pixels back.
pub fn rotate180(pixels: &mut [f32], n: usize) {
    pixels.chunks_mut(n.max(1)).for_each(<[f32]>::reverse);
}

/// How far red, green and blue lie beside where they belong, to the right and down. A grey picture is only the first.
pub type Apart = [(f64, f64); 3];

struct Parsed<'a> {
    cards: Vec<&'a [u8]>,
    w: usize,
    h: usize,
    /// The file's first row is the picture's bottom one.
    bottom_up: bool,
    /// One plane, or three one after the other.
    pixels: Vec<f32>,
}

impl Parsed<'_> {
    /// The same done to every plane. `f` also gets how far the plane is moved, in the order of the file's rows.
    fn each(&self, apart: Apart, f: impl Fn(&[f32], (f64, f64)) -> Vec<f32>) -> Vec<f32> {
        let up = if self.bottom_up { -1.0 } else { 1.0 };
        self.pixels.chunks_exact(self.w * self.h).zip(apart).flat_map(|(d, (x, y))| f(d, (x, up * y))).collect()
    }
}

fn key(card: &[u8]) -> &str {
    std::str::from_utf8(&card[..8]).unwrap_or("").trim()
}

fn number(cards: &[&[u8]], name: &str) -> Option<f64> {
    let c = cards.iter().find(|c| key(c) == name && &c[8..10] == b"= ")?;
    std::str::from_utf8(&c[10..]).ok()?.split('/').next()?.trim().parse().ok()
}

/// The value of a line that has text, without its quotes.
fn text(cards: &[&[u8]], name: &str) -> Option<String> {
    let c = cards.iter().find(|c| key(c) == name && &c[8..10] == b"= ")?;
    let v = String::from_utf8_lossy(&c[10..]).trim().trim_start_matches('\'').to_string();
    Some(v.split(['\'', '/']).next()?.trim().to_string())
}

/// What a header says about the filters before the pixels of a color camera, which no longer holds when the picture has its colors.
const FILTERS: [&str; 4] = ["BAYERPAT", "COLORTYP", "XBAYROFF", "YBAYROFF"];

fn parse(bytes: &[u8]) -> Result<Parsed<'_>> {
    parse_part(bytes, &|_, _, _| None).map(|p| p.0)
}

/// Tells which part of a picture is wanted, by its width, its height and its first plane with the rows from the top. `None` is all of it.
pub type Choose<'a> = &'a dyn Fn(usize, usize, &[f32]) -> Option<Cut>;

/// Only a part of the picture, and which one that is.
fn parse_part<'a>(bytes: &'a [u8], choose: Choose) -> Result<(Parsed<'a>, Option<Cut>)> {
    let end = bytes.as_chunks::<CARD>().0.iter().position(|c| key(c) == "END").context("not a FITS file (no END card)")?;
    let mut cards: Vec<&[u8]> = bytes[..end * CARD].as_chunks::<CARD>().0.iter().map(|c| c.as_slice()).collect();
    let need = |n: &str| number(&cards, n).with_context(|| format!("the FITS header has no {n}"));
    let (bitpix, axes) = (need("BITPIX")? as i64, need("NAXIS")? as i64);
    let bottom_up = cards.iter().any(|c| key(c) == "ROWORDER" && String::from_utf8_lossy(c).to_uppercase().contains("BOTTOM-UP"));
    ensure!(axes == 2 || axes == 3, "{axes} axes: there is no picture in the first part of the file");
    let (mut w, mut h) = (need("NAXIS1")? as usize, need("NAXIS2")? as usize);
    let planes = if axes == 3 { need("NAXIS3")? as usize } else { 1 };
    ensure!(planes == 1 || planes == 3, "{planes} planes: only one, or three for color, are supported");
    let n = w * h * planes;
    let data = bytes.get(((end + 1) * CARD).div_ceil(BLOCK) * BLOCK..).unwrap_or_default();
    let (scale, zero) = (number(&cards, "BSCALE").unwrap_or(1.0) as f32, number(&cards, "BZERO").unwrap_or(0.0) as f32);
    let size = n * bitpix.unsigned_abs() as usize / 8;
    let mut pixels: Vec<f32> = match bitpix {
        -32 if data.len() >= n * 4 => data[..n * 4].as_chunks().0.iter().map(|c| f32::from_be_bytes(*c) * scale + zero).collect(),
        16 if data.len() >= n * 2 => data[..n * 2].as_chunks().0.iter().map(|c| i16::from_be_bytes(*c) as f32 * scale + zero).collect(),
        8 if data.len() >= size => data[..size].iter().map(|c| *c as f32 * scale + zero).collect(),
        32 if data.len() >= size => data[..size].as_chunks().0.iter().map(|c| i32::from_be_bytes(*c) as f32 * scale + zero).collect(),
        -64 if data.len() >= size => data[..size].as_chunks().0.iter().map(|c| f64::from_be_bytes(*c) as f32 * scale + zero).collect(),
        -64 | -32 | 8 | 16 | 32 => bail!("the file is truncated"),
        other => bail!("BITPIX {other} is not supported"),
    };
    let cut = if bottom_up { choose(w, h, &upside_down(&pixels[..w * h], w, h)) } else { choose(w, h, &pixels[..w * h]) };
    // the same, counted from the first row in the file
    let first = cut.map(|c| if bottom_up { Cut { y: h - c.y - c.h, ..c } } else { c });
    if let Some(c) = first {
        pixels = c.take((w, h), &pixels);
        (w, h) = (c.w, c.h);
    }
    if planes == 3 {
        pixels = picture::planes(w * h, |p, i| pixels[p * w * h + i]);
    } else {
        let begins = |n: &str| number(&cards, n).map_or(0, |v| v.rem_euclid(2.0) as usize);
        let (x, y) = first.map_or((0, 0), |c| (c.x, c.y));
        let filters = FILTERS[..2].iter().find_map(|n| mosaic::named(&text(&cards, n)?, begins("XBAYROFF") + x, begins("YBAYROFF") + y));
        if let Some(all) = filters.and_then(|b| mosaic::planes(b, (w, h), &pixels)) {
            pixels = all;
            cards.retain(|c| !FILTERS.contains(&key(c)));
        }
    }
    Ok((Parsed { cards, w, h, bottom_up, pixels }, cut))
}

/// The pixels with the rows from the top. Without a word about it, the first row in the file is taken for the top one.
pub fn read(p: &Path) -> Result<(usize, usize, Vec<f32>)> {
    read_part(p, &|_, _, _| None).map(|r| r.0)
}

/// The same of a part of the picture, and which one that is.
pub fn read_part(p: &Path, choose: Choose) -> Result<(picture::Pixels, Option<Cut>)> {
    let bytes = std::fs::read(p).with_context(|| format!("cannot read {}", p.display()))?;
    let (Parsed { w, h, bottom_up, mut pixels, .. }, cut) = parse_part(&bytes, choose)?;
    if bottom_up {
        pixels = upside_down(&pixels, w, h);
    }
    Ok(((w, h, pixels), cut))
}

/// The rows of each plane from the last to the first.
fn upside_down(d: &[f32], w: usize, h: usize) -> Vec<f32> {
    d.chunks_exact((w * h).max(1)).flat_map(|p| p.chunks_exact(w).rev().flatten()).copied().collect()
}

fn card(text: &str) -> Vec<u8> {
    let mut c: Vec<u8> = text.bytes().filter(|b| (32..127).contains(b)).take(CARD).collect();
    c.resize(CARD, b' ');
    c
}

/// Writes 32-bit float pixels, of one plane or three, with the given header, changed where it describes the data, and `history` added.
fn write(target: &Path, cards: &[&[u8]], w: usize, h: usize, pixels: &[f32], history: &[String]) -> Result<()> {
    let data = |out: &mut Vec<u8>| pixels.iter().for_each(|p| out.extend_from_slice(&p.to_be_bytes()));
    write_as(target, cards, (w, h, pixels.len() / (w * h)), &["BITPIX  =                  -32 / 32-bit floating point"], &data, history)
}

/// `size` is the width, the height, and how many planes there are.
fn write_as(
    target: &Path,
    cards: &[&[u8]],
    (w, h, planes): (usize, usize, usize),
    kind: &[&str],
    data: &dyn Fn(&mut Vec<u8>),
    history: &[String],
) -> Result<()> {
    let mut out: Vec<u8> = Vec::with_capacity(w * h * planes * 4 + 4 * BLOCK);
    for c in cards {
        match key(c) {
            "BITPIX" => out.extend(card(kind[0])),
            "NAXIS" => out.extend(card(&format!("NAXIS   = {:>20}", if planes > 1 { 3 } else { 2 }))),
            "NAXIS3" | "BLANK" => {}
            "NAXIS1" => out.extend(card(&format!("NAXIS1  = {w:>20}"))),
            "NAXIS2" => {
                out.extend(card(&format!("NAXIS2  = {h:>20}")));
                if planes > 1 {
                    out.extend(card(&format!("NAXIS3  = {planes:>20}")));
                }
                kind[1..].iter().for_each(|k| out.extend(card(k)));
            }
            k if kind[1..].iter().any(|c| c.starts_with(k) && !k.is_empty()) => {}
            "BSCALE" | "BZERO" => {}
            _ => out.extend_from_slice(c),
        }
    }
    history.iter().for_each(|l| out.extend(card(&format!("HISTORY sunlapse: {l}"))));
    out.extend(card("END"));
    out.resize(out.len().div_ceil(BLOCK) * BLOCK, b' ');
    data(&mut out);
    out.resize(out.len().div_ceil(BLOCK) * BLOCK, 0);
    // written beside the target first, so an interrupted run never leaves half a file under the real name
    let part = target.with_extension("part");
    std::fs::write(&part, &out).with_context(|| format!("cannot write {}", part.display()))?;
    std::fs::rename(&part, target)?;
    Ok(())
}

/// Copies a stack as 32-bit float, multiplied by `gain` and limited to 0..1, rotated if asked (ADR 0006).
pub fn write_prepared(source: &Path, target: &Path, rotate: bool, gain: f64) -> Result<()> {
    write_stack(source, &[], None, target, rotate, gain)
}

/// Chooses this part of every picture that is large enough for it.
fn same(cut: Option<Cut>) -> impl Fn(usize, usize, &[f32]) -> Option<Cut> {
    move |w, h, _| cut.filter(|c| c.x + c.w <= w && c.y + c.h <= h)
}

/// Puts the light of longer exposures into a stack that is read already (ADR 0021). `bottom_up`: its rows begin at the bottom.
fn add_longer(pixels: &mut [f32], (w, h): (usize, usize), more: &[Exposure], cut: Option<Cut>, bottom_up: bool) -> Result<Vec<String>> {
    let mut history = vec![];
    for e in more {
        let ((w2, h2, mut d), _) = picture::read_part(&e.source, &same(cut)).with_context(|| e.source.display().to_string())?;
        ensure!((w2, h2, d.len()) == (w, h, pixels.len()), "{} has another size than the shorter exposure", e.source.display());
        if bottom_up {
            d = upside_down(&d, w, h);
        }
        if let Some(m) = hdr::add(w, h, pixels, &d, e.times) {
            let name = e.source.file_name().unwrap_or_default().to_string_lossy();
            history.push(format!("{name} x {:.2} moved {:.2} {:.2}", m.ratio, -m.x, -m.y));
        }
    }
    Ok(history)
}

/// The same for a frame: only the part of it that is used, and with its longer exposures put into it.
pub fn write_frame(f: &Frame, target: &Path, gain: f64) -> Result<()> {
    write_stack(&f.source, &f.more, Cut::of(f), target, f.rotate, gain)
}

fn write_stack(source: &Path, more: &[Exposure], cut: Option<Cut>, target: &Path, rotate: bool, gain: f64) -> Result<()> {
    let bytes;
    let own: Vec<Vec<u8>>;
    let (cards, w, h, bottom_up, mut pixels) = if picture::is_fits(source) {
        bytes = std::fs::read(source).with_context(|| format!("cannot read {}", source.display()))?;
        let p = parse_part(&bytes, &same(cut)).with_context(|| source.display().to_string())?.0;
        (p.cards, p.w, p.h, p.bottom_up, p.pixels)
    } else {
        let ((w, h, d), _) = picture::read_part(source, &same(cut)).with_context(|| source.display().to_string())?;
        // the lines about the size and the kind are filled in when it is written
        own = ["SIMPLE  =                    T", "BITPIX  =", "NAXIS   =", "NAXIS1  =", "NAXIS2  =", "ROWORDER= 'TOP-DOWN'"].map(card).to_vec();
        (own.iter().map(Vec::as_slice).collect(), w, h, false, d)
    };
    let mut history = add_longer(&mut pixels, (w, h), more, cut, bottom_up)?;
    history.extend(cut.map(|c| format!("the part from {} {} on, {} x {} pixels", c.x, c.y, c.w, c.h)));
    history.push(format!("values multiplied by {gain:.6e}, limited to 0..1"));
    if rotate {
        rotate180(&mut pixels, w * h);
        history.push("rotated by 180 degrees (meridian flip)".into());
    }
    prepare(&mut pixels, gain);
    write(target, &cards, w, h, &pixels, &history)
}

/// What the header tells about colors that were moved.
fn told(mut history: Vec<String>, [red, _, blue]: Apart) -> Vec<String> {
    if (red, blue) != Default::default() {
        history.push(format!("red moved by {:.2} {:.2}, blue by {:.2} {:.2}", -red.0, -red.1, -blue.0, -blue.1));
    }
    history
}

/// Copies the part of a picture whose upper left corner (seen the right way up) is at (x, y), resampled for the fractions, and with the colors
/// laid on each other.
pub fn write_window(source: &Path, target: &Path, (x, y): (f64, f64), (ow, oh): (usize, usize), apart: Apart) -> Result<()> {
    let bytes = std::fs::read(source).with_context(|| format!("cannot read {}", source.display()))?;
    let p = parse(&bytes).with_context(|| source.display().to_string())?;
    let top = if p.bottom_up { p.h as f64 - oh as f64 - y } else { y };
    let out = p.each(apart, |d, by| limb_align::window(p.w, p.h, d, x + by.0, top + by.1, ow, oh));
    write(target, &p.cards, ow, oh, &out, &told(vec![format!("aligned on the limb, moved by {:.2} {:.2}", -x, -y)], apart))
}

/// Copies a picture turned back by `angle` degrees around the disc's middle, seen from the top.
pub fn write_turned(source: &Path, target: &Path, middle: (f64, f64), angle: f64, t: &crate::crop::Turned, apart: Apart) -> Result<()> {
    let bytes = std::fs::read(source).with_context(|| format!("cannot read {}", source.display()))?;
    let p = parse(&bytes).with_context(|| source.display().to_string())?;
    let (ow, oh) = (t.size.w as usize, t.size.h as usize);
    // with the bottom row first everything is seen in a mirror, also the way it turns
    let (y, a, top) = if p.bottom_up { (p.h as f64 - 1.0 - middle.1, -angle, 1.0 - t.corner.1 - oh as f64) } else { (middle.1, angle, t.corner.1) };
    let out = p.each(apart, |d, by| {
        let mut out = limb_align::turned(p.w, p.h, d, (middle.0 + by.0, y + by.1), a, (t.corner.0, top), (ow, oh));
        if let Some(r) = t.round {
            even_sky(&mut out, ow, (t.corner.0, top), r);
        }
        out
    });
    write(target, &p.cards, ow, oh, &out, &told(vec![format!("aligned on the limb and turned by {:.3} degrees", -angle)], apart))
}

/// Writes other pixels, with the rows from the top, under the header of a picture of the same size.
pub fn write_like(source: &Path, target: &Path, pixels: &[f32], history: &str) -> Result<()> {
    let bytes = std::fs::read(source).with_context(|| format!("cannot read {}", source.display()))?;
    let p = parse(&bytes)?;
    ensure!(pixels.len() == p.pixels.len(), "{} has another size", source.display());
    let turned;
    let d = if p.bottom_up {
        turned = upside_down(pixels, p.w, p.h);
        &turned
    } else {
        pixels
    };
    write(target, &p.cards, p.w, p.h, d, &[history.to_string()])
}

/// Beyond the radius there are corners that not every frame has. They get the brightness that the sky has there, without a visible edge.
pub(crate) fn even_sky(d: &mut [f32], w: usize, corner: (f64, f64), radius: f64) {
    let fade = 0.05 * radius;
    let far = |i: usize| (corner.0 + (i % w) as f64).hypot(corner.1 + (i / w) as f64);
    let mut ring: Vec<f32> = (0..d.len()).filter(|i| (radius - fade..radius).contains(&far(*i))).map(|i| d[i]).collect();
    if ring.is_empty() {
        return;
    }
    let mid = ring.len() / 2;
    let sky = *ring.select_nth_unstable_by(mid, f32::total_cmp).1;
    for (i, v) in d.iter_mut().enumerate() {
        let k = ((radius - far(i)) / fade).clamp(0.0, 1.0) as f32;
        let k = k * k * (3.0 - 2.0 * k);
        *v = *v * k + sky * (1.0 - k);
    }
}

/// Makes the sharpened copy of an aligned picture: `f` gets the pixels (0 to 1, in one plane or three), the width and the height, whether the rows
/// begin at the bottom. What it returns is written with 16 bits.
pub fn write_sharpened(source: &Path, target: &Path, f: impl FnOnce(&[f32], usize, usize, bool) -> Vec<f32>) -> Result<()> {
    let bytes = std::fs::read(source).with_context(|| format!("cannot read {}", source.display()))?;
    let Parsed { cards, w, h, bottom_up, pixels } = parse(&bytes).with_context(|| source.display().to_string())?;
    let out = f(&pixels, w, h, bottom_up);
    ensure!(out.len() == pixels.len(), "the sharpened picture has another size");
    // the order of the rows is always told: files without it are from version 0.1 (see `read_sharpened`)
    let order = format!("ROWORDER= '{}'", if bottom_up { "BOTTOM-UP" } else { "TOP-DOWN" });
    let kind = ["BITPIX  =                   16", "BZERO   =                32768", "BSCALE  =                    1", &order];
    let data = |o: &mut Vec<u8>| {
        out.iter().for_each(|p| o.extend_from_slice(&(((p.clamp(0.0, 1.0) * 65535.0).round() as u16) ^ 0x8000).to_be_bytes()));
    };
    write_as(target, &cards, (w, h, pixels.len() / (w * h)), &kind, &data, &["sharpened".into()])
}

/// The sharpened pixels of an aligned picture as `write_sharpened` gets them, but as they are, not rounded to 16 bits: with the rows from the
/// top, and limited to 0..1.
pub fn read_with(source: &Path, f: impl FnOnce(&[f32], usize, usize, bool) -> Vec<f32>) -> Result<(usize, usize, Vec<f32>)> {
    let bytes = std::fs::read(source).with_context(|| format!("cannot read {}", source.display()))?;
    let Parsed { w, h, bottom_up, pixels, .. } = parse(&bytes).with_context(|| source.display().to_string())?;
    let mut out = f(&pixels, w, h, bottom_up);
    ensure!(out.len() == pixels.len(), "the sharpened picture has another size");
    out.iter_mut().for_each(|v| *v = if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 });
    Ok((w, h, if bottom_up { upside_down(&out, w, h) } else { out }))
}

/// Writes pixels, which have their rows from the top, for another program, under the header of the picture they were made from. The file begins
/// with the bottom row and says so (ADR 0031): Siril takes the first row for the bottom one whatever the file says, and PixInsight looks for the word.
pub fn write_for_others(source: &Path, target: &Path, (w, h): (usize, usize), pixels: &[f32], history: &[String]) -> Result<()> {
    let bytes = std::fs::read(source).with_context(|| format!("cannot read {}", source.display()))?;
    let p = parse(&bytes).with_context(|| source.display().to_string())?;
    let planes = pixels.len() / (w * h).max(1);
    ensure!(planes * w * h == pixels.len() && matches!(planes, 1 | 3), "the picture has another size than it says");
    let data = |out: &mut Vec<u8>| upside_down(pixels, w, h).iter().for_each(|p| out.extend_from_slice(&p.to_be_bytes()));
    let kind = ["BITPIX  =                  -32 / 32-bit floating point", "ROWORDER= 'BOTTOM-UP'          / the first row is the bottom one"];
    write_as(target, &p.cards, (w, h, planes), &kind, &data, history)
}

/// A sharpened picture with its rows from the top and values from 0 to 1. Those of version 0.1 were written by ImPPG, which begins with the
/// bottom row and does not say so.
pub fn read_sharpened(p: &Path) -> Result<(usize, usize, Vec<f32>)> {
    let bytes = std::fs::read(p).with_context(|| format!("cannot read {}", p.display()))?;
    let Parsed { cards, w, h, bottom_up, mut pixels } = parse(&bytes).with_context(|| p.display().to_string())?;
    pixels.iter_mut().for_each(|v| *v /= 65535.0);
    if bottom_up || !cards.iter().any(|c| key(c) == "ROWORDER") {
        pixels = upside_down(&pixels, w, h);
    }
    Ok((w, h, pixels))
}

/// The pixels of a frame as `write_frame` would write them, with the rows from the top.
pub fn read_frame(f: &Frame, gain: f64) -> Result<(usize, usize, Vec<f32>)> {
    read_stack(&f.source, &f.more, Cut::of(f), f.rotate, gain)
}

fn read_stack(source: &Path, more: &[Exposure], cut: Option<Cut>, rotate: bool, gain: f64) -> Result<(usize, usize, Vec<f32>)> {
    let ((w, h, mut v), _) = picture::read_part(source, &same(cut))?;
    add_longer(&mut v, (w, h), more, cut, false)?;
    if rotate {
        rotate180(&mut v, w * h);
    }
    prepare(&mut v, gain);
    Ok((w, h, v))
}

fn prepare(pixels: &mut [f32], gain: f64) {
    for p in pixels {
        let v = (*p as f64 * gain) as f32;
        *p = if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(dir: &Path) -> std::path::PathBuf {
        let p = dir.join("a.fits");
        let data: Vec<f32> = (0..12).map(|v| v as f32 * 100.0).collect();
        let extra = [("GAIN".to_string(), "71".to_string(), "camera gain".to_string())];
        sunlapse_stacks::fits::write(&p, 4, 3, &data, true, &extra).unwrap();
        p
    }

    fn tmp(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("sunlapse-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn a_rotation_reverses_the_pixels_and_keeps_the_header() {
        let d = tmp("rot");
        let (src, dst) = (sample(&d), d.join("b.fits"));
        write_prepared(&src, &dst, true, 0.001).unwrap();
        let (w, h, a) = sunlapse_stacks::fits::read(&src).unwrap();
        let (w2, h2, mut b, cards) = sunlapse_stacks::fits::read_with_cards(&dst).unwrap();
        assert_eq!((w, h), (w2, h2));
        rotate180(&mut b, w * h);
        for (x, y) in a.iter().zip(&b) {
            assert!(((x * 0.001).clamp(0.0, 1.0) - y).abs() < 1e-6, "{x} {y}");
        }
        assert!(cards.iter().any(|c| c.0 == "GAIN" && c.1 == "71"));
        assert_eq!(std::fs::metadata(&dst).unwrap().len() % BLOCK as u64, 0);
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn two_rotations_give_identical_pixels() {
        let d = tmp("twice");
        let (src, one, two, plain) = (sample(&d), d.join("1.fits"), d.join("2.fits"), d.join("0.fits"));
        write_prepared(&src, &plain, false, 0.0005).unwrap();
        write_prepared(&plain, &one, true, 1.0).unwrap();
        write_prepared(&one, &two, true, 1.0).unwrap();
        assert_eq!(sunlapse_stacks::fits::read(&plain).unwrap(), sunlapse_stacks::fits::read(&two).unwrap());
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_raw_picture_of_a_color_camera_has_its_colors_also_in_a_part() {
        let d = tmp("mosaic");
        let (w, h) = (48, 40);
        // RGGB from the first row of the file on, which is the bottom one here
        let seen = |x: usize, y: usize| [600.0, 1000.0, 1000.0, 300.0][(h - 1 - y) % 2 * 2 + x % 2] * (1.0 + x as f32 / 100.0);
        let data: Vec<f32> = (0..w * h).map(|i| seen(i % w, i / w)).collect();
        let (src, dst) = (d.join("raw.fits"), d.join("blinked.fits"));
        let extra = [("BAYERPAT".to_string(), "'RGGB    '".to_string(), "".to_string()), ("GAIN".to_string(), "7".to_string(), "".to_string())];
        sunlapse_stacks::fits::write(&src, w, h, &data, false, &extra).unwrap();
        let (_, _, all) = read(&src).unwrap();
        assert_eq!(all.len(), 3 * w * h);
        let at = |c: usize| all[(c * h + 20) * w + 25] / 1.25;
        assert!((at(0) - 600.0).abs() < 3.0 && (at(1) - 1000.0).abs() < 3.0 && (at(2) - 300.0).abs() < 3.0, "{} {} {}", at(0), at(1), at(2));
        // a part has the same colors, wherever it begins
        for (x, y) in [(10, 8), (11, 8), (10, 9), (11, 9)] {
            let cut = Cut { x, y, w: 20, h: 16 };
            let part = read_stack(&src, &[], Some(cut), false, 1.0 / 2000.0).unwrap().2;
            let whole: Vec<f32> = cut.take((w, h), &all).iter().map(|v| v / 2000.0).collect();
            let inside = |i: &usize| (1..19).contains(&(i % 20)) && (1..15).contains(&(i / 20 % 16));
            assert!((0..part.len()).filter(inside).all(|i| (part[i] - whole[i]).abs() < 1e-6), "{x} {y}");
            write_stack(&src, &[], Some(cut), &dst, false, 1.0 / 2000.0).unwrap();
            assert_eq!(read(&dst).unwrap(), (20, 16, part));
        }
        let cards = sunlapse_stacks::fits::read_cards(&dst).unwrap();
        assert!(cards.iter().any(|c| c.0 == "GAIN") && !cards.iter().any(|c| c.0 == "BAYERPAT"));
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_window_is_counted_from_the_top_of_the_picture() {
        let d = tmp("win");
        let (src, one, two) = (sample(&d), d.join("1.fits"), d.join("2.fits"));
        write_prepared(&src, &one, false, 0.0005).unwrap();
        write_window(&one, &two, (1.0, 0.0), (2, 2), Default::default()).unwrap();
        let (_, _, a) = sunlapse_stacks::fits::read(&one).unwrap();
        let (w, h, b) = sunlapse_stacks::fits::read(&two).unwrap();
        assert_eq!((w, h), (2, 2));
        for (i, v) in [a[1], a[2], a[5], a[6]].iter().enumerate() {
            assert!((v - b[i]).abs() < 1e-6, "{a:?} {b:?}");
        }
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_sharpened_copy_has_16_bits_and_the_same_way_up() {
        let d = tmp("sharp");
        let (src, one, two, old) = (sample(&d), d.join("1.fits"), d.join("2.fits"), d.join("3.fits"));
        write_prepared(&src, &one, false, 0.0005).unwrap();
        write_sharpened(&one, &two, |v, w, _, _| v.iter().map(|x| x * (w as f32) / 5.0).collect()).unwrap();
        let (_, _, a) = sunlapse_stacks::fits::read(&one).unwrap();
        let (w, h, b) = read_sharpened(&two).unwrap();
        assert_eq!((w, h), (4, 3));
        assert!(a.iter().zip(&b).all(|(a, b)| (a * 0.8 - b).abs() < 1e-5), "{a:?} {b:?}");
        let cards = sunlapse_stacks::fits::read_cards(&two).unwrap();
        for (k, v) in [("GAIN", "71"), ("BITPIX", "16"), ("BZERO", "32768"), ("ROWORDER", "BOTTOM-UP")] {
            assert_eq!(cards.iter().filter(|c| c.0 == k).map(|c| c.1.as_str()).collect::<Vec<_>>(), [v], "{k}");
        }
        let (_, _, p) = read_stack(&src, &[], None, false, 0.0005).unwrap();
        assert_eq!(p, a);
        // as ImPPG wrote it: the same data without a word about the rows
        let bytes = std::fs::read(&two).unwrap();
        let at = bytes.windows(8).position(|w| w == b"ROWORDER").unwrap();
        let mut o = bytes.clone();
        o[at..at + 8].copy_from_slice(b"NOTHING ");
        std::fs::write(&old, o).unwrap();
        assert_eq!(read_sharpened(&old).unwrap().2, b);
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_picture_for_others_begins_with_its_bottom_row_and_keeps_the_header() {
        let d = tmp("others");
        let (w, h) = (4, 3);
        let seen: Vec<f32> = (0..3 * w * h).map(|i| (i * i) as f32 / 1300.0).collect();
        for (order, planes) in [("TOP-DOWN", 1), ("BOTTOM-UP", 1), ("TOP-DOWN", 3), ("BOTTOM-UP", 3)] {
            let (one, two) = (d.join("1.fit"), d.join("2.fits"));
            let own = [
                "SIMPLE  =                    T",
                "BITPIX  =",
                "NAXIS   =",
                "NAXIS1  =",
                "NAXIS2  =",
                &format!("ROWORDER= '{order}'"),
                "DATE-OBS= '2026-12-24T05:59:57.123'",
                "HISTORY something else",
            ]
            .map(card);
            let seen = &seen[..planes * w * h];
            let in_file = if order == "TOP-DOWN" { seen.to_vec() } else { upside_down(seen, w, h) };
            write(&one, &own.iter().map(Vec::as_slice).collect::<Vec<_>>(), w, h, &in_file, &[]).unwrap();
            let (_, _, v) = read_with(&one, |v, _, _, bottom_up| {
                assert_eq!(bottom_up, order == "BOTTOM-UP");
                v.iter().map(|v| v * 2.0).collect()
            })
            .unwrap();
            assert!(v.iter().zip(seen).all(|(a, b)| *a == (b * 2.0).min(1.0)), "{order}");
            write_for_others(&one, &two, (w, h), &v, &["sharpened".into()]).unwrap();
            // as a program reads it that does not look for the order, like Siril: the first number in the file is the lower left corner
            let b = std::fs::read(&two).unwrap();
            let data = &b[b.len() - BLOCK..];
            assert_eq!(data.as_chunks::<4>().0.iter().take(v.len()).map(|c| f32::from_be_bytes(*c)).collect::<Vec<_>>(), upside_down(&v, w, h));
            assert_eq!(read(&two).unwrap(), (w, h, v));
            let text = String::from_utf8_lossy(&b[..b.len() - BLOCK]).to_string();
            let count = |t: &str| text.as_bytes().chunks(CARD).filter(|c| c.starts_with(t.as_bytes())).count();
            for t in [
                "ROWORDER= 'BOTTOM-UP'",
                "ROWORDER",
                "DATE-OBS= '2026-12-24T05:59:57.123'",
                "HISTORY something else",
                "HISTORY sunlapse: sharpened",
                "BITPIX  =                  -32",
            ] {
                assert_eq!(count(t), 1, "{order} {t}");
            }
        }
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_copy_of_any_picture_is_a_plain_fits_file() {
        let d = tmp("any");
        let (png, three) = (d.join("a.png"), d.join("three.fits"));
        let v: Vec<u16> = (0..12).map(|v| v * 5000).collect();
        image::ImageBuffer::<image::Luma<u16>, _>::from_raw(4, 3, v.clone()).unwrap().save(&png).unwrap();
        let f: Vec<f32> = v.iter().map(|v| *v as f32).collect();
        sunlapse_stacks::fits::write_planes(&three, 4, 3, &[&f, &f, &f], true, &[]).unwrap();
        for source in [&png, &three] {
            for rotate in [false, true] {
                let to = d.join("copy.fits");
                write_prepared(source, &to, rotate, 1e-5).unwrap();
                let (w, h, a) = sunlapse_stacks::fits::read(&to).unwrap();
                assert_eq!((w, h, a), read_stack(source, &[], None, rotate, 1e-5).unwrap());
                let cards = sunlapse_stacks::fits::read_cards(&to).unwrap();
                assert!(cards.iter().any(|c| c.0 == "NAXIS" && c.1 == "2") && cards.iter().all(|c| c.0 != "NAXIS3"));
            }
        }
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn color_goes_through_every_step() {
        let d = tmp("color");
        let (w, h) = (90, 80);
        let plane = |k: usize| (0..w * h).map(|i| ((i % w * (k + 1) + i / w * (3 - k)) % 97) as f32 / 97.0).collect::<Vec<f32>>();
        let own = [0, 1, 2].map(plane);
        for up in [false, true] {
            let [source, one, two, three] = ["s", "1", "2", "3"].map(|n| d.join(format!("{n}{up}.fits")));
            sunlapse_stacks::fits::write_planes(&source, w, h, &[&own[0], &own[1], &own[2]], true, &[]).unwrap();
            if up {
                // the same file, said to begin with the bottom row
                let mut b = std::fs::read(&source).unwrap();
                let at = b.windows(8).position(|x| x == b"ROWORDER").unwrap();
                b[at..at + 80].copy_from_slice(format!("{:80}", "ROWORDER= 'TOP-DOWN'").as_bytes());
                std::fs::write(&source, b).unwrap();
            }
            write_prepared(&source, &one, true, 1.0).unwrap();
            write_window(&one, &two, (10.0, 5.0), (70, 60), Default::default()).unwrap();
            write_sharpened(&two, &three, |v, w, h, _| {
                assert_eq!((v.len(), w, h), (3 * 70 * 60, 70, 60));
                v.to_vec()
            })
            .unwrap();
            let (_, _, all) = read_stack(&source, &[], None, true, 1.0).unwrap();
            let (ow, oh, v) = read_sharpened(&three).unwrap();
            assert_eq!((ow, oh, v.len()), (70, 60, 3 * 70 * 60));
            for (i, v) in v.iter().enumerate() {
                let (p, x, y) = (i / (70 * 60), i % 70, i % (70 * 60) / 70);
                assert!((all[p * w * h + (y + 5) * w + x + 10] - v).abs() < 1e-4, "{up} {p} {x} {y}");
            }
        }
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn what_is_not_fits_is_refused() {
        let d = tmp("bad");
        let p = d.join("x.fits");
        std::fs::write(&p, vec![b'x'; 4000]).unwrap();
        assert!(write_prepared(&p, &d.join("y.fits"), false, 1.0).is_err());
        assert!(!d.join("y.fits").exists());
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn the_colors_come_to_lie_on_each_other() {
        let d = tmp("apart");
        let (w, h) = (90, 80);
        let spot = |x: f64, y: f64| -> Vec<f32> {
            (0..w * h).map(|i| (0.1 + 0.7 * (-(((i % w) as f64 - x).powi(2) + ((i / w) as f64 - y).powi(2)) / 90.0).exp()) as f32).collect()
        };
        // seen from the top: red is to the right and further down, blue to the left and higher
        let apart = [(1.3, 0.8), (0.0, 0.0), (-2.4, -1.5)];
        let seen: Vec<f32> =
            (apart.iter().zip([1.0, 0.8, 0.5])).flat_map(|((x, y), k)| spot(44.0 + x, 38.0 + y).into_iter().map(move |v| v * k)).collect();
        for order in ["TOP-DOWN", "BOTTOM-UP"] {
            let (one, two) = (d.join("1.fits"), d.join("2.fits"));
            let own =
                ["SIMPLE  =                    T", "BITPIX  =", "NAXIS   =", "NAXIS1  =", "NAXIS2  =", &format!("ROWORDER= '{order}'")].map(card);
            let in_file = if order == "TOP-DOWN" { seen.clone() } else { upside_down(&seen, w, h) };
            write(&one, &own.iter().map(Vec::as_slice).collect::<Vec<_>>(), w, h, &in_file, &[]).unwrap();
            write_window(&one, &two, (10.0, 6.0), (70, 64), apart).unwrap();
            let (w2, h2, o) = read(&two).unwrap();
            assert_eq!((w2, h2, o.len()), (70, 64, 3 * 70 * 64));
            let n = w2 * h2;
            let middle = 32 * w2 + 34;
            assert!((0..n).all(|i| (o[i] * 0.8 - o[n + i]).abs() < 0.004 && (o[2 * n + i] * 1.6 - o[n + i]).abs() < 0.004), "{order}");
            assert!((o[middle] - 0.8).abs() < 0.004, "{order} {}", o[middle]);
        }
        std::fs::remove_dir_all(d).unwrap();
    }
}
