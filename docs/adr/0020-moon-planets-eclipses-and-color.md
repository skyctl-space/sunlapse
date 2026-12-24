# 20. The Moon, planets, eclipses, and stacks in color

- Status: Accepted, revised by [0022](0022-sharper-planets.md)
- Date: 2026-12-23
- Revises: [0018](0018-any-folder-of-pictures.md), which refused color

## Context

A timelapse of Jupiter or of an eclipse takes the same steps as one of the Sun: leave out, turn, align, sharpen, color, video. What SunLapse knew about its pictures did not fit:

- **The edge.** The limb fit expects one circle with a bright inside. In a partial eclipse a second circle, the Moon's, cuts into it; programs that align by comparing whole pictures (FFT) follow it. The Moon has an edge on its bright side only. Jupiter is flattened, Saturn has rings, and what is seen on them moves.
- **What counts as a fault.** A lunar eclipse takes the light down a thousandfold. Compared with the whole night, every frame of it is "dark".
- **Color.** Stacks of a color camera were refused.
- **How it should look.** The usual settings show the Sun in H-alpha: inverted, and orange.

## Decision

**A day has a subject: the Sun, the Moon or a planet.** It is guessed from the names of the folder, the folder around it and the files, and the `OBJECT` card. A planet's name counts most, because recorders keep the name of the last session: the first real folder was called `saturn_…` and had files called `…_Sun-22-11…`. Without a name, a small whole disc in color is a planet. The *Frames* tab says it and lets you change it; that reads the pictures again and begins with other settings.

**Finding the edge**

| | |
|---|---|
| Sun | as before (ADR 0007). When less than 70 % of the edge was found, the disc is also looked for without a guess: every point of an edge votes for a middle one radius away *on its bright side*. The votes of the Sun's own edge meet; those of the Moon's edge, which is bright outside, scatter |
| Moon | the same search, after the light of the sky is taken off |
| Planet | the outline at half the light, one point for each degree. All outlines of the day are laid on their common shape, whatever that is: a flattened disc, a phase, rings. A single frame needs no model |

**The meridian flip of a planet or a whole Moon** is found from what changes when the picture is turned by half a circle: the picture minus itself turned. The edge drops out, and unequal belts or seas remain. Every frame is compared with the ten before it.

**An eclipse of the Sun** is seen when 15 degrees or more of its edge are dark in three frames one after the other. Then the light is measured near the edge that is left, sharpness in what is left, and the turning of the field is not measured.

**The Moon's frames are judged by their neighbours,** the 15 around each that have the same exposure. Clouds pass in minutes and stand out; the Earth's shadow takes an hour. Only fast changes of the light are evened.

**Color stays, plane by plane.** Sharpening, the tone curve and local contrast work on the brightness, the mean of the three, and each color follows it in proportion. Sharpened one by one, the planes would give edges colored seams.

**White balance** is a setting of its own: a factor for each color. *Auto* measures it in the brightest frames of the day. It makes the Sun and the Moon gray. Of a planet it only takes out the green that color cameras add, by bringing green to the middle of red and blue; to make it gray would be wrong for Mars. Saturation has a slider and a curve, the curve as in PixInsight.

## Alternatives considered

- **Aligning by comparing pictures (FFT):** follows the Moon in an eclipse and the red spot on Jupiter.
- **An ellipse for planets:** right for Jupiter, wrong for Saturn and for a phase.
- **One subject for each kind of eclipse, chosen by hand:** the pictures tell it.

## Consequences

- Days of the Sun come out as before: on three real days, with 1,351 frames, no kept frame moved, and none was judged otherwise.
- Tried on 94 real stacks of Saturn in color, from AutoStakkert. **Eclipses, the Moon and the meridian flip of a planet were only tried on drawn pictures.**
- Color needs three times the memory and disk space.

## What it does not do

- **Derotation of planets.** Each stack has to be short enough by itself.
- **Aligning the colors with each other,** against the spectrum that the air makes of a low planet. Done since, in ADR 0022.
- **The field of an alt-azimuth mount** is only turned back for the Sun.
- **Totality.** A corona without the Sun's edge cannot be aligned, and one exposure cannot show it. The same holds for the Moon in full shadow next to its bright part. Several exposures for one frame are now possible (ADR 0021).
- **The Moon's size** is taken as the same all night. It changes by about 1 % from rising to its highest point.
