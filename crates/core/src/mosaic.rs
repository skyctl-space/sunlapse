//! The raw pictures of a color camera: every pixel sees only one color, through a pattern of filters (ADR 0035). The colors are made as SkyCtl's
//! stacker makes them for its stacks. Here it is only found out whether a file is such a picture, and how its pattern lies.

use sunlapse_stacks::colour::{channel_plane, Bayer};

/// The four places of the pattern differ at least by this part of their light, or there are no filters.
const COLORED: f64 = 0.02;
/// The two greens see the same. The pattern lies the other way when the other two places are so many times more alike than they are.
const ALIKE: f64 = 4.0;
/// So many squares of four pixels are looked at.
const ENOUGH: usize = 300_000;

/// The pattern by its name in the header, for a picture that begins some pixels farther right and down.
pub fn named(name: &str, right: usize, down: usize) -> Option<Bayer> {
    let b = Bayer::from_name(name)?;
    let block = [0, 1, 2, 3].map(|i| b.channel_at(i % 2 + right, i / 2 + down));
    (8..12).filter_map(Bayer::from_id).find(|b| b.block() == block)
}

/// What the four places of the pattern have where the picture is bright, above what they have in the sky.
fn light((w, h): (usize, usize), d: &[f32]) -> Option<[f64; 4]> {
    let (across, down) = (w / 2, h / 2);
    let step = ((across * down) as f64 / ENOUGH as f64).sqrt().ceil().max(1.0) as usize;
    let square = |x: usize, y: usize| [0, 1, 2, 3].map(|i| d[(2 * y + i / 2) * w + 2 * x + i % 2]);
    let sum = |s: [f32; 4]| s.iter().sum::<f32>();
    let places = || (1..down.saturating_sub(1)).step_by(step).flat_map(|y| (1..across.saturating_sub(1)).step_by(step).map(move |x| (x, y)));
    let mut all: Vec<[f32; 4]> = places().map(|(x, y)| square(x, y)).filter(|s| s.iter().all(|v| v.is_finite())).collect();
    all.sort_by(|a, b| sum(*a).total_cmp(&sum(*b)));
    // a disc may be small in its sky, or fill the picture
    let at = |part: f64| all.get((all.len().saturating_sub(1) as f64 * part) as usize).copied();
    let (sky, top) = (at(0.02)?, sum(at(0.999)?));
    let lit = |x: usize, y: usize| sum(square(x, y)) >= 0.5 * (sum(sky) + top);
    let below = if sum(sky) < 0.5 * top { sky.map(f64::from) } else { [0.0; 4] };
    // on the edge of a small disc the places differ without any filter
    let inside = |(x, y): &(usize, usize)| lit(*x, *y) && lit(x - 1, *y) && lit(x + 1, *y) && lit(*x, y - 1) && lit(*x, y + 1);
    let inner: Vec<[f32; 4]> = places().filter(inside).map(|(x, y)| square(x, y)).collect();
    (!inner.is_empty()).then(|| [0, 1, 2, 3].map(|i| inner.iter().map(|s| s[i] as f64).sum::<f64>() / inner.len() as f64 - below[i]))
}

/// The pattern that the picture itself agrees with. Programs do not agree on whether the name is meant for the file's first row or for the
/// picture's upper one, and upside down the greens change their places. `None` when all pixels see the same: some programs leave the name of
/// the pattern in the header of a picture that is no mosaic any more.
fn checked(b: Bayer, size: (usize, usize), d: &[f32]) -> Option<Bayer> {
    let l = light(size, d)?;
    let (least, most) = l.iter().fold((f64::MAX, f64::MIN), |a, v| (a.0.min(*v), a.1.max(*v)));
    let much = COLORED * l.iter().sum::<f64>() / 4.0;
    if most - least <= much {
        return None;
    }
    let (one, other) = ((l[0] - l[3]).abs(), (l[1] - l[2]).abs());
    let (greens, others) = if b.block()[0] == 1 { (one, other) } else { (other, one) };
    if greens > much && greens > ALIKE * others {
        return named(b.name(), 0, 1);
    }
    Some(b)
}

/// Red, green and blue, one plane after the other, or nothing when it is no mosaic. They are not balanced: a camera sees most in green.
pub fn planes(b: Bayer, (w, h): (usize, usize), d: &[f32]) -> Option<Vec<f32>> {
    if w.min(h) < 4 {
        return None;
    }
    let b = checked(b, (w, h), d)?;
    let mut all = channel_plane(d, w, h, b, 0);
    all.reserve_exact(2 * w * h);
    (1..3).for_each(|c| all.extend(channel_plane(d, w, h, b, c)));
    Some(all)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: (usize, usize) = (64, 48);

    /// A disc of one color in a dark sky, as the filters let it through.
    fn mosaic(b: Bayer, color: [f32; 3]) -> Vec<f32> {
        let lit = |x: usize, y: usize| (x as f32 - 30.0).hypot(y as f32 - 20.0) < 12.0;
        (0..SIZE.0 * SIZE.1).map(|i| (i % SIZE.0, i / SIZE.0)).map(|(x, y)| 500.0 + if lit(x, y) { color[b.channel_at(x, y)] } else { 0.0 }).collect()
    }

    fn middle(all: &[f32]) -> [f32; 3] {
        [0, 1, 2].map(|c| all[(c * SIZE.1 + 20) * SIZE.0 + 30])
    }

    #[test]
    fn the_colors_come_out_whatever_way_the_name_was_meant() {
        let color = [9000.0, 20000.0, 12000.0];
        for name in ["RGGB", "GRBG", "GBRG", "BGGR"] {
            let b = named(name, 0, 0).unwrap();
            let d = mosaic(b, color);
            let upside_down = named(name, 0, 1).unwrap();
            for told in [b, upside_down] {
                assert_eq!(middle(&planes(told, SIZE, &d).unwrap()), color.map(|v| v + 500.0), "{name} as {}", told.name());
            }
        }
    }

    #[test]
    fn a_grey_picture_with_the_name_of_a_pattern_stays_grey() {
        assert!(planes(Bayer::Rggb, SIZE, &mosaic(Bayer::Rggb, [9000.0; 3])).is_none());
        assert!(planes(Bayer::Rggb, SIZE, &vec![0.0; SIZE.0 * SIZE.1]).is_none());
    }

    #[test]
    fn a_part_of_the_sensor_can_begin_between_two_filters() {
        assert_eq!((named("rggb ", 1, 0), named("RGGB", 0, 1), named("RGGB", 3, 5)), (Some(Bayer::Grbg), Some(Bayer::Gbrg), Some(Bayer::Bggr)));
        assert_eq!((named("RGGB", 2, 4), named("TRUE", 0, 0)), (Some(Bayer::Rggb), None));
    }
}
