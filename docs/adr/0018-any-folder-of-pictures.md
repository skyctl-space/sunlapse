# 18. Any folder of pictures can be a day

- Status: Accepted, revised by [0020](0020-moon-planets-eclipses-and-color.md): color is taken now
- Date: 2026-12-23

## Context

Up to 1.0 beta 1, SunLapse only took stacks that SkyCtl made. Most people stack with something else. What it used, and what happened without it:

| From SkyCtl | Used for | Without it |
|---|---|---|
| `DATE-OBS` in the header | the order, the time line, pauses, the speed of the Sun's own rotation when the field turns | **the picture is refused** |
| the clock time in the file's name | what a frame is called in the window and on the command line | empty |
| exposure and gain in the header | frames are only compared with others of the same kind | all are one kind |
| sharpness, light, noise and patchiness in the header | which frames are left out or marked | measured in the picture |
| the notes beside the stack | where the disc roughly is, and whether it was turned already | found in the picture |
| the folders `stacks/DATE/sun…` and names `stack_burst_…` | finding the days | **nothing is found** |
| FITS, one plane, 16 bit or float | reading | **other files are refused** |

So the header is less of an obstacle than it looks: only the time was needed. The folders, the names and the file format are the larger part.

## Decision

**A day is a folder with pictures in it.** *Open a folder of stacks…* stands below the list of SkyCtl's days, which stays as it is. FITS, TIFF and PNG are read, with 8 or 16 bits or float. What is in folders inside it is not. If a picture is there twice, as a FITS and a TIFF or with AutoStakkert's sharpened `_conv` copy, one is taken, and the plain one of the two. What is not used is listed with the reason.

**The order** comes from the best source that *all* pictures have:

1. the time in the header,
2. a time in the name, as the usual capture programs write it (`2026-12-22-1455_3`, `14_55_18`),
3. the name, with numbers counted as numbers, so that `sun_2` is before `sun_10`.

The date of the file is never taken by itself. Stacking writes the files in any order, and copying them to another drive can give them all a new date. It can be chosen by hand.

The window says what was used, with a menu to change it. Changing it keeps what was decided about each picture. A wrong order is seen at once when the day is played.

**Without times**, that is in the order of the names or of the files' dates, the frames count as evenly spaced and are called by their number. Pauses cannot be found; the meridian flip still is, by the jump of the disc. To turn back the field of an alt-azimuth mount, the window asks for the minutes between two pictures.

**The guesses about patchiness from the picture are left out,** because they look for the tiles of SkyCtl's stacker. Dark, dim, soft and noisy frames are found as before.

**The name of a day** is the folder's name, with the name of the folder around it when it says little by itself: `2026-12-22 AS_P25`. A date would not do, because a day can be stacked twice. SkyCtl's days keep their date.

## What it does not do

- **Pictures without the Sun's edge.** The alignment needs the limb. Close-ups of the surface would need another way to align them, which is a decision of its own.
- **Color cameras.** Three equal planes are read as one. Real color is refused, because the color of a video is made here.
- **Videos** (SER, AVI): stacking stays with the programs that do it well.

## Alternatives considered

- **Asking people to rename and sort their files into SkyCtl's folders:** possible today for FITS files with a time, and what nobody will do.
- **The creation date as the usual order:** right only as long as nobody has copied the files, and wrong without a sign of it.

## Consequences

- It was tried on a real day of SkyCtl's, saved again the way AutoStakkert names its files and once only with numbers, and on an artificial day of an alt-azimuth mount. The same frames were turned, and the discs were in the same place to 0.12 pixels. **Files that another program wrote were not tried yet.**
- A FITS file that does not say which way up it is (`ROWORDER`) is read from the top. If that is wrong, the whole day is upside down, but the same in every frame.
