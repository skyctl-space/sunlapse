//! Small image helpers: binning and a validity mask.

/// A single-channel f32 image, row-major.
#[derive(Clone, Debug)]
pub struct Img {
    pub w: usize,
    pub h: usize,
    pub d: Vec<f32>,
}

impl Img {
    pub fn new(w: usize, h: usize) -> Img {
        Img { w, h, d: vec![0.0; w * h] }
    }
}

/// Average of `n` by `n` blocks (edges that do not fill a block are dropped).
pub fn bin(src: &[f32], w: usize, h: usize, n: usize) -> Img {
    if n <= 1 {
        return Img { w, h, d: src.to_vec() };
    }
    let (ow, oh) = (w / n, h / n);
    let mut out = Img::new(ow, oh);
    let inv = 1.0 / (n * n) as f32;
    for y in 0..oh {
        for x in 0..ow {
            let mut s = 0.0;
            for dy in 0..n {
                let row = (y * n + dy) * w + x * n;
                for dx in 0..n {
                    s += src[row + dx];
                }
            }
            out.d[y * ow + x] = s * inv;
        }
    }
    out
}

/// Pixels that carry signal: brighter than `floor` in the reference image, shrunk by `erode` pixels so that the sharp edge of a
/// black coronagraph mask (or of the frame) stays out of the sharpness score and the alignment.
pub fn valid_mask(reference: &Img, floor: f32, erode: usize) -> Vec<bool> {
    let (w, h) = (reference.w, reference.h);
    let on: Vec<bool> = reference.d.iter().map(|&v| v > floor).collect();
    // separable erosion by a (2*erode+1) square: first along rows, then along columns
    let mut tmp = vec![false; w * h];
    for y in 0..h {
        let row = &on[y * w..(y + 1) * w];
        let mut run = 0usize; // consecutive true pixels ending here
        let mut left = vec![0usize; w];
        for x in 0..w {
            run = if row[x] { run + 1 } else { 0 };
            left[x] = run;
        }
        let mut run = 0usize;
        for x in (0..w).rev() {
            run = if row[x] { run + 1 } else { 0 };
            tmp[y * w + x] = left[x] > erode && run > erode;
        }
    }
    let mut out = vec![false; w * h];
    for x in 0..w {
        let mut run = 0usize;
        let mut up = vec![0usize; h];
        for y in 0..h {
            run = if tmp[y * w + x] { run + 1 } else { 0 };
            up[y] = run;
        }
        let mut run = 0usize;
        for y in (0..h).rev() {
            run = if tmp[y * w + x] { run + 1 } else { 0 };
            out[y * w + x] = up[y] > erode && run > erode;
        }
    }
    out
}
