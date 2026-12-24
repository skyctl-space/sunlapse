# 24. A planet's pictures are averaged with their neighbors

- Status: Accepted
- Date: 2026-12-24
- Continues: [0022](0022-sharper-planets.md), which named this as the next step

## Context

A planet needs strong sharpening, and this makes noise strong too. A stack is made from a few seconds of video, because more would blur the planet's rotation. A timelapse has the next stack already, 40 seconds later, with other noise. On Jupiter with a radius of 169 pixels, the middle of the disc moves by 1.2 pixels in that time.

## Decision

**After the alignment, each picture of a planet is averaged with those up to a minute before and after it.** A bell curve makes the nearest count most, a noisy picture counts less, and there are as many from before as from after. At the two ends of the day there are fewer. The sharpening then works on the averages.

**The rotation is taken out first,** with a crate of its own, `planet-turn`. The disc is laid on a flattened globe, which is turned by the time between the pictures and seen from the front again. Which way it turns is found in up to eight pairs of pictures about eleven minutes apart. The axis is taken to lie in the plane of the picture. If one way round does not look clearly more alike than the other, the rotation stays in. This is done for Jupiter and Mars. One hardly sees the others turn, and Saturn's rings do not turn with it.

**New days of a planet begin with it** if the pictures are at most 50 seconds apart. Days made before stay as they are. In *Frames*, *Average with neighbors* has other times and *not at all*. The Sun and the Moon are never averaged: there one wants to see what changes.

**A frame that is left out is taken out of its neighbors too,** so the day is aligned again after that.

## How it was checked

203 stacks of Jupiter with the shadow of Ganymede, from 24 December 2026. Ten of the pictures were compared with averages of others, taken four to six minutes before and after:

| Details of | Alone | Averaged | Averaged, rotation taken out |
|---|---|---|---|
| 6 to 12 pixels | 0.956 | 0.987 | 0.987 |
| 3 to 6 pixels | 0.669 | 0.877 | 0.880 |
| 2 to 4.5 pixels | 0.444 | 0.708 | 0.718 |

(1 means the same, 0 nothing in common. These averages were of two minutes on each side.) So it is the averaging that helps. Within two minutes, taking the rotation out adds little; it would count with longer times or a larger planet.

The direction was found at 27 degrees in these stacks and at 26 degrees in SkyCtl's own stacks of the same night.

This counts noise, and does not see what fades. So the finished pictures were compared too, with the same strong sharpening. How dark the shadow of the moon is, against what is around it, and how much fine structure a plain part has, which is mostly grain:

| Averaged with | Shadow | Fine structure |
|---|---|---|
| nothing | 0.05 | 1.24 |
| 1 minute on each side | 0.07 | 1.04 |
| 2 minutes on each side | 0.08 | 1.00 |

To the eye, two minutes also lose the small dark spots beside the belts, and stronger sharpening does not bring them back. One minute keeps nearly all of them, and most of the grain is gone already. So one minute is the default.

## Alternatives considered

- **Longer times.** The shadow of a moon does not move as the clouds do. Near the edge of the disc it would be smeared by several pixels in four minutes.
- **Longer videos.** The same light, but then the rotation is in every stack, and the telescope's computer has no time to stack them.
- **Averaging the finished pictures.** Then the noise was sharpened already, and the noise reduction has taken details with it.

## Consequences

- What changes within a minute gets a little softer: a moon that comes out from behind the planet, or its shadow close to the edge.
- Before the first alignment, the picture in the window is a single stack. It has more noise than the video will have. So look at the sharpening again after the first video: it can often be stronger.
- Leaving out a frame takes longer than on a day of the Sun, because everything is made again.
