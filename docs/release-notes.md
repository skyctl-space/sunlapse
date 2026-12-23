The first beta of 1.0. **There is nothing else to install any more:** SunLapse aligns, sharpens and colors the frames itself. You do not need ImPPG, which inspired it.

- **Adjust and see it at once.** *Sharpening* has deconvolution, unsharp masks and a tone curve; *Color* has curves and local contrast. The frame on the screen follows your hand, and you can compare it with the video.
- **A new day waits for you.** It opens on one of its sharpest frames, with your last settings. Nothing is made until you press *Make video*. Then 400 frames take about five minutes.
- **Zoom** with two fingers, the wheel or the keys. The place stays the same in every frame.
- **Export a copy, if you want one.** A run makes the full video. *Export* makes a copy of it in the size you need, of the part you choose, with your logo.
- **Alt-azimuth mounts:** when the whole Sun is in the picture, the turning of the field over the day is measured and taken back. This was only tried on artificial pictures so far. If you have such a day, please tell how it went.
- **It remembers** the day, the frame, the tab and everything you chose, also after a restart.
- **It updates itself** from now on, when you tell it to. A button at the top shows that there is a new version.
- **Help:** a tour of the window, and [your first timelapse](https://github.com/skyctl-space/sunlapse/blob/main/docs/walkthrough.md), step by step.

Days made with 0.1 stay as they are, and their settings are taken over; ImPPG's settings files can be imported. The smaller `SunLapse DATE.mov` of earlier days stays where it is, but is not brought up to date any more: export a copy instead.

| Your computer | File |
|---|---|
| Mac with Apple silicon (M1 and later) | `Mac-Apple-silicon.dmg` |
| Mac with an Intel processor | `Mac-Intel.dmg` |
| Windows 10 or 11 | `Windows.exe` |

The files are not signed with a paid certificate, so the system warns you the first time: on a Mac use System Settings, Privacy & Security, *Open Anyway*; on Windows *More info*, *Run anyway*. [Installing SunLapse](https://github.com/skyctl-space/sunlapse/blob/main/docs/install.md) has every step.

Works on Windows in the automatic tests. **Nobody has made a whole video there yet.**

ffmpeg is inside, under the GPL, version 3. The file `licences/ffmpeg.txt` in the app tells where it is from and where its source is.
