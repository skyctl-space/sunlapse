**You choose how fast an exported video plays.** The *Export* tab has a *Speed*, from 1 to 60 frames of the day per second, and tells how long the copy will be.

- **Play shows it.** While *Export* is open, the day plays as fast as the copy will. The buttons 3, 6, 12 and 24 change it there too; in the other tabs they only change how fast you look through the day.
- **Nothing is made again.** The copy comes from the video you have, so a slow one and a fast one take seconds.
- **Slow copies play everywhere.** Below 24 frames per second each frame is shown more than once in the file, because some players and web sites refuse slower videos.
- On the command line it is `sunlapse export DAY --fps 12`.

**If you have an earlier beta,** press *Get 1.0 beta 4* at the top of the window. It loads and installs this version, and starts again. Your days and settings stay as they are.

Coming from beta 2? Planets, the Moon, eclipses, stacks in color, and coloring with PixInsight are [new since beta 3](https://github.com/skyctl-space/sunlapse/releases/tag/v1.0.0-beta.3).

| Your computer | File |
|---|---|
| Mac with Apple silicon (M1 and later) | `Mac-Apple-silicon.dmg` |
| Windows 10 or 11 | `Windows.exe` |

The files are not signed with a paid certificate, so the system warns you the first time: on a Mac use System Settings, Privacy & Security, *Open Anyway*; on Windows *More info*, *Run anyway*. [Installing SunLapse](https://github.com/skyctl-space/sunlapse/blob/main/docs/install.md) has every step.

Works on Windows in the automatic tests. **Nobody has made a whole video there yet.**

New to SunLapse? [Your first timelapse](https://github.com/skyctl-space/sunlapse/blob/main/docs/walkthrough.md) goes through a day step by step.

ffmpeg is inside, under the GPL, version 3. The file `licences/ffmpeg.txt` in the app tells where it is from and where its source is.
