//! Writing the `blinked` and `aligned` copies of a stack with its header kept.
//! This works in file order, so row order never matters; `picture::read` gives the pixels with the rows from the top.

use crate::picture;
use anyhow::{bail, ensure, Context, Result};
use std::path::Path;

const BLOCK: usize = 2880;
const CARD: usize = 80;

/// The pixels turned by 180 degrees: the reversed order, no resampling. Twice gives the same pixels back.
pub fn rotate180(pixels: &mut [f32]) {
    pixels.reverse();
}

struct Parsed<'a> {
    cards: Vec<&'a [u8]>,
    w: usize,
    h: usize,
    /// The file's first row is the picture's bottom one.
    bottom_up: bool,
    pixels: Vec<f32>,
}

fn key(card: &[u8]) -> &str {
    std::str::from_utf8(&card[..8]).unwrap_or("").trim()
}

fn number(cards: &[&[u8]], name: &str) -> Option<f64> {
    let c = cards.iter().find(|c| key(c) == name && &c[8..10] == b"= ")?;
    std::str::from_utf8(&c[10..]).ok()?.split('/').next()?.trim().parse().ok()
}

fn parse(bytes: &[u8]) -> Result<Parsed<'_>> {
    let end = bytes.as_chunks::<CARD>().0.iter().position(|c| key(c) == "END").context("not a FITS file (no END card)")?;
    let cards: Vec<&[u8]> = bytes[..end * CARD].as_chunks::<CARD>().0.iter().map(|c| c.as_slice()).collect();
    let need = |n: &str| number(&cards, n).with_context(|| format!("the FITS header has no {n}"));
    let (bitpix, axes) = (need("BITPIX")? as i64, need("NAXIS")? as i64);
    let bottom_up = cards.iter().any(|c| key(c) == "ROWORDER" && String::from_utf8_lossy(c).to_uppercase().contains("BOTTOM-UP"));
    ensure!(axes == 2 || axes == 3, "{axes} axes: there is no picture in the first part of the file");
    let (w, h) = (need("NAXIS1")? as usize, need("NAXIS2")? as usize);
    let planes = if axes == 3 { need("NAXIS3")? as usize } else { 1 };
    ensure!(planes == 1 || planes == 3, "{planes} planes: only monochrome pictures are supported");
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
    if planes == 3 {
        pixels = picture::one_plane(w * h, |p, i| pixels[p * w * h + i])?;
    }
    Ok(Parsed { cards, w, h, bottom_up, pixels })
}

/// The pixels with the rows from the top. Without a word about it, the first row in the file is taken for the top one.
pub fn read(p: &Path) -> Result<(usize, usize, Vec<f32>)> {
    let bytes = std::fs::read(p).with_context(|| format!("cannot read {}", p.display()))?;
    let Parsed { w, h, bottom_up, mut pixels, .. } = parse(&bytes)?;
    if bottom_up && w > 0 {
        pixels = pixels.chunks_exact(w).rev().flatten().copied().collect();
    }
    Ok((w, h, pixels))
}

fn card(text: &str) -> Vec<u8> {
    let mut c: Vec<u8> = text.bytes().filter(|b| (32..127).contains(b)).take(CARD).collect();
    c.resize(CARD, b' ');
    c
}

/// Writes 32-bit float pixels with the given header, changed where it describes the data, and `history` added.
fn write(target: &Path, cards: &[&[u8]], w: usize, h: usize, pixels: &[f32], history: &[String]) -> Result<()> {
    let data = |out: &mut Vec<u8>| pixels.iter().for_each(|p| out.extend_from_slice(&p.to_be_bytes()));
    write_as(target, cards, w, h, &["BITPIX  =                  -32 / 32-bit floating point"], &data, history)
}

