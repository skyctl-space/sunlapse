//! FITS files of stacks, as SkyCtl writes them: unsigned 16-bit (BZERO = 32768) or 32-bit float, rows bottom-up like the recorder's FITS.

use std::io::Write;
use std::path::Path;

pub(crate) fn card(key: &str, value: &str, comment: &str) -> String {
    let mut s = format!("{key:<8}= {value:>20}");
    if !comment.is_empty() {
        s.push_str(&format!(" / {comment}"));
    }
    s.truncate(80);
    format!("{s:<80}")
}

fn text(v: &str) -> String {
    format!("'{}'", v.replace('\'', "''"))
}

/// Header entries beyond the structural ones: (key, already formatted value, comment).
pub type Extra = (String, String, String);

pub fn write(path: &Path, w: usize, h: usize, data: &[f32], float: bool, extra: &[Extra]) -> std::io::Result<()> {
    write_planes(path, w, h, &[data], float, extra)
}

/// One plane (NAXIS = 2), or the planes of a colour image (NAXIS = 3, NAXIS3 = the number of planes: red, green, blue), each stored
/// bottom-up.
pub fn write_planes(path: &Path, w: usize, h: usize, planes: &[&[f32]], float: bool, extra: &[Extra]) -> std::io::Result<()> {
    let mut cards = vec![
        card("SIMPLE", "T", "conforms to FITS"),
        card("BITPIX", if float { "-32" } else { "16" }, ""),
        card("NAXIS", if planes.len() > 1 { "3" } else { "2" }, ""),
        card("NAXIS1", &w.to_string(), ""),
        card("NAXIS2", &h.to_string(), ""),
    ];
    if planes.len() > 1 {
        cards.push(card("NAXIS3", &planes.len().to_string(), "planes: red, green, blue"));
    }
    if !float {
        cards.push(card("BZERO", "32768", "unsigned 16-bit offset"));
        cards.push(card("BSCALE", "1", ""));
    }
    cards.push(card("ROWORDER", &text("BOTTOM-UP"), "first row is the bottom of the image"));
    cards.push(card("SWCREATE", &text("skyctl-stack"), ""));
    for (k, v, c) in extra {
        cards.push(card(k, v, c));
    }
    cards.push(format!("{:<80}", "END"));
    let mut head: Vec<u8> = cards.concat().into_bytes();
    while head.len() % 2880 != 0 {
        head.push(b' ');
    }
    let mut body = Vec::with_capacity(planes.len() * w * h * if float { 4 } else { 2 });
    for data in planes {
        for y in (0..h).rev() {
            for &v in &data[y * w..(y + 1) * w] {
                if float {
                    body.extend_from_slice(&v.to_be_bytes());
                } else {
                    let u = v.round().clamp(0.0, 65535.0) as u16;
                    body.extend_from_slice(&(u ^ 0x8000).to_be_bytes());
                }
            }
        }
    }
    while body.len() % 2880 != 0 {
        body.push(0);
    }
    let mut f = std::io::BufWriter::new(std::fs::File::create(path)?);
    f.write_all(&head)?;
    f.write_all(&body)?;
    f.flush()
}

pub fn quoted(v: &str) -> String {
    text(v)
}

/// Reads a FITS still written by `write` (and similar): 16-bit (with BZERO) or 32-bit float, two axes. Rows come back top-down
/// (the file has them bottom-up when ROWORDER says so, as ours do).
pub fn read(path: &Path) -> Result<(usize, usize, Vec<f32>), String> {
    read_with_cards(path).map(|(w, h, v, _)| (w, h, v))
}

/// The value of one header card: a quoted string up to its closing quote ('' is a quote inside), otherwise up to the comment.
fn card_value(rest: &str) -> String {
    let t = rest.trim_start();
    if let Some(q) = t.strip_prefix('\'') {
        let (mut out, mut chars) = (String::new(), q.chars().peekable());
        while let Some(c) = chars.next() {
            if c == '\'' {
                if chars.peek() == Some(&'\'') {
                    out.push('\'');
                    chars.next();
                    continue;
                }
                break;
            }
            out.push(c);
        }
        return out.trim_end().to_string();
    }
    t.split('/').next().unwrap_or("").trim().to_string()
}

