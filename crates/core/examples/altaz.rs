//! Makes the stacks of a day at an alt-azimuth mount, to try the derotation: the whole disc, turning as the sky does over the camera, with
//! wandering, seeing and some clouds. `truth.csv` says how each picture is turned.
//!
//! cargo run --release -p sunlapse-core --example altaz -- FOLDER [FRAMES] [LATITUDE]
//! Then: sunlapse run 2026-06-21 --source FOLDER

use disc_roll::fake::{Shot, Sun};
use rayon::prelude::*;
use std::path::PathBuf;

/// The angle between north and up at the Sun's place, in degrees.
fn parallactic(unix: f64, latitude: f64, longitude: f64) -> f64 {
    let (ra, dec) = skyctl_tracking::solar::sun_equatorial(unix);
    let h = ((skyctl_tracking::solar::local_sidereal_hours(unix, longitude) - ra) * 15.0).to_radians();
    let (lat, dec) = (latitude.to_radians(), dec.to_radians());
    h.sin().atan2(lat.tan() * dec.cos() - dec.sin() * h.cos()).to_degrees()
}

fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let root = PathBuf::from(args.next().ok_or_else(|| anyhow::anyhow!("altaz FOLDER [FRAMES] [LATITUDE]"))?);
    let n: usize = args.next().map_or(Ok(160), |v| v.parse())?;
    let latitude: f64 = args.next().map_or(Ok(40.0), |v| v.parse())?;
    let date = "2026-06-21";
    let dir = root.join("stacks").join(date).join("Sun");
    std::fs::create_dir_all(&dir)?;

    let first = chrono::NaiveDate::from_ymd_opt(2026, 6, 21).unwrap().and_hms_opt(8, 0, 0).unwrap().and_utc();
    let hours = 8.0;
    let sun = Sun { seed: 5, north: 12.0, lean: 2.0, structure: 1.0 };
    let start = parallactic(first.timestamp() as f64, latitude, 0.0);
    let rows: Vec<anyhow::Result<String>> = (0..n)
        .into_par_iter()
        .map(|i| {
            let t = hours * i as f64 / (n - 1).max(1) as f64;
            let at = first + chrono::Duration::seconds((t * 3600.0).round() as i64);
            let roll = parallactic(at.timestamp() as f64, latitude, 0.0) - start;
            let k = i as f64;
            let shot = Shot {
                w: 1400,
                h: 1240,
                x: 700.0 + 14.0 * (k * 0.21).sin() + 6.0 * (k * 1.7).sin(),
                y: 615.0 + 10.0 * (k * 0.13).cos() + 5.0 * (k * 2.3).sin(),
                r: 540.0,
                roll,
                hours: t,
                blur: 0.9 + 0.7 * (k * 0.9).sin().powi(2) + 0.6 * (t / hours - 0.5).abs(),
                noise: 0.008,
                seed: 1000 + i as u32,
            };
            let mut data = sun.shot(&shot);
            // a cloud passes in the afternoon
            let cloud = if (0.62..0.66).contains(&(t / hours)) { 0.45 } else { 1.0 };
            data.iter_mut().for_each(|v| *v = (*v * 0.7 * cloud).clamp(0.0, 1.0));
            let clock = at.format("%H%M%S");
            let card = |k: &str, v: String| (k.to_string(), v, String::new());
            let cards = [
                card("DATE-OBS", format!("'{}'", at.format("%Y-%m-%dT%H:%M:%S"))),
                card("EXPTIME", "0.007".into()),
                card("GAIN", "71".into()),
                card("KEPTBRIT", "0.999".into()),
            ];
            sunlapse_stacks::fits::write(&dir.join(format!("stack_burst_{clock}_Sun_b{i:03}.fits")), shot.w, shot.h, &data, true, &cards)?;
            Ok(format!("{clock},{roll:.4}\n"))
        })
        .collect();
    let rows = rows.into_iter().collect::<anyhow::Result<String>>()?;
    std::fs::write(root.join("truth.csv"), format!("clock,degrees\n{rows}"))?;
    println!("{n} stacks in {}", dir.display());
    Ok(())
}
