//! Blurs with a narrow kernel, row by row and with whole vectors.

use pixel_lanes::{block, Block, Lanes, Loop, BLOCK};

/// The widest kernel that is summed up, in pixels from its middle.
pub const MAX_REACH: usize = 6;

/// From its middle outwards; zero beyond `reach`.
#[derive(Clone, Copy)]
pub struct Kernel {
    pub reach: usize,
    of: [f32; MAX_REACH + 1],
}

impl Kernel {
    /// None if it is too wide.
    pub fn new(k: &[f32]) -> Option<Kernel> {
        let mut of = [0.0; MAX_REACH + 1];
        of.get_mut(..k.len())?.copy_from_slice(k);
        Some(Kernel { reach: k.len() - 1, of })
    }
}

/// A row with room at both ends, where its first and its last pixel go on.
pub struct Line {
    d: Vec<f32>,
    w: usize,
}

impl Line {
    pub fn new(w: usize) -> Line {
        Line { d: vec![0.0; w.next_multiple_of(BLOCK) + 2 * MAX_REACH], w }
    }

    pub fn row(&mut self) -> &mut [f32] {
        &mut self.d[MAX_REACH..][..self.w]
    }

    /// To be called when the row has changed.
    fn close(&mut self) {
        let (first, last) = (self.d[MAX_REACH], self.d[MAX_REACH + self.w - 1]);
        self.d[..MAX_REACH].fill(first);
        self.d[MAX_REACH + self.w..].fill(last);
    }
}

/// The last rows of a picture after the blur along them, as many as the kernel covers.
pub struct Ring<'a> {
    d: Vec<f32>,
    pad: usize,
    k: &'a Kernel,
}

impl Ring<'_> {
    pub fn new(w: usize, k: &Kernel) -> Ring<'_> {
        let pad = w.next_multiple_of(BLOCK);
        Ring { d: vec![0.0; pad * (2 * k.reach + 1)], pad, k }
    }

    fn at(&self, y: usize) -> std::ops::Range<usize> {
        let from = y % (2 * self.k.reach + 1) * self.pad;
        from..from + self.pad
    }

    /// Blurs row `y` along itself, and keeps it.
    pub fn put(&mut self, y: usize, line: &mut Line) {
        line.close();
        let at = self.at(y);
        pixel_lanes::run(Along { line: &line.d, to: &mut self.d[at], k: self.k });
    }

    /// The blur at `y` of a picture of `h` rows, whose first and last one go on beyond it. `end` makes the result from it and from what is in
    /// `with` at the same place.
    pub fn get(&self, y: usize, h: usize, with: &[f32], to: &mut [f32], end: End) {
        let rows = std::array::from_fn(|i| {
            let d = i.div_ceil(2).min(self.k.reach);
            &self.d[self.at(if i % 2 == 1 { y.saturating_sub(d) } else { (y + d).min(h - 1) })]
        });
        pixel_lanes::run(Across { rows, with, to, k: self.k, end });
    }
}

/// What becomes of the blur `b` and the other value `v`.
#[derive(Clone, Copy)]
pub enum End {
    /// b
    Blur,
    /// v / b, and 0 where that is not possible
    Ratio,
    /// v * b
    Product,
}

/// Makes the sums for a block, and gives each vector of them to `end` with its number. `row` gives the blocks to sum up: number 0 is the middle,
/// then come the ones before and after it by their distance.
#[inline(always)]
fn sum<'a, L: Lanes, const R: usize>(row: impl Fn(usize) -> &'a Block, k: &[L; MAX_REACH + 1], mut end: impl FnMut(usize, L)) {
    /// So many vectors at a time: with more, there are not enough registers for them.
    const GROUP: usize = 4;
    const { assert!(L::N * GROUP <= BLOCK) };
    let middle = row(0);
    let pairs: [(&Block, &Block); R] = std::array::from_fn(|d| (row(2 * d + 1), row(2 * d + 2)));
    for first in (0..BLOCK / L::N).step_by(GROUP) {
        let mut s: [L; GROUP] = std::array::from_fn(|i| L::load(middle, first + i).times(k[0]));
        for ((a, b), k) in pairs.iter().zip(&k[1..]) {
            for (i, s) in s.iter_mut().enumerate() {
                *s = s.plus_product(L::load(a, first + i).plus(L::load(b, first + i)), *k);
            }
        }
        s.into_iter().enumerate().for_each(|(i, s)| end(first + i, s));
    }
}

