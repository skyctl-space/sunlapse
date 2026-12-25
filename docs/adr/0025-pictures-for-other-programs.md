# 25. The pictures of a video can be exported with their full depth

- Status: Accepted, extended by [0029](0029-copies-in-the-run.md): a still needs no video; the order of the rows is changed by [0031](0031-a-program-for-single-pictures.md)
- Date: 2026-12-24
- Extends: [0015](0015-full-video-and-export.md), which exports only a copy of the video

## Context

Some people want to go on with the pictures in PixInsight or another program: with all of them, or with one good frame of the day. The files in the day's folders are not made for that. The finished ones in `processed` are JPEG with 8 bits, the names sort wrongly over midnight, frames that were left out lie among the others, and the rows of the FITS files begin at the top or at the bottom, as the recording program had it. Whoever works in those folders can also break the day.

## Decision

***Export* has a choice: the video, its pictures, or one still.** *Pictures* makes a new folder with a file for each frame of the video, in order, without the frames that were left out. *One still* is the frame on the screen.

**One chooses how far they are made.**

| Step | What it has | File |
|---|---|---|
| Aligned | linear light: the exposures of a round put together, aligned, a planet averaged with its neighbors | FITS, 32-bit float |
| Sharpened | the same with the sharpening and its tone curve, also those for outside the disc | FITS, 32-bit float |
| Finished | with the color, as in the video | TIFF, 16 bits for each color |

The first two can also be TIFF with 16 bits, for programs that do not read FITS.

**Sharpened is the default.** Aligning and sharpening hundreds of frames alike is what SunLapse is for, and it is tedious in PixInsight. Color, contrast and the last touch are what one wants PixInsight for. It is also where the work was handed over before there was SunLapse. A finished picture has its curves in it already, which leaves less room. Aligned is for those who also want to sharpen themselves.

**The pictures are those of the video.** They are made with the adjustments that the video has, not with later ones, and the panel says when there are later ones. They are computed again from the aligned pictures and never read from the JPEG files. If the aligned pictures were deleted to free their space, they are made again beside the export, and the day stays as it is. If a process icon of PixInsight makes the color, our own instance of PixInsight colors the exported pictures too, and writes 16 bits.

**The rows begin at the top, and the header says so** (`ROWORDER= 'TOP-DOWN'`). The FITS standard does not say which row is the upper one. PixInsight [supports this word since version 1.8.8-6](https://siril.readthedocs.io/en/latest/file-formats/FITS.html), and a program that does not know it but takes the first row for the upper one is right as well. The other headers of the stack are kept, such as the time and the exposure, and what SunLapse did is added to its history. A TIFF has the same text as its description.

**All values are between 0 and 1.** Resampling can go a little beyond. PixInsight would then rescale a picture, each one in another way.

**Whole pictures, never resized.** A part can be cut out with the same frame that a copy of the video has. The logo goes only on finished pictures, and only when one asks for it.

**Nothing is overwritten.** A folder that is there gets a neighbor with a number. A still replaces a file only after the system's own question. Everything is written in a hidden folder first and moved when it is complete, so one that is stopped or fails leaves nothing. The day's own folders and those of the stacks are refused: there the files would be deleted, or taken for new stacks. The size on the disk is told before, and the free space is checked.

**Only a still has the button *Open in PixInsight*.** Hundreds of windows at once help nobody, so for a folder there is only *Show in Finder*.

**On the command line** it is `sunlapse export DAY --as pictures` or `--as still`. The step and the kind of file are those of the last time, in the window or there, unless one names others. The part and the logo have to be named each time: a script should not get a cut that somebody made in the window.

## How it was checked

A day of the Sun with 488 frames, nine rounds with two exposures, and 203 averaged pictures of Jupiter:

- Sharpened pictures differ from those the video was made of by half a step of 16 bits at most, which is their rounding.
- Finished pictures differ from the JPEG files of the video exactly as much as from a JPEG made of themselves (0.6 of 255 on average).
- Aligned pictures have the very same numbers. Made again after the originals were deleted, the files are the same to the last bit.
- The files were read back with other programs, FITS from its bytes and TIFF with ffmpeg and macOS: the right way up, and not mirrored. PixInsight itself was not used for this.

## Alternatives considered

- **XISF,** PixInsight's own format: it reads FITS as well, and FITS is read by nearly every other program too.
- **32 bits for finished pictures:** the color is computed with 16 bits, so more would only look like more.
- **The present adjustments instead of those of the video:** one would get pictures that nobody has seen moving, and that do not go with the video.
- **The folders of the day, tidied up:** they are emptied and filled again with every change.

## Consequences

- There has to be a video first, and a frame that was taken back since is exported only after the video was updated.
- A folder of finished pictures of a long day needs several gigabytes: about 14 MB for each picture of 1700 x 1400 pixels.
