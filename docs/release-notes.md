**Nothing else to install.** SunLapse now sharpens and colours the frames itself. ImPPG and PixInsight are not needed any more.

- **Adjust and see it at once.** *Sharpening* has deconvolution, unsharp masks and a tone curve; *Colour* has curves and local contrast. The frame on the screen follows the sliders.
- **A new day waits for you.** It opens on one of its sharpest frames, with your last settings. Nothing is made until you press *Make video*.
- **Your settings come along.** Import your ImPPG settings file, or your PixInsight process icon with curves and local contrast. In our comparison the pictures were the same to the eye. Days made with 0.1 stay as they are.
- **Faster.** 400 frames are sharpened and coloured in a few minutes.

| Your computer | File |
|---|---|
| Mac with Apple silicon (M1 and later) | `Mac-Apple-silicon.dmg` |
| Mac with an Intel processor | `Mac-Intel.dmg` |
| Windows 10 or 11 | `Windows.exe` |

The files are not signed with a paid certificate, so the system warns you the first time: on a Mac use System Settings, Privacy & Security, *Open Anyway*; on Windows *More info*, *Run anyway*. [Installing SunLapse](https://github.com/skyctl-space/sunlapse/blob/main/docs/install.md) has every step.

Works on Windows in the automatic tests. **Nobody has made a whole video there yet.**

ffmpeg is inside, under the GPL, version 3. The file `licences/ffmpeg.txt` in the app tells where it is from and where its source is.
