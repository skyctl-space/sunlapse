**Go on with your pictures in PixInsight or any other program.** *Export* now also makes a folder with every frame, or one still.

- **Pictures** is a new folder with every frame of the video, in order. **One still** is the frame on the screen, and it opens in PixInsight with one click.
- **You choose how far they are made:** aligned and linear, sharpened, or finished with their color.
- **Nothing is lost on the way.** They are FITS files with 32 bits and all their headers, or TIFF with 16, in the size they were recorded, whole or a part of them. [More about the files](https://github.com/skyctl-space/sunlapse/blob/main/docs/guide.md#pictures-for-pixinsight-and-other-programs).

**The Sun with its prominences, from a real recording.** Beta 5 could put the two exposures of SkyCtl's *+ Prominence* together, but had seen few real ones. Now a real recording went through it, and it came out well. [How to record them](https://github.com/skyctl-space/sunlapse/blob/main/docs/guide.md#several-exposures).

Do you come from beta 4 or earlier? [Beta 5](https://github.com/skyctl-space/sunlapse/releases/tag/v1.0.0-beta.5) brought a lot: own adjustments outside the disc, sharper planets, and stacks from your videos.

**If you have an earlier beta,** press *Get 1.0 beta 6* at the top of the window. It loads and installs this version, and starts again. Your days and settings stay as they are. If it says that the file system is read-only, quit SunLapse, drag it from the disk image to Applications, and open that one.

| Your computer | File |
|---|---|
| Mac with Apple silicon (M1 and later) | `Mac-Apple-silicon.dmg` |
| Windows 10 or 11 | `Windows.exe` |

The files are not signed with a paid certificate, so the system warns you the first time: on a Mac use System Settings, Privacy & Security, *Open Anyway*; on Windows *More info*, *Run anyway*. [Installing SunLapse](https://github.com/skyctl-space/sunlapse/blob/main/docs/install.md) has every step.

Works on Windows in the automatic tests. **Nobody has made a whole video there yet.**

New to SunLapse? [Your first timelapse](https://github.com/skyctl-space/sunlapse/blob/main/docs/walkthrough.md) goes through a day step by step.

ffmpeg is inside, under the GPL, version 3. The file `licences/ffmpeg.txt` in the app tells where it is from and where its source is.
