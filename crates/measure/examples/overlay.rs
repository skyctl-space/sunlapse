//! Lays measurements over a finished picture:
//!
//! ```text
//! cargo run --release -p disc-measure --example overlay -- picture.jpeg job.json out.png [out.svg]
//! ```
//!
//! The job says where the disc is, when the picture was taken (seconds since 1970, UTC), where north is, and what to draw:
//!
//! ```json
//! {"body": "sun", "disc": {"x": 1286, "y": 1390, "r": 1226.4}, "time": 1797608284, "north": {"angle": -107, "mirrored": true},
//!  "part": [0, 0, 900, 700], "times": 2, "contents": {"earth": {"at": [0.6, -0.9]}, "heights": {}, "scale": true}}
//! ```

use disc_measure::{Body, Contents, Disc, North, Scene, Time};
use image::imageops::FilterType;
use serde::Deserialize;

#[derive(Deserialize)]
struct Job {
    #[serde(default)]
    body: Body,
    disc: Disc,
    time: Option<Time>,
    north: Option<North>,
    /// Left, top, width and height of the part that is shown, and how many times larger.
    part: Option<[u32; 4]>,
    #[serde(default = "one")]
    times: f64,
    /// Instead: a place in units of the disc as from straight above, and how many km the square picture is wide.
    above: Option<([f64; 2], f64)>,
    #[serde(default)]
    contents: Contents,
}

fn one() -> f64 {
    1.0
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [picture, job, out, ..] = &args[..] else { return Err("give a picture, a job and a file for the result".into()) };
    let job: Job = serde_json::from_slice(&std::fs::read(job)?)?;
    let mut to = image::open(picture)?.to_rgb8();
    let mut scene = Scene { sky: None, north: job.north, ..Scene::new(job.body, job.disc) };
    if let Some(t) = job.time {
        scene = scene.at(t);
    }
    if let Some((at, km)) = job.above {
        const SIDE: u32 = 900;
        let map = scene.above(at, km, SIDE as usize)?;
        let mut o = image::RgbImage::new(SIDE, SIDE);
        for (p, from) in o.pixels_mut().zip(map) {
            if let Some(c) = from.and_then(|f| image::imageops::interpolate_bilinear(&to, f[0] as f32, f[1] as f32)) {
                *p = c;
            }
        }
        return Ok(o.save(out)?);
    }
    if job.part.is_some() || job.times != 1.0 {
        let [x, y, w, h] = job.part.unwrap_or([0, 0, to.width(), to.height()]);
        scene = scene.cut(x as f64, y as f64, job.times);
        let size = |v: u32| (v as f64 * job.times).round() as u32;
        to = image::imageops::resize(&*image::imageops::crop_imm(&to, x, y, w, h), size(w), size(h), FilterType::CatmullRom);
    }
    if let Some(s) = &scene.sky {
        println!("{s:#?}\n{:.2} arcseconds per pixel", scene.arcseconds_per_pixel().unwrap_or(0.0));
    }
    println!("{:.1} km per pixel", scene.km_per_pixel());
    for m in &job.contents.marks {
        match scene.measure(&m.what) {
            Ok(v) => println!("{:?}: {v:?}", m.what),
            Err(e) => println!("{:?}: {e}", m.what),
        }
    }
    let (over, _) = job.contents.overlay(&scene, to.width(), to.height())?;
    let rgba = over.rgba(1.0).ok_or("this size is not possible")?;
    for (p, o) in to.pixels_mut().zip(rgba.data.as_chunks::<4>().0) {
        let a = o[3] as f32 / 255.0;
        p.0.iter_mut().zip(o).for_each(|(v, o)| *v = (*v as f32 * (1.0 - a) + *o as f32 * a).round() as u8);
    }
    to.save(out)?;
    if let Some(svg) = args.get(3) {
        std::fs::write(svg, over.svg())?;
    }
    Ok(())
}
