# 33. The turning of the field is also measured on parts of the disc

- Status: Accepted
- Date: 2026-12-24

## Context

Most of our days show a third of the disc, recorded with a long focal length on an equatorial mount. When its axis is not quite parallel to that of the Earth, the picture turns slowly. Nothing measured this ([ADR 0016](0016-derotation-from-the-pictures.md) needs the whole disc), so a mark that follows the Sun was 7 to 21 pixels beside its spot after five hours.

On a part of the disc, a turning field and the turning Sun look much alike, and an error of the disc's middle looks like both.

## Decision

**One Sun for the whole day.** The Sun's axis keeps its direction in the sky, and its speed. 24 sharp frames are compared with each other as turned globes, all pairs up to 2.5 hours apart. Then one axis, one speed and an angle for each of these frames are found that agree best with all pairs; pairs that contradict the others count less. Near the poles the Sun turns slower, as Snodgrass measured it. Every other frame is compared with the two of them beside it.

**It has to look like the Sun.** If the speed is not near that of the Sun, or the pairs contradict each other, nothing is told, and the day is as before.

**A jump stays a jump.** At a meridian flip, and where the camera was turned by hand, the angles are not smoothed over.

**These days are not turned back.** A picture filled by a part of the disc would lose its corners. The angles are used for marks, the grid and the arrows. No file becomes out of date.

**The axis is a first guess for north.** *Set north…* begins there. Whether the picture is mirrored cannot be seen from the turning, so there are two guesses, on opposite sides.

**The lean of the axis is added when north is known.** The axis leans towards us by up to 7°, and the part of the Sun's turning that comes from it looks exactly like a turning field: 0.07° per hour. With the date and north it is calculated.

## What was checked

- Real days, December 2026: the Sun's equator comes out at 0.50° to 0.65° per hour on eight days, and at 0.55° to 0.58° on the five best (it is 0.557°). The field turned by 0.4° to 2.6°.
- On 9 December the angle jumps by 6° between two frames. The camera was indeed turned: with that angle the pictures are 87 % alike, without it 8 %.
- 22 December: a mark on a spot at 8:54 is still on it at 13:55, within about two recorded pixels, after a meridian flip and a turn of 1.7°.
- The axis against pictures of the GONG network on three days: 0.0°, 0.4° and 2.3° off. On artificial days it is up to 5° off.
- An artificial day with a flip and an axis that leans by 7°: marks are within 0.1 % of the radius after six hours.
- It takes less than a second for 400 frames.

While checking, two days with thick clouds were found to be taken for eclipses of the Sun. Now what is left of the Sun has to be as bright as usual for that.

## Alternatives considered

- **Comparing neighbors only and adding up:** the errors add up as well, and the Sun's turning cannot be told apart.
- **Turning these days back, too:** possible with a smaller picture. It can be added if somebody wants it.

## Consequences

- Days of earlier versions have no angles. The window looks for them when *Measure* is opened there, takes over nothing else, and nothing becomes out of date.
- Days shorter than about an hour, white light with hardly any spots, and clouds all day tell nothing. There it is as before.
- An alt-azimuth mount with only a part of the disc was not tried. It turns much faster, up to where the comparison loses its way.
