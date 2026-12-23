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
| `session.json` | every decision and its reason |

If it is interrupted, the same command goes on with the first stage that is not finished.

### What is decided for you

- Dark, dim and patchy frames are left out. Soft and noisy ones are kept, and marked.
- A few frames are left out when the mount was bumped and keeping them would make the common picture much smaller.
- Frames after the meridian flip are turned by 180 degrees.

`sunlapse status 2026-12-22` lists what was left out or marked, and why.

## Reviewing in the window

The app opens the latest session. It plays the draft from the finished pictures, so the frame you see is the frame you act on.

| Key | What it does |
|---|---|
| Space | play or pause |
| Left, Right | the frame before or after, including those left out |
| Shift + Left, Right, or a drag on the time line | select several |
| X | while playing: stop. Otherwise: leave the frame or the selection out, or take it back |
| Cmd + Z | undo |
| 1 to 4 | stack, aligned, sharpened, finished |
| S | the next of the sharpest frames |
| I, P | open the frame in ImPPG, in PixInsight |
| C | local contrast: faint tiles and smudges become obvious |

The right side lists what was left out or marked, with the reason; click one to see it. *Update video* redoes what your changes need. *Another day…* in the list of days makes a new session.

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

In the window, *Sharpest* lists the best frames to tune on, and S goes from one to the next.

1. *Open in ImPPG* opens the aligned frame, with the session's present settings if ImPPG was not running yet. Tune it, save the settings, and choose the file with *Use other settings…*. Then *Update video*.
2. *Open in PixInsight* opens the same frame as ImPPG sharpened it. Tune it and save it as a process icon (below), choose that file in the same way, and *Update video* again.

If you save over the session's own `imppg.xml`, there is nothing to choose: the window sees it when you come back to it.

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
