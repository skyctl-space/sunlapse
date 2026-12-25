//! Red, green and blue from a Bayer mosaic, as the stacker makes them for the frames of a one-shot colour recording (SkyCtl's ADR 0041).

/// The pattern of the colour filters, named after the 2x2 block at the top left (the SER file's ColorID 8 to 11 and the ring's
/// format code).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Bayer {
    Rggb,
    Grbg,
    Gbrg,
    Bggr,
}

/// Channel numbers of a colour stack's planes.
pub const R: usize = 0;
pub const G: usize = 1;
pub const B: usize = 2;

impl Bayer {
    /// From the SER ColorID or the ring's format code (8 RGGB, 9 GRBG, 10 GBRG, 11 BGGR).
    pub fn from_id(id: u32) -> Option<Bayer> {
        match id {
            8 => Some(Bayer::Rggb),
            9 => Some(Bayer::Grbg),
            10 => Some(Bayer::Gbrg),
            11 => Some(Bayer::Bggr),
            _ => None,
        }
    }
    pub fn from_name(name: &str) -> Option<Bayer> {
        match name.trim().to_ascii_uppercase().as_str() {
            "RGGB" => Some(Bayer::Rggb),
            "GRBG" => Some(Bayer::Grbg),
            "GBRG" => Some(Bayer::Gbrg),
            "BGGR" => Some(Bayer::Bggr),
            _ => None,
        }
    }
    pub fn id(self) -> u32 {
        match self {
            Bayer::Rggb => 8,
            Bayer::Grbg => 9,
            Bayer::Gbrg => 10,
            Bayer::Bggr => 11,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Bayer::Rggb => "RGGB",
            Bayer::Grbg => "GRBG",
            Bayer::Gbrg => "GBRG",
            Bayer::Bggr => "BGGR",
        }
    }
    /// The channel (0 red, 1 green, 2 blue) of the photosites of the 2x2 block, row-major.
    pub fn block(self) -> [usize; 4] {
        match self {
            Bayer::Rggb => [R, G, G, B],
            Bayer::Grbg => [G, R, B, G],
            Bayer::Gbrg => [G, B, R, G],
            Bayer::Bggr => [B, G, G, R],
        }
    }
    pub fn channel_at(self, x: usize, y: usize) -> usize {
        self.block()[(y & 1) * 2 + (x & 1)]
    }
}

/// Reflect an index at the edges (-1 becomes 1, n becomes n - 2): the neighbour is then of the same colour as the one that is missing,
/// because the photosites repeat every two pixels.
fn mirror(i: isize, n: usize) -> usize {
    let n = n as isize;
    (if i < 0 {
        -i
    } else if i >= n {
        2 * n - 2 - i
    } else {
        i
    })
    .clamp(0, n - 1) as usize
}

/// One colour plane of a mosaic, bilinear: the photosites of the channel keep their value, the others get the mean of the nearest
/// photosites of that channel (2 or 4 of them). `w` and `h` must be even. The values are not scaled: a plane of a mosaic that is flat
/// in each channel is flat.
pub fn channel_plane(m: &[f32], w: usize, h: usize, bayer: Bayer, c: usize) -> Vec<f32> {
    let mut out = vec![0f32; w * h];
    let xl: Vec<usize> = (0..w).map(|x| mirror(x as isize - 1, w)).collect();
    let xr: Vec<usize> = (0..w).map(|x| mirror(x as isize + 1, w)).collect();
    let blk = bayer.block();
    for y in 0..h {
        let (yu, yd) = (mirror(y as isize - 1, h), mirror(y as isize + 1, h));
        let (row, up, dn) = (&m[y * w..(y + 1) * w], &m[yu * w..(yu + 1) * w], &m[yd * w..(yd + 1) * w]);
        let o = &mut out[y * w..(y + 1) * w];
        let own = [blk[(y & 1) * 2], blk[(y & 1) * 2 + 1]]; // the channels of this row's even and odd columns
        for x in 0..w {
            let k = own[x & 1];
            o[x] = if k == c {
                row[x]
            } else if c == G {
                // a red or blue site: green on the four sides
                (row[xl[x]] + row[xr[x]] + up[x] + dn[x]) * 0.25
            } else if k == G {
                // a green site and red or blue wanted: they sit left and right when this row holds the channel, else above and below
                if own[0] == c || own[1] == c {
                    (row[xl[x]] + row[xr[x]]) * 0.5
                } else {
                    (up[x] + dn[x]) * 0.5
                }
            } else {
                // the other of red and blue: on the four diagonals
                (up[xl[x]] + up[xr[x]] + dn[xl[x]] + dn[xr[x]]) * 0.25
            };
        }
    }
    out
}
