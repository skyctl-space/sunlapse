**Not only the Sun any more: planets, the Moon, eclipses, and stacks in color.** Open a folder with your stacks of Jupiter or Saturn, for example from AutoStakkert, and make a timelapse of them.

- **Planets** are aligned by their outline, with rings or a phase. What moves on them does not disturb it.
- **Partial solar eclipses:** the Moon in front of the Sun is noticed, and the frames stay aligned on the Sun.
- **The Moon and lunar eclipses** are aligned on the bright part of the edge. Clouds are left out, the shadow is not.
- **Color cameras:** the color stays. The green cast is taken out by itself, and there are controls for the white balance and the saturation.

What the pictures show is guessed from their names. If it is wrong, change *Pictures of* at the bottom of the *Frames* tab.

This was tried on real stacks of Saturn. **The Moon and eclipses were only tried on drawn pictures.** Please [tell](https://github.com/skyctl-space/sunlapse/issues) how it does with yours.

**PixInsight, if you have it, can make the color again.** Choose *Color with PixInsight* in the *Color* tab and give it a process icon. It works instead of the color curves or after them. *Open in PixInsight* takes the frame there, and the panel shows how to make an icon from what you did. Without PixInsight nothing changes.

Also new:

- A saturation curve, next to those for red, green and blue.
- A number that you type stays there when the panel changes.

**If you have 1.0 beta 1 or 2,** press *Get 1.0 beta 3* at the top of the window. It loads and installs this version, and starts again. Your days and settings stay as they are.

| Your computer | File |
|---|---|
| Mac with Apple silicon (M1 and later) | `Mac-Apple-silicon.dmg` |
| Windows 10 or 11 | `Windows.exe` |

The files are not signed with a paid certificate, so the system warns you the first time: on a Mac use System Settings, Privacy & Security, *Open Anyway*; on Windows *More info*, *Run anyway*. [Installing SunLapse](https://github.com/skyctl-space/sunlapse/blob/main/docs/install.md) has every step.

Works on Windows in the automatic tests. **Nobody has made a whole video there yet.**

New to SunLapse? [Your first timelapse](https://github.com/skyctl-space/sunlapse/blob/main/docs/walkthrough.md) goes through a day step by step.

ffmpeg is inside, under the GPL, version 3. The file `licences/ffmpeg.txt` in the app tells where it is from and where its source is.
