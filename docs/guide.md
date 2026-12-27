# Guide

Everything in detail. To install it, see [Installing SunLapse](install.md); to go through a day for the first time, [Your first timelapse](walkthrough.md). [What SunLapse can do](features.md) lists every feature and where it is, and [How it works](how-it-works.md) tells what happens to your pictures.

## Settings

*Settings* at the top right (Cmd + , or Ctrl + ,) has the folders: what was found by itself, and *Choose…* for anything else. You do not have to go there first. Without a choice of yours, the videos and working files go to the folder that the list of days names, and an external drive is better for them: a day of 400 pictures takes about 10 GB.

**Which drive the stacks come from:** every connected drive with a folder `skyctl` or `rustflare` is looked at. If a day is on two of them, the one with more stacks of that day is taken. A folder that you choose is used instead of the drives.

**Days that you copied somewhere else,** to free the recorder's drive: *Add a folder…* takes a copy of SkyCtl's data folder, with its `stacks` in it. Its days are in the list with the others. A day that you made before, and whose stacks are not where they were, finds them there by itself. Nothing is made again for that.

The settings are kept in `~/.config/sunlapse/config.toml` (Windows: `%APPDATA%\sunlapse\config.toml`), or in the file named by the variable `SUNLAPSE_CONFIG`. The command line reads the same file. A few settings are only there:

```toml
sessions = "/Volumes/My Drive/Solar"          # one folder per day is made in here; the only one that is required

# source = "/Volumes/ASTRODRIVE/skyctl"       # SkyCtl's data
# archives = ["/Volumes/My Drive/Astro/skyctl"]  # copies of it, looked at too
# ffmpeg = "/path/to/ffmpeg"
# pixinsight = "/path/to/PixInsight.app"      # only if it is not where it is usually installed
# editor = "/Applications/Siril.app"          # what single pictures are opened with; otherwise PixInsight, or Siril
# allow_internal_disk = true
# encoder = "software"                        # on a Mac: do not use its own encoder; slower, and copies are smaller

[rules]
# orient = "after"                            # bring the day to the orientation after the meridian flip
# derotate = "off"                            # for new days: do not turn the frames of an alt-azimuth mount back ("auto", "on", "off")

[video]
# fps = 30.0
```

