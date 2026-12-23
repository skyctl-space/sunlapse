//! How useful is a finished stack? Measurements of one stack (absolute numbers, stored once) and a grade of a stack against the
//! OTHER stacks of its folder (derived whenever the folder is listed). See ADR 0036.
//!
//! Ranking inside a burst is fine (the stacker keeps the sharp frames); what slips through is a burst that was dark as a whole
//! (cloud, a palm tree's shadow over the whole picture): its best 10 % is dark, soft or nearly black, and the file looks like any other.
//! A stack cannot be judged by itself (it depends on the Sun's height, the exposure, the filter), so the grade compares it with its
//! neighbours made with the same exposure and gain.

use serde::{Deserialize, Serialize};

/// Pixels above this fraction of the 95th percentile (of a strided sample) are the disc.
pub const DISC_FRACTION: f32 = 0.5;
/// The measures keep this far from the disc's edge (pixels), so the limb does not count as sharpness.
const EDGE: usize = 8;
/// The sharpness method: 1 was the Laplacian of the raw pixels (noise and fixed pattern dominated it), 2 blurs first. A stack measured
/// with another version is not compared (it reads as not measured, and Measure redoes it).
pub const SHARP_VERSION: u32 = 2;
/// Side of the flat block at the disc's centre where the noise is measured.
const BLOCK: usize = 64;
/// The multi-point grid of a default stack, in full-resolution pixels: the first alignment point is at `TILE_FIRST`, the next ones every
/// `TILE_PITCH` (24 px half-width of a box, 2x binning: boxes 96 px wide overlapping by 24). Inside `TILE_R` of a point's centre a pixel
/// comes from that point's frames alone.
const TILE_FIRST: usize = 48;
const TILE_PITCH: usize = 72;
const TILE_R: usize = 24;

/// What one stack measured. All relative to the stack's own brightness except `level`, so two stacks compare.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct Measure {
    /// Median of the disc's pixels (the stack's own units).
    pub level: f64,
    /// Laplacian variance over the disc divided by level squared: comparable from stack to stack.
    pub sharp: f64,
    /// Standard deviation of a small high-pass in a flat block at the disc's centre, divided by level. Huge for a near-black stack.
    pub noise: f64,
    /// Brightness difference of the disc's halves (left-right or top-bottom, the larger) over level: a partial shadow.
    pub gradient: f64,
    /// A black disc was drawn over the Sun (coronagraph lanes): the numbers describe the corona, and such a stack is not graded.
    #[serde(default)]
    pub masked: bool,
    /// The kept frames' median brightness over the burst's 90th-percentile frame brightness (1 = the best light of the burst), when the
    /// stacker made the stack.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kept_brightness_rel: Option<f64>,
    /// Multi-point stacks: how uneven the light of the tiles still is, the spread (95th minus 5th percentile) over the alignment points of
    /// their frames' light relative to the kept frames' light there (the stacker knows; `Report::quilt`). Absent from older stacks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quilt: Option<f64>,
    /// The same spread without the level matching: how patchy the stack would have been (`Report::quilt_raw`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quilt_raw: Option<f64>,
    /// Estimated from the finished picture alone: the robust spread of the tiles' own level around their neighbours' on the multi-point
    /// grid (`tile_step`). For stacks that carry no `quilt`, and a check on those that do.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quilt_img: Option<f64>,
    /// Multi-point stacks: the step in light across the outline of the gridded area, the finished picture against the global stack it fades into
    /// (the stacker knows; `Report::border`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border: Option<f64>,
    /// Multi-point stacks: the amplitude of a pattern at the grid's pitch in the finished picture against the global stack (`Report::grid`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grid: Option<f64>,
    /// Estimated from the finished picture alone: the step in light across the outline of the default multi-point grid (`quilt::border_step_from_picture`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border_img: Option<f64>,
}

fn median(v: &mut [f32]) -> f32 {
    if v.is_empty() {
        return 0.0;
    }
    let k = v.len() / 2;
    *v.select_nth_unstable_by(k, |a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal)).1
}

