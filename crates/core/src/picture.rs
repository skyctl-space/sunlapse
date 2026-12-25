//! Reading a picture whatever program made it: FITS, TIFF or PNG, in grey or in color (ADR 0018, 0020).
//! A color picture has its red, green and blue planes one after the other.

use crate::fits;
use crate::part::Cut;
use anyhow::{bail, ensure, Context, Result};
use std::path::Path;

/// The files that are read, by the ends of their names. Of the same picture in two of them, the first one is taken.
const ENDS: [&str; 6] = ["fits", "fit", "fts", "tif", "tiff", "png"];
const FITS: usize = 3;
/// Three planes count as one when no more than this part of the pixels differs by more than this part of the brightest one.
const FEW: usize = 1000;
const SAME: f32 = 0.01;

/// Where a file is in the order of preference, or `None` when it is not read.
pub fn rank(p: &Path) -> Option<usize> {
    let end = p.extension()?.to_string_lossy().to_lowercase();
    ENDS.iter().position(|e| *e == end)
}

pub fn is_fits(p: &Path) -> bool {
    rank(p).is_some_and(|r| r < FITS)
}

/// The width, the height, and the pixels with the rows from the top, with the values that the file has. Color becomes grey.
pub fn read(p: &Path) -> Result<(usize, usize, Vec<f32>)> {
    let (w, h, d) = read_all(p)?;
    Ok((w, h, grey(w * h, d)))
}

/// The mean of the three planes, or the only one.
pub fn grey(n: usize, d: Vec<f32>) -> Vec<f32> {
    if d.len() == 3 * n {
        return sunlapse_develop::grey(&d, n);
    }
    d
}

/// The width, the height, and the values of a picture.
pub type Pixels = (usize, usize, Vec<f32>);

/// The same with the color: `width x height` values, or three times as many.
pub fn read_all(p: &Path) -> Result<(usize, usize, Vec<f32>)> {
    read_part(p, &|_, _, _| None).map(|r| r.0)
}

/// The same of a part of the picture, and which one that is.
pub fn read_part(p: &Path, choose: fits::Choose) -> Result<(Pixels, Option<Cut>)> {
    let whole = |r: Result<Pixels>| {
        let (w, h, d) = r?;
        Ok(match d.get(..w * h).and_then(|first| choose(w, h, first)) {
            Some(c) => ((c.w, c.h, c.take((w, h), &d)), Some(c)),
            None => ((w, h, d), None),
        })
    };
    let r = match rank(p) {
        Some(r) if r < FITS => fits::read_part(p, choose),
        Some(r) if ENDS[r] == "png" => whole(png(p)),
        Some(_) => whole(tiff(p)),
        None => bail!("not a FITS, TIFF or PNG file"),
    };
    let ((w, h, mut d), cut) = r?;
    ensure!(w > 0 && h > 0 && (d.len() == w * h || d.len() == 3 * w * h), "the file has another number of pixels than it says");
    d.iter_mut().filter(|v| !v.is_finite()).for_each(|v| *v = 0.0);
    Ok(((w, h, d), cut))
}

/// Writes a PNG with 8 bits: colors, or with transparency as well when there are four values for each pixel.
pub fn write_png(to: &Path, w: u32, h: u32, d: &[u8]) -> Result<()> {
    use image::codecs::png::{CompressionType, FilterType, PngEncoder};
    use image::ImageEncoder;
    let failed = || format!("cannot write {}", to.display());
    let mut f = std::io::BufWriter::new(std::fs::File::create(to).with_context(failed)?);
    let e = PngEncoder::new_with_quality(&mut f, CompressionType::Fast, FilterType::Adaptive);
    let kind = if d.len() == 4 * w as usize * h as usize { image::ExtendedColorType::Rgba8 } else { image::ExtendedColorType::Rgb8 };
    e.write_image(d, w, h, kind).with_context(failed)?;
    std::io::Write::flush(&mut f).with_context(failed)
}

/// Writes a picture with 16 bits as a TIFF, for another program to go on with: grey, or with three values for each pixel. `about` is what the
/// file tells about itself, if there is something to tell.
pub fn write_tiff(to: &Path, w: usize, h: usize, d: &[u16], about: &str) -> Result<()> {
    use tiff::encoder::{colortype, TiffEncoder};
    use tiff::tags::Tag;
    let failed = || format!("cannot write {}", to.display());
    let part = to.with_extension("part");
    let mut e = TiffEncoder::new(std::io::BufWriter::new(std::fs::File::create(&part).with_context(failed)?)).with_context(failed)?;
    macro_rules! write {
        ($kind:ty) => {{
            let mut i = e.new_image::<$kind>(w as u32, h as u32).with_context(failed)?;
            i.encoder().write_tag(Tag::Software, "SunLapse").with_context(failed)?;
            if !about.is_empty() {
                // the kind of text that the format has knows no other signs
                let about: String = about.chars().map(|c| if c.is_ascii() { c } else { '?' }).collect();
                i.encoder().write_tag(Tag::ImageDescription, about.as_str()).with_context(failed)?;
            }
            i.write_data(d).with_context(failed)?;
        }};
    }
    if d.len() == w * h {
        write!(colortype::Gray16)
    } else {
        write!(colortype::RGB16)
    }
    drop(e);
    std::fs::rename(&part, to).with_context(failed)
}

