# Guide

Everything in detail. To install it, see [Installing SunLapse](install.md); to go through a day for the first time, [Your first timelapse](walkthrough.md).

## Settings

The gear at the top right (Cmd + , or Ctrl + ,) has the folders: what was found by itself, and *Choose…* for anything else.

**Which drive the stacks come from:** every connected drive with a folder `skyctl` or `rustflare` is looked at. If a day is on two of them, the one with more stacks of that day is taken. A folder that you choose is used instead of the drives.

**Days that you copied somewhere else,** to free the recorder's drive: *Add a folder…* takes a copy of SkyCtl's data folder, with its `stacks` in it. Its days are in the list with the others. A day that you made before, and whose stacks are not where they were, finds them there by itself. Nothing is made again for that.

The settings are kept in `~/.config/sunlapse/config.toml` (Windows: `%APPDATA%\sunlapse\config.toml`), or in the file named by the variable `SUNLAPSE_CONFIG`. The command line reads the same file. A few settings are only there:

```toml
sessions = "/Volumes/My Drive/Solar"          # one folder per day is made in here; the only one that is required

# source = "/Volumes/ASTRODRIVE/skyctl"       # SkyCtl's data
# archives = ["/Volumes/My Drive/Astro/skyctl"]  # copies of it, looked at too
# ffmpeg = "/path/to/ffmpeg"
# pixinsight = "/path/to/PixInsight.app"      # only if it is not where it is usually installed
# allow_internal_disk = true

[rules]
# orient = "after"                            # bring the day to the orientation after the meridian flip
# derotate = "off"                            # for new days: do not turn the frames of an alt-azimuth mount back ("auto", "on", "off")

[video]
# fps = 30.0
```

**New versions:** SunLapse asks GitHub when it starts, and once a day. If there is one, a button *Get …* appears at the top. Nothing is loaded or installed before you press it and say so. You can switch this off, and look yourself in *Help*, *About SunLapse*. *Also test versions* offers what comes next, earlier and less tried; it is off unless you switch it on.

## A day