/// The picture blurred by a 5x5 box applied twice (about sigma 2 px; the edge pixels keep their value). Separable, so it costs a few
/// passes over the picture.
fn blur_box2x2(w: usize, h: usize, data: &[f32]) -> Vec<f32> {
    fn pass(w: usize, h: usize, src: &[f32], horizontal: bool) -> Vec<f32> {
        let mut out = src.to_vec();
        let r = 2usize;
        let (len, lines, step, line_step) = if horizontal { (w, h, 1, w) } else { (h, w, w, 1) };
        for l in 0..lines {
            let base = l * line_step;
            for k in r..len - r {
                let mut acc = 0.0f32;
                for d in 0..2 * r + 1 {
                    acc += src[base + (k + d - r) * step];
                }
                out[base + k * step] = acc / (2 * r + 1) as f32;
            }
        }
        out
    }
    let a = pass(w, h, data, true);
    let b = pass(w, h, &a, false);
    let c = pass(w, h, &b, true);
    pass(w, h, &c, false)
}

/// Measures a stack given as rows top-down. `None` only when the size does not fit the data; a stack with no light or no disc at all is
/// measured as black (level 0, noise 1000), so it grades `dark`.
pub fn measure(w: usize, h: usize, data: &[f32], kept_brightness_rel: Option<f64>, masked: bool) -> Option<Measure> {
    if data.len() != w * h || w < 4 * EDGE || h < 4 * EDGE {
        return None;
    }
    let black = Some(Measure {
        level: 0.0,
        sharp: 0.0,
        noise: 1000.0,
        gradient: 0.0,
        masked,
        kept_brightness_rel,
        quilt: None,
        quilt_raw: None,
        quilt_img: None,
        border: None,
        grid: None,
        border_img: None,
    });
    let mut sample: Vec<f32> = data.iter().step_by(7).copied().filter(|v| v.is_finite()).collect();
    if sample.is_empty() {
        return black;
    }
    sample.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let p95 = sample[((sample.len() - 1) as f64 * 0.95) as usize];
    if !(p95 > 0.0) {
        return black;
    }
    let thr = DISC_FRACTION * p95;
    let on = |x: usize, y: usize| data[y * w + x] > thr;
    // level, centroid and the halves, from every second pixel of every second row
    let (mut vals, mut sx, mut sy) = (Vec::<f32>::new(), 0.0f64, 0.0f64);
    for y in (0..h).step_by(2) {
        for x in (0..w).step_by(2) {
            if on(x, y) {
                vals.push(data[y * w + x]);
                sx += x as f64;
                sy += y as f64;
            }
        }
    }
    if vals.len() < 200 {
        return black;
    }
    let (cx, cy) = ((sx / vals.len() as f64) as usize, (sy / vals.len() as f64) as usize);
    let level = median(&mut vals) as f64;
    if !(level > 0.0) {
        return black;
    }
    let (mut l, mut r, mut t, mut b) = ((0.0f64, 0usize), (0.0f64, 0usize), (0.0f64, 0usize), (0.0f64, 0usize));
    for y in (0..h).step_by(2) {
        for x in (0..w).step_by(2) {
            if on(x, y) {
                let v = data[y * w + x] as f64;
                let (a, c) = (if x < cx { &mut l } else { &mut r }, if y < cy { &mut t } else { &mut b });
                a.0 += v;
                a.1 += 1;
                c.0 += v;
                c.1 += 1;
            }
        }
    }
    let mean = |p: (f64, usize)| if p.1 > 0 { p.0 / p.1 as f64 } else { level };
    let gradient = ((mean(l) - mean(r)).abs().max((mean(t) - mean(b)).abs())) / level;

    // sharpness: the 5-point Laplacian of the picture blurred to about sigma 2 px, where the disc reaches EDGE pixels in every direction.
    // On the raw pixels the Laplacian is dominated by pixel-scale content (noise, a flat's or a dark's fixed pattern): stacks of one day that
    // look alike differed twentyfold (2026-12-10, version 1 of the measure). A blur keeps the detail the eye judges (granulation, filaments).
    let blur = blur_box2x2(w, h, data);
    let (mut s, mut s2, mut n) = (0.0f64, 0.0f64, 0usize);
    for y in EDGE..h - EDGE {
        for x in EDGE..w - EDGE {
            if on(x, y) && on(x - EDGE, y) && on(x + EDGE, y) && on(x, y - EDGE) && on(x, y + EDGE) {
                let i = y * w + x;
                let lap = (4.0 * blur[i] - blur[i - 1] - blur[i + 1] - blur[i - w] - blur[i + w]) as f64;
                s += lap;
                s2 += lap * lap;
                n += 1;
            }
        }
    }
    let sharp = if n >= 200 { ((s2 / n as f64) - (s / n as f64).powi(2)).max(0.0) / (level * level) } else { 0.0 };

    // noise: the residual of every pixel from the mean of its 3x3 neighbourhood, in a block at the centre
    let (x0, y0) = (cx.saturating_sub(BLOCK / 2).clamp(1, w - BLOCK - 1), cy.saturating_sub(BLOCK / 2).clamp(1, h - BLOCK - 1));
    let (mut s, mut s2, mut n) = (0.0f64, 0.0f64, 0usize);
    for y in y0..y0 + BLOCK {
        for x in x0..x0 + BLOCK {
            let mut all = true;
            let mut m = 0.0f64;
            for dy in 0..3 {
                for dx in 0..3 {
                    let (xx, yy) = (x + dx - 1, y + dy - 1);
                    all &= on(xx, yy);
                    m += data[yy * w + xx] as f64;
                }
            }
            if all {
                let d = data[y * w + x] as f64 - m / 9.0;
                s += d;
                s2 += d * d;
                n += 1;
            }
        }
    }
    let noise = if n >= 100 { ((s2 / n as f64) - (s / n as f64).powi(2)).max(0.0).sqrt() / level } else { 1.0 };
    let quilt_img = if masked { None } else { tile_step(w, h, data, thr * 1.1) };
    let border_img = if masked { None } else { crate::quilt::border_step_from_picture(w, h, data) };
    Some(Measure {
        level,
        sharp,
        noise,
        gradient,
        masked,
        kept_brightness_rel,
        quilt: None,
        quilt_raw: None,
        quilt_img,
        border: None,
        grid: None,
        border_img,
    })
}

