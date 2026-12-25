//! What the pictures show. The Sun, the Moon and the planets differ in what their edge looks like, in what may change over a day without
//! being a fault, and in how they are shown (ADR 0020).

use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};
use sunlapse_stacks::measure::Measure;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Subject {
    #[default]
    Sun,
    Moon,
    Planet,
}

/// Names in some languages, as people give them to files and folders.
const PLANETS: [&str; 18] = [
    "jupiter", "jup", "saturn", "saturne", "saturno", "sat", "venus", "uranus", "urano", "neptune", "neptun", "neptuno", "mercury", "mercure",
    "mercurio", "merkur", "marte", "planet",
];
const MOONS: [&str; 7] = ["moon", "lunar", "luna", "lune", "mond", "eclipselunar", "lua"];
const SUNS: [&str; 6] = ["sun", "solar", "sol", "soleil", "sonne", "solex"];

impl Subject {
    pub const ALL: [Subject; 3] = [Subject::Sun, Subject::Moon, Subject::Planet];

    pub fn parse(s: &str) -> Result<Subject> {
        match s {
            "sun" => Ok(Subject::Sun),
            "moon" => Ok(Subject::Moon),
            "planet" => Ok(Subject::Planet),
            _ => bail!("\"{s}\" is not sun, moon or planet"),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Subject::Sun => "sun",
            Subject::Moon => "moon",
            Subject::Planet => "planet",
        }
    }

    /// In a sentence.
    pub fn called(self) -> &'static str {
        match self {
            Subject::Sun => "the Sun",
            Subject::Moon => "the Moon",
            Subject::Planet => "the planet",
        }
    }

    /// From names of files and folders. A planet's name counts most: recorders keep the name of the last session, which was often the Sun.
    pub fn named(texts: &[String]) -> Option<Subject> {
        let words: Vec<String> =
            texts.iter().flat_map(|t| t.split(|c: char| !c.is_alphabetic())).filter(|w| !w.is_empty()).map(str::to_lowercase).collect();
        let any = |names: &[&str]| words.iter().any(|w| names.iter().any(|n| w == n || n.len() >= 6 && w.starts_with(n)));
        [(&PLANETS[..], Subject::Planet), (&MOONS, Subject::Moon), (&SUNS, Subject::Sun)]
            .into_iter()
            .find(|(names, _)| any(names))
            .map(|x| x.1)
            // in French it is also a month
            .or_else(|| any(&["mars"]).then_some(Subject::Planet))
    }
}

/// A part of a picture: left, top, right and bottom, the last two not included.
#[derive(Clone, Copy, Debug)]
pub struct Part(pub usize, pub usize, pub usize, pub usize);

impl Part {
    /// The square around a place, as far as it is in the picture.
    pub fn around(w: usize, h: usize, x: f64, y: f64, half: f64) -> Part {
        let cut = |v: f64, n: usize| v.clamp(0.0, n as f64) as usize;
        Part(cut(x - half, w), cut(y - half, h), cut(x + half + 1.0, w), cut(y + half + 1.0, h))
    }
}

/// What the sky has in a picture: nearly the darkest value.
pub fn sky(d: &[f32]) -> f32 {
    let mut v: Vec<f32> = d.iter().step_by(d.len() / 100_000 + 1).copied().filter(|v| v.is_finite()).collect();
    if v.is_empty() {
        return 0.0;
    }
    let k = v.len() / 100;
    *v.select_nth_unstable_by(k, f32::total_cmp).1
}

/// What most of a picture has that shows a small planet: the middle of its darker half.
pub fn usual_sky(d: &[f32]) -> f64 {
    let mut v: Vec<f32> = d.iter().step_by(d.len() / 100_000 + 1).copied().filter(|v| v.is_finite()).collect();
    if v.is_empty() {
        return 0.0;
    }
    let k = v.len() / 4;
    *v.select_nth_unstable_by(k, f32::total_cmp).1 as f64
}

