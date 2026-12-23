# Guide

## What you need

- A Mac, and an external drive for the sessions. A day of 400 stacks takes about 10 GB until you free the space.
- Stacks recorded by [SkyCtl](https://github.com/skyctl-space/skyctl).
- [ImPPG](https://github.com/GreatAttractor/imppg), in a version that has the `--run-script` option.
- [ffmpeg](https://ffmpeg.org).
- PixInsight, if you want your own final look. Without it a built-in orange is used.

Build the command line with `cargo build --release -p sunlapse`; the program is then `target/release/sunlapse`.

Build the review window with `cargo install tauri-cli --version ^2`, then `cargo tauri build` in `crates/app`; the app is then in `target/release/bundle/macos`. The first time it runs, macOS asks whether it may read the external drives. It has to.

## Settings

`~/.config/sunlapse/config.toml`, or the file named by the variable `SUNLAPSE_CONFIG`. Only `sessions` is required.

```toml
sessions = "/Volumes/My Drive/Solar"          # one folder per day is made in here

# source = "/Volumes/ASTRODRIVE/skyctl"       # SkyCtl's data; by default the connected drives are searched
# imppg = "/Applications/ImPPG.app/Contents/MacOS/ImPPG"
# ffmpeg = "/path/to/ffmpeg"
# allow_internal_disk = true

[rules]
# orient = "after"                            # bring the day to the orientation after the meridian flip
# aligner = "imppg"                           # align with ImPPG instead of our own limb fit
```

## A day

```
sunlapse run 2026-12-22
```

The session's folder then holds:

| Folder or file | What is in it |
|---|---|
| `blinked` | the good stacks, all the same way up, with even brightness |
| `aligned` | the same, aligned on the limb and cropped |
| `calibrated` | sharpened by ImPPG |
| `processed` | the final pictures, as JPEG |
| `SunLapse DATE.mov` | 1920 x 1080, H.264 |
| `SunLapse DATE full.mov` | the full picture size, HEVC |
| `looks` | every version of the settings that you loaded |
| `imppg.xml`, `look.xpsm` | the settings to start with, for you to change |
| `session.json` | every decision and its reason |

If it is interrupted, the same command goes on with the first frame that is not finished.

### What is decided for you

- Dark, dim and patchy frames are left out. Soft and noisy ones are kept, and marked.
- A few frames are left out when the mount was bumped and keeping them would make the common picture much smaller.
- Frames after the meridian flip are turned by 180 degrees.

`sunlapse status 2026-12-22` lists what was left out or marked, and why.

## Reviewing in the window

The app opens the latest session. It plays the draft from the finished pictures, so the frame you see is the frame you act on. The button with the date lists the days that your drives have stacks of, and makes a video of one.

**At the top** is what you have decided but the video does not have yet, and how long making it will take. *Update video* makes only what your changes need. You can go on working meanwhile: what you change then goes into the next video. *Stop* ends it; the frames that are finished are kept, and *Update video* goes on from there.

**Above the picture** are the four steps of a frame: the stack, aligned, sharpened, finished. Each says how it stands for the frame you see: *as in the video*, *new* or *new, this frame* (made with your new settings), *old sharpening* and the like (the video has it, but it will be made again), or how far a run is.

**On the right**, *Frames* lists what was left out, what you should check, and why. *Look* has the settings (below).

**The time line** shows sharpness. Drag to move through the day, Shift+drag to select a stretch. A blue line marks the frames that have the new settings.

| Key | What it does |
|---|---|
| Space | play or pause |
| Left, Right | the frame before or after, including those left out; with Shift, select |
| X | while playing: pause. Otherwise: leave the frame or the selection out, or take it back |
| N, Shift + N | the next frame with a problem, the one before |
| S | the next sharp frame to tune on |
| 1 to 4 | stack, aligned, sharpened, finished |
| C | local contrast, in the first two steps: faint tiles and smudges become obvious |
| Z, or a double click | every pixel, at the same place in all frames; drag to move |
| B | hold to see what the video has |
| T | try the new settings on this frame |
| R | reload the settings that changed |
| I, P | open the frame in ImPPG, in PixInsight |
| Cmd + Z | undo |

Taking back a frame in which the mount had moved makes the whole picture smaller, because all frames share it. The window tells how much.

## Reviewing on the command line

Look at the video, then change what you do not like and run the same command again. Only the stages that depend on the change are redone.

```
sunlapse discard 2026-12-22 --frame 134159            # one frame, by its local time
sunlapse discard 2026-12-22 --frame 134159-135100     # a cloudy stretch
sunlapse restore 2026-12-22 --frame 105923            # take one back
sunlapse run 2026-12-22
```

Discarding only makes the video again, and so does restoring a frame that you discarded. Restoring one that was left out from the start begins at the alignment, because the crop depends on all frames. Your own verdicts are kept when the automatic ones are worked out again.

Smudges and dust are not recognised, so those frames are yours to discard.

## Your own look

In the window, *Look* has three sharp frames to tune on, the settings in use, and what is in them.

1. *Open in ImPPG* opens the aligned frame. If ImPPG was not running, it also gets your settings file; otherwise load it there. Tune, and save over the same file.
2. The window tells that the file has changed. *Reload* loads it and tries it on the frame you see: a few seconds later it is sharpened and coloured. Nothing is loaded by itself.
3. Compare it with the video: *In the video*, *Split* with a line to drag, *New*. On another frame, *Try the new settings here* does the same.
4. *Open in PixInsight* opens the frame as it is sharpened now. Tune it and save it as a process icon (below). *Reload* tries that too; starting PixInsight takes it about 20 seconds.
5. *Update video* when you like it.

*Choose…* takes another file. Everything you load is kept with a number, so you can go back and forth between 1, 2, 3; a frame that was already tried with them changes at once. *Go back to the video's settings* undoes it all. The originals are in the session's `looks` folder.

On a Mac, opening a frame needs a version of ImPPG that takes files from the system; an older one only starts.

On the command line, `sunlapse look 2026-12-22` names the frames to tune on.

- **ImPPG:** open one of them from `aligned`, tune it, save the settings, then `sunlapse look 2026-12-22 --imppg settings.xml`.
- **PixInsight:** open one of them from `calibrated` and tune it. Drag the process, or a ProcessContainer with several, to the workspace; name the icon `sunlapse`; save it with *Process Icons > Save Process Icons*. Then `sunlapse look 2026-12-22 --pixinsight icons.xpsm`.

Then `run` again. A new day starts with the looks of the last one.

PixInsight is started in an instance of its own and closed again. One that you have open is not touched.

## Freeing disk space

```
sunlapse drop 2026-12-22 --dry-run      # how much it would free
sunlapse drop 2026-12-22                # everything but the final pictures and the video
```

The files go to the Trash of the drive they are on, so the space is free after the Trash is emptied. Your stacks and `session.json` stay, so `run` can make everything again.