/// How patchy the picture is, from the picture alone: the level of each tile of the multi-point grid (the median of the 48 px square at its
/// centre, which only that point's frames made) against the median of its neighbouring tiles' levels, as a ratio minus one; the robust
/// spread (1.4826 times the median absolute deviation) of that over the tiles on the disc (above `floor`). A smooth picture gives about 1 %
/// (granulation and filaments are what is left); a patchwork of tiles that carry different light gives 2 to 3 % and more. `None` with fewer
/// than 30 tiles on the disc. Measured on the 539 stacks of 2026-12-09 (see ADR 0036): median 1.1 %, 99th percentile 2.0 %.
pub fn tile_step(w: usize, h: usize, data: &[f32], floor: f32) -> Option<f64> {
    let nx = if w >= 2 * TILE_FIRST { (w - TILE_FIRST - TILE_R) / TILE_PITCH + 1 } else { 0 };
    let ny = if h >= 2 * TILE_FIRST { (h - TILE_FIRST - TILE_R) / TILE_PITCH + 1 } else { 0 };
    if nx < 3 || ny < 3 {
        return None;
    }
    let mut t = vec![f32::NAN; nx * ny];
    let mut block = Vec::with_capacity(4 * TILE_R * TILE_R);
    for j in 0..ny {
        for i in 0..nx {
            let (cx, cy) = (TILE_FIRST + i * TILE_PITCH, TILE_FIRST + j * TILE_PITCH);
            if cx + TILE_R > w || cy + TILE_R > h {
                continue;
            }
            block.clear();
            for y in cy - TILE_R..cy + TILE_R {
                block.extend_from_slice(&data[y * w + cx - TILE_R..y * w + cx + TILE_R]);
            }
            let m = median(&mut block);
            if m.is_finite() && m > floor {
                t[j * nx + i] = m;
            }
        }
    }
    let mut res = Vec::<f32>::new();
    for j in 0..ny {
        for i in 0..nx {
            let c = t[j * nx + i];
            if c.is_nan() {
                continue;
            }
            let mut nb = Vec::<f32>::with_capacity(8);
            for jj in j.saturating_sub(1)..(j + 2).min(ny) {
                for ii in i.saturating_sub(1)..(i + 2).min(nx) {
                    let v = t[jj * nx + ii];
                    if (ii, jj) != (i, j) && !v.is_nan() {
                        nb.push(v);
                    }
                }
            }
            if nb.len() >= 5 {
                res.push(c / median(&mut nb) - 1.0);
            }
        }
    }
    if res.len() < 30 {
        return None;
    }
    let m = median(&mut res.clone());
    let mut dev: Vec<f32> = res.iter().map(|v| (v - m).abs()).collect();
    Some(1.4826 * median(&mut dev) as f64)
}