/// How bright the lit part is in red, green and blue, for `light` that is the mean of the three planes in `d`.
pub fn tint(d: &[f32], light: &[f32], top: f32) -> Option<[f64; 3]> {
    let n = light.len();
    let floor = 0.5 * top;
    let lit: Vec<usize> = (0..n).filter(|i| light[*i] > floor).collect();
    let of = |p: usize| {
        let plane = &d[p * n..(p + 1) * n];
        lit.iter().map(|i| plane[*i] as f64).sum::<f64>() / lit.len() as f64 - sky(plane) as f64
    };
    (d.len() == 3 * n && !lit.is_empty()).then(|| [of(0), of(1), of(2)]).filter(|t| t.iter().all(|v| *v > 0.0))
}

/// A planet as it is known.
struct World {
    names: &'static [&'static str],
    /// How much of the sunlight it sends back in red, green and blue: the geometric albedos at 616, 530 and 460 nm, where color cameras see
    /// best. From table 7 of A. Mallama, B. Krobusek and H. Pavlov, "Comprehensive wide-band magnitudes and albedos for the planets", Icarus
    /// 282 (2017); green and blue lie between two of its bands.
    color: [f64; 3],
    turning: Option<Turning>,
}

/// How a planet turns, if one can see it turn: not those whose clouds show nothing, nor Saturn, whose rings do not turn with it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Turning {
    /// The hours of one turn, for the features one sees.
    pub hours: f64,
    /// How much shorter the radius to the poles is.
    pub flat: f64,
}

const fn world(names: &'static [&'static str], color: [f64; 3]) -> World {
    World { names, color, turning: None }
}

const WORLDS: [World; 7] = [
    // the middle of system I (9 h 50.5 min) and system II (9 h 55.7 min)
    World { turning: Some(Turning { hours: 9.885, flat: 0.0649 }), ..world(&["jupiter", "jup"], [0.575, 0.530, 0.482]) },
    world(&["saturn", "saturne", "saturno", "sat"], [0.618, 0.482, 0.396]),
    World { turning: Some(Turning { hours: 24.623, flat: 0.0059 }), ..world(&["mars", "marte"], [0.245, 0.154, 0.102]) },
    world(&["venus"], [0.712, 0.682, 0.662]),
    world(&["mercury", "mercure", "mercurio", "merkur"], [0.169, 0.139, 0.120]),
    world(&["uranus", "urano"], [0.355, 0.507, 0.560]),
    world(&["neptune", "neptun", "neptuno"], [0.307, 0.466, 0.545]),
];

/// The planet that one of these texts names; the first one counts most.
fn world_of(texts: &[String]) -> Option<&'static World> {
    let named = |t: &String| {
        let words: Vec<String> = t.split(|c: char| !c.is_alphabetic()).map(str::to_lowercase).collect();
        WORLDS.iter().find(|p| words.iter().any(|w| p.names.iter().any(|n| w == n || n.len() >= 6 && w.starts_with(n))))
    };
    texts.iter().find_map(named)
}

/// The color a planet has as a whole on a screen, if one of these texts names it. The values of a stack are shown as they are, while a screen
/// expects them raised to 1 / 2.2: without that, a color would look much stronger than it is.
pub fn color_of(texts: &[String]) -> Option<[f64; 3]> {
    world_of(texts).map(|w| w.color.map(|v| v.powf(1.0 / 2.2)))
}

/// The name of the planet that one of these texts names.
pub fn planet_in(texts: &[String]) -> Option<String> {
    let name = world_of(texts)?.names[0];
    Some(name[..1].to_uppercase() + &name[1..])
}

/// What a folder of SkyCtl's shows by its name, `jupiter_ASI533MC-Pro_C11`: "Jupiter". Only its first word tells, since the rest can have the
/// name of another session. None for darks, test pictures and the like.
pub fn title_in(folder: &str) -> Option<String> {
    let first = folder.split('_').next().unwrap_or_default().to_lowercase();
    // older versions of SkyCtl put a session with a lane for the prominences directly into the day
    if first.starts_with("sun") || first == "prominence" {
        return Some("Sun".into());
    }
    let first = [first];
    match Subject::named(&first)? {
        Subject::Sun => Some("Sun".into()),
        Subject::Moon => Some("Moon".into()),
        Subject::Planet => planet_in(&first).or_else(|| Some("Planet".into())),
    }
}