fn write_as(target: &Path, cards: &[&[u8]], w: usize, h: usize, kind: &[&str], data: &dyn Fn(&mut Vec<u8>), history: &[String]) -> Result<()> {
    let mut out: Vec<u8> = Vec::with_capacity(w * h * 4 + 4 * BLOCK);
    for c in cards {
        match key(c) {
            "BITPIX" => out.extend(card(kind[0])),
            "NAXIS" => out.extend(card("NAXIS   =                    2")),
            "NAXIS3" | "BLANK" => {}
            "NAXIS1" => out.extend(card(&format!("NAXIS1  = {w:>20}"))),
            "NAXIS2" => {
                out.extend(card(&format!("NAXIS2  = {h:>20}")));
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
    let bytes;
    let own: Vec<Vec<u8>>;
    let (cards, w, h, mut pixels) = if picture::is_fits(source) {
        bytes = std::fs::read(source).with_context(|| format!("cannot read {}", source.display()))?;
        let p = parse(&bytes).with_context(|| source.display().to_string())?;
        (p.cards, p.w, p.h, p.pixels)
    } else {
        let (w, h, d) = picture::read(source).with_context(|| source.display().to_string())?;
        // the lines about the size and the kind are filled in when it is written
        own = ["SIMPLE  =                    T", "BITPIX  =", "NAXIS   =", "NAXIS1  =", "NAXIS2  =", "ROWORDER= 'TOP-DOWN'"].map(card).to_vec();
        (own.iter().map(Vec::as_slice).collect(), w, h, d)
    };
    let mut history = vec![format!("values multiplied by {gain:.6e}, limited to 0..1")];
    if rotate {
        rotate180(&mut pixels);
        history.push("rotated by 180 degrees (meridian flip)".into());
    }
    prepare(&mut pixels, gain);
    write(target, &cards, w, h, &pixels, &history)
}

/// Copies the part of a picture whose upper left corner (seen the right way up) is at (x, y), resampled for the fractions.
pub fn write_window(source: &Path, target: &Path, x: f64, y: f64, ow: usize, oh: usize) -> Result<()> {
    let bytes = std::fs::read(source).with_context(|| format!("cannot read {}", source.display()))?;
    let Parsed { cards, w, h, bottom_up, pixels } = parse(&bytes).with_context(|| source.display().to_string())?;
    let top = if bottom_up { h as f64 - oh as f64 - y } else { y };
    let out = limb_align::window(w, h, &pixels, x, top, ow, oh);
    write(target, &cards, ow, oh, &out, &[format!("aligned on the limb, moved by {:.2} {:.2}", -x, -y)])
}

/// Copies a picture turned back by `angle` degrees around the disc's middle, seen from the top.
pub fn write_turned(source: &Path, target: &Path, middle: (f64, f64), angle: f64, t: &crate::crop::Turned) -> Result<()> {
    let bytes = std::fs::read(source).with_context(|| format!("cannot read {}", source.display()))?;
    let Parsed { cards, w, h, bottom_up, pixels } = parse(&bytes).with_context(|| source.display().to_string())?;
    let (ow, oh) = (t.size.w as usize, t.size.h as usize);
    // with the bottom row first everything is seen in a mirror, also the way it turns
    let (y, a, top) = if bottom_up { (h as f64 - 1.0 - middle.1, -angle, 1.0 - t.corner.1 - oh as f64) } else { (middle.1, angle, t.corner.1) };
    let mut out = limb_align::turned(w, h, &pixels, (middle.0, y), a, (t.corner.0, top), (ow, oh));
    if let Some(r) = t.round {
        even_sky(&mut out, ow, (t.corner.0, top), r);
    }
    write(target, &cards, ow, oh, &out, &[format!("aligned on the limb and turned by {:.3} degrees", -angle)])
}

/// Beyond the radius there are corners that not every frame has. They get the brightness that the sky has there, without a visible edge.
fn even_sky(d: &mut [f32], w: usize, corner: (f64, f64), radius: f64) {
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

/// Makes the sharpened copy of an aligned picture: `f` gets the pixels (0 to 1) and the width, and what it returns is written with 16 bits.
pub fn write_sharpened(source: &Path, target: &Path, f: impl FnOnce(&[f32], usize) -> Vec<f32>) -> Result<()> {
    let bytes = std::fs::read(source).with_context(|| format!("cannot read {}", source.display()))?;
    let Parsed { cards, w, h, bottom_up, pixels } = parse(&bytes).with_context(|| source.display().to_string())?;
    let out = f(&pixels, w);
    ensure!(out.len() == w * h, "the sharpened picture has another size");
    // the order of the rows is always told: files without it are from version 0.1 (see `read_sharpened`)
    let order = format!("ROWORDER= '{}'", if bottom_up { "BOTTOM-UP" } else { "TOP-DOWN" });
    let kind = ["BITPIX  =                   16", "BZERO   =                32768", "BSCALE  =                    1", &order];
    let data = |o: &mut Vec<u8>| {
        out.iter().for_each(|p| o.extend_from_slice(&(((p.clamp(0.0, 1.0) * 65535.0).round() as u16) ^ 0x8000).to_be_bytes()));
    };
    write_as(target, &cards, w, h, &kind, &data, &["sharpened".into()])
}

/// A sharpened picture with its rows from the top and values from 0 to 1. Those of version 0.1 were written by ImPPG, which begins with the
/// bottom row and does not say so.
pub fn read_sharpened(p: &Path) -> Result<(usize, usize, Vec<f32>)> {
    let (w, h, mut v, cards) = sunlapse_stacks::fits::read_with_cards(p).map_err(anyhow::Error::msg)?;
    v.iter_mut().for_each(|v| *v /= 65535.0);
    if !cards.iter().any(|c| c.0 == "ROWORDER") {
        v = v.chunks_exact(w).rev().flatten().copied().collect();
    }
    Ok((w, h, v))
}

/// The pixels of a stack as `write_prepared` would write them, with the rows from the top.
pub fn read_prepared(source: &Path, rotate: bool, gain: f64) -> Result<(usize, usize, Vec<f32>)> {
    let (w, h, mut v) = picture::read(source)?;
    if rotate {
        rotate180(&mut v);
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
        rotate180(&mut b);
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
    fn a_window_is_counted_from_the_top_of_the_picture() {
        let d = tmp("win");
        let (src, one, two) = (sample(&d), d.join("1.fits"), d.join("2.fits"));
        write_prepared(&src, &one, false, 0.0005).unwrap();
        write_window(&one, &two, 1.0, 0.0, 2, 2).unwrap();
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
        write_sharpened(&one, &two, |v, w| v.iter().map(|x| x * (w as f32) / 5.0).collect()).unwrap();
        let (_, _, a) = sunlapse_stacks::fits::read(&one).unwrap();
        let (w, h, b) = read_sharpened(&two).unwrap();
        assert_eq!((w, h), (4, 3));
        assert!(a.iter().zip(&b).all(|(a, b)| (a * 0.8 - b).abs() < 1e-5), "{a:?} {b:?}");
        let cards = sunlapse_stacks::fits::read_cards(&two).unwrap();
        for (k, v) in [("GAIN", "71"), ("BITPIX", "16"), ("BZERO", "32768"), ("ROWORDER", "BOTTOM-UP")] {
            assert_eq!(cards.iter().filter(|c| c.0 == k).map(|c| c.1.as_str()).collect::<Vec<_>>(), [v], "{k}");
        }
        let (_, _, p) = read_prepared(&src, false, 0.0005).unwrap();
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
                assert_eq!((w, h, a), read_prepared(source, rotate, 1e-5).unwrap());
                let cards = sunlapse_stacks::fits::read_cards(&to).unwrap();
                assert!(cards.iter().any(|c| c.0 == "NAXIS" && c.1 == "2") && cards.iter().all(|c| c.0 != "NAXIS3"));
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
}
