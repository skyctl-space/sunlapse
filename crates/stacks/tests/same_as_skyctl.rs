//! The copy must measure and grade exactly like SkyCtl does.
#![cfg(unix)]

use skyctl_stack::{colour as their_colour, fits as their_fits, measure as theirs};
use sunlapse_stacks::{colour, fits, measure as ours};

const W: usize = 900;
const H: usize = 700;

/// A textured disc; `tiles` gives the squares of the stacker's grid different light, `shade` darkens one side.
fn disc(level: f32, noise: f32, shade: f32, tiles: f32, seed: u64) -> Vec<f32> {
    let mut s = seed;
    let mut random = move || {
        s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((s >> 33) as f32) / (1u64 << 31) as f32 - 0.5
    };
    let at = |x: usize, y: usize| ((x as f32 - W as f32 / 2.0).powi(2) + (y as f32 - H as f32 / 2.0).powi(2)).sqrt();
    let mut v = vec![0f32; W * H];
    for y in 0..H {
        for x in 0..W {
            let light = if at(x, y) < H as f32 * 0.45 { 1.0 } else { 0.05 };
            let texture = 1.0 + 0.05 * ((x as f32 / 5.0).sin() * (y as f32 / 7.0).cos());
            let tile = 1.0 + tiles * (((x / 72) * 7 + (y / 72) * 13) % 5) as f32;
            v[y * W + x] = level * light * texture * tile * (1.0 - shade * x as f32 / W as f32) * (1.0 + noise * random());
        }
    }
    v
}

#[test]
fn stacks_are_measured_and_graded_like_skyctl_does() {
    let mut pictures: Vec<Vec<f32>> = (0..6).map(|i| disc(0.5 + 0.01 * i as f32, 0.01, 0.0, 0.0, i)).collect();
    pictures.extend([
        disc(0.1, 0.01, 0.0, 0.0, 7),
        disc(0.3, 0.01, 0.0, 0.0, 8),
        disc(0.5, 0.2, 0.0, 0.0, 9),
        disc(0.5, 0.01, 0.7, 0.0, 10),
        disc(0.5, 0.01, 0.0, 0.04, 11),
        vec![0.0; W * H],
    ]);
    let mine: Vec<_> = pictures.iter().map(|p| ours::measure(W, H, p, None, false)).collect();
    let original: Vec<_> = pictures.iter().map(|p| theirs::measure(W, H, p, None, false)).collect();
    assert_eq!(serde_json::to_value(&mine).unwrap(), serde_json::to_value(&original).unwrap());
    assert!(mine[0].unwrap().quilt_img.is_some(), "the pictures are large enough for the tile measures");

    let mine = ours::grade_folder(&mine.iter().map(|m| ours::GradeInput { measure: *m, exposure_us: Some(500.0), gain: None }).collect::<Vec<_>>());
    let original =
        theirs::grade_folder(&original.iter().map(|m| theirs::GradeInput { measure: *m, exposure_us: Some(500.0), gain: None }).collect::<Vec<_>>());
    assert_eq!(serde_json::to_value(&mine).unwrap(), serde_json::to_value(&original).unwrap());
    let grades: std::collections::BTreeSet<_> = mine.iter().flatten().map(|g| g.grade).collect();
    assert!(grades.len() >= 4, "only {grades:?}");
}

#[test]
fn files_and_their_measurements_are_read_like_skyctl_does() {
    let dir = std::env::temp_dir().join(format!("sunlapse-same-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let picture = disc(0.5, 0.01, 0.0, 0.0, 1);
    let measured = theirs::measure(W, H, &picture, Some(0.9), false).unwrap();
    for float in [true, false] {
        let p = dir.join(format!("{float}.fits"));
        let scaled: Vec<f32> = picture.iter().map(|v| v * 40000.0).collect();
        their_fits::write(&p, W, H, &scaled, float, &theirs::cards(&measured)).unwrap();
        let (mine, original) = (fits::read_with_cards(&p).unwrap(), their_fits::read_with_cards(&p).unwrap());
        assert_eq!(mine, original);
        let (mine, original) = (ours::from_cards(&mine.3).unwrap(), theirs::from_cards(&original.3).unwrap());
        assert_eq!(serde_json::to_value(mine).unwrap(), serde_json::to_value(original).unwrap());
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_mosaic_gets_its_colors_like_skyctl_does() {
    let mosaic = disc(0.5, 0.1, 0.2, 0.0, 3);
    for name in ["RGGB", "GRBG", "GBRG", "BGGR"] {
        let (mine, original) = (colour::Bayer::from_name(name).unwrap(), their_colour::Bayer::from_name(name).unwrap());
        for c in 0..3 {
            assert_eq!(colour::channel_plane(&mosaic, W, H, mine, c), their_colour::channel_plane(&mosaic, W, H, original, c), "{name} {c}");
        }
    }
}
