**Color cameras and eclipses.** Single raw frames of a color camera get their colors now, and an eclipse of the Sun is framed and judged as it should be. Tried on the 734 raw frames of the annular eclipse of 14 October 2023.

- **Raw color frames.** If the header of a FITS file names the pattern of the camera's filters, the picture gets its colors, for the Sun, the Moon and planets alike. The pixels are asked, too: monochrome pictures stay monochrome.
- **A small Sun is framed for you.** With a short telescope, only the part around the Sun or the Moon is used. It is larger in the video, and everything is quicker. *All settings for frames* has a button for the whole pictures.
- **Eclipses of the Sun keep more frames.** Each one is compared with those around it, so the edge of the Moon and a long stretch of thin haze are no reason any more to leave it out. The full Sun before and after sets the brightness.
- **Large pictures need less memory.**

In an eclipse, clouds that cover only a part of the Sun are often not noticed: stop there and press `X`. Eclipses of the Moon were tried only on drawn pictures, and a color camera behind an H-alpha filter not at all. [Tell](https://github.com/skyctl-space/sunlapse/issues) how yours looks.

**If you come from beta 6 or earlier,** the window is new as well: you look first, then SunLapse works. A small draft of your whole day plays after a few seconds, a path in colors leads to the finished video, and **Show me** explains the buttons. You can also [measure, with the Earth for scale](https://github.com/skyctl-space/sunlapse/blob/main/docs/guide.md#measuring).

**If you have an earlier beta,** press *Get 1.0 beta 8* at the top of the window. It loads and installs this version, and starts again. Your days, videos and looks stay as they are. If it says that the file system is read-only, quit SunLapse, drag it from the disk image to Applications, and open that one.

| Your computer | File |
|---|---|
| Mac with Apple silicon (M1 and later) | `Mac-Apple-silicon.dmg` |
| Windows 10 or 11 | `Windows.exe` |

The files are not signed with a paid certificate, so the system warns you the first time: on a Mac use System Settings, Privacy & Security, *Open Anyway*; on Windows *More info*, *Run anyway*. [Installing SunLapse](https://github.com/skyctl-space/sunlapse/blob/main/docs/install.md) has every step.

Works on Windows in the automatic tests. **Nobody has made a whole video there yet.**

New to SunLapse? [Your first timelapse](https://github.com/skyctl-space/sunlapse/blob/main/docs/walkthrough.md) goes through a day step by step. Tell [what was hard to find](https://github.com/skyctl-space/sunlapse/issues): that helps most.

ffmpeg is inside, under the GPL, version 3. The file `licences/ffmpeg.txt` in the app tells where it is from and where its source is.