/// The FITS cards a measurement is written as: (key, value, comment).
pub fn cards(m: &Measure) -> Vec<(String, String, String)> {
    let mut v = vec![
        ("STKLEVEL".to_string(), format!("{:.6E}", m.level), "median of the disc pixels".to_string()),
        ("STKSHARP".to_string(), format!("{:.6E}", m.sharp), "Laplacian variance of the blurred disc / level^2".to_string()),
        ("STKSHVER".to_string(), SHARP_VERSION.to_string(), "sharpness method (2: after a sigma 2 blur)".to_string()),
        ("STKNOISE".to_string(), format!("{:.6E}", m.noise), "high-pass std at the centre / level".to_string()),
        ("STKGRAD".to_string(), format!("{:.5}", m.gradient), "disc halves' brightness difference / level".to_string()),
    ];
    if let Some(k) = m.kept_brightness_rel {
        v.push(("KEPTBRIT".to_string(), format!("{k:.4}"), "kept frames' brightness / burst's 90th percentile".to_string()));
    }
    if let Some(q) = m.quilt {
        v.push(("STKQUILT".to_string(), format!("{q:.6E}"), "tile-to-tile light spread (p95-p5), multi-point".to_string()));
    }
    if let Some(q) = m.quilt_raw {
        v.push(("STKQRAW".to_string(), format!("{q:.6E}"), "the same without level matching".to_string()));
    }
    if let Some(q) = m.quilt_img {
        v.push(("STKQIMG".to_string(), format!("{q:.6E}"), "tile steps estimated from the picture".to_string()));
    }
    if let Some(q) = m.border {
        v.push(("STKQBORD".to_string(), format!("{q:.6E}"), "light step across the outline of the gridded area".to_string()));
    }
    if let Some(q) = m.grid {
        v.push(("STKQGRID".to_string(), format!("{q:.6E}"), "pattern at the grid pitch vs the global stack".to_string()));
    }
    if let Some(q) = m.border_img {
        v.push(("STKQBIMG".to_string(), format!("{q:.6E}"), "outline step estimated from the picture".to_string()));
    }
    v
}

/// Reads a measurement back from a FITS header's cards (written by `cards`).
pub fn from_cards(cards: &[(String, String)]) -> Option<Measure> {
    let f = |k: &str| cards.iter().find(|c| c.0 == k).and_then(|c| c.1.parse::<f64>().ok());
    if f("STKSHVER")? as u32 != SHARP_VERSION {
        return None;
    }
    Some(Measure {
        level: f("STKLEVEL")?,
        sharp: f("STKSHARP")?,
        noise: f("STKNOISE")?,
        gradient: f("STKGRAD")?,
        masked: cards.iter().any(|c| c.0 == "DISCMASK" && c.1 == "T"),
        kept_brightness_rel: f("KEPTBRIT"),
        quilt: f("STKQUILT"),
        quilt_raw: f("STKQRAW"),
        quilt_img: f("STKQIMG"),
        border: f("STKQBORD"),
        grid: f("STKQGRID"),
        border_img: f("STKQBIMG"),
    })
}

// ---------------------------------------------------------------------------------------------------------------------------------
// The grade: a stack against the other stacks of its folder.

