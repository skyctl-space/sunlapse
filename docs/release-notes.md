**The Mac app is signed and notarized now: it opens normally, with no *Open Anyway*.**

- **On a Mac,** SunLapse is signed with a Developer ID and checked by Apple, so macOS opens it like any other app (it checks with Apple the first time, so be online). The disk image and the update that the app loads are notarized too. Before, every Mac asked you to allow it in *Privacy & Security*.
- **On Windows** the installer is still not signed with a paid certificate, so Windows warns you the first time: *More info*, *Run anyway*.
- Each finished app is started once before a release is made, and its signature is checked, so an app that does not open never reaches you.

**If you come from beta 15 or earlier, that is the only change.** Your days, videos and looks stay as they are.

**Better French, and the field rotation is easy to find.**

- **The French was reviewed by an observer** who uses SunLapse: *empiler*, *tuiles*, *poses*, *le champ* and many more. [Thank you!](https://github.com/skyctl-space/sunlapse/issues/1) The Spanish was made by a machine and nobody has reviewed it yet. [Tell](https://github.com/skyctl-space/sunlapse/issues) what reads oddly.
- **Field rotation** has its own line in *Frames*, *All settings for frames*. It says how far the camera's view turned over the day, as with an alt-azimuth mount, and whether the frames are turned back. If there is nothing to choose, it says why. Before, there was only a button, and only on some days.
- **There is a [manual](https://skyctl.space/sunlapse/manual/) now,** with [every feature and where to find it](https://skyctl.space/sunlapse/manual/features.html) and [how it works](https://skyctl.space/sunlapse/manual/how-it-works.html). *Help* opens it. It is in English.

**If you come from beta 13 or earlier, SunLapse also speaks Spanish and French, and making a day from videos is kinder to smaller computers.**

- **Spanish and French:** the window takes the language of your computer. You can change it above the list of days or in *Settings*. Web pages that you export show themselves in the language of whoever looks at them.

The next points come from [the first report from Linux](https://github.com/skyctl-space/sunlapse/issues/1). Thank you!

- **The picture of a trial stack is really the stack.** The rough picture could stay on the screen under the words *Trial stack of this video*.
- **The sliders of a look stay where they are** when you change a single setting. Only a slider that works on the same setting goes back to its middle; what it did is kept.
- **Finding the best way to stack your videos is much less work,** 11 minutes instead of an hour on the laptop of that report. It tries three videos instead of five, reads each only as often as needed, and compares only the part with the planet.
- **Your computer stays free.** SunLapse stops stacking a video as soon as you go on to another one, and leaves some of the processor to everything else. You can also turn off that each video you stop at is stacked, and press *Stack this video* for those you want.
- **A video is no longer left out only because its first rough picture looks bad,** unless it is dark. It is marked instead.
- **You cut or renamed videos after opening the day?** SunLapse notices, and reads the folder again.
- **Remove a day** with the bin beside it in the list. Its videos and stacks from your recorder stay where they are.
- **The estimate before the first stack** comes from your own computer now.
- *Correct something…* opens what was called *Something is wrong here…* before, and a folder with a single video or picture says why it cannot become a timelapse.

**If you come from beta 12 or earlier, a copy can also be a web page, and there is a Linux version.** The page has a line of the day under the video, to drag to any moment, as on [SunLapse's own page](https://skyctl.space/sunlapse/). Choose it among the copies in *Video*. [More about it](https://skyctl.space/sunlapse/manual/video.html)

**If you come from beta 11 or earlier, *Show me* is easier to read.** Its heading no longer covers the path at the top, and in a narrow window no note covers the list on the right.

**If you come from beta 10 or earlier, adjusting while you look closer also stays quick.** The rest of the picture no longer gets in the way of your next change.

- **Closer views:** SunLapse adjusts what is on the screen first. The rest of the picture follows when you pause, move the picture or zoom, and is given up when you change something again. Before, it was always finished, which made the next change slow, above all on older computers.
- **Outside the disc:** it could keep an old result when *Less grain* was changed while its own sharpening was off. It follows now.
- **On a Mac,** the disk image has a picture that shows where SunLapse goes.

**If you come from beta 9 or earlier, videos also take about half the time.** The code that sharpens every picture changed for that, so tell us if a picture looks different from before.

- **Sharpening and *Less grain* are faster,** about twice on a Mac and three to four times on a Surface from 2017. A day of 443 pictures, from the sharpening to the finished video, takes under three minutes on a Mac with an M4 instead of almost six.
- **On a Mac, its own video encoder writes the videos,** and a copy takes seconds. The full video has the same quality and size as before; copies are about a third larger. If you want them smaller, write `encoder = "software"` in the [settings file](https://skyctl.space/sunlapse/manual/settings.html).
- **On Windows** the video is made with quicker settings.

Your finished videos stay as they are. Only what you make again is made in the new way.

In an eclipse, clouds that cover only a part of the Sun are often not noticed: stop there and press `X`. Eclipses of the Moon were tried only on drawn pictures, and a color camera behind an H-alpha filter not at all. [Tell](https://github.com/skyctl-space/sunlapse/issues) how yours looks.

**If you come from beta 6 or earlier,** the window is new as well: you look first, then SunLapse works. A small draft of your whole day plays after a few seconds, a path in colors leads to the finished video, and **Show me** explains the buttons. You can also [measure, with the Earth for scale](https://skyctl.space/sunlapse/manual/measuring.html).

**If you have an earlier beta,** press *Get 1.0 rc1* at the top of the window. It loads and installs this version, and starts again. Your days, videos and looks stay as they are. If it says that the file system is read-only, quit SunLapse, drag it from the disk image to Applications, and open that one.

| Your computer | File |
|---|---|
| Mac with Apple silicon (M1 and later) | `Mac-Apple-silicon.dmg` |
| Windows 10 or 11 | `Windows.exe` |
| Ubuntu, Debian or Linux Mint | `Linux.deb` |
| Any other Linux | `Linux.AppImage` |

The Mac app is notarized by Apple and opens normally. The Windows installer is not signed with a paid certificate, so Windows warns you the first time: *More info*, *Run anyway*. On Linux, allow the AppImage to run first (*Properties*, *Executable as Program*). [Installing SunLapse](https://skyctl.space/sunlapse/manual/install.html) has every step.

New to SunLapse? [Your first timelapse](https://skyctl.space/sunlapse/manual/first-timelapse.html) goes through a day step by step. Tell [what was hard to find](https://github.com/skyctl-space/sunlapse/issues): that helps most.

ffmpeg is inside, under the GPL, version 3. The file `licences/ffmpeg.txt` in the app tells where it is from and where its source is.
