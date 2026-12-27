//! One frame as the alignment makes it, without a file: to look at it, to judge the adjustments on it, or to give it to another program before
//! there is a video (ADR 0026).

use anyhow::{Context, Result};
use rayon::prelude::*;
use std::path::Path;
use sunlapse_core::canvas::Canvas;
use sunlapse_core::fits;
use sunlapse_core::session::{Frame, Session, Stage};

/// Averages go no farther than this here, in minutes: the rotation of the planet, which only the run takes out, does not show in so short a time.
const SHORT: f64 = 1.5;

/// The frames that a planet's is averaged with, itself among them, and how much each counts: as many from before as from after.
pub fn neighbors(s: &Session, of: usize) -> Vec<(usize, f32)> {
    let own = &s.frames[of];
    let Some(minutes) = s.averages().filter(|_| own.verdict.keep) else { return vec![(of, 1.0)] };
    let away = |j: usize| (s.frames[j].time - own.time) / 60.0;
    let side = |all: &mut dyn Iterator<Item = usize>| {
        let good = |j: &usize| s.frames[*j].verdict.keep && s.frames[*j].disc.is_some_and(|d| d.fitted);
        all.filter(good).take_while(|j| away(*j).abs() <= minutes.min(SHORT)).collect::<Vec<_>>()
    };
    let (before, after) = (side(&mut (0..of).rev()), side(&mut (of + 1..s.frames.len())));
    let n = before.len().min(after.len());
    let bell = |j: usize| (-0.5 * (2.0 * away(j) / minutes).powi(2)).exp() as f32;
    before[..n].iter().chain([&of]).chain(&after[..n]).map(|j| (*j, bell(*j))).collect()
}

/// The mean of pictures that lie on each other.
pub fn mean(all: Vec<(Vec<f32>, f32)>) -> Vec<f32> {
    let sum: f32 = all.iter().map(|a| a.1).sum();
    let mut all = all.into_iter();
    let Some((mut o, own)) = all.next() else { return vec![] };
    if all.len() == 0 {
        return o;
    }
    o.par_iter_mut().for_each(|v| *v *= own / sum);
    for (d, k) in all {
        o.par_iter_mut().zip(&d).for_each(|(o, v)| *o += v * k / sum);
    }
    o
}

/// Whether this is the frame as the day has it. One from a trial stack is not: it has no file, and its neighbors are stacked in another way.
pub fn is_of_day(s: &Session, f: &Frame) -> bool {
    s.frames.iter().any(|x| x.name == f.name && x.source == f.source)
}

/// The aligned picture of a frame: from its file if that has this cut, or made from the stacks.
pub fn aligned(s: &Session, f: &Frame, c: &Canvas) -> Result<(usize, usize, Vec<f32>)> {
    let (w, h) = c.small(1);
    if !is_of_day(s, f) {
        return Ok((w, h, laid(s, f, c)?));
    }
    let file = s.path(Stage::Align, &f.name);
    if s.is_current_for(Stage::Align) && file.is_file() {
        let made = fits::read(&file)?;
        if (made.0, made.1) == (w, h) {
            return Ok(made);
        }
    }
    let of = s.frames.iter().position(|x| x.name == f.name).context("there is no such frame")?;
    let one = |(j, k): &(usize, f32)| Ok((laid(s, &s.frames[*j], c)?, *k));
    Ok((w, h, mean(neighbors(s, of).par_iter().map(one).collect::<Result<_>>()?)))
}

/// The same as a file with the headers of the stack. `work` is a folder for what is in between.
pub fn write(s: &Session, f: &Frame, c: Option<&Canvas>, work: &Path, to: &Path) -> Result<()> {
    let file = s.path(Stage::Align, &f.name);
    if s.is_current_for(Stage::Align) && file.is_file() && fits::read(&file).is_ok_and(|p| c.is_none_or(|c| (p.0, p.1) == c.small(1))) {
        std::fs::copy(&file, to)?;
        return Ok(());
    }
    anyhow::ensure!(f.source.is_file(), "the stack of this frame is not there ({}). Is its drive connected?", f.source.display());
    let c = c.with_context(|| format!("{}'s edge was not found in the frames of this day", s.subject.called()))?;
    let prepared = work.join("prepared.fits");
    fits::write_frame(f, &prepared, s.light.gain(&f.quality))?;
    let of = s.frames.iter().position(|x| x.name == f.name).context("there is no such frame")?;
    let others = neighbors(s, of).len() - 1;
    if others == 0 {
        return c.write(s, f, &prepared, to);
    }
    let alone = work.join("alone.fits");
    c.write(s, f, &prepared, &alone)?;
    fits::write_like(&alone, to, &aligned(s, f, c)?.2, &format!("averaged with {others} neighbors"))
}

/// The same from this frame's stack alone.
fn laid(s: &Session, f: &Frame, c: &Canvas) -> Result<Vec<f32>> {
    let there = f.source.is_file();
    anyhow::ensure!(
        there,
        "This frame cannot be shown with the new settings: its stack is not there ({}). Is its drive connected?",
        f.source.display()
    );
    let (w, h, d) = fits::read_frame(f, s.light.gain(&f.quality))?;
    c.lay(s, f, 1, (w, h, &d)).with_context(|| format!("{}'s edge was not found in this frame", s.subject.called()))
}