/// Only the header cards of a FITS file (the pixels are not read).
pub fn read_cards(path: &Path) -> Result<Vec<(String, String)>, String> {
    use std::io::Read;
    let mut f = std::fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut head = Vec::new();
    loop {
        let mut block = [0u8; 2880];
        f.read_exact(&mut block).map_err(|_| "not a FITS file".to_string())?;
        head.extend_from_slice(&block);
        if block.chunks(80).any(|c| c.starts_with(b"END     ")) || head.len() > 2880 * 64 {
            break;
        }
    }
    Ok(cards_of(&head))
}

fn cards_of(head: &[u8]) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for c in head.chunks(80) {
        if c.starts_with(b"END     ") {
            break;
        }
        let line = String::from_utf8_lossy(c).to_string();
        if line.len() > 10 && line.get(8..10) == Some("= ") {
            out.push((line[..8].trim().to_string(), card_value(&line[10..])));
        }
    }
    out
}

/// Like `read`, and the header cards as (key, value) pairs: strings unquoted, comments dropped.
pub fn read_with_cards(path: &Path) -> Result<(usize, usize, Vec<f32>, Vec<(String, String)>), String> {
    let (w, h, mut planes, cards) = read_planes(path)?;
    // a colour stack read as one picture is its luminance (the measures, the grade and the previews of a mono file all work on it)
    let v = if planes.len() == 3 { luminance(&planes[0], &planes[1], &planes[2]) } else { planes.swap_remove(0) };
    Ok((w, h, v, cards))
}

/// Every plane of a FITS still written by `write_planes` (one, or three for a colour stack: red, green, blue), rows top-down.
pub fn read_planes(path: &Path) -> Result<(usize, usize, Vec<Vec<f32>>, Vec<(String, String)>), String> {
    let b = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let end = b.windows(80).step_by(80).position(|c| c.starts_with(b"END     ")).ok_or("not a FITS file")?;
    let head = String::from_utf8_lossy(&b[..(end + 1) * 80]).to_string();
    let cards = cards_of(head.as_bytes());
    let key = |k: &str| -> Option<String> {
        head.as_bytes().chunks(80).find_map(|c| {
            let line = std::str::from_utf8(c).ok()?;
            (line.starts_with(&format!("{k:<8}="))).then(|| line[10..].split('/').next().unwrap_or("").trim().trim_matches('\'').trim().to_string())
        })
    };
    let num = |k: &str| key(k).and_then(|v| v.parse::<f64>().ok());
    let (bitpix, w, h) =
        (num("BITPIX").ok_or("no BITPIX")? as i64, num("NAXIS1").ok_or("no NAXIS1")? as usize, num("NAXIS2").ok_or("no NAXIS2")? as usize);
    let np = if num("NAXIS").unwrap_or(2.0) as usize >= 3 { num("NAXIS3").unwrap_or(1.0) as usize } else { 1 };
    if np != 1 && np != 3 {
        return Err(format!("{np} planes: only mono and three-plane colour stacks are read"));
    }
    let bzero = num("BZERO").unwrap_or(0.0) as f32;
    let data = &b[(end * 80 / 2880 + 1) * 2880..];
    let flip = key("ROWORDER").map_or(false, |v| v.eq_ignore_ascii_case("BOTTOM-UP"));
    let n = w * h * np;
    let mut v: Vec<f32> = match bitpix {
        16 if data.len() >= n * 2 => data[..n * 2].chunks_exact(2).map(|c| i16::from_be_bytes([c[0], c[1]]) as f32 + bzero).collect(),
        -32 if data.len() >= n * 4 => data[..n * 4].chunks_exact(4).map(|c| f32::from_be_bytes([c[0], c[1], c[2], c[3]])).collect(),
        _ => return Err(format!("unsupported FITS data (BITPIX {bitpix}) or a truncated file")),
    };
    let mut planes: Vec<Vec<f32>> = Vec::with_capacity(np);
    for _ in 0..np {
        let rest = v.split_off(w * h);
        let plane = std::mem::replace(&mut v, rest);
        planes.push(if flip { plane.chunks(w).rev().flatten().copied().collect() } else { plane });
    }
    Ok((w, h, planes, cards))
}

/// The luminance of a colour stack: (R + 2 G + B) / 4, which is the mean of a mosaic's 2x2 block.
fn luminance(r: &[f32], g: &[f32], b: &[f32]) -> Vec<f32> {
    r.iter().zip(g).zip(b).map(|((r, g), b)| (r + 2.0 * g + b) * 0.25).collect()
}
