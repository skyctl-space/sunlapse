<p align="center"><img src="docs/images/icon.png" width="128" alt=""></p>
<h1 align="center">SunLapse</h1>
<p align="center">From a day of solar stacks to a timelapse, with one command and a window to review it in.</p>

![The review window: a finished frame of the Sun, the steps it went through, the frames to check, and the day as a time line](docs/images/review.jpg)

SunLapse takes the stacks that [SkyCtl](https://github.com/skyctl-space/skyctl) recorded in a day and

1. leaves out the cloudy and dark frames, and turns the ones taken after the meridian flip,
2. aligns the frames on the solar limb and crops them to the part they share,
3. sharpens them and gives them their colour, the way you adjusted it,
4. and makes the video.

It does all of this itself; there is nothing else to install. You adjust one frame, press *Make video*, throw out what you do not like, and update the video: only what depends on the change is made again. Your stacks are only read, and nothing you leave out is deleted.

## Review

- **Play the day** and press `X` on a bad frame. Frames that were left out, or look worse than the others, are listed with the reason.
- **See where each frame stands.** Its four steps, stack, aligned, sharpened and finished, say whether they are as in the video, new, or still to be made.
- **Stop at any time.** The finished frames are kept, and you can go on reviewing while the video is made.

## Adjust

![Adjusting the sharpening: the frame split by a line, as in the video on the left and with the new settings on the right, next to the sliders and the tone curve](docs/images/look.jpg)

- **Sharpening:** deconvolution, unsharp masks and a tone curve. **Colour:** curves for red, green and blue, and local contrast. The frame follows your hand.
- **Compare with the video** before all frames are made again, whole or split by a line.
- **Go back and forth.** The settings of every video are kept with the day, and the next day starts with your last ones.
- **Bring what you have.** Settings files of [ImPPG](https://github.com/GreatAttractor/imppg) and process icons of [PixInsight](https://pixinsight.com) with curves and local contrast can be imported, and give practically the same picture.

## Install

1. Download SunLapse for Mac or Windows from the [releases](https://github.com/skyctl-space/sunlapse/releases).
2. Open it, choose a folder for the videos, and choose a day.

[Installing SunLapse](docs/install.md) has every step, including how to open an app that is not signed. The [guide](docs/guide.md) tells how to work with it: the keys, the adjustments, the command line, and freeing disk space.

SunLapse is early. It has been used on a Mac, with one telescope and one camera. The Windows version is built and tested automatically, but nobody has made a whole video with it yet.

## Inside

| Crate | What it does |
|---|---|
| [`limb-align`](crates/align) | Finds the solar limb and places the disc to a fraction of a pixel; no dependencies |
| [`stack-sharpen`](crates/sharpen) | Lucy-Richardson deconvolution and unsharp masks |
| [`tone-curves`](crates/tone) | Curves, histograms and local contrast |
| [`sunlapse-develop`](crates/develop) | The adjustments: how they are saved, imported, and applied step by step |
| [`sunlapse-stacks`](crates/stacks) | Reads SkyCtl's stacks and grades them; copied from SkyCtl and compared with it in a test |
| [`sunlapse-core`](crates/core) | The session: verdicts, orientation, crop, what is out of date |
| [`sunlapse-tools`](crates/tools) | Makes a day, stage by stage, and runs ffmpeg |
| [`sunlapse`](crates/cli) | The command line |
| [`sunlapse-review`](crates/review) | What the review window shows and does, and its interface |
| [`sunlapse-app`](crates/app) | The window (Tauri) |

`limb-align`, `stack-sharpen` and `tone-curves` depend on nothing else here and can be used in other programs.

Why it works this way is written down in the [decisions](docs/adr/README.md). How to build, test and change it is in [CONTRIBUTING.md](CONTRIBUTING.md).

## Licence

[MIT](LICENSE). ffmpeg (GPL-3), which makes the video files, is a separate program that SunLapse starts. It is in the installers with [its licence and where its source is](crates/app/licences/ffmpeg.txt).
