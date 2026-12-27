//! What is measured on a day, on the copies of its video and on its pictures as files (ADR 0030).

use crate::export::{Export, Layers};
use crate::process::go_on;
use crate::Stopped;
use anyhow::{ensure, Context, Result};
use disc_measure::{Contents, Rgba, Words};
use rayon::prelude::*;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use sunlapse_core::canvas::Canvas;
use sunlapse_core::overlay::Laid;
use sunlapse_core::picture;
use sunlapse_core::session::{Frame, Session};

/// What is laid over the pictures of a day, ready to be drawn on any of them.
pub(crate) struct Sheet {
    laid: Laid,
    canvas: Canvas,
}

impl Sheet {
    /// `None` when nothing is laid over the day, or nothing can be. `canvas` is that of the pictures.
    pub fn new(s: &Session, canvas: Option<Canvas>, words: &Words) -> Result<Option<Sheet>> {
        let Some(mut laid) = s.laid().filter(|l| !l.is_empty() && s.body().is_some()) else { return Ok(None) };
        let canvas = canvas.context("the edge was not found on this day, so nothing can be measured; export without the measurements")?;
        laid.contents.words = words.clone();
        Ok(Some(Sheet { laid, canvas }))
    }

    /// For pictures of this size that were made with the video.
    pub fn of_video(s: &Session, (w, h): (u32, u32), words: &Words) -> Result<Option<Sheet>> {
        let Some(sheet) = Sheet::new(s, Canvas::of(s), words)? else { return Ok(None) };
        ensure!(s.in_video.is_some(), "there is no video yet");
        let size = sheet.canvas.size;
        // the video has even numbers
        let same = s.is_video_aligned() && size.w.abs_diff(w) < 2 && size.h.abs_diff(h) < 2;
        ensure!(same, "the day was aligned in another way since the video was made, so the measurements do not fit it; update the video first");
        Ok(Some(sheet))
    }

    /// Chooses the place of the heights' numbers once for all pictures, where they are not under any of the marks.
    fn settle(&mut self, s: &Session, f: &Frame, [x, y, times]: [f64; 3], (w, h): (u32, u32)) -> Result<()> {
        if self.laid.contents.heights.is_none_or(|h| h.numbers.is_some()) {
            return Ok(());
        }
        let d = s.drawn(&self.laid, &self.canvas, f).context("nothing can be measured on this day")?;
        let all = Contents { marks: self.laid.marks.iter().map(|m| m.mark.clone()).collect(), ..d.contents };
        let numbers = all.overlay(&d.scene.cut(x, y, times), w, h)?.0.numbers;
        self.laid.contents.heights.iter_mut().for_each(|h| h.numbers = numbers);
        Ok(())
    }

    /// The layer for a part of the picture of a frame: where the part begins, how many times larger it is, and its size.
    pub fn draw(&self, s: &Session, f: &Frame, [x, y, times]: [f64; 3], (w, h): (u32, u32)) -> Result<Rgba> {
        let d = s.drawn(&self.laid, &self.canvas, f).context("nothing can be measured on this day")?;
        let (o, _) = d.contents.overlay(&d.scene.cut(x, y, times), w, h)?;
        o.rgba(1.0).context("the measurements do not fit in the memory")
    }
}

/// Lays a layer over a picture of its size with 16 bits and three values for each pixel.
pub(crate) fn put(layer: &Rgba, rgb: &mut [u16]) {
    for (o, p) in rgb.as_chunks_mut::<3>().0.iter_mut().zip(layer.data.as_chunks::<4>().0).filter(|(_, p)| p[3] > 0) {
        let k = p[3] as f32 / 255.0;
        o.iter_mut().zip(p).for_each(|(o, v)| *o = (*o as f32 + (*v as f32 * 257.0 - *o as f32) * k).round() as u16);
    }
}

