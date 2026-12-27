//! Measuring in the window: what is laid over a picture, drawn for the size it has on the screen (ADR 0030).

use anyhow::{ensure, Context, Result};
use disc_measure::{Body, North, Time, What, Words};
use serde::Deserialize;
use serde_json::{json, Value};
use sunlapse_core::canvas::Canvas;
use sunlapse_core::overlay::Laid;
use sunlapse_core::session::{Frame, Session};

/// The part of the picture that is shown, as parts of the whole: left, top, right, bottom. And how many pixels it has on the screen.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Shown {
    pub view: [f64; 4],
    pub width: u32,
    pub height: u32,
}

const NO: &str = "the edge of the disc was not found on this day, so nothing can be measured";

/// The layer as SVG, and what each mark says or why it is not there.
pub fn draw(s: &Session, canvas: Option<Canvas>, f: &Frame, laid: &Laid, shown: Shown) -> Result<Value> {
    ensure!(s.body().is_some(), "only the Sun and the Moon can be measured");
    let canvas = canvas.context(NO)?;
    let d = s.drawn(laid, &canvas, f).context(NO)?;
    let ([x0, y0, x1, _], (w, h)) = (shown.view, (canvas.size.w as f64, canvas.size.h as f64));
    ensure!(x1 > x0 && (16..=8192).contains(&shown.width) && (16..=8192).contains(&shown.height), "this part of the picture cannot be shown");
    let scene = d.scene.cut(x0 * w, y0 * h, shown.width as f64 / ((x1 - x0) * w));
    let (o, refused) = d.contents.overlay(&scene, shown.width, shown.height)?;
    let mut marks = vec![Value::Null; laid.marks.len()];
    for (mark, i) in d.contents.marks.iter().zip(&d.which) {
        marks[*i] = measured(&d.scene, &mark.what, &laid.contents.words);
        // where it is in this picture: it may have turned with the Sun
        marks[*i]["what"] = json!(mark.what);
    }
    refused.iter().for_each(|(n, e)| marks[d.which[*n]]["why"] = json!(e.to_string()));
    d.away.iter().for_each(|(i, e)| marks[*i] = json!({ "why": e.to_string() }));
    let missing: Vec<&str> = [
        ("time", laid.contents.time && !d.contents.time),
        ("north", laid.contents.north && !d.contents.north),
        ("grid", laid.contents.grid.is_some() && d.contents.grid.is_none()),
    ]
    .into_iter()
    .filter_map(|(name, is)| is.then_some(name))
    .collect();
    Ok(json!({ "svg": o.svg(), "marks": marks, "missing": missing, "disc": disc(&canvas) }))
}

/// The disc in the aligned picture, as parts of its width and height: the window turns the place of the mouse into units of the disc with it.
fn disc(c: &Canvas) -> Value {
    let (w, h) = (c.size.w as f64, c.size.h as f64);
    json!({ "x": c.middle.0 / w, "y": c.middle.1 / h, "r": c.radius / w, "width": w, "height": h })
}

fn measured(scene: &disc_measure::Scene, what: &What, words: &Words) -> Value {
    match scene.measure(what) {
        Ok(v) => json!({ "value": v, "label": v.label(scene.body, words) }),
        Err(e) => json!({ "why": e.to_string() }),
    }
}

/// One measurement while it is made. `laid` tells where north is.
pub fn measure(s: &Session, canvas: Option<Canvas>, f: &Frame, laid: &Laid, what: &What) -> Result<Value> {
    ensure!(s.body().is_some(), "only the Sun and the Moon can be measured");
    let scene = s.scene(&canvas.context(NO)?, f, laid.north, &laid.frame).context(NO)?;
    Ok(measured(&scene, what, &laid.contents.words))
}

/// What the window has to know to begin with.
pub fn about(s: &Session, canvas: Option<Canvas>) -> Value {
    let Some((body, c)) = s.body().zip(canvas) else { return Value::Null };
    json!({ "body": body, "disc": disc(&c), "utc": s.knows_utc(), "video": s.is_video_aligned(), "laid": s.laid(), "north": north(s), "lacks_field": s.lacks_field() })
}

/// Where north seems to be by how the Sun turned, to a few degrees: in a picture as in the sky, and in a mirrored one. Which of them it is
/// cannot be seen. `turned` is what has to be added for each frame.
fn north(s: &Session) -> Value {
    let Some((axis, first)) = s.axis.zip(s.frames.first()).filter(|_| s.knows_utc()) else { return Value::Null };
    let sky = Body::Sun.sky(Time(first.time));
    let of = |axis: f64, mirrored: bool| North::of_axis(axis, mirrored, &sky).turned(0.0).angle;
    let turned = (!s.turns()).then(|| s.frames.iter().map(|f| (f.roll * 100.0).round() / 100.0).collect::<Vec<_>>());
    json!({ "plain": of(axis + 180.0, false), "mirrored": of(axis, true), "turned": turned })
}
