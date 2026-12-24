# disc-measure

Measures on pictures of the Sun and the Moon, and draws the Earth for scale, rulers, grids and labels over them. It depends on no other part of SunLapse. A program gives it the disc (its middle and radius in pixels), the time, and the direction of north; it gives back numbers and a layer to put over the picture, as SVG or as pixels.

```bash
cargo run --release -p disc-measure --example overlay -- picture.jpeg job.json out.png out.svg
```

The [example](examples/overlay.rs) says what is in `job.json`.

## What each part needs

| | Disc | Time | North |
|---|:-:|:-:|:-:|
| Earth and Moon for scale, scale bar, circles for prominences, edge, covered disc | x | | |
| Straight distance, height above the edge | x | | |
| Distance on the surface, path, area | x | better with it | |
| Arcseconds per pixel | x | x | |
| Coordinates, grid | x | x | x |

Without the time, the Sun is taken to be as far away as on average. The Earth then shows Africa and Europe; with the time, it shows the side that was turned to the Sun, or to the Moon.

`North` says how many degrees clockwise from up celestial north is, and whether the picture is mirrored, as it is behind a star diagonal. Where the axis of the Sun is known instead, `North::of_axis` turns that into it.

## LuSol-3D

The idea comes from [LuSol-3D](https://web.archive.org/web/20220526055901/http://www-old.astro-gresivaudan.fr/logiciels/lusol3d/) by Olivier Cioni, a free Java program for pictures of the Sun and the Moon. This is no copy of it: nothing was taken from the program, its pictures or its texts, and it was not run. What it does is known from its page, a [tutorial](http://sweiller.free.fr/Lusol3D/Lusol3D.htm) by S. Weiller and posts in forums ([1](https://www.webastro.net/forums/topic/113801-lusol-nouvelle-version-un-peu-de-traitement-solaire/), [2](http://www.astrosurf.com/topic/156012-protue-du-4-c-est-pas-fini/)). Its manual was not to be had any more.

| LuSol function | Here | Differs how |
|---|---|---|
| Finds the edge, or a circle through three points that one moves | the caller gives the disc | SunLapse has already fitted the edge of each frame (`limb-align`). |
| The Earth to scale, at a place one chooses | `Contents::earth` | It is drawn, not a photo, so it is sharp at every size, and it shows the side that saw the Sun. It can have the Moon beside it, or at its true distance. |
| Circles above the edge, every 50 000 km, with numbers | `Contents::heights` | The step suits the size of the picture unless one gives it, and the numbers go where there is room. |
| Ticks along the edge, as far apart as the circles | `Contents::heights` | the same |
| Ruler on the surface | `What::Surface`, with ticks | It lies between two points one chooses, and follows the globe. How LuSol's looks is not described. |
| Black disc, as in a coronagraph | `Contents::cover` | the same |
| Size of the texts | `Contents::size` | the same |
| The globe seen from another side, to look at a place from the front | `Scene::above` | One place as from straight above, as a list of where each pixel comes from. The globe cannot be turned with the mouse. |
| Red and cyan pictures, and pairs for the left and right eye | left out | It is a view of its own, not a layer over a picture. |
| Brightness, gamma and contrast inside and outside the disc | left out | SunLapse has them (*Outside the disc*). |
| Alignment, cutting, many pictures at once | left out | SunLapse has them. |
| An ellipse for Jupiter | left out | The Sun and the Moon are round. |
| nothing described | `What::Straight`, `Height`, `Path`, `Area`, `Ellipse`, `Place` | Measurements with numbers, each with the error that one pixel makes. |
| nothing described | `Body::sky`, `Contents::grid`, `north`, `time`, `scale` | The tilt of the Sun, the libration of the Moon, a grid, north and east, time, scale bar |

LuSol is not described as measuring the height of a mountain on the Moon from its shadow, so this does not either.

## How exact it is

**Where the globe is.** Compared with [JPL Horizons](https://ssd.jpl.nasa.gov/horizons/) on 115 dates from 2000 to 2030, seen from the middle of the Earth, the largest differences are:

| | Sun | Moon |
|---|---|---|
| Position angle of the axis | 0.005° | 0.009° |
| Latitude of the middle | 0.004° | 0.028° |
| Longitude of the middle | 0.007° | 0.008° |
| Distance | 8600 km (0.006 %) | 8 km (9 dates) |

The worked examples of Meeus come out as printed.

**The Moon from where one stands.** All values are for the middle of the Earth, because the place of the observer is not asked for. For the Sun that makes no difference one can see. The Moon is nearer: from the ground, it can be 1.8 % larger, and seen up to 1° from another side. So coordinates on the Moon can be wrong by about 1° (30 km), and arcseconds per pixel by 1.8 %. Kilometers come from the size of the disc and do not change.

**Kilometers.** One pixel is as many kilometers as the radius of the body divided by that of the disc. An error of the fitted edge goes into every number in the same proportion. In H-alpha the edge that is seen is not the one the radius is defined for but lies a few thousand kilometers higher. All lengths could be too small by up to about half a percent for that reason. This is not corrected.

**Each measurement** has the error that one pixel makes. It does not contain the above, nor how well one hits the end of a filament. A label shows only the digits this error leaves.

**Near the edge** a pixel covers a lot of ground. More than 80° from the middle nothing is measured on the surface, and the answer is a `Refusal` that says so. The same goes for places that are off the disc, prominences that are on it, outlines that cross themselves, and coordinates without a time or north.

## Things to know

- East and west are those of the sky for the Sun, and those of the map for the Moon: Mare Crisium is at 59° E, but on the western side as seen in the sky. The arrows N and E always mean the sky.
- Features on the Sun move, by 14° each day. `Scene::follow` says where a place is at another time.
- Heights are measured across the line of sight. A prominence that leans toward us or away is higher than that.
- An overlay is made for one size of picture. For another one, make it again from the same `Contents` with `Scene::cut`: lines and texts then suit that size.

## Sources

- J. Meeus, *Astronomical Algorithms*, 2nd edition: the Sun (chapters 25, 29), the Moon (47, 53). The prime meridian of the Sun follows the rate of the IAU, fitted to Horizons.
- W. T. Thompson, *Coordinate systems for solar image data*, A&A 449, 791 (2006): from a picture to the globe, seen from a finite distance.
- H. B. Snodgrass, *Magnetic rotation of the solar photosphere*, ApJ 270, 288 (1983): how fast each latitude of the Sun turns.
- Radius of the Sun: 695 700 km, the nominal value of the IAU (2015, resolution B3). Of the Moon: 1737.4 km. Of the Earth: 6371 km.
- The land on the Earth is from [Natural Earth](https://www.naturalearthdata.com/), which is in the public domain. Deserts and forests are drawn by hand and only roughly right.
- The letters are from [Inter](https://rsms.me/inter/), reduced to the characters that are needed, under the [SIL Open Font License](data/font-license.txt). The rest is MIT.

[`data/make.py`](data/make.py) makes both files.
