# Measurements in the window, the videos and the stills

A proposal; nothing of it is wired in. The crate is [`disc-measure`](../crates/measure/README.md) (add it to `[workspace.dependencies]` with the first crate that uses it), the reasons are in [ADR 0030](adr/0030-measurements-and-the-earth-for-scale.md).

## The scene of a frame

`Canvas::of(&session)` has the middle and the radius of the disc in the aligned pictures; they are the same for all frames. The time is `frame.time`, which is seconds since 1970 in UTC, like `Time`.

```rust
let c = Canvas::of(&s).context("nothing is aligned yet")?;
let disc = Disc { x: c.middle.0, y: c.middle.1, r: c.radius };
let mut scene = Scene::new(Body::Sun, disc).at(Time(frame.time));
if let Some(n) = north { scene = scene.north(n) }
```

- `subject` decides between `Body::Sun` and `Body::Moon`. For planets it is not offered.
- In a solar eclipse the disc has to be that of the Sun.
- Pictures without times have a number instead of one. Then `at` must be left out: heights, the Earth, the scale and lengths still work.

## Calls for the window

Three calls fit the list in `crates/review/src/lib.rs`:

| Call | Gets | Gives |
|---|---|---|
| `overlay` | day, frame, `Contents`, the part that is shown, and its size on the screen | the SVG, and for each measurement its `Value` and label, or why not |
| `measure` | day, frame, one `What` | its `Value` and label, while the mouse is moving |
| `overlay_save` | day, `Contents`, north | what is saved now |

`overlay` is quick enough for every change: about 15 ms for `overlay` and `svg` together at 1802 x 1297 with everything on. The SVG has 100 to 340 kB; most of it is the grid and the outlines of letters. It goes into an element that lies over the picture and has the same size. When one zooms, the window asks again, with `Scene::cut(left, top, times)` for the part that is shown.

The window turns the place of the mouse into units of the disc and sends only those. A `Contents` is plain JSON:

```json
{"earth": {"at": [-0.59, -0.98], "moon": "beside"}, "heights": {}, "scale": true, "time": true,
 "marks": [{"kind": "height", "top": [-0.838, -0.677], "name": "Prominence"},
           {"kind": "surface", "from": [-0.356, -0.701], "to": [0.240, -0.408]}]}
```

Suggested tools, simplest first: the Earth, to be moved with the mouse; heights on and off; scale and time on and off; *Height* (one click on the top); *Distance* (two); *Path* and *Area* (several); *Place* and the grid, which need north. A `Refusal` reads as a sentence and can be shown as it is.

## Saving in the session

A new field with a default, so that older sessions are read as before:

```rust
#[serde(default, skip_serializing_if = "Option::is_none")]
pub overlay: Option<Laid>,

pub struct Laid {
    pub contents: Contents,
    /// The frame whose orientation the places have, and its time.
    pub frame: String,
    pub time: f64,
    pub north: Option<North>,
}
```

**A new alignment** can change the crop, the middle and the radius in pixels. Places in units of the disc are not touched by that. One thing can still change: the pictures as a whole are turned when another frame comes first, when the turning of the field is measured again, or when the meridian flip is corrected by hand. So the places are kept in the orientation of one frame's **stack**, which never changes. A stack is the aligned picture turned clockwise by the frame's `roll`, and by 180° if it has `rotate`. So the places are turned by that before they are saved, and by as much the other way after they are loaded, with the values the frame has then:

```rust
/// Clockwise by some degrees; y goes down.
fn turned(p: At, by: f64) -> At {
    let (s, c) = by.to_radians().sin_cos();
    [p[0] * c - p[1] * s, p[0] * s + p[1] * c]
}
let turn = f.roll + if f.rotate { 180.0 } else { 0.0 };
// to save: turned(p, turn), to use: turned(p, -turn)
```

`North::angle` and `Ellipse::turn` get the same number of degrees added or taken away, as do the directions in `Heights::numbers` and `WithMoon::Away`, if they are to stay with the picture. The sign of `roll` was read from the comments in `session.rs` and at `limb_align::turned`, not tried: a test with a turned frame should come with this.