/// The header of a FITS file. The other kinds have none that tells about the recording: the date in a TIFF file is that of the stacking.
pub fn cards(p: &Path) -> Vec<(String, String)> {
    if is_fits(p) {
        sunlapse_stacks::fits::read_cards(p).unwrap_or_default()
    } else {
        vec![]
    }
}

/// Many programs write a monochrome picture with three equal planes: then it has only one here. `at` gives a value by its plane and pixel.
pub(crate) fn planes(n: usize, at: impl Fn(usize, usize) -> f32) -> Vec<f32> {
    let mut first: Vec<f32> = (0..n).map(|i| at(0, i)).collect();
    let near = SAME * first.iter().copied().filter(|v| v.is_finite()).fold(0.0, f32::max);
    let other = (0..n).filter(|i| [1, 2].iter().any(|p| (at(*p, *i) - first[*i]).abs() > near)).count();
    if other > n / FEW {
        first.extend((1..3).flat_map(|p| (0..n).map(move |i| (p, i))).map(|(p, i)| at(p, i)));
    }
    first
}

/// Pixels that have their values one after the other, of which the last may be how transparent they are.
fn mixed(n: usize, samples: usize, d: &[f32]) -> Result<Vec<f32>> {
    ensure!(d.len() == n * samples, "the file is truncated");
    match samples {
        1 => Ok(d.to_vec()),
        2 => Ok(d.iter().step_by(2).copied().collect()),
        _ => Ok(planes(n, |p, i| d[i * samples + p])),
    }
}

fn png(p: &Path) -> Result<(usize, usize, Vec<f32>)> {
    let i = image::ImageReader::open(p)?.with_guessed_format()?.decode()?;
    let (w, h) = (i.width() as usize, i.height() as usize);
    let samples = i.color().channel_count() as usize;
    let d: Vec<f32> = match i {
        image::DynamicImage::ImageLuma8(b) => floats(b.into_raw()),
        image::DynamicImage::ImageLumaA8(b) => floats(b.into_raw()),
        image::DynamicImage::ImageRgb8(b) => floats(b.into_raw()),
        image::DynamicImage::ImageRgba8(b) => floats(b.into_raw()),
        image::DynamicImage::ImageLuma16(b) => floats(b.into_raw()),
        image::DynamicImage::ImageLumaA16(b) => floats(b.into_raw()),
        image::DynamicImage::ImageRgb16(b) => floats(b.into_raw()),
        image::DynamicImage::ImageRgba16(b) => floats(b.into_raw()),
        _ => bail!("this kind of PNG is not supported"),
    };
    Ok((w, h, mixed(w * h, samples, &d)?))
}

fn floats<T: Into<f32>>(v: Vec<T>) -> Vec<f32> {
    v.into_iter().map(Into::into).collect()
}

