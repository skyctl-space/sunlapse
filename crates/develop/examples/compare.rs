//! Compares our sharpening and color with what ImPPG and PixInsight made of the same frames:
//! `compare SESSION IMPPG.xml LOOK.xpsm [EVERY]`. It only reads. Used to check a change of the image code against a session of version 0.1.

use std::path::Path;
use std::time::Instant;
use sunlapse_develop::{Color, Sharpening};

fn differences(name: &str, a: &[f32], b: &[f32], w: usize) {
    let h = a.len() / w;
    // the outermost pixels are guesses in every program
    let inside = |i: &usize| (8..w - 8).contains(&(i % w)) && (8..h - 8).contains(&(i / w));
    let mut d: Vec<f32> = (0..a.len()).filter(inside).map(|i| (a[i] - b[i]).abs() * 255.0).collect();
    let mean = d.iter().sum::<f32>() / d.len() as f32;
    d.sort_by(f32::total_cmp);
    let at = |q: f64| d[((d.len() - 1) as f64 * q) as usize];
    println!("  {name}: of 255 levels, mean {mean:.3}, median {:.3}, 99% {:.2}, 99.9% {:.2}, most {:.2}", at(0.5), at(0.99), at(0.999), at(1.0));
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (dir, every) = (Path::new(&a[0]), a.get(3).map_or(96, |n| n.parse().unwrap()));
    let sharp = Sharpening::read(Path::new(&a[1])).unwrap();
    let color = Color::read(Path::new(&a[2]), None).unwrap();
    println!("left out: {:?} {:?}", sharp.left_out, color.left_out);
    let mut files: Vec<_> =
        std::fs::read_dir(dir.join("aligned")).unwrap().map(|e| e.unwrap().path()).filter(|p| p.extension().is_some_and(|e| e == "fit")).collect();
    files.sort();
    for f in files.iter().skip(every / 2).step_by(every) {
        let name = f.file_stem().unwrap().to_string_lossy().to_string();
        let (w, h, d) = sunlapse_stacks::fits::read(f).unwrap();
        let t = Instant::now();
        let mine = sharp.settings.apply(&d, w, h);
        let sharpening = t.elapsed();
        let read = |p: std::path::PathBuf| sunlapse_stacks::fits::read(&p).unwrap().2.iter().map(|v| v / 65535.0).collect::<Vec<f32>>();
        let theirs = read(dir.join("calibrated").join(format!("{name}_out.fit")));
        // ImPPG writes no ROWORDER; the aligned file may have one
        let flip = |d: &[f32]| d.chunks(w).rev().flatten().copied().collect::<Vec<f32>>();
        let theirs = if sum(&mine, &theirs) < sum(&mine, &flip(&theirs)) { theirs } else { flip(&theirs) };
        println!("{name} {w} x {h}");
        differences("sharpened", &mine, &theirs, w);
        let t = Instant::now();
        let rgb = color.settings.apply(&theirs, w, h);
        println!("  sharpening {sharpening:.0?}, color {:.0?}", t.elapsed());
        let bytes = std::fs::read(dir.join("processed").join(format!("{name}_out.jpeg"))).unwrap();
        let ref_rgb = jpeg_decoder::Decoder::new(&bytes[..]).decode().unwrap();
        let part = |d: &[u8], c: usize| d.iter().skip(c).step_by(3).map(|v| *v as f32 / 255.0).collect::<Vec<f32>>();
        for (c, n) in ["red", "green", "blue"].iter().enumerate() {
            let (a, b) = (part(&rgb, c), part(&ref_rgb, c));
            let b = if sum(&a, &b) < sum(&a, &flip(&b)) { b } else { flip(&b) };
            differences(n, &a, &b, w);
        }
        let whole = color.settings.apply(&mine, w, h);
        let (a, b) = (part(&whole, 1), part(&ref_rgb, 1));
        let b = if sum(&a, &b) < sum(&a, &flip(&b)) { b } else { flip(&b) };
        differences("both, green", &a, &b, w);
    }
}

fn sum(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(a, b)| (a - b).abs()).sum()
}
