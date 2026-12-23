//! The step in light across the outline of the multi-point grid, estimated from the finished picture.

use crate::image::bin;

const BLOCK: usize = 4;

/// The default grid as the stacker lays it on a full-resolution picture: a point every `GRID_PITCH` pixels from `GRID_FIRST`, a box of
/// `GRID_BOX` pixels (the stacker's `ap_half` 24 and bin 2; a stack made with other settings has another grid and this estimate is blind to it).
pub const GRID_FIRST: usize = 48;
pub const GRID_PITCH: usize = 72;
pub const GRID_BOX: usize = 96;

/// The step in light across the outline of the multi-point grid, estimated from the finished picture alone (a stack the stacker did not
/// measure, or measured before this existed). The default grid is laid on the picture (a point where its whole box lies on signal; the
/// stacker also drops points with no detail, which this cannot see), and along every straight stretch of the outline the log of the 4 x 4
/// block level just inside (9 blocks) is taken from that just outside (the disc outside the boxes, ditto); the median of all those steps.
/// Over the owner's 492 stacks of 2026-12-09 a stack the eye calls patchy steps 3.3 to 17 % (median 5.5), the others 2.3 to 3.6 % (median
/// 2.9: the limb and the glow around it): see ADR 0036. `None` when the outline has fewer than 20 straight stretches (a picture with no
/// edge, or one the grid covers entirely).
pub fn border_step_from_picture(w: usize, h: usize, data: &[f32]) -> Option<f64> {
    if data.len() != w * h || w < 2 * GRID_FIRST + GRID_BOX || h < 2 * GRID_FIRST + GRID_BOX {
        return None;
    }
    let mut sample: Vec<f32> = data.iter().step_by(11).copied().filter(|v| v.is_finite()).collect();
    if sample.len() < 100 {
        return None;
    }
    sample.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let floor = 0.3 * sample[(sample.len() - 1) * 99 / 100];
    if floor <= 0.0 {
        return None;
    }
    let (bw, bh) = (w / BLOCK, h / BLOCK);
    // a block counts as signal when its corner pixel does, shrunk by 4 blocks (16 px: the stacker's own margin)
    let sub = crate::image::Img { w: bw, h: bh, d: (0..bw * bh).map(|i| data[(i / bw) * BLOCK * w + (i % bw) * BLOCK]).collect() };
    let valid = crate::image::valid_mask(&sub, floor, 4);
    let mut cov = vec![false; bw * bh];
    let half = GRID_BOX / 2;
    let mut cy = GRID_FIRST;
    while cy + half <= h {
        let mut cx = GRID_FIRST;
        while cx + half <= w {
            let (y0, y1, x0, x1) = ((cy - half) / BLOCK, (cy + half) / BLOCK, (cx - half) / BLOCK, (cx + half) / BLOCK);
            if y1 <= bh && x1 <= bw && (y0..y1).all(|y| (x0..x1).all(|x| valid[y * bw + x])) {
                for y in y0..y1 {
                    cov[y * bw + x0..y * bw + x1].iter_mut().for_each(|c| *c = true);
                }
            }
            cx += GRID_PITCH;
        }
        cy += GRID_PITCH;
    }
    if cov.iter().filter(|&&c| c).count() < 400 {
        return None;
    }
    let b = bin(data, w, h, BLOCK);
    let lv: Vec<f32> = b.d.iter().map(|&v| v.max(1e-9).ln()).collect();
    let on: Vec<bool> = b.d.iter().map(|&v| v > floor).collect();
    let mut steps: Vec<f32> = Vec::new();
    for dir in 0..2 {
        // dir 0: along rows (the outline's vertical stretches); dir 1: along columns
        let (len, lines) = if dir == 0 { (bw, bh) } else { (bh, bw) };
        let at = |l: usize, p: usize| if dir == 0 { l * bw + p } else { p * bw + l };
        for l in 3..lines.saturating_sub(3) {
            for x in 12..len.saturating_sub(12) {
                let (a, c) = (cov[at(l, x - 1)], cov[at(l, x)]);
                if a == c || cov[at(l - 3, x - 1)] == cov[at(l - 3, x)] || cov[at(l + 3, x - 1)] == cov[at(l + 3, x)] {
                    continue;
                }
                let (ins, out) = if a { (x - 10..x - 1, x + 1..x + 10) } else { (x + 1..x + 10, x - 10..x - 1) };
                if ins.clone().all(|p| cov[at(l, p)]) && out.clone().all(|p| !cov[at(l, p)] && on[at(l, p)]) {
                    let mean = |r: std::ops::Range<usize>| r.map(|p| lv[at(l, p)]).sum::<f32>() / 9.0;
                    steps.push(mean(ins) - mean(out));
                }
            }
        }
    }
    if steps.len() < 20 {
        return None;
    }
    steps.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    Some(steps[steps.len() / 2] as f64)
}