/// Below this share of the folder's median level a stack is `dim`.
pub const DIM_BELOW: f64 = 0.70;
/// Below this share it is `dark`.
pub const DARK_BELOW: f64 = 0.35;
/// A sharpness below this share of the folder's median is `soft`.
pub const SOFT_BELOW: f64 = 0.50;
/// Noise above this multiple of the folder's median is `noisy`; above `DARK_NOISE` it is `dark` (a near-black stack is all noise).
pub const NOISY_ABOVE: f64 = 2.0;
pub const DARK_NOISE: f64 = 6.0;
/// One side of the disc darker than the other by more than this above the folder's median difference: a shadow over part of the picture (`dim`).
pub const GRADIENT_ABOVE: f64 = 0.20;
/// A burst whose kept frames were this much dimmer than its best light was taken in changing light (`dim`).
pub const KEPT_BRIGHTNESS_BELOW: f64 = 0.70;
/// A multi-point stack whose tiles' light spreads (95th minus 5th percentile) by more than this is `patchy`: the stacker measured it, so the
/// number is absolute. After the level matching a normal burst has 0.2 to 1 %; the bench's raw (unmatched) quilt reached 4 %, the owner's
/// worst stack of 2026-12-09 looks like 10 to 15 %.
pub const PATCHY_ABOVE: f64 = 0.03;
/// A stack with no stacker statistic is `patchy` when the picture's tile-step estimate (`tile_step`) is above this, and above
/// `PATCHY_IMG_TIMES` the folder's median of the estimate: of the owner's 539 stacks of 2026-12-09 it flags 12 (the median is 1.1 %).
pub const PATCHY_IMG_ABOVE: f64 = 0.018;
pub const PATCHY_IMG_TIMES: f64 = 1.5;
/// A stack whose gridded area ends with a step in light of more than this against the global stack it fades into (`Report::border`) is `patchy`.
/// The noise of the measure is 0.1 to 0.35 % on bursts of even light, a band the eye catches is 3 % and more.
pub const PATCHY_BORDER_ABOVE: f64 = 0.015;
/// The same for a pattern at the grid's pitch (`Report::grid`): bursts of even light measure 0 to 0.15 %.
pub const PATCHY_GRID_ABOVE: f64 = 0.006;
/// The picture's own estimate of the outline step (`quilt::border_step_from_picture`): above this, and above `PATCHY_BORDER_IMG_TIMES` the
/// folder's median (the limb and its glow give 2.3 to 3.6 %, median 2.9), the stack is `patchy`. Of the owner's 34 labelled stacks it flags
/// 25 and of his 458 others 5, of which the 4 strongest show the band when looked at (ADR 0036).
pub const PATCHY_BORDER_IMG_ABOVE: f64 = 0.04;
pub const PATCHY_BORDER_IMG_TIMES: f64 = 1.4;
/// The fewest measured stacks of one kind (exposure and gain) in a folder that make a reference.
pub const MIN_REFERENCE: usize = 3;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Grade {
    /// 0 (useless) to 100.
    pub quality: u8,
    /// `good`, `dim`, `soft`, `noisy`, `patchy` or `dark`.
    pub grade: &'static str,
    pub reason: String,
    /// Level and sharpness over the folder's median.
    pub level_rel: f64,
    pub sharp_rel: f64,
}

/// A stack to grade: its measurement and the settings it was made with (stacks of different exposure or gain are different kinds).
#[derive(Clone, Copy, Debug)]
pub struct GradeInput {
    pub measure: Option<Measure>,
    pub exposure_us: Option<f64>,
    pub gain: Option<f64>,
}

fn med(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    if v.is_empty() {
        0.0
    } else {
        v[v.len() / 2]
    }
}

fn kind(i: &GradeInput) -> (i64, i64) {
    (i.exposure_us.map_or(-1, |e| e.round() as i64), i.gain.map_or(-1, |g| (g * 10.0).round() as i64))
}

/// Grades every stack of a folder against the others of its kind. `None` for a stack with no measurement, a masked one, and a kind with
/// fewer than `MIN_REFERENCE` measured stacks.
pub fn grade_folder(items: &[GradeInput]) -> Vec<Option<Grade>> {
    items
        .iter()
        .map(|me| {
            let m = me.measure.filter(|m| !m.masked)?;
            let same: Vec<Measure> = items.iter().filter(|o| kind(o) == kind(me)).filter_map(|o| o.measure).filter(|m| !m.masked).collect();
            if same.len() < MIN_REFERENCE {
                return None;
            }
            let ref_level = med(same.iter().map(|m| m.level).collect());
            let ref_sharp = med(same.iter().map(|m| m.sharp).collect());
            let ref_noise = med(same.iter().map(|m| m.noise).collect());
            let ref_grad = med(same.iter().map(|m| m.gradient).collect());
            let ref_img = med(same.iter().filter_map(|m| m.quilt_img).collect());
            let ref_border_img = med(same.iter().filter_map(|m| m.border_img).collect());
            Some(grade_one(&m, ref_level, ref_sharp, ref_noise, ref_grad, ref_img, ref_border_img))
        })
        .collect()
}

fn pct(x: f64) -> String {
    format!("{:.0} %", x * 100.0)
}

