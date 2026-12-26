//! The iterations of the deconvolution with a narrow kernel. All that one does to a row is done while the row is in the processor's cache: it is
//! blurred, compared with the picture, the ratio is blurred, and the row is multiplied with it.

use crate::rows::{End, Kernel, Line, Ring};
use crate::{BAND, UNKNOWN};
use rayon::prelude::*;

/// `share` is how much of what surrounds a pixel counts, if not all of it does.
pub fn run(mut u: Vec<f32>, d: &[f32], w: usize, k: &Kernel, share: Option<&[f32]>, iterations: u32) -> Vec<f32> {
    let mut next = vec![0.0; u.len()];
    for _ in 0..iterations {
        next.par_chunks_mut(w * BAND).enumerate().for_each(|(i, to)| band(&u, d, w, k, share, i * BAND, to));
        std::mem::swap(&mut u, &mut next);
    }
    u.par_chunks_mut(w).for_each(|row| row.iter_mut().for_each(|v| *v = v.clamp(0.0, 1.0)));
    u
}

/// One iteration for the rows from `top` on.
fn band(u: &[f32], d: &[f32], w: usize, k: &Kernel, share: Option<&[f32]>, top: usize, to: &mut [f32]) {
    let (h, end, reach) = (u.len() / w, top + to.len() / w, k.reach);
    let (mut seen, mut factor, mut line) = (Ring::new(w, k), Ring::new(w, k), Line::new(w));
    // the next row whose ratio can be made, and the next one that can be finished
    let (mut r, mut o) = (top.saturating_sub(reach), top);
    for y in top.saturating_sub(2 * reach)..(end + 2 * reach).min(h) {
        line.row().copy_from_slice(&u[y * w..][..w]);
        seen.put(y, &mut line);
        while r < (end + reach).min(h) && (r + reach).min(h - 1) <= y {
            seen.get(r, h, &d[r * w..][..w], line.row(), End::Ratio);
            factor.put(r, &mut line);
            while o < end && (o + reach).min(h - 1) <= r {
                let (u, to) = (&u[o * w..][..w], &mut to[(o - top) * w..][..w]);
                factor.get(o, h, u, to, End::Product);
                if let Some(share) = share {
                    let share = &share[o * w..][..w];
                    to.iter_mut().zip(u).zip(share).for_each(|((to, u), share)| *to = if *share > UNKNOWN { *to / share } else { *u });
                }
                o += 1;
            }
            r += 1;
        }
    }
}
