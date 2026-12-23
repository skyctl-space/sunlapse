<p align="center"><img src="docs/images/icon.png" width="128" alt=""></p>
<h1 align="center">SunLapse</h1>
<p align="center">From a day of solar stacks to a timelapse, with one command and a window to review it in.</p>

![The review window: a finished frame of the Sun, the steps it went through, the frames to check, and the day as a time line](docs/images/review.jpg)

SunLapse takes the stacks that [SkyCtl](https://github.com/skyctl-space/skyctl) recorded in a day and

1. leaves out the cloudy and dark frames, and turns the ones taken after the meridian flip,
2. aligns the frames on the solar limb and crops them to the part they share,
3. sharpens them with [ImPPG](https://github.com/GreatAttractor/imppg),
4. gives them their final look with your PixInsight process icon, or a built-in orange,
5. and makes the video.

Nothing asks for approval on the way. You get a draft, throw out what you do not like, and update the video: only what depends on the change is made again. Your stacks are only read, and nothing you leave out is deleted.

## Review

- **Play the day** and press `X` on a bad frame. Frames that were left out, or look worse than the others, are listed with the reason.
- **See where each frame stands.** Its four steps, stack, aligned, sharpened and finished, say whether they are as in the video, new, or still to be made.
- **Stop at any time.** The finished frames are kept, and you can go on reviewing while the video is made.

## Find your look

![Comparing new sharpening settings with the video: the same frame, split by a line, at full size](docs/images/look.jpg)

- **Tune in the programs you know.** Open a sharp frame in ImPPG or PixInsight, save your settings, and press *Reload*.
- **Try it on one frame first,** and compare it with the video before all frames are made again.
- **Go back and forth.** Every version of your settings is kept with the session.

## Install

1. Download SunLapse for Mac or Windows from the [releases](https://github.com/skyctl-space/sunlapse/releases).
2. Install **[ImPPG](https://github.com/GreatAttractor/imppg)**, which sharpens the frames. It needs a version with `--run-script`, which has to be built for now.
3. Install **[PixInsight](https://pixinsight.com)**, which gives the frames your own look. Without it the videos get a built-in orange.
4. Open SunLapse, choose a folder for the videos, and choose a day.

[Installing SunLapse](docs/install.md) has every step, including how to build ImPPG and how to open an app that is not signed. The [guide](docs/guide.md) tells how to work with it: the keys, your own look, the command line, and freeing disk space.

SunLapse is early. It has been used on a Mac, with one telescope and one camera. The Windows version is built and tested automatically, but has not been used with a real ImPPG or PixInsight yet.

## Inside

| Crate | What it does |
|---|---|
| [`limb-align`](crates/align) | Finds the solar limb and places the disc to a fraction of a pixel; no dependencies |
| [`sunlapse-stacks`](crates/stacks) | Reads SkyCtl's stacks and grades them; copied from SkyCtl and compared with it in a test |
| [`sunlapse-core`](crates/core) | The session: verdicts, orientation, crop, what is out of date |
| [`sunlapse-tools`](crates/tools) | Runs ImPPG, PixInsight and ffmpeg |
| [`sunlapse`](crates/cli) | The command line |
| [`sunlapse-review`](crates/review) | What the review window shows and does, and its interface |
| [`sunlapse-app`](crates/app) | The window (Tauri) |

Why it works this way is written down in the [decisions](docs/adr/README.md). How to build, test and change it is in [CONTRIBUTING.md](CONTRIBUTING.md).

## Licence

[MIT](LICENSE). ImPPG (GPL-3), PixInsight and ffmpeg (GPL-3) are separate programs that SunLapse starts. Only ffmpeg is in the installers, with [its licence and where its source is](crates/app/licences/ffmpeg.txt).
