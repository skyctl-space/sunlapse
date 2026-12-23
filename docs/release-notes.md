The first release with installers.

**Before you start:** SunLapse needs [ImPPG](https://github.com/GreatAttractor/imppg) in a version with `--run-script`, which has to be built for now, and [PixInsight](https://pixinsight.com) if you want your own colours. [Installing SunLapse](https://github.com/skyctl-space/sunlapse/blob/main/docs/install.md) has every step.

| Your computer | File |
|---|---|
| Mac with Apple silicon (M1 and later) | `Mac-Apple-silicon.dmg` |
| Mac with an Intel processor | `Mac-Intel.dmg` |
| Windows 10 or 11 | `Windows.exe` |

The files are not signed with a paid certificate, so the system warns you the first time: on a Mac use System Settings, Privacy & Security, *Open Anyway*; on Windows *More info*, *Run anyway*.

- The app can be set up in its own window: where the stacks are, where the videos go, and which programs are used. It shows what is missing.
- Works on Windows in the automatic tests. **It has not been used there with a real ImPPG or PixInsight yet.**
- ffmpeg is inside, under the GPL, version 3. The file `licences/ffmpeg.txt` in the app tells where it is from and where its source is.