/// Calls `$f::<L, R>` for the reach of a kernel, so that every loop over it has a fixed length.
macro_rules! with_reach {
    ($reach:expr, $f:ident($($a:expr),*)) => {
        match $reach {
            0 => $f::<L, 0>($($a),*),
            1 => $f::<L, 1>($($a),*),
            2 => $f::<L, 2>($($a),*),
            3 => $f::<L, 3>($($a),*),
            4 => $f::<L, 4>($($a),*),
            5 => $f::<L, 5>($($a),*),
            _ => $f::<L, MAX_REACH>($($a),*),
        }
    };
}

struct Along<'a> {
    line: &'a [f32],
    to: &'a mut [f32],
    k: &'a Kernel,
}

impl Loop for Along<'_> {
    #[inline(always)]
    fn run<L: Lanes>(self) {
        with_reach!(self.k.reach, along(self.line, self.to, &self.k.of.map(L::all)))
    }
}

#[inline(always)]
fn along<L: Lanes, const R: usize>(line: &[f32], to: &mut [f32], k: &[L; MAX_REACH + 1]) {
    for (b, to) in to.as_chunks_mut::<BLOCK>().0.iter_mut().enumerate() {
        let at = b * BLOCK + MAX_REACH;
        // one check of the limits for all of them
        let near = &line[at - R..][..BLOCK + 2 * R];
        sum::<L, R>(|i| block(near, if i % 2 == 1 { R - i.div_ceil(2) } else { R + i / 2 }), k, |i, s| s.store(to, i));
    }
}

struct Across<'a> {
    rows: [&'a [f32]; 2 * MAX_REACH + 1],
    with: &'a [f32],
    to: &'a mut [f32],
    k: &'a Kernel,
    end: End,
}

impl Loop for Across<'_> {
    #[inline(always)]
    fn run<L: Lanes>(self) {
        match self.end {
            End::Blur => with_reach!(self.k.reach, across(self, |b, _| b)),
            End::Ratio => with_reach!(self.k.reach, across(self, |b, v| v.over(b).where_above_zero(b))),
            End::Product => with_reach!(self.k.reach, across(self, |b, v| v.times(b))),
        }
    }
}

#[inline(always)]
fn across<L: Lanes, const R: usize>(a: Across, end: impl Fn(L, L) -> L) {
    let (k, n) = (a.k.of.map(L::all), a.to.len().div_ceil(BLOCK));
    let rows = a.rows.map(|r| &r.as_chunks::<BLOCK>().0[..n]);
    let (with, with_rest) = a.with.as_chunks::<BLOCK>();
    let (to, to_rest) = a.to.as_chunks_mut::<BLOCK>();
    for (b, (to, with)) in to.iter_mut().zip(with).enumerate() {
        sum::<L, R>(|i| &rows[i][b], &k, |i, s| end(s, L::load(with, i)).store(to, i));
    }
    if !to_rest.is_empty() {
        let (mut with, mut o) = ([0.0; BLOCK], [0.0; BLOCK]);
        with[..with_rest.len()].copy_from_slice(with_rest);
        sum::<L, R>(|i| &rows[i][n - 1], &k, |i, s| end(s, L::load(&with, i)).store(&mut o, i));
        to_rest.copy_from_slice(&o[..to_rest.len()]);
    }
}
