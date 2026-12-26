**Show me is easier to read.** Its heading no longer covers the path at the top.

- ***Show me*:** on a finished video with the time or the Earth on it, the heading lay on the path. It is below now, and in a narrow window no note covers the list on the right.

**If you come from beta 10 or earlier, adjusting while you look closer also stays quick.** The rest of the picture no longer gets in the way of your next change.

- **Closer views:** SunLapse adjusts what is on the screen first. The rest of the picture follows when you pause, move the picture or zoom, and is given up when you change something again. Before, it was always finished, which made the next change slow, above all on older computers.
- **Outside the disc:** it could keep an old result when *Less grain* was changed while its own sharpening was off. It follows now.
- **On a Mac,** the disk image has a picture that shows where SunLapse goes.

**If you come from beta 9 or earlier, videos also take about half the time.** The code that sharpens every picture changed for that, so tell us if a picture looks different from before.

- **Sharpening and *Less grain* are faster,** about twice on a Mac and three to four times on a Surface from 2017. A day of 443 pictures, from the sharpening to the finished video, takes under three minutes on a Mac with an M4 instead of almost six.
- **On a Mac, its own video encoder writes the videos,** and a copy takes seconds. The full video has the same quality and size as before; copies are about a third larger. If you want them smaller, write `encoder = "software"` in the [settings file](https://github.com/skyctl-space/sunlapse/blob/main/docs/guide.md#settings).
- **On Windows** the video is made with quicker settings.

Your finished videos stay as they are. Only what you make again is made in the new way.

In an eclipse, clouds that cover only a part of the Sun are often not noticed: stop there and press `X`. Eclipses of the Moon were tried only on drawn pictures, and a color camera behind an H-alpha filter not at all. [Tell](https://github.com/skyctl-space/sunlapse/issues) how yours looks.

**If you come from beta 6 or earlier,** the window is new as well: you look first, then SunLapse works. A small draft of your whole day plays after a few seconds, a path in colors leads to the finished video, and **Show me** explains the buttons. You can also [measure, with the Earth for scale](https://github.com/skyctl-space/sunlapse/blob/main/docs/guide.md#measuring).

**If you have an earlier beta,** press *Get 1.0 beta 12* at the top of the window. It loads and installs this version, and starts again. Your days, videos and looks stay as they are. If it says that the file system is read-only, quit SunLapse, drag it from the disk image to Applications, and open that one.

| Your computer | File |
|---|---|
| Mac with Apple silicon (M1 and later) | `Mac-Apple-silicon.dmg` |
| Windows 10 or 11 | `Windows.exe` |

The files are not signed with a paid certificate, so the system warns you the first time: on a Mac use System Settings, Privacy & Security, *Open Anyway*; on Windows *More info*, *Run anyway*. [Installing SunLapse](https://github.com/skyctl-space/sunlapse/blob/main/docs/install.md) has every step.

New to SunLapse? [Your first timelapse](https://github.com/skyctl-space/sunlapse/blob/main/docs/walkthrough.md) goes through a day step by step. Tell [what was hard to find](https://github.com/skyctl-space/sunlapse/issues): that helps most.

ffmpeg is inside, under the GPL, version 3. The file `licences/ffmpeg.txt` in the app tells where it is from and where its source is.