**The language** of the window is that of your computer, if it is English, Spanish or French, and otherwise English. *Language* in the settings, or the choice above the list of days, changes it. This guide, the command line and the names of files are in English. If a translation is wrong or odd, [tell us](https://github.com/skyctl-space/sunlapse/issues), or [correct it](translating.md).

**New versions:** SunLapse asks GitHub when it starts, and once a day. If there is one, a button *Get …* appears at the top. Nothing is loaded or installed before you press it and say so. You can switch this off, and look yourself in *Help and keys*, *About SunLapse*. *Also test versions* offers what comes next, earlier and less tried; it is off unless you switch it on.

## A day

You look first, then SunLapse works. Choose a day from the list and press *Open*. After some seconds you see a small, moving draft of the whole day, aligned and in color. On it you decide everything. Then one button makes the video, which takes about three minutes for 400 frames on a recent Mac and asks nothing more.

**The path** at the top has a station for each decision, each with its number and color. Go to them in any order, and back again whenever you like. None of them has to be visited.

| Station | What you decide there |
|---|---|
| Stacks | only for [days from videos](#stacks-from-videos): how the videos are stacked |
| Frames | which frames go into the video |
| Look | sharpening and color |
| Video | its speed, copies in other sizes, and the frames as files |
| Finished | the finished video, and what was made with it |

**The line below it** says what to do now. At its right end, one bright button always leads on: to the next station, and from *Video* it makes the video. At its left end, *Back* leads back. Going back changes nothing. A button has the color of the station it leads to.

**Show me,** or `H`, explains the station you are at, with notes that point at the buttons. It opens by itself the first time you come to a station; any click closes it. *Help and keys* shows the whole way in four pictures.

![Look, with notes that point at the looks, the sliders, the frames to check, the buttons on the picture, and the ways back and on](images/show.jpg)

*Settings*, *Help in the window*, switches the line and the notes off. Then the button that makes the video is in the path.

**Make the video** makes everything that is missing, and later *Update the video* does the same. Beside it you see what that is, and how long each part takes. If you need no more decisions, *Make it now* starts it from any station before. After a change of a finished day, a dot marks the station where something is not in the video yet, and only what depends on it is made again.

**While it works** you can go on looking around, or open another day that was open before; a new one has to wait. What you change meanwhile goes into the next video. *Stop* keeps what is finished, and the next start goes on from there.

**New pictures** that were recorded since are told in the list of days. They are taken in when you open the day, or with *Take them in* while it is open.

### Draft and frame

While the day plays, you see the draft: small pictures, made in memory in about a minute for a long day. It plays roughly from the first seconds on. When you stop, the frame on the screen is made with every pixel, as it will be in the video. Judge motion, clouds and color on the draft, and detail and grain on the frame. The box at the top left of the picture says which one you see.

### Removing a day

The bin beside a day in the list moves everything SunLapse made of it to the Trash: its video, the adjustments, the working files, and the stacks it made from your videos. It says first how much that is. The pictures and videos you recorded stay where they are, so you can open the day again. A day from SkyCtl comes back to the list as a new one by itself, as long as its stacks are there.

To get back only space, use *Free … on the disk* in *Finished*: the video and the adjustments stay.

### What is on the disk

Opening a day makes no pictures. After the video was made, the folder of the day holds:

| Folder or file | What is in it |
|---|---|
| `blinked` | the good stacks, all the same way up, with even brightness |
| `aligned` | the same, aligned on the limb and cropped |
| `calibrated` | sharpened |
| `processed` | the final pictures, as JPEG |
| `SunLapse DATE full.mov` | the video, with every pixel of the pictures, HEVC |
| `SunLapse DATE 1080x1920.mp4`, `SunLapse DATE.gif` and the like | the copies that you wanted |
| `SunLapse DATE web page` | a folder with the day as a web page, if you wanted it |
| `looks` | the versions of your adjustments |
| `session.json` | every decision and its reason |

If the work is interrupted, it goes on with the first frame that is not finished.

On the command line, `sunlapse run 2026-12-22` makes a day at once, with the adjustments of the day you worked on last.

**Each target of a date is a day of its own.** The Sun is called like the date. Everything else that SkyCtl recorded has its name added: `sunlapse run "2026-12-24 Jupiter"`, or `sunlapse run 2026-12-24 --target jupiter`. A second camera on the Sun is `2026-12-22 Sun ASI533MC-Pro`.

### Stacks of other programs

*Open a folder of pictures or videos…*, in the list of days, takes a folder with the stacks of one day. It then stands in the list with the others, under the folder's name.

- **Files:** FITS, TIFF or PNG with 8, 16 or 32 bits, all in the folder itself. Folders inside it are not looked at.
- **Monochrome or in color.** A picture with three equal color planes counts as monochrome.
- **Single raw frames of a color camera** get their colors, if the header of the FITS file names the pattern of the filters (`BAYERPAT`). When all pixels see the same, the picture stays monochrome, whatever the header says.
- **The edge of the Sun or the Moon has to be in the picture,** because the frames are aligned on it; a planet has to be there as a whole. Close-ups of the surface do not work yet.
- **Not sharpened,** if you have the choice, because that is done here. AutoStakkert's `_conv` copies are passed over when the plain ones are there too.

In *Frames*, *All settings for frames*, *Files not used* lists what was passed over, and why.

**The order** can be changed there, too, with *Sorted by*:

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

If you saved the videos (SER files), SunLapse can make the stacks from them, on a Mac and on Linux for now. It needs at least two. Open their folder as you would open a folder of stacks. Every video gets a rough picture from a few of its frames, which takes seconds and not half an hour. With these you look through the night, leave out the bad videos and choose a look. Only the videos that you keep are stacked, when you make the video.

**How they are stacked** is chosen in *Stacks*. The sharpest pictures of a video are put together, as a whole or in small patches that are aligned on their own. Fewer pictures are crisper, more of them have less grain. Choose a way, and the video on the screen is stacked with it. *Sharpest*, *Typical* and *Poorest* lead to other videos. A trial stack takes some seconds on a fast computer and longer on others; it ends when you go to another video. If that is too much for yours, turn off *Stack each video I stop at*: then only *Stack this video*, on the picture, stacks one.

If you want to know it better, let SunLapse find the best way: it tries twelve on three of the videos that you keep, in some minutes, and suggests the one with the fewest pictures that are good enough. You can go on meanwhile.

**Look at a stacked video before you sharpen.** The rough pictures are softer and have more grain. The box on the picture says which of them you see. Because of that grain, only dark videos are left out for you; those that look dim or patchy stay in and are marked, until you decide.

**If you add videos, delete some, or cut them again under other names,** *Frames* tells it, and *Read the folder again* takes the new ones in. What you decided about the others stays. You can delete the videos when they are stacked: the stacks stay.

If SkyCtl kept only its stacks for a part of the day, these fill the gaps. If the videos of a day are still there, *Stack the videos again…*, in *All settings for frames*, opens another day from them, so you can compare.

On the command line:

```
sunlapse run --folder "/Volumes/My Drive/Jupiter"                # a folder with only videos: stacks them, then makes the timelapse
sunlapse stack "/Volumes/My Drive/Jupiter" --try                 # only tells which settings are best
sunlapse stack "/Volumes/My Drive/Jupiter" --keep 30 --patches false
```

The videos are only read. The stacks go to the folder `stacks` beside your days. If SkyCtl's folder has a dark that fits a video, it is used. It has to be taken with the same settings, on the same part of the sensor, and with at least as many frames as are kept of a video. Take 200 or more.

### The Moon, planets and eclipses

What the pictures show is guessed from the names of the folder and the files, such as `Jup` or `moon`. If it is wrong, change *Pictures of* in *Frames*, *All settings for frames*. The pictures are then read again.

| Pictures of | Aligned on | |
|---|---|---|
| the Sun | its edge | An eclipse is noticed by itself: the Moon in front does not disturb the alignment. A frame is then compared with the ones around it, so a single cloud is left out, but not a long stretch of thin haze |
| the Moon | the bright part of its edge | A frame is only compared with the ones around it. So clouds are left out, but not a lunar eclipse, and the shadow stays as dark as it was |
| a planet | its outline, with rings or a phase | The whole planet has to be in every picture, at least 15 pixels wide |

**A small Sun or Moon in a large sky,** as with a short telescope, is framed for you: only the part around it is used. It is larger in the video, and everything is quicker. *All settings for frames* has a button for the whole pictures; on the command line it is `--whole true`.

A new day of the Sun or the Moon starts with the settings of the last one of the same kind, or else with mild sharpening. So does a planet, if the one before was about as large in the picture. Otherwise a planet starts with settings made for its size:

- **The colors are laid on each other.** The air makes a small spectrum of a low planet, with a red rim on one side and a blue one on the other. Red and blue are moved onto green in every frame. *All settings for frames* says by how much, with a button to leave them as recorded; on the command line it is `--join-colors false`.
- **The planet gets the color it has,** if its name is in the folder, the file names or the header, such as `Jupiter` or `Sat`. The white balance is then worked out from its published color.
- **Each picture is averaged with its neighbors,** up to a minute before and after it, if they are at most 50 seconds apart. This takes out noise, so you can sharpen more. Longer times take out more, but small spots and the shadow of a moon fade. The rotation of Jupiter and Mars is taken out first. *Average with neighbors* in *All settings for frames* has other times and *no*. The draft and the frame on the screen are averaged as well.
- **It is sharpened more than the Sun.** The tools are the same, but the blur of a planet is often several pixels wide, so the settings of a solar day do little. Noise is taken out first, then deconvolution, then wavelets.

- **Planets turn quickly.** Each stack has to be short enough not to blur by itself: SunLapse does not take the rotation out.
- **Exposures:** keep one exposure for as long as you can. In a lunar eclipse a longer one is needed in the shadow; the video then jumps in brightness there.

On the command line it is `sunlapse run --folder FOLDER --subject moon` (or `sun`, or `planet`).

> This was tried on real stacks of Saturn and Jupiter. Mars and Venus have a bright, hard edge that shows rings sooner: start with less deconvolution there. The Moon was tried on 62 stacks of one evening, with a part of its edge in the picture. An eclipse of the Sun was tried on the 734 raw color frames of one, of 14 October 2023; eclipses of the Moon only on drawn pictures. In an eclipse, clouds that cover only a part of the Sun are often not noticed: leave those frames out with `X`. Please [tell](https://github.com/skyctl-space/sunlapse/issues) how it does with yours.

### Several exposures

A long exposure shows what is faint, a short one what is bright. SkyCtl records both in turn, and SunLapse puts each round together to one frame:

| | In SkyCtl | |
|---|---|---|
| Sun | *+ Prominence* | the disc as always, and the prominences about 8 times longer. Leave *Black disc on prominence stacks* off, and let it save the disc's position |
| Moon, eclipses | *HDR lanes* | for example three exposures, each 4 times longer than the one before. The shortest must not be overexposed anywhere |

Keep the gain and the field the same for the whole recording. Nothing has to be set in SunLapse: it finds the exposures that belong together, moves them onto each other and adds them. The line under the picture then says *2 exposures*, and *Look* has the slider *Prominences* at the top. A round that lacks a long exposure is still a frame, only with more noise in the faint parts.

For the Sun, *Outside the disc* in [all settings](#sharpening) is then on from the start. For the Moon and planets there is *Lift the dark* under *Tone curve*.

### What is decided for you

- Dark, dim and patchy frames are left out. Soft and noisy ones are kept, and marked. (Patchy ones are only looked for in SkyCtl's stacks.)
- A few frames are left out when the mount was bumped and keeping them would make the common picture much smaller.
- Frames may have different sizes, for example after you changed the camera's region. The picture is what the frames of the most common size share. A larger frame is used, and one that is too small for that is left out. *Take back* in *Frames* uses those too, and the whole video gets as small as they are.
- Frames after the meridian flip are turned by 180 degrees.
- If the whole Sun is in the picture and it turns over the day, every frame is [turned back](#alt-azimuth-mounts).

`sunlapse status 2026-12-22` lists what was left out or marked, and why.

### Alt-azimuth mounts

On such a mount the camera stays level while the sky turns, so the Sun turns in the picture, by 100 degrees and more over a long summer day. SunLapse measures this in the pictures, without knowing your place or your mount, and turns every frame back to how the first one stands. The Sun's own rotation is told apart from it and stays in the video.

It is done by itself when the whole disc is in the picture and the field turned by a degree or more. *Frames* then says by how much, and *All settings for frames* has a button for it: *Let it turn, as recorded* switches it off, *Turn every frame back* on again. On a day where nothing turned, there is no such button. On the command line it is `sunlapse run DATE --derotate off` (or `on`, or `auto`). The picture becomes a square around the disc.

The rotation of a planet is another thing. For Jupiter and Mars it is taken out when each picture is [averaged with its neighbors](#the-moon-planets-and-eclipses). The field rotation of planets and the Moon is not measured.

It needs something to go by: spots, filaments or other structure. A disc without any is left as it is. If only a part of the Sun is in the picture, the turning is measured too, but the frames stay as recorded: they would lose their corners. *Measure* uses it to keep marks on their spots.

> This was only tried on artificial pictures, because there was no recording from such a mount. There the angle was right to 0.15 degrees. Please [tell](https://github.com/skyctl-space/sunlapse/issues) how it does with yours.

## Frames

*Frames* lists what was left out for you, by its reason, and what looks worse than the others but is still in. Click on a small picture to go there. *Take back* does it for a whole group. For the doubtful ones there are *Leave them out* and *They are fine*.

**Play the day** and stop when something disturbs you. Then leave the frame out with *Leave out* or `X`. Drag with Shift over the time line to select a stretch, and leave it out as a whole.

**The time line** shows how sharp each frame is. A yellow dot is one to check, a red mark one that is left out.

**What SunLapse worked out** about the day is below the list, such as the meridian flip and the size of the picture. *All settings for frames* has what can be corrected.

Taking back a frame in which the mount had moved makes the whole picture smaller, because all frames share it. The window tells how much. If the frames that are left out now would allow a larger picture, *Frames* offers it: *Align again for 3 % more picture*.

**To look closer,** press *Closer*, pinch on the trackpad, or turn the wheel with Cmd (Ctrl on Windows and Linux). Two fingers or dragging move the picture. A double click shows every pixel, and another one the whole picture. The place stays the same in every frame.

**Adjusting while you look closer** changes only what is on the screen, with every pixel, so it follows the slider quickly. The closer you are, the quicker it is. The rest of the picture follows when you let go.

**What the picture shows** can be changed at its top right: the finished frame, or an earlier step of it, also as it was recorded. *Faint tiles and smudges* shows these with much more contrast.

| Key | What it does |
|---|---|
| Space | play, or stop |
| Left, Right | one frame back or on; with Shift, select |
| Page keys | ten frames back or on |
| X | leave the frame or the selection out, or take it back |
| N, Shift + N | the next problem, the one before |
| S | the sharpest, a typical and the poorest frame |
| 1 to 5 | the stations of the path |
| H | what is what on the screen |
| Z, or a double click | every pixel, or the whole picture |
| + and − | closer, away |
| 0 | the whole picture |
| B | hold it to see the look of the video |
| M | [measure](#measuring), with the Earth for scale |
| C | faint tiles and smudges |
| Esc | clears the selection |
| Up, Down | in the list, from day to day; Return opens one |
| Cmd + Z | undo |
| Cmd + Return | make the video |
| Cmd + , | the settings |

On Windows and Linux it is Ctrl instead of Cmd.

### On the command line

Look at the video, then change what you do not like and run the same command again. Only the stages that depend on the change are redone.

```
sunlapse discard 2026-12-22 --frame 134159            # one frame, by its local time
sunlapse discard 2026-12-22 --frame 134159-135100     # a cloudy stretch
sunlapse restore 2026-12-22 --frame 105923            # take one back
sunlapse run 2026-12-22
```

Discarding only makes the video again, and so does restoring a frame that you discarded. Restoring one that was left out from the start begins at the alignment, because the crop depends on all frames. Your own verdicts are kept when the automatic ones are worked out again.

Smudges and dust are not recognized, so those frames are yours to discard.

## Look

**Start with a look:** the small pictures show your own day with each of them. *As last time* has the settings of the last day [of the same kind](#the-moon-planets-and-eclipses).

**Then move the sliders** until you like it. In their middle they leave the look as it is, and a double click brings them back there. A slider that would do nothing on this day is not shown.

| Slider | |
|---|---|
| Prominences | what is outside the disc, on its own. With one exposure they get grainy when they are made much brighter |
| Detail | how much is sharpened |
| Less grain | averages places that look the same, before anything is sharpened |
| Brightness | of the finished picture |
| Color | how strong the colors are |

**Check it on** has the sharpest frame, a typical one and the poorest (`S` goes through them). What is right for the sharpest may be too much for the others. Look at every pixel (`Z`) for the detail, and press play to see the whole day with it.

Everything is saved by itself, and Cmd + Z takes back one change at a time.

**Every single setting** is in *All settings for the look*, at the bottom of the panel. The rest of this chapter is about those. If you change one of them, your look is called *Own settings*, and the sliders stay where they are. Only a slider that works on the same setting begins at its middle again; what it did is kept.

### Sharpening

| | |
|---|---|
| Noise | *Reduction* averages places that look the same, before anything is sharpened. 1 to 2 is usual; more takes fine detail along. On the Sun, 1 takes the grain out and leaves the fibrils |
| Deconvolution | takes out blur. *Sigma* is its width in pixels, *Iterations* how far it goes. If it seems to do nothing, the blur is wider than *Sigma*. Fine lines beside dark and bright bands mean too many iterations. *Prevent ringing* avoids dark rims where the picture is fully white |
| Unsharp masks | bring out details of the size *Sigma*. An *Amount* of 1 does nothing. *Other amount in the dark* is for prominences and the sky: below the *Limit* the other amount is used, and *Transition* is how gradual that is |
| Wavelets | make details stronger or weaker by their size, from 1 pixel to 32. A *Strength* of 1 does nothing. The *Noise limit* holds back what is as faint as the noise, best only in the two smallest sizes. On the Sun the unsharp masks do nearly the same: use one or the other. *Protect the edge* avoids a dark ring around the disc and a bright rim in it |
| Tone curve | what brightness becomes which. If it falls on the right, the disc is shown inverted |
| Brightness before sharpening | gives the darkest and the brightest pixel of every frame the same values. Usually not needed, because the frames have an even brightness already |

**Outside the disc** (Sun) gives the prominences and the sky their own sharpening and brightness; everything else then changes only the disc. It works for every day, also with a single exposure. *Show* has only the disc or only the outside on the screen while you adjust. The video always has both.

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
| Color curves | one for each of red, green and blue, and one for all three after them. *Sat* is the saturation curve: how strong a color becomes for how strong it is. For a gray Sun, *Start from…* has a few colors to begin with, and changes only these curves |
| Local contrast | brings out faint structure of the size *Radius*. *Amount* is how much of it is mixed in; a lower *Limit* keeps noise down |

### Color with PixInsight

If you have [PixInsight](https://pixinsight.com), a process icon of yours can run on every frame. Press *Color it with your own PixInsight process…* in *Look*. *Color with* has the choice:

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
5. *Choose a process icon…* takes that file in SunLapse, and *Change…* another one later. If it has several icons, a menu lets you pick one. An icon called `sunlapse` is taken first.

PixInsight is too slow to follow your hand, so the frame is shown without it. *Try on this frame* runs the icon on that one, in about 15 seconds. The run for the video uses it on all, at about two seconds a frame. SunLapse starts a PixInsight of its own for this and ends it afterwards; the one you have open is left alone.

An icon made on a gray frame is for *PixInsight*, one made on a frame in color for *Both*.

On the command line it is `sunlapse look 2026-12-22 --pixinsight icons.xpsm`, with `--icon NAME` for one of several and `--after-color` for *Both*. `--no-pixinsight` goes back.

### Curves

Drag a point, or click on a free place to add one. A double click or Delete removes it. The arrow keys move the point that was chosen last by a small step, with Shift by a larger one, and *In* and *Out* take exact numbers. Behind the curve is how often each brightness occurs, on a logarithmic scale; the dashed line is the curve that the video has. *Widen the dark part* only changes the drawing.

### Comparing, and going back

When a day has a video and you changed the look, the picture has the buttons *Old*, *Split* with a line to drag, and *New*. Hold B to see the look of the video for a moment.

*Earlier looks* lists those that a video of this day was made with. *Take it* uses one again. *Back to the start of this look* puts the sliders to their middle, and *Back to the look of the video* undoes all that is new.

### Bringing settings along

In *All settings for the look*, *Show the file* shows the settings in use, to give them to somebody or to keep them. *Import…* reads such a file.

For the sharpening, *Import…* also takes a settings file of ImPPG (`.xml`). What cannot be taken over is listed.

On the command line it is `sunlapse look 2026-12-22 --file settings.xml`, and `sunlapse look 2026-12-22` tells what is in use.

## Video and copies

The full video is always made, with every frame and every pixel. *Speed* says how many frames are shown in one second. For another speed no picture has to be made again.

**Copies** are for showing the video somewhere. Tick the ones you want, such as *For a phone* or *Square*, a *GIF*, a *Web page*, or *Another size…*. They are made in the same run as the video, and again when the video changes. *As last time* takes those that you chose last.

| | |
|---|---|
| The part | drag the bright frame on the picture, or its corners, or pinch. *Fill* takes as much of the picture as possible without bars, *Whole picture* everything, with black bars where it does not reach |
| The size | any width and height. *Turn* makes it upright instead of wide |
| Another speed than the video | 1 to 60 frames a second. Below 24, each frame is in the file more than once, because some players and web sites refuse such a video |
| My logo on it | a PNG, JPEG or WebP file; transparent parts stay transparent. Drag it anywhere, or choose one of the nine places. The blue dot, a pinch on it, or *Size* makes it larger or smaller. *Opacity* below 100 % makes it a faint watermark. *Size* and *Margin* are parts of the video's width |
| With the measurements | the Earth for scale, rulers and marks, if you [laid them over the picture](#measuring) |
| One more in this size | for example two prominences of the same day |

**A GIF** plays by itself, again and again, in messages and on web pages that show no videos. It is much larger than a video of the same size, and how large depends on the picture: at 640 pixels, a day of the Sun can take more than 60 MB, an eclipse about 11. So you choose the most that it may have, 10 MB at first. To fit, it gets fewer colors, then fewer frames a second, and then fewer pixels; the day goes by as fast as before. *Finished* tells the size that it got. For more pixels in the same space, choose a smaller part or a higher speed. For everything else, a video looks better.

**A web page** shows the video with a line of the day under it, as on [SunLapse's own page](https://skyctl.space/sunlapse/): one bar for each frame, taller when it is sharper, with the time, the meridian flip, and a red mark for what you left out. Whoever looks at it can play it, or drag along the line to any moment. It is a folder:

- **On your computer,** open `index.html` in it, or press *Open* in *Finished*.
- **On your web site,** upload the whole folder. If you call it `sun`, the page is at `your-site/sun/`. It needs nothing else, and loads nothing from other sites.
- **Inside another page,** `<iframe src="sun/" width="100%" height="700" style="border:0"></iframe>` shows it.

The page is in the language of whoever looks at it, if that is English, Spanish or French. Type a *Title*, or leave it empty for one with the date, which is translated with the rest. *Times* are as recorded, in UTC, in any other time zone, or in that of whoever looks at the page; for these the page also tells the zone and the date there. If your pictures only have a time in their names, their time in UTC is not known, and they stay as recorded. The video in it is made small, about 13 MB for a day of the Sun. The page is made again with the next video, so if you change something in `index.html`, keep a copy elsewhere.

All other copies are H.264 in MP4, which plays everywhere. A copy is in the folder of the day, and *Finished* has a button to show it. If you take a copy out again, its file stays. *Save this copy somewhere else…* makes one from the finished video in a place of your choice; SunLapse does not follow what becomes of that file.

On the command line:

```
sunlapse export 2026-12-22 --as gif --most 25
sunlapse export 2026-12-22 --as page --title "Prominences in the west" --zone UTC
sunlapse export 2026-12-22 --help
```

## Pictures for PixInsight and other programs

To go on with the pictures yourself, there are two ways:

- **One frame:** *Frame to PixInsight…* or *Frame to Siril…* on the picture. It opens the frame there, or saves it as a file. No video is needed for that. *Open pictures with* in the *Settings* has the program, which can also be another one; for that TIFF is suggested first, because it may not read FITS. If you have none, the button is called *Save this frame…*.
- **All frames as files,** in *Video*: a folder with one file for each frame of the video, in order. Frames that you left out are not in it. It is made in the same run as the video.

Then choose how far they are made:

| Step | What you get |
|---|---|
| Aligned | the light as it was recorded, linear. Several exposures are put together, the frames are aligned, a planet is averaged with its neighbors. Nothing else, so you can sharpen yourself |
| Sharpened | also with your sharpening and its tone curve, before the color. This is the usual choice for PixInsight: only the color is left to do |
| Finished | with the color, as in the video |

The first two are FITS files with 32 bits, with the time, the exposure and the other headers of your stacks, or TIFF with 16 bits if your program does not read FITS. Finished pictures are TIFF files with 16 bits for each color, or PNG or JPEG for showing them.

> FITS files that beta 6 made are upside down in Siril. Make them again, or mirror them there from top to bottom.

You get the whole picture, or a part of it that you choose with the bright frame. It is never resized. On finished pictures you can put your logo and your [measurements](#measuring).

The panel tells how much space the files take. They are named like `SunLapse_0001_093015_sharpened.fits`: the number in the video, the time, the step. When they are made again, the old folder goes to the Trash. *Save them somewhere else…* makes a new folder in a place of your choice, and never writes into one that is there already.

The FITS files begin with the bottom row, as Siril and PixInsight expect it.

To work on a whole folder in PixInsight, set up your process on one picture and run it on the others with an ImageContainer.

On the command line:

```
sunlapse export 2026-12-22 --as pictures --stage aligned --to ~/Pictures/aligned
sunlapse export 2026-12-22 --as still --frame 093015
```

Without `--stage` and `--format` it is as the last time. Without `--frame` it is the sharpest frame.

## Measuring

On the Sun and the Moon you can measure, and show how large things are. Press *Measure* on the picture, or `M`, in *Look* or *Finished*.

![Measuring: the Earth beside a prominence, whose height is 161 300 km, and a scale at the bottom](images/measure.jpg)

**Laid over the picture:**

| | |
|---|---|
| Earth for scale | only on the Sun: as large as it would be there. Drag it to where you need it. *With the Moon* puts the Moon beside it, *At its distance* as far away as it is |
| Heights | circles above the edge, with their height |
| Scale | a bar with its length |
| Time | when the frame was recorded, in universal time |
| Edge | where the edge of the disc is |

**Measured by clicking:**

| | |
|---|---|
| Height | of a prominence above the edge: click on its top |
| Distance | between two points, along the curved surface or straight across: click on the words beside the value to change that |
| Path | along a filament: click on several points, or draw with the button held |
| Area | of a spot or a region, in millionths of the visible half of the Sun, and in Earths; on the Moon in km² |
| Place | latitude and longitude of a point |

The value stands beside the pointer before you click. The list below has everything that you measured, with a name if you give it one. The points can be dragged afterwards.

**North** has to be set once for each day, for the grid, the arrows and *Place*. Press *Set north…* and turn the grid until it fits. When the Sun was seen to turn, over an hour or more, the grid is already there to a few degrees. A link opens a map of the Sun of that day in your browser, to compare the spots. If the picture is mirrored, as with a star diagonal, say so there: if it is wrong, the regions are on the opposite side.

**What moves:** if north is set, marks on the Sun move with it through the day. Otherwise they are shown only close to the time when they were measured, and so are heights, because a prominence changes. A mark that is not on the present frame is gray in the list; click on its time to go there.

**What you laid over the picture stays with the day.** The video never shows it. Copies, finished pictures and a single frame can have it: tick *With the measurements*. The eye beside *Measure* hides it for a while.

**The words in the picture,** such as *Earth*, are in the language of the window. A copy that is made already keeps the ones it has.

**On the Moon,** latitude and longitude are lunar coordinates. They are worked out for the middle of the Earth, so they can be up to 1 degree off where you are. Lengths and areas are not affected. *Height* is for what stands out beyond the edge, not for the depth of a crater.

**How exact is it?** Values are rounded to what one recorded pixel is worth. Near the edge that is a lot, so farther than 80 degrees from the middle nothing is measured on the surface. In H-alpha the edge lies a little higher than the Sun's official one, so lengths may be too small by up to half a percent. With an equatorial mount that is not aligned well the picture turns a little over the day. That is measured, and a mark is within two or three recorded pixels of its spot after five hours. On a day from an earlier version it is looked up when you open *Measure* for the first time, which takes some seconds.

Planets cannot be measured yet.

## Freeing disk space

*Finished* has *Free … on the disk…*. It moves the working files to the Trash and keeps the videos and the finished pictures. If you change something later, they are made again from your stacks.

On the command line:

```
sunlapse drop 2026-12-22 --dry-run      # how much it would free
sunlapse drop 2026-12-22                # everything but the final pictures and the video
```

The files go to the Trash of the drive they are on, so the space is free after the Trash is emptied. Your stacks and `session.json` stay, so everything can be made again.
