# How it works

What SunLapse does to your pictures, step by step, by which methods, and where you can change it. The numbers are from our own recordings, mostly made with one telescope, so yours will differ.

Everything is written in Rust and runs on your computer. Most steps are [parts of their own](https://github.com/skyctl-space/sunlapse#inside), under the MIT licence, that other programs can use.

| Order | Step | Sun | Moon | Planets |
|---|---|---|---|---|
| 1 | [Stacking videos](#stacking-videos), if you have no stacks | ✓ | ✓ | ✓ |
| 2 | [Judging the frames](#judging-the-frames) | ✓ | ✓ | ✓ |
| 3 | [Even brightness](#even-brightness) | ✓ | ✓ | ✓ |
| 4 | [Adding the exposures of a round](#adding-exposures) | ✓ | ✓ | |
| 5 | [Aligning](#aligning), [turning](#turning), [colors](#colors-that-the-air-pulled-apart) | ✓ | ✓ | ✓ |
| 6 | [Averaging with neighbors](#averaging-a-planet-with-its-neighbors) | | | ✓ |
| 7 | [Noise](#noise), [deconvolution](#sharpening), wavelets, unsharp masks | ✓ | ✓ | ✓ |
| 8 | Tone curve, [outside the disc](#outside-the-disc) | ✓ | tone curve | tone curve |
| 9 | [Color](#color): white balance, curves, local contrast | ✓ | ✓ | ✓ |
| 10 | [Video](#video), copies, files | ✓ | ✓ | ✓ |

## Stacking videos

The stacker is [SkyCtl's](https://github.com/skyctl-space/skyctl). It ranks the pictures of a video by sharpness, takes the best ones, and lays them on each other: as a whole, or in many small patches, because the air bends each part of the picture differently.

**How many pictures are best?** Few are crisp but grainy, many are smooth but soft. *Find out which is best* measures it on three of your videos. The even and the odd pictures of each are stacked apart. Both stacks show the same planet with different noise, so what they have in common is detail, and the rest is noise (Fourier ring correlation: Saxton and Baumeister 1982; van Heel and Schatz 2005). SunLapse takes the fewest pictures that still have three quarters of the best result, because those stand strong sharpening best.

*Change it in* Stacks.

## Judging the frames

Each stack is measured: light, sharpness, noise, and whether its tiles differ in brightness. Dark, dim and patchy ones are left out; soft and grainy ones stay in and are marked. SkyCtl's own notes about a stack are used when they are there.

What counts as bad depends on what you record:

- **Sun:** a frame is compared with the whole day.
- **Moon, and any eclipse:** a frame is compared with the ones around it. A cloud passes in minutes and stands out. The shadow of the Earth takes an hour, and stays in.

A frame is also left out when the mount was bumped and the picture that all frames share would get much smaller with it: at most one in a hundred, and only if the picture gains 5 percent or more.

*Change it in* Frames.

## Even brightness

Every frame gets one factor that brings it to the usual light of the day. After that, the brightness of the sharpened frames of a full day varied by about 3 percent. In a lunar eclipse only fast changes are evened, so the shadow stays dark.

## Adding exposures

SkyCtl can record the disc and the prominences, or a dark and a bright part of the Moon, in turn. SunLapse finds the exposures of each round, moves them onto each other to a quarter of a pixel, measures how many times brighter one is than the other, and adds them as linear light. Each counts more the more light it has, and nothing where it is overexposed. The noise of the sky was halved in our first pair.

This happens before the alignment, so everything after it works as for a single exposure.

## Aligning

**The Sun and the Moon** are placed by their edge, also when only a part of it is in the picture. The edge is found along hundreds of rays. A short arc does not tell the radius well, so all frames of a day get the same one, and only the middle is fitted. On our test day the disc then stayed in its place to about half a pixel. The surface of the Sun cannot be used for this: it turns, by more than 60 pixels on that day.

**In an eclipse of the Sun,** programs that compare whole pictures follow the Moon. SunLapse tells the two edges apart: the Sun is bright on the inner side of its edge, the Moon on the outer one.

**A planet** is placed by its outline at half its brightness, whatever its shape is: flattened, with rings, or with a phase. What moves on it does not disturb this.

The frames are moved once, with Lanczos resampling, and cut to the part that all of them share.

## Turning

**The meridian flip** is found in the pictures. Before and after each gap or jump, the frames are compared as they are and turned by half a circle; the better match counts.

**Field rotation.** On an alt-azimuth mount the Sun turns in the picture, by 100 degrees and more on a long summer day. SunLapse compares the discs of the whole day as globes. A turn around the line of sight is the field's, a turn around an axis across the picture is the Sun's own rotation, which stays in the video. No place, time zone or mount has to be known.

- It is taken back by itself if the whole disc is in the picture and the field turned by a degree or more. *Frames → All settings for frames → Field rotation* says what was measured, and switches it off or on.
- If only a part of the Sun is in the picture, it is measured but not taken back, because the frames would lose their corners. Marks and the grid of *Measure* follow it.
- For the Moon and planets it is not measured.
- It was right to 0.15 degrees on artificial days. We have no real one yet.

**The rotation of a planet** is another thing: see [averaging](#averaging-a-planet-with-its-neighbors).

## Colors that the air pulled apart

The air bends blue light more than red, so a low planet has a red rim on one side and a blue one on the other. The shift of red and blue against green is measured in every frame (least squares, Lucas and Kanade 1981) and taken back together with the alignment, so nothing is resampled twice. In a stack of Jupiter it was 2.0 and 2.7 pixels before, and less than a hundredth of a pixel after.

*Change it in* Frames, All settings for frames.

## Averaging a planet with its neighbors

Strong sharpening needs little noise. In a timelapse the next picture comes within a minute, with different noise, so each picture is averaged with those up to a minute before and after. The nearest counts most.

For **Jupiter and Mars** the rotation is taken out first: the disc is laid on a flattened globe, turned by the minutes between the pictures, and seen from the front again. In which direction it turns is found in the pictures; if that is not clear, it stays in. The pictures inside your videos are not turned: keep a video of Jupiter short.

With 203 stacks of Jupiter, details of 3 to 6 pixels were alike to 0.67 before, and to 0.88 after (1 is the same). Longer times take out more noise, but small spots and the shadow of a moon fade.

*Change it in* Frames, All settings for frames, *Average with neighbors*.

## Noise

Non-local means (Buades, Coll and Morel 2005; summed as by Darbon and others 2008): each pixel becomes the mean of pixels near it whose surroundings look the same. An edge is only averaged along itself, so it stays sharp. The noise is measured in every picture. For color, the brightness decides for all three.

## Sharpening

In this order:

1. **Deconvolution** (Richardson 1972, Lucy 1974) takes out a blur of the width *Sigma*. *Prevent ringing* avoids dark rims around white places.
2. **Wavelets** (the à trous transform; Starck and Murtagh 2006) split the picture into six layers, with details from 1 to 32 pixels. Each can be made stronger or weaker, and holds back what is as faint as the noise. *Protect the edge* avoids a dark ring around the disc.
3. **Unsharp masks,** one after the other, each also with another amount for the dark part.
4. **Tone curve.**

**The usual settings depend on the subject.** For the Sun, deconvolution and unsharp masks bring out fibrils. The blur of a planet is wider, so it starts with a wider deconvolution, noise reduction and wavelets, and these follow the size of the planet in your pictures. Sharpening works on the brightness, and the colors follow it, so edges get no colored seams.

The controls mean the same as in [ImPPG](https://github.com/GreatAttractor/imppg), and give practically the same picture. The code was written anew from the published methods.

## Outside the disc

A prominence is many times fainter than the disc. What sharpens the disc makes grain of it, and what makes it bright burns out the disc. So everything outside the Sun's edge can have its own brightness, deconvolution and mask, with the glow of the sky taken off. The two parts go over into each other along the edge that the alignment found.

For the Moon there is no such border. *Lift the dark* brightens the dark parts of the whole picture instead.

## Color

- **White balance.** The Sun and the Moon are made gray. A planet whose name is known gets the color that was published for it (Mallama, Krobusek and Pavlov 2017); others only lose the green cast of the camera.
- **Black sky** takes off the light of the sky, for each color by itself.
- **Curves** for red, green and blue, for all three, and for the saturation.
- **Local contrast** brings out faint structure (histogram equalisation in a round neighborhood, with a limit against noise).
- **PixInsight,** if you have it: a process icon of yours makes the color of each frame, or goes on from ours.

## Video

The full video is HEVC with 10 bits, in the size of the pictures. On a Mac its own encoder makes it, elsewhere x265. Copies are H.264, which plays everywhere. A GIF gets fewer colors, then fewer frames, then fewer pixels, until it fits the size you allow.

SunLapse remembers what every file was made from. After a change it makes again only what depends on it.

## Measuring

The edge from the alignment tells where the disc is and how large. The Sun's radius, its distance on that day and its inclination give kilometers, areas and places on the globe. In H-alpha the edge lies a little higher than the official one, so lengths may be too small by up to half a percent. [More about how exact it is](guide.md#measuring).

---

Why each step is done this way, what was tried instead, and what was measured is in the [decisions](adr/README.md).
