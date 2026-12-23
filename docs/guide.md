# Guide

What you need and how to install it is in [Installing SunLapse](install.md).

## Settings

The gear at the top right (Cmd + , or Ctrl + ,) has the folders: what was found by itself, and *Choose…* for anything else.

**Which drive the stacks come from:** every connected drive with a folder `skyctl` or `rustflare` is looked at. If a day is on two of them, the one with more stacks of that day is taken. A folder that you choose is the only one used.

The settings are kept in `~/.config/sunlapse/config.toml` (Windows: `%APPDATA%\sunlapse\config.toml`), or in the file named by the variable `SUNLAPSE_CONFIG`. The command line reads the same file. A few settings are only there:

```toml
sessions = "/Volumes/My Drive/Solar"          # one folder per day is made in here; the only one that is required

# source = "/Volumes/ASTRODRIVE/skyctl"       # SkyCtl's data
# ffmpeg = "/path/to/ffmpeg"
# allow_internal_disk = true

[rules]
# orient = "after"                            # bring the day to the orientation after the meridian flip

[video]
# fps = 30.0
```

## A day

Choose it from the button with the date. The first time, its stacks are read, which can take a few minutes from a slow drive, and the day opens on one of its sharpest frames. Nothing is made yet: [adjust](#adjusting) the sharpening and the colour, look at a few other frames, and press *Make video*. 400 frames take about five minutes on a recent Mac.

On the command line, `sunlapse run 2026-12-22` does it at once, with the adjustments of the day before.

The session's folder then holds:

| Folder or file | What is in it |
|---|---|
| `blinked` | the good stacks, all the same way up, with even brightness |
| `aligned` | the same, aligned on the limb and cropped |
| `calibrated` | sharpened |
| `processed` | the final pictures, as JPEG |
| `SunLapse DATE.mov` | 1920 x 1080, H.264 |
| `SunLapse DATE full.mov` | the full picture size, HEVC |
| `looks` | the versions of your adjustments |
| `session.json` | every decision and its reason |

If it is interrupted, it goes on with the first frame that is not finished.

### What is decided for you

- Dark, dim and patchy frames are left out. Soft and noisy ones are kept, and marked.
- A few frames are left out when the mount was bumped and keeping them would make the common picture much smaller.
- Frames after the meridian flip are turned by 180 degrees.

`sunlapse status 2026-12-22` lists what was left out or marked, and why.

## Reviewing in the window

The app opens the latest day. It plays the draft from the finished pictures, so the frame you see is the frame you act on.

**At the top** is what you have decided but the video does not have yet, and how long making it will take. *Update video* makes only what your changes need. You can go on working meanwhile: what you change then goes into the next video. *Stop* ends it; the frames that are finished are kept, and *Update video* goes on from there.

**Above the picture** are the four steps of a frame: the stack, aligned, sharpened, finished. Each says how it stands for the frame you see: *as in the video*, *new* (with adjustments that the video does not have), *preview* (nothing is made of this frame yet), or how far a run is.

**On the right**, *Frames* lists what was left out, what you should check, and why. *Sharpening* and *Colour* have the adjustments (below).

**The time line** shows sharpness. Drag to move through the day, Shift+drag to select a stretch. A blue line marks the frames that have the new settings.

| Key | What it does |
|---|---|
| Space | play or pause |
| Left, Right | the frame before or after, including those left out; with Shift, select |
| X | while playing: pause. Otherwise: leave the frame or the selection out, or take it back |
| N, Shift + N | the next frame with a problem, the one before |
| S | the next sharp frame to adjust on |
| 1 to 4 | stack, aligned, sharpened, finished |
| C | local contrast, in the first two steps: faint tiles and smudges become obvious |
| Z, or a double click | every pixel, at the same place in all frames; drag to move |
| B | hold to see what the video has |
| Cmd + Z | undo |
| Cmd + , | the settings |

On Windows it is Ctrl instead of Cmd.

Taking back a frame in which the mount had moved makes the whole picture smaller, because all frames share it. The window tells how much.

## Reviewing on the command line

Look at the video, then change what you do not like and run the same command again. Only the stages that depend on the change are redone.

```
sunlapse discard 2026-12-22 --frame 134159            # one frame, by its local time
sunlapse discard 2026-12-22 --frame 134159-135100     # a cloudy stretch
sunlapse restore 2026-12-22 --frame 105923            # take one back
sunlapse run 2026-12-22
```

Discarding only makes the video again, and so does restoring a frame that you discarded. Restoring one that was left out from the start begins at the alignment, because the crop depends on all frames. Your own verdicts are kept when the automatic ones are worked out again.

Smudges and dust are not recognised, so those frames are yours to discard.

## Adjusting

*Sharpening* and *Colour* change the frame you see while you move a slider or a point. The other frames follow when you look at them, and all of them when you press *Update video*. Everything is saved by itself, and Cmd + Z takes back one change at a time.

**Sharp frames** at the top of the panel are good ones to adjust on. Look at every pixel (Z) for the sharpening, and at a soft frame too: what is right for the sharpest may be too much for the others.

### Sharpening

| | |
|---|---|
| Deconvolution | takes out blur. *Sigma* is its width in pixels, *Iterations* how far it goes. *Prevent ringing* avoids dark rims where the picture is fully white |
| Unsharp masks | bring out details of the size *Sigma*. An *Amount* of 1 does nothing. *Other amount in the dark* is for prominences and the sky: below the *Limit* the other amount is used, and *Transition* is how gradual that is |
| Tone curve | what brightness becomes which. If it falls on the right, the disc is shown inverted |
| Brightness before sharpening | gives the darkest and the brightest pixel of every frame the same values. Usually not needed, because the frames have an even brightness already |

### Colour

| | |
|---|---|
| Colour curves | one for each of red, green and blue, and one for all three after them. *Start from…* has a few colours to begin with |
| Local contrast | brings out faint structure of the size *Radius*. *Amount* is how much of it is mixed in; a lower *Limit* keeps noise down |

### Curves

Drag a point, or click on a free place to add one. A double click or Delete removes it. The arrow keys move the point that was chosen last by a small step, with Shift by a larger one, and *In* and *Out* take exact numbers. Behind the curve is how often each brightness occurs, on a logarithmic scale; the dashed line is the curve that the video has. *Widen the dark part* only changes the drawing.

### Comparing, and going back

*In the video*, *Split* with a line to drag, and *New* compare the frame with the video's. Hold B to see the video's for a moment.

The settings of each video are kept with a number; click on it to use them again. *Go back to the video's settings* undoes all that is new. A new day starts with the settings of the last one.

### Settings of ImPPG and PixInsight

*Import…* takes a settings file of ImPPG (`.xml`), or process icons of PixInsight (`.xpsm`, saved with *Process Icons > Save Process Icons*). From PixInsight, CurvesTransformation and LocalHistogramEqualization are taken over, alone or in a ProcessContainer. If a file has several icons, you can choose one. What is not taken over is listed.

*Show file* shows the settings in use, to give them to somebody. *Import…* reads those too.

On the command line it is `sunlapse look 2026-12-22 --file settings.xml`, and `sunlapse look 2026-12-22` tells what is in use.

## Freeing disk space

```
sunlapse drop 2026-12-22 --dry-run      # how much it would free
sunlapse drop 2026-12-22                # everything but the final pictures and the video
```

The files go to the Trash of the drive they are on, so the space is free after the Trash is emptied. Your stacks and `session.json` stay, so everything can be made again.
