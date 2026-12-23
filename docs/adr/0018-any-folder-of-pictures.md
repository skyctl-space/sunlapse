# 18. Any folder of pictures can be a day

- Status: Proposed
- Date: 2026-12-23

## Context

SunLapse only takes stacks that SkyCtl made. Most people stack with something else. What it uses today, and what happens without it:

| From SkyCtl | Used for | Without it |
|---|---|---|
| `DATE-OBS` in the header | the order, the time line, pauses, the speed of the Sun's own rotation when the field turns | **the picture is refused** |
| the clock time in the file's name | what a frame is called in the window and on the command line | empty |
| exposure and gain in the header | frames are only compared with others of the same kind | all are one kind |
| sharpness, light, noise and patchiness in the header | which frames are left out or marked | measured in the picture |
| the notes beside the stack | where the disc roughly is, and whether it was turned already | found in the picture |
| the folders `stacks/DATE/sun…` and names `stack_burst_…` | finding the days | **nothing is found** |
| FITS, one plane, 16 bit or float | reading | **other files are refused** |

So the header is less of an obstacle than it looks: only the time is needed. The folders, the names and the file format are the larger part.

## Proposal

**A day is a folder with pictures in it.** *Open a folder…* stands next to the list of SkyCtl's days, which stays as it is. FITS, TIFF and PNG are read, with 8 or 16 bits or float. What is in folders inside it is not.

**The order** comes from the best source that *all* pictures have:

1. the time in the header,
2. a time in the name, as the usual capture programs write it (`2026-12-22-1455_3`, `14_55_18`),
3. the name, with numbers counted as numbers, so that `sun_2` is before `sun_10`.

The date of the file is never taken by itself. Stacking writes the files in any order, and copying them to another drive can give them all a new date. It can be chosen by hand.

The window says what was used, "Sorted by name", with a button to change it. A wrong order is seen at once when the day is played.

**Without times** the frames count as evenly spaced and are called by their number. Pauses cannot be found; the meridian flip still is, by the jump of the disc. To turn back the field of an alt-azimuth mount, the window asks for the time between two pictures.

**The guesses about patchiness from the picture are left out,** because they look for the tiles of SkyCtl's stacker. Dark, dim, soft and noisy frames are found as before.

**The name of a day** is the date of its first picture, or else the folder's name. Now the date is the key to a day everywhere in the program, so this is the largest change.

## What it does not do

- **Pictures without the Sun's edge.** The alignment needs the limb. Close-ups of the surface would need another way to align them, which is a decision of its own.
- **Color cameras.** Three equal planes are read as one. Real color is refused, because the color of a video is made here.
- **Videos** (SER, AVI): stacking stays with the programs that do it well.

## Alternatives considered

- **Asking people to rename and sort their files into SkyCtl's folders:** possible today for FITS files with a time, and what nobody will do.
- **The creation date as the usual order:** right only as long as nobody has copied the files, and wrong without a sign of it.

## Before it is accepted

It needs real stacks to try it on, from two or three programs, with and without times in their names.
