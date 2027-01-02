<p align="center"><img src="docs/images/icon.png" width="128" alt=""></p>
<h1 align="center">SunLapse</h1>
<p align="center">From a day of stacks to a timelapse you are happy with: the Sun, the Moon, a planet.</p>
<p align="center">
  <a href="https://github.com/skyctl-space/sunlapse/releases"><img src="https://img.shields.io/github/v/release/skyctl-space/sunlapse?include_prereleases&label=download" alt="Download"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue" alt="MIT license"></a>
  <a href="https://github.com/sponsors/ddompe"><img src="https://img.shields.io/badge/sponsor-%E2%9D%A4-ea4aaa?logo=githubsponsors&logoColor=white" alt="Sponsor"></a>
</p>

![The window: a frame of the Sun with a prominence, the path from the frames to the finished video, what was left out, and the day as a time line](docs/images/frames.jpg)

SunLapse takes the stacks of a day, from [SkyCtl](https://github.com/skyctl-space/skyctl) or any other stacking program, and

1. leaves out the cloudy and dark frames, and turns the ones taken after the meridian flip,
2. aligns the frames on the edge of the Sun, the Moon or the planet, and crops them to the part they share,
3. sharpens them and gives them their color, the way you adjusted it,
4. and makes the video.

**It does all of this itself.** You do not need any other program. **You look first:** a small draft of the whole day plays after a few seconds. On it you leave out what disturbs you and choose a look. Then one button makes the video, without more questions. Your stacks are only read, and nothing you leave out is deleted.

## Your stacks

The days that SkyCtl recorded are found by themselves, the Sun, the Moon and planets each on their own. For any other program, **open the folder with its stacks**: FITS, TIFF or PNG, monochrome or in color, with the edge of the Sun or the Moon in the picture, or a whole planet. They are sorted by the time in the file or in its name, or else by name.

**Not only the Sun:** Jupiter, Saturn and other planets are aligned by their outline, and the Moon and eclipses by the edge that is left. On a Mac and on Linux, SunLapse also makes the stacks, if you open a folder of SER videos. You look through the night first, and only the videos you keep are stacked.

![Jupiter three times: one blurred and grainy frame of a video, the soft stack of the sharpest 80 frames, and the finished picture with two shadows of moons, belts and small ovals](docs/images/jupiter.jpg)

*One of 400 frames, the stack of the sharpest 80, and the finished picture from the [timelapse of that night](https://skyctl.space/sunlapse/#planets), 24 December 2026.*

Planets are new. They were tried on Jupiter and Saturn, the Moon on one evening, an eclipse of the Sun on the one of 14 October 2023, and eclipses of the Moon only on drawn pictures, so please [tell](https://github.com/skyctl-space/sunlapse/issues) how it goes with yours.

## Look first

- **Play the day** and press `X` on a frame that disturbs you. Frames that were left out, or look worse than the others, are listed with the reason.
- **Always know the way.** A path in colors leads from the frames over the look to the finished video. One bright button leads on, another one back, and *Show me* explains what is on the screen.
- **See every pixel** of any frame, as it will be in the video, before anything is made.
- **Change your mind.** After a change, SunLapse shows what will be made again and how long it takes. The rest stays.
- **Alt-azimuth mount?** With the whole Sun in the picture, the turning of the field over the day is measured and taken back. *This is new, and was only tried on artificial pictures; if you have such a day, please [tell](https://github.com/skyctl-space/sunlapse/issues) how it went.*

## Choose a look

![Look: pictures of the day in several colors to start with, and sliders for prominences, detail, grain, brightness and color](docs/images/look.jpg)

- **Start with a picture of your own day** in one of several colors, or with the look of the last day. Five sliders do the rest.
- **Every setting is there, if you want it:** deconvolution, wavelets, unsharp masks, noise reduction, tone and color curves, local contrast, white balance. The frame follows your hand.
- **Prominences** and the sky around the Sun can have their own sharpening and brightness. Days that SkyCtl recorded with several exposures are put together to one picture for each frame.
- **Compare with the video,** split by a line, and go back to the look of any earlier one.
- **Bring what you have.** Settings files of [ImPPG](https://github.com/GreatAttractor/imppg) can be imported, and give practically the same picture. If you have PixInsight, one of your process icons can make the color, or go on from it. The window shows how to make one.

## Show it

![Video: a tall frame over the picture shows the part that goes into the copy for a phone, with a logo in its corner](docs/images/video.jpg)

The video of a day has every pixel. **Copies** for a phone, a post or a television are made in the same go: drag a frame over the part you want, set how fast the day goes by, and add your logo. A **GIF** is made to fit the megabytes you allow.

**To go on in PixInsight, Siril** or another program, take one frame, or a folder with all of them: aligned, sharpened or finished, as FITS with 32 bits or TIFF with 16.

## Measure it

![Measuring: the Earth beside a prominence, whose height is 161 300 km, and a scale](docs/images/measure.jpg)

Put the **Earth for scale** beside a prominence, measure its height, the length of a filament or the area of a spot, and lay a grid over the Sun or the Moon. Copies of the video and single pictures can show it.

## Install

1. Download SunLapse for Mac (Apple silicon), Windows or Linux from the [releases](https://github.com/skyctl-space/sunlapse/releases).
2. Open it, choose a folder for the videos, and choose a day.

[Installing SunLapse](docs/install.md) has every step, including how to open the Windows installer, which is not signed. [Your first timelapse](docs/walkthrough.md) goes through a day step by step. [What SunLapse can do](docs/features.md) lists every feature and where you find it, [How it works](docs/how-it-works.md) tells which methods it uses, and the [guide](docs/guide.md) has the rest: the keys, every setting, measuring, the command line, and freeing disk space.

The window is in English, Spanish and French. The translations were made by a machine: if one reads oddly, [tell us, or correct it](docs/translating.md).

SunLapse is in beta. It has been used on a Mac and on Windows, with one telescope and one camera. The Linux version is new, and has been used on one real computer so far: please [tell](https://github.com/skyctl-space/sunlapse/issues) how it does on yours.

## Inside

| Crate | What it does |
|---|---|
| [`limb-align`](crates/align) | Finds the edge of the Sun or the Moon, also in an eclipse, or the outline of a planet, and places it to a fraction of a pixel; no dependencies |
| [`disc-roll`](crates/roll) | Measures how the solar disc turns in the picture over a day |
| [`stack-sharpen`](crates/sharpen) | Lucy-Richardson deconvolution and unsharp masks |
| [`wavelet-layers`](crates/wavelets) | Sharpens by the size of the details, with a noise limit for each size and no rings at the edge |
| [`stack-denoise`](crates/denoise) | Takes noise out before the sharpening, with non-local means |
| [`planet-turn`](crates/turn) | Takes the rotation of a planet out of pictures from a few minutes, so that they can be averaged |
| [`disc-measure`](crates/measure) | Measures on the Sun and the Moon, and draws the Earth for scale, rulers, grids and labels as a layer over a picture |
| [`color-align`](crates/colors) | Lays red and blue on green, which the air has pulled apart, to a small fraction of a pixel |
| [`tone-curves`](crates/tone) | Curves, histograms and local contrast |
| [`pixel-lanes`](crates/lanes) | Runs a loop over pixels with the widest vectors that the processor has |
| [`sunlapse-develop`](crates/develop) | The adjustments: how they are saved, imported, and applied step by step |
| [`sunlapse-stacks`](crates/stacks) | Grades the stacks and reads SkyCtl's notes about them; copied from SkyCtl and compared with it in a test |
| [`sunlapse-restack`](crates/restack) | Makes stacks from videos with SkyCtl's stacker, and finds how many frames to keep |
| [`sunlapse-core`](crates/core) | The session: verdicts, orientation, crop, what is out of date |
| [`sunlapse-tools`](crates/tools) | Makes a day, stage by stage, and runs ffmpeg, and PixInsight if you want it |
| [`sunlapse`](crates/cli) | The command line |
| [`sunlapse-review`](crates/review) | What the review window shows and does, and its interface |
| [`sunlapse-app`](crates/app) | The window (Tauri) |

`limb-align`, `disc-roll`, `color-align`, `planet-turn`, `disc-measure`, `tone-curves` and `pixel-lanes` depend on nothing else here and can be used in other programs. So can `stack-sharpen` and `wavelet-layers`, which need only `pixel-lanes`, and `stack-denoise`, which needs these last two.

Why it works this way is written down in the [decisions](docs/adr/README.md). How to build, test and change it is in [CONTRIBUTING.md](CONTRIBUTING.md).

## Thanks

The measuring was inspired by LuSol-3D, a program for the Sun and the Moon that is hard to find today. SunLapse was inspired by [ImPPG](https://github.com/GreatAttractor/imppg) by Filip Szczerek. The steps it taught us, aligning on the limb, deconvolution, unsharp masks and a tone curve, are the ones SunLapse takes, and its first version ran ImPPG for them. The code here was written anew from published methods. If you work on single pictures, use ImPPG; it is excellent.

[SkyCtl](https://github.com/skyctl-space/skyctl) records and stacks solar days, and lends SunLapse its eye for bad frames. [ffmpeg](https://ffmpeg.org) makes the video files.

## Support the project

SunLapse is built in the open, on one person's telescope. If it is useful to you, you can support the work on [GitHub Sponsors](https://github.com/sponsors/ddompe). Telling how it works with your telescope, [issues](https://github.com/skyctl-space/sunlapse/issues) and pull requests help just as much.

## License

[MIT](LICENSE). ffmpeg (GPL-3), which makes the video files, is a separate program that SunLapse starts. It is in the installers with [its license and where its source is](crates/app/licences/ffmpeg.txt).