fn tiff(p: &Path) -> Result<(usize, usize, Vec<f32>)> {
    use tiff::decoder::{Decoder, DecodingResult as D, Limits};
    use tiff::ColorType as C;
    let file = std::io::BufReader::new(std::fs::File::open(p)?);
    let mut t = Decoder::new(file).context("not a TIFF file that can be read")?.with_limits(Limits::unlimited());
    let (w, h) = t.dimensions()?;
    let (w, h) = (w as usize, h as usize);
    let samples = match t.colortype()? {
        C::Gray(_) => 1,
        C::GrayA(_) => 2,
        C::RGB(_) => 3,
        C::RGBA(_) => 4,
        other => bail!("this kind of TIFF is not supported ({other:?})"),
    };
    let d = match t.read_image()? {
        D::U8(v) => floats(v),
        D::U16(v) => floats(v),
        D::F32(v) => v,
        D::U32(v) => v.into_iter().map(|x| x as f32).collect(),
        D::F64(v) => v.into_iter().map(|x| x as f32).collect(),
        _ => bail!("this kind of TIFF is not supported"),
    };
    // with its planes one after the other only the first is given
    ensure!(samples == 1 || d.len() != w * h, "a TIFF with separate planes; save it with the colors of a pixel together");
    Ok((w, h, mixed(w * h, samples, &d)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tiff::encoder::{colortype as k, TiffEncoder};

    const W: usize = 7;
    const H: usize = 5;

    fn value(i: usize) -> u16 {
        1000 + 37 * i as u16
    }

    fn fits(name: &Path, bitpix: i32, planes: usize, order: &str, value: impl Fn(usize, usize) -> f64) {
        let mut b = String::new();
        let mut card = |t: String| b += &format!("{t:80}");
        card("SIMPLE  =                    T".into());
        card(format!("BITPIX  = {bitpix:>20}"));
        card(format!("NAXIS   = {:>20}", if planes > 1 { 3 } else { 2 }));
        card(format!("NAXIS1  = {W:>20}"));
        card(format!("NAXIS2  = {H:>20}"));
        if planes > 1 {
            card(format!("NAXIS3  = {planes:>20}"));
        }
        if bitpix == 8 {
            card("BSCALE  =                 10.0".into());
            card("BZERO   =                500.0".into());
        }
        card(order.into());
        card("END".into());
        let mut b = format!("{b:2880}").into_bytes();
        for p in 0..planes {
            for i in 0..W * H {
                let v = value(p, i);
                match bitpix {
                    8 => b.push(((v - 500.0) / 10.0).round() as u8),
                    32 => b.extend((v as i32).to_be_bytes()),
                    -64 => b.extend(v.to_be_bytes()),
                    _ => b.extend((v as f32).to_be_bytes()),
                }
            }
        }
        b.resize(b.len().div_ceil(2880) * 2880, 0);
        std::fs::write(name, b).unwrap();
    }

    #[test]
    fn the_same_picture_is_read_from_every_kind_of_file() {
        let d = std::env::temp_dir().join(format!("sunlapse-picture-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let grey: Vec<u16> = (0..W * H).map(value).collect();
        let three: Vec<u16> = grey.iter().flat_map(|v| [*v; 3]).collect();
        let (w, h) = (W as u32, H as u32);
        let tif = |n: &str| TiffEncoder::new(std::fs::File::create(d.join(n)).unwrap()).unwrap();
        tif("grey.TIF").write_image::<k::Gray16>(w, h, &grey).unwrap();
        tif("three.tiff").write_image::<k::RGB16>(w, h, &three).unwrap();
        tif("float.tif").write_image::<k::Gray32Float>(w, h, &floats(grey.clone())).unwrap();
        image::ImageBuffer::<image::Luma<u16>, _>::from_raw(w, h, grey.clone()).unwrap().save(d.join("grey.png")).unwrap();
        image::ImageBuffer::<image::Rgb<u16>, _>::from_raw(w, h, three.clone()).unwrap().save(d.join("three.png")).unwrap();
        let plain = |_: usize, i: usize| value(i) as f64;
        fits(&d.join("float.fit"), -32, 1, "", plain);
        fits(&d.join("double.fits"), -64, 1, "", plain);
        fits(&d.join("whole.fits"), 32, 1, "", plain);
        fits(&d.join("planes.fits"), -32, 3, "", plain);
        fits(&d.join("up.fits"), -32, 1, "ROWORDER= 'BOTTOM-UP'", |_, i| value((H - 1 - i / W) * W + i % W) as f64);
        for f in std::fs::read_dir(&d).unwrap().flatten() {
            let (w, h, v) = read(&f.path()).unwrap_or_else(|e| panic!("{:?}: {e:#}", f.file_name()));
            assert_eq!((w, h, v), (W, H, floats(grey.clone())), "{:?}", f.file_name());
        }
        fits(&d.join("byte.fits"), 8, 1, "", |_, i| 500.0 + 10.0 * i as f64);
        assert_eq!(read(&d.join("byte.fits")).unwrap().2[3], 530.0);
        // color stays, plane by plane, and is grey for what does not need it
        let color: Vec<u16> = grey.iter().flat_map(|v| [*v, v / 2, v / 3]).collect();
        tif("color.tif").write_image::<k::RGB16>(w, h, &color).unwrap();
        fits(&d.join("color.fits"), -32, 3, "", |p, i| value(i) as f64 / (p + 1) as f64);
        for n in ["color.tif", "color.fits"] {
            let (w, h, v) = read_all(&d.join(n)).unwrap();
            assert_eq!((w, h, v.len()), (W, H, 3 * W * H));
            for i in 0..W * H {
                let own = [1.0, 2.0, 3.0].map(|p| value(i) as f32 / p);
                assert!((0..3).all(|p| (v[p * W * H + i] - own[p]).abs() < 1.0), "{n}");
                assert!((read(&d.join(n)).unwrap().2[i] - own.iter().sum::<f32>() / 3.0).abs() < 1.0);
            }
        }
        std::fs::write(d.join("text.tif"), "nothing").unwrap();
        let e = format!("{:#}", read(&d.join("text.tif")).unwrap_err());
        assert!(e.contains("TIFF"), "{e}");
        std::fs::remove_dir_all(d).unwrap();
    }
}
