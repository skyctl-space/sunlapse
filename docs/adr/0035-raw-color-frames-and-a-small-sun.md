# 35. Raw color frames get their colors, and only the part around a small Sun is used

- Status: Accepted
- Date: 2026-12-25

## Context

Until now, SunLapse got finished stacks: grey, or with three color planes. A folder with the annular eclipse of 14 October 2023 has neither. It has 734 single frames of a color camera (ASI2600MC Pro, 26 megapixels) behind a white light filter, with a telescope of 350 mm. This showed three gaps:

- In a raw frame of a color camera every pixel sees one color, through a pattern of filters. It was taken for a grey picture, with a checkerboard on it.
- The Sun is 870 pixels wide in a picture of 6248. Most of the time and space went into black sky, and the Sun was a dot in the video.
- The frames of an eclipse were judged by the usual measures of a whole day. The edge of the Moon counts as sharpness there, and long thin haze made an hour of good frames look too dark.

## Decision

**The colors are made like SkyCtl makes them.** `sunlapse-stacks` has a copy of that code, and the test that compares the copy with SkyCtl ([ADR 0012](0012-releases.md)) covers it. It is done wherever a FITS file is read, for the Sun, the Moon and planets alike. The recordings of a camera (SER) had it before.

**The header names the pattern, the pixels confirm it.** `BAYERPAT` or `COLORTYP` has to be there. Then the four places of the pattern are compared where the picture is bright. If they see the same, the picture is grey: some programs leave the name in the header of a picture that has no pattern any more. If the two greens are found on the other diagonal, the pattern is read upside down, because programs do not agree on which row is the first.

**Only the part around a small disc is used.** If four radii are at most 70 % of the picture's shorter side, the whole disc is in it, and the picture has 4 megapixels or more, every frame is cut to four radii in height. The session notes where, so the originals stay as they are, and one button brings the whole pictures back.

**A frame of an eclipsed Sun is compared with the 15 around it,** as it was for the Moon. But when these have less than 60 % of the day's light, they count as clouds themselves.

**The full Sun sets the brightness.** The brightest spot of a usual frame becomes white. In an eclipse most frames may have only the darker edge of the Sun, so there the brightest tenth of the frames decides, without the few where only a hot pixel is that bright. Otherwise the middle of the full Sun is cut off: green first, and it turns pink.

**Few large pictures at once.** How many are worked on at the same time follows from their size, so that they take about 3 GB together.

## What was checked

- The 734 frames, on a Mac with 16 GB: open after 2:20 minutes instead of 4, and 618 frames kept instead of 551. No good frame was left out for its sharpness any more.
- 25 of these frames in color: 4 seconds. With whole pictures it was 36, and the Mac ran out of memory with all 734.
- The colors of a part are the same as those of the whole picture, wherever the part begins.
- Grey pictures with the name of a pattern in their header stay grey.

## Alternatives considered

- **An own way to make the colors:** two ways would give two colors for the same camera.
- **Asking whether a picture is in color:** the header and the pixels know it.
- **Cropping only the video:** the time and the space would still go into the sky.

## Consequences

- Frames in color take three times the space of grey ones: this eclipse needs 80 GB until the space is freed.
- A cloud that covers only a part of an eclipsed Sun is often not noticed. Such frames have to be left out by hand.
- A color camera behind an H-alpha filter sees almost only red. That was not tried.
- Days that were opened before stay as they are until their pictures are read again.
