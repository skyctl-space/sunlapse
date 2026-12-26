# 36. A copy can be a GIF, which is made to fit a size

- Status: Accepted
- Date: 2026-12-25
- Extends: [0015](0015-full-video-and-export.md) and [0029](0029-copies-in-the-run.md)

## Context

Forums, messages and pages of projects often show a GIF where they do not play a video, but refuse one that is too large. A GIF has at most 256 colors and hardly any compression, and fine detail that changes in every picture is the worst case for it. The Sun is just that. We measured 12 pictures per second at 640 pixels:

| | MB |
|---|---|
| A day of the Sun, 18 s | 63 |
| Jupiter with a moon's shadow, 14 s | 14 |
| An eclipse of the Sun, 26 s | 11 |

So nobody can tell from the width and the length how large the file becomes.

## Decision

**A GIF is a copy like the others:** made from the video in the same run, with a part, a speed, a logo and the measurements.

**One chooses the most megabytes that it may have,** 10 at first, or any size. It is made, measured, and made again smaller until it fits. A try takes a few seconds.

**What is given up, in this order:**

1. Colors, from 256 to 64. The colored Sun has few, and no difference was seen. This saves about 40 % there, 40 % with Jupiter and 20 % with an eclipse.
2. Pictures per second, down to no fewer than 7.5, while the longer side would have less than 480 pixels.
3. Pixels. With fewer than 120 on the longer side it is refused, and the message says what helps.

**Pictures are left out evenly,** so the day goes by as fast as it should, without a jerk. There are never more than 15 per second, and a slow GIF does not repeat any.

**The colors are chosen for the whole video,** in a run of ffmpeg before the one that writes the file. In a single run ffmpeg would keep all pictures in memory. Between two colors there is a regular pattern, which stays in its place from picture to picture.

**Its name has no size,** because that is only known afterwards. *Finished* tells it.

## Alternatives considered

- **Telling the expected size and letting the user find what fits:** the estimate would be wrong by a factor of six, and finding it by hand is what the program does better.
- **Smoothing in time before:** saves another fifth, but blurs what moves, and that is what the video is about.
- **Animated WebP or AVIF:** much smaller, but many of the places that want a GIF do not take them.

## Consequences

- With 10 MB, a day of the Sun of 18 seconds has about 400 pixels. A smaller part or a higher speed gives more detail.
- A GIF has no button to open it: Preview on the Mac shows its pictures one by one. A browser or Quick Look plays it.