Overlays change no picture of a day, so they must stay out of the keys of the stages (`Session::wanted`): moving the Earth must not make the day out of date.

## Where north is

Only the grid, coordinates and the two arrows need it. It is two things: an angle, and whether the picture is mirrored.

- **Mirrored** belongs to the telescope. A star diagonal mirrors, and so do some solar telescopes: the H-alpha pictures that were tried are mirrored, the ones of the Moon from another telescope are not. Ask once and remember it with the equipment, not with the day.
- **The angle** changes when the camera is turned, and with an alt-azimuth mount all the time.

Ways to get the angle, in the order in which I would build them:

1. The person turns the grid with the mouse until it fits, beside a public picture of the same day (GONG, SDO). This needs no network in SunLapse and helps for the mirroring too.
2. SunLapse compares with a picture of [GONG](https://gong2.nso.edu/) by itself. This was tried by hand on three days: turning both to the same size and trying all angles, with and without a mirror, gave a clear peak (correlation 0.43 and 0.59 where it was noted) and coordinates within 2° of NOAA's. It asks a server for a picture, so it must be a button, never automatic.
3. From the turning of the Sun in the day's own frames. A simple version was wrong by 2° to 13°. Not good enough yet.

## Into the video copies

`Export::cut` in `crates/tools/src/export.rs` has the part of the picture and where it goes in the video. That makes the scene and the size:

```rust
let Cut { from: [x, y, cw, _], to: [px, py, sw, _] } = export.cut(w, h);
let k = sw as f64 / cw as f64;
let scene = scene.cut(x as f64 - px as f64 / k, y as f64 - py as f64 / k, k);
let (o, _) = contents.overlay(&scene, export.width, export.height)?;
let layer = o.rgba(1.0);
```

Write `layer` as a PNG and give it to ffmpeg as a further `-i`. In `filter()`, before the logo and after `setsar=1`:

```text
[v];[1:v]format=rgba,scale=out_color_matrix=bt709:out_range=tv,format=yuva444p[o];[v][o]overlay=0:0:format=yuv444p10
```

The alpha is straight, not multiplied, which is what `overlay` expects. This was tried on one frame: the layer lies on the same pixels as in the still. The logo's input is then `[2:v]`.

**What changes during the video.** Most of it does not: the Earth, circles, scale, edge, names, `Grid::Middle`. Three things do.

| | How |
|---|---|
| The time | a layer of its own |
| Places, lengths and areas on the disc, `Grid::Surface` | they move with the Sun, about 3° or 66 pixels in the middle in 5.6 hours: `Scene::follow` for each point, from `Laid::time` to the time of the frame. It needs north; without it, show them only near their frame |
| The height of a prominence | it holds for one frame. Show it only near that frame, or leave it out of videos |

For these make one PNG for each frame of the video, and hand them to ffmpeg as a list, as `render.rs` does with the pictures (`ffconcat`, the same duration for each). A layer takes about 0.15 s at 1802 x 1297 and 0.4 s at twice that, on one core, and can be made in parallel. A PNG has about 0.4 MB, so 500 frames are 200 MB for the time of the export; they belong beside the export, on the disk of the sessions. If only the time changes, a layer as high as one line of text is enough.

Two steps make sense: first one layer that stands still, without the time and without marks on the disc; then the list.

## Into the stills

`crates/tools/src/pictures.rs` puts the logo on finished pictures as 16 bits with a strength per pixel (`Logo`). The layer is the same kind of thing: 8 bits and a strength, for the whole picture at 0, 0. Use the scene of that frame, with `Scene::cut` if a part is exported. The rule for the logo holds here as well: only on *Finished* pictures, never on linear data for other programs. The full video of the day stays without it, too; it is what everything else is made from.

## What to decide

- Whether an overlay belongs to a day, or whether its style (Earth, rulers, scale, size of the texts) is remembered for the next day like the export's settings. I would remember the style and keep the marks with the day.
- Whether *One still* gets the overlay by default when one is on the screen. I would say yes: one exports what one sees.