Choose it from the button with the date. The first time, its stacks are read, which can take a few minutes from a slow drive, and the day opens on one of its sharpest frames. Nothing is made yet: [adjust](#adjusting) the sharpening and the color, look at a few other frames, and press *Make video*. 400 frames take about five minutes on a recent Mac.

On the command line, `sunlapse run 2026-12-22` does it at once, with the adjustments of the day you worked on last.

The session's folder then holds:

| Folder or file | What is in it |
|---|---|
| `blinked` | the good stacks, all the same way up, with even brightness |
| `aligned` | the same, aligned on the limb and cropped |
| `calibrated` | sharpened |
| `processed` | the final pictures, as JPEG |
| `SunLapse DATE full.mov` | the video, with every pixel of the pictures, HEVC |
| `looks` | the versions of your adjustments |
| `session.json` | every decision and its reason |

If it is interrupted, it goes on with the first frame that is not finished.

### Stacks of other programs

*Open a folder of stacks…*, in the list of days, takes a folder with the stacks of one day. It then stands in the list with the others, under the folder's name.

- **Files:** FITS, TIFF or PNG with 8, 16 or 32 bits, all in the folder itself. Folders inside it are not looked at.
- **Monochrome or in color.** A picture with three equal color planes counts as monochrome.
- **The edge of the Sun or the Moon has to be in the picture,** because the frames are aligned on it; a planet has to be there as a whole. Close-ups of the surface do not work yet.
- **Not sharpened,** if you have the choice, because that is done here. AutoStakkert's `_conv` copies are passed over when the plain ones are there too.

At the bottom of the *Frames* tab, *Files not used* lists what was passed over, and why.

**The order** is above the list, and can be changed there:

| Sorted by | |
|---|---|
| time in the headers | `DATE-OBS` in FITS files. The best, taken when all have it |
| time in the names | such as `2026-12-22-1455_3` or `14_55_18`, taken when all have it |
| name | numbers count as numbers, so `sun_2` is before `sun_10` |
| date of the files | never taken by itself: copying can give all files a new date |

Sorted by name or by the files' dates, nothing is known about the time, so the frames are called *No. 1*, *No. 2* and so on, and count as evenly spaced. The meridian flip is found all the same. To take back the turning of the field of an [alt-azimuth mount](#alt-azimuth-mounts), fill in the minutes between two pictures.

On the command line:

```
sunlapse run --folder "/Volumes/My Drive/2026-12-22/AS_P25"                        # the first time
sunlapse run --folder "/Volumes/My Drive/Sun" --sort name --minutes 1.5            # header, clock, name or file
sunlapse run "2026-12-22 AS_P25"                                                   # later, by its name
sunlapse discard "Sun" --frame 12-20                                               # numbered frames
```

> This was not tried on files of many programs yet. If yours are not read, or in a wrong order, please [tell](https://github.com/skyctl-space/sunlapse/issues) which program wrote them, and one of the names.

### Stacks from videos

If you saved the videos (SER files), SunLapse can make the stacks from them, on a Mac for now. Open their folder as you would open a folder of stacks. SunLapse tries on five of the videos how many frames to keep, and whether to align the whole picture or many small patches. Then it takes the fewest frames that are good enough, because the best frames are the crispest, stacks every video, and opens the day. For 100 videos this can take half an hour. If you stop it, the stacks made so far are kept.

At the bottom of the *Frames* tab you see what was taken. *Stack again with* has the other settings. More frames are softer and have less noise, so they need more sharpening. It makes another day, so you can compare. Days that SkyCtl recorded have this too, if their videos are still there. If SkyCtl kept only its stacks for a part of the day, these fill the gaps.

On the command line:

```
sunlapse run --folder "/Volumes/My Drive/Jupiter"                # a folder with only videos: stacks them, then makes the timelapse
sunlapse stack "/Volumes/My Drive/Jupiter" --try                 # only tells which settings are best
sunlapse stack "/Volumes/My Drive/Jupiter" --keep 30 --patches false
```

The videos are only read. The stacks go to the folder `stacks` beside your days, and other settings get another folder, so you can compare. If SkyCtl's folder has a dark that fits a video, it is used. It has to be taken with the same settings, on the same part of the sensor, and with at least as many frames as are kept of a video. Take 200 or more.

### The Moon, planets and eclipses

What the pictures show is guessed from the names of the folder and the files, such as `Jup` or `moon`. If it is wrong, change *Pictures of* at the bottom of the *Frames* tab. The pictures are then read again.

| Pictures of | Aligned on | |
|---|---|---|
| the Sun | its edge | A partial eclipse is noticed by itself: the Moon in front does not disturb the alignment |
| the Moon | the bright part of its edge | A frame is only compared with the ones around it. So clouds are left out, but not a lunar eclipse, and the shadow stays as dark as it was |
| a planet | its outline, with rings or a phase | The whole planet has to be in every picture, at least 15 pixels wide |

A new day of the Sun or the Moon starts with the settings of the last one of the same kind, or else with mild sharpening. So does a planet, if the one before was about as large in the picture. Otherwise a planet starts with settings made for its size:

- **The colors are laid on each other.** The air makes a small spectrum of a low planet, with a red rim on one side and a blue one on the other. Red and blue are moved onto green in every frame. The *Frames* tab says by how much, with a button to leave them as recorded; on the command line it is `--join-colors false`.
- **The planet gets the color it has,** if its name is in the folder, the file names or the header, such as `Jupiter` or `Sat`. The white balance is then worked out from its published color.
- **Each picture is averaged with its neighbors,** up to a minute before and after it, if they are at most 50 seconds apart. This takes out noise, so you can sharpen more. Longer times take out more, but small spots and the shadow of a moon fade. The rotation of Jupiter and Mars is taken out first. *Average with neighbors* at the bottom of *Frames* has other times and *not at all*. Before the first video, the picture in the window is a single stack and has more noise than the video will have: look at the sharpening again afterwards.
- **It is sharpened more than the Sun.** The tools are the same, but the blur of a planet is often several pixels wide, so the settings of a solar day do little. Noise is taken out first, then deconvolution, then wavelets.


- **Planets turn quickly.** Each stack has to be short enough not to blur by itself: SunLapse does not take the rotation out.
- **Exposures:** keep one exposure for as long as you can. In a lunar eclipse a longer one is needed in the shadow; the video then jumps in brightness there.

On the command line it is `sunlapse run --folder FOLDER --subject moon` (or `sun`, or `planet`).

> This was tried on real stacks of Saturn and Jupiter. Mars and Venus have a bright, hard edge that shows rings sooner: start with less deconvolution there. The Moon and eclipses were only tried on drawn pictures. Please [tell](https://github.com/skyctl-space/sunlapse/issues) how it does with yours.

### Several exposures

A long exposure shows what is faint, a short one what is bright. SkyCtl records both in turn, and SunLapse puts each round together to one frame:

| | In SkyCtl | |
|---|---|---|
| Sun | *+ Prominence* | the disc as always, and the prominences about 8 times longer. Leave *Black disc on prominence stacks* off, and let it save the disc's position |
| Moon, eclipses | *HDR lanes* | for example three exposures, each 4 times longer than the one before. The shortest must not be overexposed anywhere |

Keep the gain and the field the same for the whole recording. Nothing has to be set in SunLapse: it finds the exposures that belong together, moves them onto each other and adds them. The line under the picture then says *2 exposures*. A round that lacks a long exposure is still a frame, only with more noise in the faint parts.

For the Sun, *Outside the disc* in [Sharpening](#sharpening) is then on from the start. For the Moon and planets there is *Lift the dark* under *Tone curve*.

### What is decided for you

- Dark, dim and patchy frames are left out. Soft and noisy ones are kept, and marked. (Patchy ones are only looked for in SkyCtl's stacks.)
- A few frames are left out when the mount was bumped and keeping them would make the common picture much smaller.
- Frames may have different sizes, for example after you changed the camera's region. The picture is what the frames of the most common size share. A larger frame is used, and one that is too small for that is left out. *Take back all* in the *Frames* tab uses those too, and the whole video gets as small as they are.
- Frames after the meridian flip are turned by 180 degrees.
- If the whole Sun is in the picture and it turns over the day, every frame is [turned back](#alt-azimuth-mounts).

`sunlapse status 2026-12-22` lists what was left out or marked, and why.

### Alt-azimuth mounts

On such a mount the camera stays level while the sky turns, so the Sun turns in the picture, by 100 degrees and more over a long summer day. SunLapse measures this in the pictures, without knowing your place or your mount, and turns every frame back to how the first one stands. The Sun's own rotation is told apart from it and stays in the video.

It is done by itself when the whole disc is in the picture and the field turned by a degree or more. The *Frames* tab then says by how much, with a button to leave the frames as recorded. On the command line it is `sunlapse run DATE --derotate off` (or `on`, or `auto`). The picture becomes a square around the disc.

It needs something to go by: spots, filaments or other structure. A disc without any is left as it is. If only a part of the Sun is in the picture, nothing is measured either.

> This was only tried on artificial pictures, because there was no recording from such a mount. There the angle was right to 0.15 degrees. Please [tell](https://github.com/skyctl-space/sunlapse/issues) how it does with yours.

## Reviewing in the window

The app opens the day you had open last, at the same frame and with the same tab. It plays the draft from the finished pictures, so the frame you see is the frame you act on.

**At the top** is what you have decided but the video does not have yet, and how long making it will take. *Update video* makes only what your changes need. You can go on working meanwhile: what you change then goes into the next video. *Stop* ends it; the frames that are finished are kept, and *Update video* goes on from there.

**Above the picture** are the four steps of a frame: the stack, aligned, sharpened, finished. Each says how it stands for the frame you see: *as in the video*, *new* (with adjustments that the video does not have), *preview* (nothing is made of this frame yet), or how far a run is.

**On the right**, *Frames* lists what was left out, what you should check, and why. *Sharpening* and *Color* have the adjustments, and *Export* makes a copy of the video, or files of its pictures (all below).

**To look closer,** pinch on the trackpad, turn the wheel with Cmd (Ctrl on Windows), or press + and −. Two fingers or dragging move the picture. A double click shows every pixel, and another one the whole picture. The place stays the same in every frame.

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
| + and − | zoom |
| Z, or a double click | every pixel, or the whole picture again |
| 0 | the whole picture |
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

*Sharpening* and *Color* change the frame you see while you move a slider or a point. The other frames follow when you look at them, and all of them when you press *Update video*. Everything is saved by itself, and Cmd + Z takes back one change at a time.

**Sharp frames** at the top of the panel are good ones to adjust on. Look at every pixel (Z) for the sharpening, and at a soft frame too: what is right for the sharpest may be too much for the others.

### Sharpening

| | |
|---|---|
| Noise | *Reduction* averages places that look the same, before anything is sharpened. 1 to 2 is usual; more takes fine detail along. On the Sun, 1 takes the grain out and leaves the fibrils |
| Deconvolution | takes out blur. *Sigma* is its width in pixels, *Iterations* how far it goes. If it seems to do nothing, the blur is wider than *Sigma*. Fine lines beside dark and bright bands mean too many iterations. *Prevent ringing* avoids dark rims where the picture is fully white |
| Unsharp masks | bring out details of the size *Sigma*. An *Amount* of 1 does nothing. *Other amount in the dark* is for prominences and the sky: below the *Limit* the other amount is used, and *Transition* is how gradual that is |
| Wavelets | make details stronger or weaker by their size, from 1 pixel to 32. A *Strength* of 1 does nothing. The *Noise limit* holds back what is as faint as the noise, best only in the two smallest sizes. On the Sun the unsharp masks do nearly the same: use one or the other. *Protect the edge* avoids a dark ring around the disc and a bright rim in it |
| Tone curve | what brightness becomes which. If it falls on the right, the disc is shown inverted |
| Brightness before sharpening | gives the darkest and the brightest pixel of every frame the same values. Usually not needed, because the frames have an even brightness already |

**Outside the disc** (Sun) gives the prominences and the sky their own sharpening and brightness; everything else in the panel then changes only the disc. It works for every day, also with a single exposure. *Show* has only the disc or only the outside on the screen while you adjust. The video always has both.

| | |
|---|---|
| Brightness | how many times brighter than the disc the outside is shown |
| Faint parts | how much more the faintest parts are lightened than the bright ones |
| Glow off | how much of the glow around the disc is taken off |
| Sigma, Iterations | deconvolution, as for the disc. Start low: prominences are faint and get noisy sooner |
| Detail size, Detail | one unsharp mask. A *Detail* of 1 does nothing |

### Color

| | |
|---|---|
| White balance | only for stacks in color: what red, green and blue are multiplied by. *Auto* gives a planet its published color, if its name is known, and otherwise takes out the green cast of the camera. Both are measured in all frames, and it is on for a new day. *As recorded* leaves the color alone |
| Black sky | only for stacks in color: takes off the light of the sky, which is not the same in red, green and blue |
| Saturation | only for stacks in color: 1 keeps the colors as strong as they are, 0 makes the picture gray |
| Color curves | one for each of red, green and blue, and one for all three after them. *Sat* is the saturation curve: how strong a color becomes for how strong it is. *Start from…* has a few colors to begin with |
| Local contrast | brings out faint structure of the size *Radius*. *Amount* is how much of it is mixed in; a lower *Limit* keeps noise down |

### Color with PixInsight

If you have [PixInsight](https://pixinsight.com), a process icon of yours can run on every frame. *Color with* at the top of the panel has the choice:

| | |
|---|---|
| SunLapse | the curves and the local contrast of the panel. Nothing else is needed |
| PixInsight | the icon gets the frame sharpened and gray, and makes the color. Stacks in color keep the color they were recorded with, without white balance |
| Both | the icon gets the frame in the color of the panel |

To make a process icon from what you did to one frame:

1. *Open in PixInsight* takes the frame there, as the icon will get it.
2. Process it as you like. Work on the picture itself, not on a preview, and without masks: every frame comes alone.
3. Right-click the picture and choose *Load History Explorer*. Drag the small triangle at the lower left of that window onto the workspace. This makes one icon with all your steps.
4. In the menu, *Process*, *Process Icons*, *Save Process Icons*.
5. *Choose…* that file in SunLapse. If it has several icons, a menu lets you pick one. An icon called `sunlapse` is taken first.

PixInsight is too slow to follow your hand, so the frame is shown without it. *Try on this frame* runs the icon on that one, in about 15 seconds. *Update video* runs it on all, at about two seconds a frame. SunLapse starts a PixInsight of its own for this and ends it afterwards; the one you have open is left alone.

An icon made on a gray frame is for *PixInsight*, one made on a frame in color for *Both*.

On the command line it is `sunlapse look 2026-12-22 --pixinsight icons.xpsm`, with `--icon NAME` for one of several and `--after-color` for *Both*. `--no-pixinsight` goes back.

### Curves

Drag a point, or click on a free place to add one. A double click or Delete removes it. The arrow keys move the point that was chosen last by a small step, with Shift by a larger one, and *In* and *Out* take exact numbers. Behind the curve is how often each brightness occurs, on a logarithmic scale; the dashed line is the curve that the video has. *Widen the dark part* only changes the drawing.

### Comparing, and going back

*In the video*, *Split* with a line to drag, and *New* compare the frame with the video's. Hold B to see the video's for a moment.

The settings of each video are kept with a number; click on it to use them again. *Go back to the video's settings* undoes all that is new. A new day starts with the settings of the last day [of the same kind](#the-moon-planets-and-eclipses).

### Bringing settings along

*Show file* shows the settings in use, to give them to somebody or to keep them. *Import…* reads such a file.

In *Sharpening*, *Import…* also takes a settings file of ImPPG (`.xml`). What cannot be taken over is listed.

On the command line it is `sunlapse look 2026-12-22 --file settings.xml`, and `sunlapse look 2026-12-22` tells what is in use.

## Exporting a copy

A run makes one video, with every pixel. *Export* makes a copy of it for a certain place. It is optional, and it changes nothing in the day.

| | |
|---|---|
| Size | the usual ones, or any width and height. *Turn* makes it upright instead of wide |
| Part of the picture | drag the bright frame, or its corners, or pinch. *Fill* shows as much as possible without bars, *Whole picture* everything, with black bars where it does not reach |
| Speed | how many frames of the day are shown in one second, 1 to 60. It begins with the speed of the full video, 24. The panel tells how long the copy will be |
| Logo | a PNG, JPEG or WebP file; transparent parts stay transparent. Drag it anywhere, or choose one of the nine places. The blue dot, a pinch on it, or *Size* makes it larger or smaller. *Opacity* below 100 % makes it a faint watermark. *Size* and *Margin* are parts of the video's width |

The buttons 3, 6, 12 and 24 beside *Play* set the speed of the copy while *Export* is open, and *Play* shows it that fast. In the other tabs they only change how fast you look through the day. No picture and no video of the day has to be made again for another speed. A copy with fewer than 24 frames per second shows each of them more than once, because some players and web sites refuse such a video.

This is with *Video* chosen at the top. *Pictures* and *One still* are in the [next section](#pictures-for-pixinsight-and-other-programs).

*Export…* asks where the file goes. It is H.264 in MP4, which plays everywhere. The choices are kept for the next time. If the video is not up to date, update it first: the copy has what the video has.

On the command line:

```
sunlapse export 2026-12-22 --help
```

## Pictures for PixInsight and other programs

To go on with the pictures yourself, choose at the top of *Export*:

- **Pictures** makes a new folder with one file for each frame of the video, in order. Frames that you left out are not in it.
- **One still** makes one file, of the frame on the screen.

Then choose how far they are made:

| Step | What you get |
|---|---|
| Aligned | the light as it was recorded, linear. Several exposures are put together, the frames are aligned, a planet is averaged with its neighbors. Nothing else, so you can sharpen yourself |
| Sharpened | also with your sharpening and its tone curve, before the color. This is the usual choice for PixInsight: only the color is left to do |
| Finished | with the color, as in the video |

Finished pictures are TIFF files with 16 bits for each color. The others are FITS files with 32 bits, with the time, the exposure and the other headers of your stacks, or TIFF with 16 bits if your program does not read FITS. All of them are deeper than the pictures in the folder `processed`, which are only for the video.

You get the whole picture, or with *A part* what is in the bright frame. It is never resized. The frame has the shape of the size that is chosen under *Video*. On finished pictures you can put your logo.

The panel tells how much space it takes. *Export…* asks for a place. For *Pictures*, SunLapse makes a new folder there, such as `SunLapse 2026-12-22 sharpened`, and never writes into one that is there already. The files in it are named like `SunLapse_0001_093015_sharpened.fits`: the number in the video, the time, the step. If you press *Stop*, nothing is left.

Afterwards *Show in Finder* shows what was made. *Open in PixInsight* opens a still, if you have PixInsight. To work on a whole folder there, set up your process on one picture and run it on the others with an ImageContainer.

The pictures have the adjustments of the video, like a copy of it. If you changed something since, update the video first.

On the command line:

```
sunlapse export 2026-12-22 --as pictures --stage aligned --to ~/Pictures/aligned
sunlapse export 2026-12-22 --as still --frame 093015
```

Without `--stage` and `--format` it is as the last time. Without `--frame` it is the sharpest frame.

## Freeing disk space

```
sunlapse drop 2026-12-22 --dry-run      # how much it would free
sunlapse drop 2026-12-22                # everything but the final pictures and the video
```

The files go to the Trash of the drive they are on, so the space is free after the Trash is emptied. Your stacks and `session.json` stay, so everything can be made again.
