**Go on with your pictures in PixInsight or any other program.** *Export* now has *Pictures*, a folder with every frame of the video in order, and *One still*, the frame on the screen. Take them aligned and linear, sharpened, or finished with their color. They are FITS files with 32 bits and all their headers, or TIFF with 16, and a still opens in PixInsight with one click. [What you get](https://github.com/skyctl-space/sunlapse/blob/main/docs/guide.md#pictures-for-pixinsight-and-other-programs).

**Prominences get their own sharpening and brightness.** Switch on *Outside the disc* in *Sharpening*, and what you change there leaves the disc as it is. It works for every day of the Sun.

- **See them apart.** *Show* has only the disc, or only what is outside, on the screen while you adjust. The video always has both.
- **Sharper planets, in their own color.** Red and blue are laid on green, where the air pulled them apart. Noise is taken out before the sharpening. Wavelets make details stronger by their size. Jupiter, Saturn and the others get their published color by themselves, on a black sky. Days you made before stay as they are.
- **Less noise in planets.** Each picture is averaged with those of a minute before and after it, with the rotation of Jupiter or Mars taken out. You can sharpen more, and the video is calmer.
- **Stacks from your videos.** Open a folder of SER videos, and SunLapse stacks them first, on a Mac for now. It finds out how many frames to keep, and you can stack them again another way. [How it works](https://github.com/skyctl-space/sunlapse/blob/main/docs/guide.md#stacks-from-videos).
- **Frames of different sizes in one day.** If you changed the camera's area while recording, all frames are used that cover the picture. The others are listed, and you can take them back for a smaller picture.
- **Several exposures become one picture.** Record the Sun in SkyCtl with *+ Prominence*, or the Moon with *HDR lanes*, and SunLapse puts the exposures of each round together. [How to record them](https://github.com/skyctl-space/sunlapse/blob/main/docs/guide.md#several-exposures). This is new and was tried on few real recordings, so tell us how yours come out.
- **Close-ups of the Moon.** The edge of the Moon is found also when only a part of it is in the picture.
- **Days that you copied to another drive.** *Settings*, *Add a folder…* takes a copy of SkyCtl's data, and the days you made before find their stacks there.
- **From the disk image to Applications.** Opened from its disk image on a Mac, SunLapse offers to copy itself to Applications. From the disk image it could not be updated.
- **Test versions, if you want them.** *Settings*, *Also test versions* offers the next versions earlier. It is off unless you switch it on.

**If you have an earlier beta,** press *Get 1.0 beta 5* at the top of the window. It loads and installs this version, and starts again. Your days and settings stay as they are. If it says that the file system is read-only, quit SunLapse, drag it from the disk image to Applications, and open that one.

| Your computer | File |
|---|---|
| Mac with Apple silicon (M1 and later) | `Mac-Apple-silicon.dmg` |
| Windows 10 or 11 | `Windows.exe` |

The files are not signed with a paid certificate, so the system warns you the first time: on a Mac use System Settings, Privacy & Security, *Open Anyway*; on Windows *More info*, *Run anyway*. [Installing SunLapse](https://github.com/skyctl-space/sunlapse/blob/main/docs/install.md) has every step.

Works on Windows in the automatic tests. **Nobody has made a whole video there yet.**

New to SunLapse? [Your first timelapse](https://github.com/skyctl-space/sunlapse/blob/main/docs/walkthrough.md) goes through a day step by step.

ffmpeg is inside, under the GPL, version 3. The file `licences/ffmpeg.txt` in the app tells where it is from and where its source is.
