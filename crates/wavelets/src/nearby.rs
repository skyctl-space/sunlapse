//! The darkest and the brightest value in the square around every pixel, in the same time for every size of the square.

use rayon::prelude::*;
use std::collections::VecDeque;

pub fn lowest(d: &[f32], w: usize, reach: usize) -> Vec<f32> {
    both_ways(d, w, reach, |a, b| a <= b)
}

pub fn highest(d: &[f32], w: usize, reach: usize) -> Vec<f32> {
    both_ways(d, w, reach, |a, b| a >= b)
}

type Better = fn(f32, f32) -> bool;

fn both_ways(d: &[f32], w: usize, reach: usize, better: Better) -> Vec<f32> {
    let h = d.len() / w;
    turned(&rows(&turned(&rows(d, w, reach, better), w), h, reach, better), h)
}

/// Rows become columns.
fn turned(d: &[f32], w: usize) -> Vec<f32> {
    let h = d.len() / w;
    let mut o = vec![0.0; d.len()];
    o.par_chunks_mut(h).enumerate().for_each(|(x, o)| o.iter_mut().enumerate().for_each(|(y, o)| *o = d[y * w + x]));
    o
}

fn rows(d: &[f32], w: usize, reach: usize, better: Better) -> Vec<f32> {
    let mut o = vec![0.0; d.len()];
    o.par_chunks_mut(w).zip(d.par_chunks(w)).for_each_init(VecDeque::new, |best, (o, d)| {
        // the places that can still be the best one of a window, the best first
        best.clear();
        let mut next = 0;
        for (x, o) in o.iter_mut().enumerate() {
            while next < w && next <= x + reach {
                while best.back().is_some_and(|b| better(d[next], d[*b])) {
                    best.pop_back();
                }
                best.push_back(next);
                next += 1;
            }
            while best.front().is_some_and(|b| b + reach < x) {
                best.pop_front();
            }
            *o = d[best[0]];
        }
    });
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_finds_what_a_search_finds() {
        let (w, h) = (23, 17);
        let d: Vec<f32> = (0..w * h).map(|i| ((i * 7919) % 101) as f32).collect();
        for reach in [0, 1, 4, 30] {
            let (low, high) = (lowest(&d, w, reach), highest(&d, w, reach));
            for i in 0..w * h {
                let near = (0..w * h).filter(|k| (k % w).abs_diff(i % w) <= reach && (k / w).abs_diff(i / w) <= reach).map(|k| d[k]);
                assert_eq!((low[i], high[i]), near.fold((f32::MAX, f32::MIN), |r, v| (r.0.min(v), r.1.max(v))));
            }
        }
    }
}
