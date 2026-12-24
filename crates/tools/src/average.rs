//! Averages each aligned picture of a planet with its neighbors, with the planet's rotation taken out (ADR 0024).

use anyhow::{ensure, Result};
use planet_turn::{Found, Globe, Spin};
use rayon::prelude::*;
use std::path::Path;
use sunlapse_core::fits;
use sunlapse_core::session::{Frame, Session, Stage};

/// Pictures this far apart, in minutes, show best how a planet turns: far enough to see it, and most of it is still there.
const PAIR: f64 = 11.0;
const PAIRS: usize = 8;
/// So much more alike two pictures have to be with this way round than with the other.
const SURE: f64 = 0.05;

/// The brightness of a picture: the mean of its colors.
fn light(d: &[f32], n: usize) -> Vec<f32> {
    let planes = d.len() / n;
    (0..n).map(|i| (0..planes).map(|p| d[p * n + i]).sum::<f32>() / planes as f32).collect()
}

/// Finds which way round the planet turns, in pairs of pictures from the whole day.
fn spin(frames: &[&Frame], folder: &Path, globe: &Globe, rate: f64) -> Result<Option<Found>> {
    let later = |i: usize| {
        let far = |j: &usize| ((frames[*j].time - frames[i].time) / 60.0 - PAIR).abs();
        (i + 1..frames.len()).min_by(|a, b| far(a).total_cmp(&far(b))).filter(|j| far(j) < 0.5 * PAIR).map(|j| (i, j))
    };
    let all: Vec<(usize, usize)> = (0..frames.len()).filter_map(later).collect();
    let n = PAIRS.min(all.len());
    let some: Vec<(usize, usize)> = (0..n).map(|k| all[(2 * k + 1) * all.len() / (2 * n)]).collect();
    let read = |i: usize| -> Result<(usize, Vec<f32>)> {
        let (w, h, d) = fits::read(&folder.join(Stage::Align.file(&frames[i].name)))?;
        Ok((w, light(&d, w * h)))
    };
    let pairs = some.par_iter().map(|(i, j)| Ok((read(*i)?, read(*j)?, (frames[*j].time - frames[*i].time) / 60.0))).collect::<Result<Vec<_>>>()?;
    let Some(w) = pairs.first().map(|p| p.0 .0) else { return Ok(None) };
    let pairs: Vec<(&[f32], &[f32], f64)> = pairs.iter().map(|(a, b, t)| (&a.1[..], &b.1[..], *t)).collect();
    Ok(planet_turn::find(w, globe, rate, &pairs))
}

/// Reads the pictures of all kept frames in `from` and writes the averages into `to`. Tells what it did.
pub fn average(s: &Session, minutes: f64, from: &Path, to: &Path, next: &(dyn Fn() -> Result<()> + Sync)) -> Result<String> {
    let frames: Vec<&Frame> = s.kept().collect();
    let disc = s.disc_of(&|f| f.verdict.keep);
    ensure!(disc.is_some(), "the planet was not found");
    let flat = s.turning.map_or(0.0, |t| t.flat);
    // the measured radius is that of a circle as large as the disc
    let globe = disc.map(|d| Globe { x: d.x, y: d.y, r: d.r / (1.0 - flat).sqrt(), flat }).unwrap_or(Globe { x: 0.0, y: 0.0, r: 1.0, flat });
    let found = match s.turning {
        Some(t) => spin(&frames, from, &globe, std::f64::consts::TAU / (60.0 * t.hours))?.filter(|f| f.alike > f.other_way + SURE),
        None => None,
    };
    let still = Spin { to: 0.0, rate: 0.0 };
    let spin = found.map_or(still, |f| f.spin);
    let read = |f: &Frame| fits::read(&from.join(Stage::Align.file(&f.name)));
    // a noisy picture counts less
    let noise = |f: &&Frame| -> Result<f64> {
        let (w, h, d) = read(f)?;
        Ok(stack_denoise::noise(&light(&d, w * h), w).map_or(0.0, |n| n.0 as f64))
    };
    let noise = frames.par_iter().map(noise).collect::<Result<Vec<f64>>>()?;
    let mut sorted = noise.clone();
    sorted.sort_by(f64::total_cmp);
    let usual = sorted.get(sorted.len() / 2).copied().unwrap_or(0.0);
    let counts = |i: usize| if usual > 0.0 { (usual / noise[i].max(0.2 * usual)).powi(2) } else { 1.0 };
    let one = |i: usize| -> Result<usize> {
        let away = |j: usize| (frames[j].time - frames[i].time) / 60.0;
        // as many from before as from after: else the shading of the disc would lean to one side
        let side = |all: &mut dyn Iterator<Item = usize>| all.take_while(|j| away(*j).abs() <= minutes).collect::<Vec<_>>();
        let (before, after) = (side(&mut (0..i).rev()), side(&mut (i + 1..frames.len())));
        let n = before.len().min(after.len());
        let used: Vec<usize> = before[..n].iter().chain([&i]).chain(&after[..n]).copied().collect();
        let all = used.iter().map(|j| read(frames[*j])).collect::<Result<Vec<_>>>()?;
        let (w, h, own) = &all[n];
        let bell = |j: usize| (-0.5 * (2.0 * away(j) / minutes).powi(2)).exp();
        let mut out = Vec::with_capacity(own.len());
        for p in 0..own.len() / (w * h) {
            let plane: Vec<(&[f32], f64, f32)> =
                used.iter().zip(&all).map(|(j, d)| (&d.2[p * w * h..(p + 1) * w * h], away(*j), (bell(*j) * counts(*j)) as f32)).collect();
            out.extend(planet_turn::average(*w, &globe, &spin, &plane));
        }
        let name = Stage::Align.file(&frames[i].name);
        fits::write_like(&from.join(&name), &to.join(&name), &out, &format!("averaged with {} neighbors", 2 * n))?;
        next()?;
        Ok(2 * n)
    };
    let used = (0..frames.len()).into_par_iter().map(one).collect::<Result<Vec<usize>>>()?;
    let most = used.iter().max().copied().unwrap_or(0);
    Ok(match (found, s.turning) {
        (Some(f), _) => format!(
            "each picture averaged with up to {most} neighbors, the rotation taken out (towards {:.0} degrees, alike {:.2}, the other way round {:.2})",
            f.spin.to.to_degrees(),
            f.alike,
            f.other_way
        ),
        (None, Some(_)) => format!("each picture averaged with up to {most} neighbors; how the planet turns was not found, so its rotation stays in"),
        (None, None) => format!("each picture averaged with up to {most} neighbors"),
    })
}