/// Draws the layers for a copy of the video in a folder: one for each of its pictures if they differ. `progress` gets the part that is done.
pub(crate) fn layers(
    s: &Session,
    how: &Export,
    (w, h): (u32, u32),
    words: &Words,
    folder: &Path,
    stop: &AtomicBool,
    progress: &(dyn Fn(f64) + Sync),
) -> Result<Option<Layers>> {
    let Some(mut sheet) = Sheet::of_video(s, (w, h), words)? else { return Ok(None) };
    let video = s.in_video.as_ref().context("there is no video yet")?;
    let mut frames: Vec<&Frame> = s.frames.iter().filter(|f| video.frames.contains(&f.name)).collect();
    ensure!(frames.len() == video.frames.len(), "some pictures of the video are not in this day any more; update the video first");
    if !s.changes(&sheet.laid) {
        frames.truncate(1);
    }
    let (place, ready) = (how.place(w, h), AtomicUsize::new(0));
    sheet.settle(s, frames[0], place, (how.width, how.height))?;
    let sheet = &sheet;
    let one = |(n, f): (usize, &&Frame)| {
        go_on(stop)?;
        let to = folder.join(format!("{n:05}.png"));
        let l = sheet.draw(s, f, place, (how.width, how.height))?;
        picture::write_png(&to, l.width, l.height, &l.data)?;
        progress((ready.fetch_add(1, Ordering::Relaxed) + 1) as f64 / frames.len() as f64);
        Ok(to)
    };
    // the first failure would otherwise be shown even when it was only stopped
    let files = frames.par_iter().enumerate().map(one).collect::<Result<Vec<_>>>();
    if stop.load(Ordering::Relaxed) {
        return Err(Stopped.into());
    }
    Ok(Some(Layers { files: files?, fps: how.fps.or(video.fps).unwrap_or(s.video.fps) }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use disc_measure::{EarthAt, Heights, Mark, What, WithMoon};
    use std::collections::BTreeSet;
    use sunlapse_core::crop::Size;
    use sunlapse_core::overlay::Noted;
    use sunlapse_core::scan::{Rules, Scan};
    use sunlapse_core::session::{Disc, InVideo, Quality, Stage, Verdict};

    /// Frames of 400 x 300 pixels half an hour apart, all in the video, the last one left out since.
    fn day() -> Session {
        let frame = |i: usize| Frame {
            name: format!("f{i}"),
            clock: format!("10000{i}"),
            source: "none".into(),
            more: vec![],
            obs: String::new(),
            time: 1_798_110_000.0 + 1800.0 * i as f64,
            size: Size { w: 400, h: 300 },
            quality: Quality::default(),
            disc: Some(Disc { x: 200.0, y: 330.0, r: 250.0, fitted: true }),
            segment: 0,
            rotate: false,
            roll: 0.0,
            apart: None,
            way: None,
            part: None,
            verdict: Verdict::keep(),
        };
        let scan = Scan { frames: (0..4).map(frame).collect(), ..Scan::default() };
        let none = Path::new("none");
        let mut s = Session::new(none, "2026-12-24", none, none, Rules::default(), scan);
        let names: BTreeSet<String> = s.frames.iter().map(|f| f.name.clone()).collect();
        s.set_done(Stage::Align, names.clone());
        let looks = s.looks.used();
        s.in_video = Some(InVideo { calibrate: s.wanted_with(Stage::Calibrate, &looks), looks, frames: names, ..InVideo::default() });
        s.decide(&[3], false, "");
        s
    }

    #[test]
    fn a_video_gets_one_layer_or_one_for_each_picture() {
        let folder = std::env::temp_dir().join(format!("sunlapse-layers-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let (mut s, how, go) = (day(), Export { width: 640, height: 360, overlay: true, ..Export::default() }, AtomicBool::new(false));
        let make = |s: &Session, size| layers(s, &how, size, &Words::default(), &folder, &go, &|_| {});
        assert!(make(&s, (400, 300)).unwrap().is_none());
        let contents = Contents { edge: true, heights: Some(Heights::default()), ..Contents::default() };
        let laid = Laid { contents, frame: "f0".into(), ..Laid::default() };
        s.lay_over(Some(laid.clone()));
        assert_eq!(make(&s, (400, 300)).unwrap().unwrap().files.len(), 1);
        // a mark that is only on its own picture: the rest of the layer stays as it is, also the place of the numbers
        let mark = Mark { what: What::Height { top: [-0.3, -1.1] }, name: String::new() };
        s.lay_over(Some(Laid { marks: vec![Noted { mark, frame: "f1".into() }], ..laid.clone() }));
        let l = make(&s, (400, 300)).unwrap().unwrap();
        let all: Vec<_> = l.files.iter().map(|f| picture::read_all(f).unwrap()).collect();
        assert_eq!((all.len(), all[0].0, all[0].1, l.fps), (4, 640, 360, 24.0));
        let same = |a: usize, b: usize| all[a].2 == all[b].2;
        assert_eq!((same(0, 2), same(2, 3), same(0, 1)), (true, true, false));
        // the Earth turns
        let earth = Some(EarthAt { at: [0.3, -1.05], moon: WithMoon::No });
        s.lay_over(Some(Laid { contents: Contents { earth, ..Contents::default() }, ..laid }));
        assert_eq!(make(&s, (400, 300)).unwrap().unwrap().files.len(), 4);
        // a video of another alignment
        let e = make(&s, (380, 300)).unwrap_err();
        assert!(e.to_string().contains("update the video first"), "{e}");
        go.store(true, Ordering::Relaxed);
        assert!(make(&s, (400, 300)).unwrap_err().is::<Stopped>());
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_layer_covers_as_much_as_its_strength_says() {
        let layer = Rgba { width: 3, height: 1, data: vec![255, 0, 0, 0, 255, 0, 128, 255, 200, 100, 50, 51] };
        let mut rgb = vec![1000; 9];
        put(&layer, &mut rgb);
        assert_eq!(rgb, [1000, 1000, 1000, 65535, 0, 32896, 11080, 5940, 3370]);
    }
}
