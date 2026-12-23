**SunLapse now takes the stacks of any program.** *Open a folder of stacks…*, in the list of days, takes a folder of FITS, TIFF or PNG files, for example from AutoStakkert, and makes a day of it. SkyCtl's days work as before.

- **The order** comes from the time in the files, or in their names, or else from the names. The *Frames* tab says which, and lets you change it.
- **Without times** the frames are numbered. The meridian flip is found all the same.
- **What is not used** is listed with the reason, such as a color picture or a second copy.
- The pictures have to be monochrome, with the edge of the Sun in them.

This was tried on one day of SkyCtl's, saved again the way other programs name their files, but **not on files that another program wrote.** If yours are not read, or in a wrong order, please tell which program wrote them.

Also new:

- A new day starts with the settings of the day you worked on last, not of the latest date.
- The line at the meridian flip stands at the flip, and no longer a few frames after it.

**There is no version for Macs with an Intel processor any more.** 1.0 beta 1 was the last one; it goes on working, but finds no updates.

**If you have 1.0 beta 1,** press *Get 1.0 beta 2* at the top of the window. It loads and installs this version, and starts again. Your days and settings stay as they are.

| Your computer | File |
|---|---|
| Mac with Apple silicon (M1 and later) | `Mac-Apple-silicon.dmg` |
| Windows 10 or 11 | `Windows.exe` |

The files are not signed with a paid certificate, so the system warns you the first time: on a Mac use System Settings, Privacy & Security, *Open Anyway*; on Windows *More info*, *Run anyway*. [Installing SunLapse](https://github.com/skyctl-space/sunlapse/blob/main/docs/install.md) has every step.

Works on Windows in the automatic tests. **Nobody has made a whole video there yet.**

New to SunLapse? [Your first timelapse](https://github.com/skyctl-space/sunlapse/blob/main/docs/walkthrough.md) goes through a day step by step.

ffmpeg is inside, under the GPL, version 3. The file `licences/ffmpeg.txt` in the app tells where it is from and where its source is.