pub fn turning_of(texts: &[String]) -> Option<Turning> {
    world_of(texts)?.turning
}

/// What the three colors have to be multiplied by. Color cameras see most in green, and stacking programs leave that as it is. The Sun and
/// the Moon become grey. A planet gets its `known` color; if it is not known which one it is, only the green is brought to the middle of the
/// other two, or Mars would become grey.
pub fn balance(tint: [f64; 3], subject: Subject, known: Option<[f64; 3]>) -> [f64; 3] {
    let [r, g, b] = tint;
    let gains = match (subject, known) {
        (Subject::Planet, Some(k)) => [k[0] / r, k[1] / g, k[2] / b],
        (Subject::Planet, None) => [1.0, (r + b) / 2.0 / g, 1.0],
        _ => [1.0 / r, 1.0 / g, 1.0 / b],
    };
    // the brightness stays
    let k = (r + g + b) / (gains[0] * r + gains[1] * g + gains[2] * b);
    gains.map(|v| (v * k * 1000.0).round() / 1000.0)
}

/// Measures the lit part of a disc that has sky, night or a shadow around it: `measure::measure` takes everything for the disc that is half
/// as bright as most of the picture, which is the sky when the disc is small. Also gives the brightness that only the brightest spots
/// exceed. `r` is about the size of the lit part.
pub fn measure(w: usize, d: &[f32], part: Part, sky: f32, r: f64) -> Option<(Measure, f32)> {
    let Part(x0, y0, x1, y1) = part;
    let at = |x: usize, y: usize| d[y * w + x] - sky;
    let mut all: Vec<f32> = (y0..y1).flat_map(|y| (x0..x1).map(move |x| (x, y))).map(|(x, y)| at(x, y)).filter(|v| v.is_finite()).collect();
    if all.len() < 100 {
        return None;
    }
    let mut nth = |q: f64| {
        let k = ((all.len() - 1) as f64 * q) as usize;
        *all.select_nth_unstable_by(k, f32::total_cmp).1
    };
    let top = nth(0.995);
    let floor = 0.3 * top;
    let mut lit: Vec<f32> = all.into_iter().filter(|v| *v > floor).collect();
    if top <= 0.0 || lit.len() < 50 {
        return None;
    }
    let k = lit.len() / 2;
    let level = *lit.select_nth_unstable_by(k, f32::total_cmp).1 as f64;
    let peak = {
        let k = ((lit.len() - 1) as f64 * 0.998) as usize;
        *lit.select_nth_unstable_by(k, f32::total_cmp).1
    };
    // away from the edge, or its steepness would count as sharpness
    let e = ((r / 4.0) as usize).clamp(3, 8);
    let blurred = |x: usize, y: usize| {
        let row = |y: usize| at(x - 1, y) + 2.0 * at(x, y) + at(x + 1, y);
        (row(y - 1) + 2.0 * row(y) + row(y + 1)) / 16.0
    };
    let (mut detail, mut grain, mut n) = (0f64, 0f64, 0f64);
    for y in y0.max(e)..y1.min(d.len() / w - e) {
        for x in x0.max(e)..x1.min(w - e) {
            if [(x, y), (x - e, y), (x + e, y), (x, y - e), (x, y + e)].iter().any(|p| at(p.0, p.1) <= floor) {
                continue;
            }
            let b = blurred(x, y);
            detail += (4.0 * b - blurred(x - 2, y) - blurred(x + 2, y) - blurred(x, y - 2) - blurred(x, y + 2)).powi(2) as f64;
            grain += (at(x, y) - b).powi(2) as f64;
            n += 1.0;
        }
    }
    let of = |sum: f64| if n > 0.0 { sum / n / (level * level) } else { 0.0 };
    let m = Measure {
        level,
        sharp: of(detail),
        noise: of(grain).sqrt(),
        gradient: 0.0,
        masked: false,
        kept_brightness_rel: None,
        quilt: None,
        quilt_raw: None,
        quilt_img: None,
        border: None,
        grid: None,
        border_img: None,
    };
    Some((m, peak + sky))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_tell_what_is_in_the_pictures() {
        let n = |t: &[&str]| Subject::named(&t.iter().map(|t| t.to_string()).collect::<Vec<_>>());
        assert_eq!(n(&["AS_P15", "saturn_ASI533MC-Pro_C11", "burst_025359Z_Sun-22-11-Take4_b001"]), Some(Subject::Planet));
        assert_eq!(n(&["2026-01-03-0412_3-DD-Jup"]), Some(Subject::Planet));
        assert_eq!(
            (n(&["lunar eclipse"]), n(&["Sun numbered"]), n(&["mars 2026", "soleil"])),
            (Some(Subject::Moon), Some(Subject::Sun), Some(Subject::Sun))
        );
        assert_eq!((n(&["Mars"]), n(&["solution", "satisfied", "2026"])), (Some(Subject::Planet), None));
    }

    #[test]
    fn a_green_cast_is_taken_away() {
        let close = |a: [f64; 3], b: [f64; 3]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.002);
        let t = [0.5, 0.8, 0.4];
        let even = balance(t, Subject::Moon, None);
        assert!(close([0, 1, 2].map(|i| t[i] * even[i]), [1.7 / 3.0; 3]));
        // whatever the camera saw, Jupiter gets the color it has
        let jupiter = color_of(&["2026-12-24".into(), "Jupiter-Christmas-transit".into(), "sat".into()]).unwrap();
        assert!(turning_of(&["Jup".into()]).is_some() && turning_of(&["Saturn".into()]).is_none());
        let k = balance(t, Subject::Planet, Some(jupiter));
        assert!((t[0] * k[0] / (t[1] * k[1]) - 1.038).abs() < 0.005 && (t[2] * k[2] / (t[1] * k[1]) - 0.958).abs() < 0.005, "{k:?}");
        assert!(color_of(&["saturday".into(), "the Moon".into()]).is_none());
        let p = balance(t, Subject::Planet, None);
        assert!((p[0] - p[2]).abs() < 1e-9 && (p[1] * 0.8 / (p[0] * 0.45) - 1.0).abs() < 0.005, "{p:?}");
        // half sky with an offset, half lit
        let d: Vec<f32> = t.iter().flat_map(|v| (0..200).map(move |i| 0.1 + if i < 100 { 0.0 } else { *v as f32 })).collect();
        let light: Vec<f32> = (0..200).map(|i| (d[i] + d[200 + i] + d[400 + i]) / 3.0).collect();
        assert!(close(tint(&d, &light, 0.66).unwrap(), t));
    }

    #[test]
    fn a_small_disc_in_a_large_sky_is_measured() {
        let (w, h, r) = (300, 200, 12.0);
        let make = |level: f32, detail: f32| -> Vec<f32> {
            (0..w * h)
                .map(|i| {
                    let (x, y) = ((i % w) as f64 - 150.0, (i / w) as f64 - 90.0);
                    0.01 + if x.hypot(y) < r { level * (1.0 + detail * (x as f32 * 1.2).sin()) } else { 0.0 }
                })
                .collect()
        };
        let m = |d: &[f32]| measure(w, d, Part::around(w, h, 150.0, 90.0, 20.0), sky(d), r).unwrap();
        let (soft, sharp, dim) = (m(&make(0.5, 0.02)), m(&make(0.5, 0.06)), m(&make(0.25, 0.02)));
        assert!((soft.0.level - 0.5).abs() < 0.02 && (dim.0.level - 0.25).abs() < 0.01);
        assert!(sharp.0.sharp > 5.0 * soft.0.sharp && (dim.0.sharp / soft.0.sharp - 1.0).abs() < 0.05);
        assert!((soft.1 - 0.52).abs() < 0.01);
        assert!(measure(w, &vec![0.0; w * h], Part(0, 0, w, h), 0.0, r).is_none());
    }
}
