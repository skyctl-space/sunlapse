//! The Earth as a small globe: coasts from Natural Earth (public domain), deserts and forests drawn by hand. Nothing here is a photograph.

/// See data/make.py for what is in it.
static DATA: &[u8] = include_bytes!("../data/earth.bin");

/// What the parts are painted with, in the order in which they are drawn.
pub(crate) const COLORS: [(u8, [u8; 4]); 4] =
    [(0, [92, 128, 72, 255]), (2, [196, 168, 112, 255]), (3, [52, 100, 52, 255]), (1, [236, 242, 246, 255])];

struct Ring {
    kind: u8,
    /// Longitude and latitude.
    points: Vec<(f64, f64)>,
}

fn rings() -> Vec<Ring> {
    let mut o = vec![];
    let mut d = DATA;
    while let [kind, a, b, rest @ ..] = d {
        let n = 4 * u16::from_le_bytes([*a, *b]) as usize;
        let one = |c: &[u8; 4]| (i16::from_le_bytes([c[0], c[1]]) as f64 / 100.0, i16::from_le_bytes([c[2], c[3]]) as f64 / 100.0);
        o.push(Ring { kind: *kind, points: rest[..n].as_chunks::<4>().0.iter().map(one).collect() });
        d = &rest[n..];
    }
    o
}

/// Whether a place lies in an odd number of the rings, on the flat map in which they were drawn.
fn within(rings: &[&Ring], lon: f64, lat: f64) -> bool {
    let mut odd = false;
    for r in rings {
        for (i, a) in r.points.iter().enumerate() {
            let b = r.points[(i + 1) % r.points.len()];
            if (a.1 > lat) != (b.1 > lat) && lon < a.0 + (lat - a.1) / (b.1 - a.1) * (b.0 - a.0) {
                odd = !odd;
            }
        }
    }
    odd
}

/// The outlines of one kind as they are seen, on a disc of radius 1 with north up, to be filled by the even-odd rule. Points nearer to each
/// other than `fine` are left out.
///
/// What is on the far side is moved to the edge, straight away from the middle. That keeps the inside and the outside of an outline right,
/// except when the point opposite to the middle is in it: then everything is turned inside out, and a circle around all of it turns it back.
pub(crate) fn seen(kind: u8, facing: (f64, f64), fine: f64) -> Vec<Vec<[f64; 2]>> {
    let all = rings();
    let of: Vec<&Ring> = all.iter().filter(|r| r.kind == kind).collect();
    let (s0, c0) = facing.0.to_radians().sin_cos();
    let place = |lon: f64, lat: f64| {
        let ((sa, ca), (so, co)) = (lat.to_radians().sin_cos(), (lon - facing.1).to_radians().sin_cos());
        [ca * so, -(sa * c0 - ca * co * s0), sa * s0 + ca * co * c0]
    };
    let mut o = vec![];
    for r in &of {
        let mut line: Vec<[f64; 2]> = vec![];
        let mut last: Option<f64> = None;
        let mut near = false;
        let mut put = |p: [f64; 2]| {
            if line.last().is_none_or(|l| (l[0] - p[0]).hypot(l[1] - p[1]) > fine) {
                line.push(p);
            }
        };
        for (i, a) in r.points.iter().enumerate() {
            let b = r.points[(i + 1) % r.points.len()];
            let n = (b.0 - a.0).abs().max((b.1 - a.1).abs()).ceil().max(1.0);
            for k in 0..n as usize {
                let t = k as f64 / n;
                let [x, y, z] = place(a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
                if z >= 0.0 {
                    near = true;
                    last = None;
                    put([x, y]);
                    continue;
                }
                let to = y.atan2(x);
                // along the edge, not across the disc
                if let Some(from) = last {
                    let way = crate::sky::half((to - from).to_degrees()).to_radians();
                    let steps = (way.abs() / 0.05).ceil() as usize;
                    (1..steps).map(|k| from + way * k as f64 / steps as f64).for_each(|a| put([a.cos(), a.sin()]));
                }
                last = Some(to);
                put([to.cos(), to.sin()]);
            }
        }
        // what is all on the far side is nothing, unless it goes around the edge
        if (near || line.len() > 60) && line.len() > 2 {
            o.push(line);
        }
    }
    if within(&of, crate::sky::half(facing.1 + 180.0), -facing.0) {
        o.push((0..120).map(|i| (i as f64 * 3f64.to_radians()).sin_cos()).map(|(s, c)| [c, s]).collect());
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whether a point of the disc is in the outlines.
    fn painted(lines: &[Vec<[f64; 2]>], x: f64, y: f64) -> bool {
        let mut odd = false;
        for l in lines {
            for (i, a) in l.iter().enumerate() {
                let b = l[(i + 1) % l.len()];
                if (a[1] > y) != (b[1] > y) && x < a[0] + (y - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) {
                    odd = !odd;
                }
            }
        }
        odd
    }

    #[test]
    fn land_is_where_it_is_from_every_side() {
        let all = rings();
        for kind in [0, 1] {
            let of: Vec<&Ring> = all.iter().filter(|r| r.kind == kind).collect();
            let (mut wrong, mut n) = (0, 0);
            for lat in (-80..=80).step_by(20) {
                for lon in (-180..180).step_by(17) {
                    let facing = (lat as f64 + 0.3, lon as f64 + 0.2);
                    let lines = seen(kind, facing, 0.0);
                    let (s0, c0) = facing.0.to_radians().sin_cos();
                    for (x, y) in (0..81).map(|i| ((i % 9) as f64 / 4.5 - 0.89, (i / 9) as f64 / 4.5 - 0.89)).filter(|(x, y)| x.hypot(*y) < 0.97) {
                        let z: f64 = (1.0 - x * x - y * y).sqrt();
                        let la = (-y * c0 + z * s0).asin().to_degrees();
                        let lo = facing.1 + x.atan2(z * c0 + y * s0).to_degrees();
                        n += 1;
                        wrong += (painted(&lines, x, y) != within(&of, crate::sky::half(lo), la)) as usize;
                    }
                }
            }
            // points right at a coast
            assert!(wrong * 300 < n, "{kind}: {wrong} of {n}");
        }
    }
}