/// The grade of one measurement against a reference (the folder's medians).
pub fn grade_one(m: &Measure, ref_level: f64, ref_sharp: f64, ref_noise: f64, ref_grad: f64, ref_quilt_img: f64, ref_border_img: f64) -> Grade {
    let level_rel = if ref_level > 0.0 { m.level / ref_level } else { 1.0 };
    let sharp_rel = if ref_sharp > 0.0 { m.sharp / ref_sharp } else { 1.0 };
    let noise_rel = if ref_noise > 0.0 { m.noise / ref_noise } else { 1.0 };
    let shade = (m.gradient - ref_grad).max(0.0);
    // each part 0..1; the quality is the weakest one, so a single fault shows
    let q_level = (level_rel / 0.9).clamp(0.0, 1.0);
    let q_sharp = (sharp_rel / 0.8).clamp(0.0, 1.0);
    let q_noise = (1.0 - (noise_rel - 1.5) / (DARK_NOISE - 1.5)).clamp(0.0, 1.0);
    let q_shade = (1.0 - shade / (2.0 * GRADIENT_ABOVE)).clamp(0.0, 1.0);
    let q_burst = m.kept_brightness_rel.map_or(1.0, |k| (k / 0.85).clamp(0.0, 1.0));
    // patchiness: how many times over its limit, from the stacker's own statistic when the stack has one, else the picture's estimate
    // each kind of evidence as how many times over its limit it is; the worst one grades the stack and gives the reason
    let mut patch: Vec<(f64, String)> = Vec::new();
    match (m.quilt, m.quilt_img) {
        (Some(q), _) => patch.push((q / PATCHY_ABOVE, format!("the tiles of the picture differ in brightness by {} (a patchwork)", pct(q)))),
        (None, Some(e)) => patch.push((
            e / PATCHY_IMG_ABOVE.max(PATCHY_IMG_TIMES * ref_quilt_img),
            format!("the picture looks patchy: tiles about {:.1} % off their neighbours, estimated from the picture", e * 100.0),
        )),
        (None, None) => {}
    }
    if let Some(b) = m.border {
        patch.push((
            b / PATCHY_BORDER_ABOVE,
            format!("the area the tiles cover ends with a step of {:.1} % against the rest of the picture", b * 100.0),
        ));
    }
    if let Some(g) = m.grid {
        patch.push((g / PATCHY_GRID_ABOVE, format!("the tiles hand over to each other in visible seams ({:.1} %)", g * 100.0)));
    }
    if let Some(e) = m.border_img {
        patch.push((
            e / PATCHY_BORDER_IMG_ABOVE.max(PATCHY_BORDER_IMG_TIMES * ref_border_img),
            format!("the picture shows a band along the edge of the tiles' area: a step of {:.1} % in light, estimated from the picture", e * 100.0),
        ));
    }
    let (patch_x, patch_reason) = patch.into_iter().fold((0.0, String::new()), |a, c| if c.0 > a.0 { c } else { a });
    let q_patch = (1.0 - (patch_x - 0.6) / 1.4).clamp(0.0, 1.0);
    let quality = (100.0 * q_level.min(q_sharp).min(q_noise).min(q_shade).min(q_burst).min(q_patch)).round() as u8;
    let (grade, reason): (&'static str, String) = if level_rel < DARK_BELOW {
        ("dark", format!("level {} of this folder's median", pct(level_rel)))
    } else if noise_rel > DARK_NOISE {
        ("dark", format!("noise {:.1} times this folder's median (nearly black)", noise_rel))
    } else if level_rel < DIM_BELOW {
        ("dim", format!("level {} of this folder's median", pct(level_rel)))
    } else if shade > GRADIENT_ABOVE {
        ("dim", format!("one side of the picture is {} darker than the other (a shadow)", pct(m.gradient)))
    } else if m.kept_brightness_rel.map_or(false, |k| k < KEPT_BRIGHTNESS_BELOW) {
        ("dim", format!("the light changed during the burst: the kept frames were {} of its brightest", pct(m.kept_brightness_rel.unwrap_or(0.0))))
    } else if patch_x > 1.0 {
        ("patchy", patch_reason)
    } else if noise_rel > NOISY_ABOVE {
        ("noisy", format!("noise {:.1} times this folder's median", noise_rel))
    } else if sharp_rel < SOFT_BELOW {
        ("soft", format!("sharpness {} of this folder's median", pct(sharp_rel)))
    } else {
        ("good", String::new())
    };
    Grade { quality, grade, reason, level_rel, sharp_rel }
}
