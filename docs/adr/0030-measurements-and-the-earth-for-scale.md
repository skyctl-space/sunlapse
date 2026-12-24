# 30. Measurements and the Earth for scale are a layer over the picture

- Status: Proposed
- Date: 2026-12-24

## Context

A prominence says little to people until the Earth is beside it. [LuSol-3D](https://web.archive.org/web/20220526055901/http://www-old.astro-gresivaudan.fr/logiciels/lusol3d/), a free Java program, is used for that: it lays the Earth to scale, circles for the height of prominences and rulers over a picture. It works on one picture after another, its page is gone, and its code was never published. SunLapse already knows most of what is needed: it has fitted the edge of every frame, it knows the time, and the aligned disc lies at the same place in all of them.

## Decision

**A crate of its own, `disc-measure`, that knows nothing of SunLapse.** It gets a disc, a time and the direction of north. It is written from published astronomy. LuSol's program was not loaded, and its pictures and texts were not used; only its functions, as they are publicly described, were taken as a list of wishes. The [README](../../crates/measure/README.md) compares them.

**All places are in units of the disc:** from its middle, with its radius as 1. They fit the aligned picture, a part of it, a video of any size, and a picture that was aligned anew.

**The layer is data first.** `Contents` is what somebody wants to see, `Overlay` is lines, circles, texts and globes for a picture of one size. SVG and pixels are both made from that, with the same outlines, also those of the letters. So the window shows what the video will have, and no font has to be installed.

**It is made anew for each size, never scaled.** A label that was placed for the whole picture would be cut off or tiny in a part of it. The labels look for a place where they cover nothing.

**It says no instead of a silly number.** Near the edge a pixel is tens of thousands of kilometers long. More than 80° from the middle nothing is measured on the surface. Every number comes with the error of one pixel and is rounded to it.

**From the middle of the Earth.** For the Sun the place of the observer does not matter. For the Moon it matters up to 1° for coordinates. That is not worth asking people where they live, and storing it. Kilometers are not affected.

**The Earth is drawn from Natural Earth,** which is in the public domain, as outlines of 21 kB. A photo from NASA would also be free, but it is large or blurred, and shows one side only. The letters are 39 kB of Inter, whose license permits it.

## How it was checked

- Position, tilt and longitude of the Sun and the Moon with Meeus' worked examples and with JPL Horizons on 115 dates: within 0.03° at worst.
- Lengths, areas and heights on made-up discs, where the answer is known: to nine digits for lengths and 0.002 % for areas.
- A picture of 18 December 2026: north was found by comparing it with one that the GONG network took 18 seconds later. The two active regions in it then came out at N12.6 L288.5 and S18.5 L314.7. NOAA lists them at N14 L289 and S18 L316, in whole degrees for the middle of the group.
- A stack of the Moon: seven craters are within 0.1° of their latitudes, and 0.3° to 0.6° beside their longitudes, which is what the place of the observer makes.
- SVG and pixels are the same picture: WebKit's drawing differs from ours by 6 of 255 on the lines, mostly from the resampling for the comparison.
- The layer was put over a frame with ffmpeg as the export does it with a logo, and lies on the same pixels.

## Alternatives considered

- **In the window only,** with SVG and JavaScript: the videos and the command line would need it a second time.
- **ffmpeg's `drawtext`:** it needs fonts, cannot draw circles or globes, and looks different from the window.
- **Turning the globe in 3D, and pictures for red and cyan glasses,** as in LuSol: nice, but not a layer over a video. `Scene::above` has the useful half of it, a place seen from straight above.
- **The height of a mountain from its shadow:** LuSol is not described as doing it. It needs the end of the shadow on level ground, and in most of our pictures the Moon is not seen that closely.
- **Finding north from the turning of the Sun:** tried with block matching on three days, it was wrong by 2° to 13°. A better method may do. Until then north has to be told once, see [measure-integration](../measure-integration.md).

## Consequences

- Six more crates to compile (`tiny-skia`, `ttf-parser` and what they need), all in Rust.
- Coordinates and the grid need north and whether the picture is mirrored. SunLapse knows neither yet. The Earth, the rulers, heights, lengths and areas work without them.
- In H-alpha the edge lies higher than the radius is defined for, so lengths may be too small by up to about half a percent.
