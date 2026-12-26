# 39. On a Mac, its own encoder writes the videos

- Status: Accepted
- Date: 2026-12-25

## Context

The full video is HEVC with 10 bits, and copies are H.264. ffmpeg calculated both, with x265 and x264, which took about as long as coloring the frames. Every Mac with Apple silicon has a part in its processor for this.

## Decision

**On a Mac the videos are written by its own encoder (VideoToolbox).** The quality is set so that the result is as close to the pictures as before:

| 443 frames of a real day | Time | Size | Likeness (SSIM) |
|---|---|---|---|
| Full video, x265 `medium`, as before | 50 s | 122 MB | 0.9777 |
| Full video, x265 `fast` | 27 s | 114 MB | 0.9766 |
| **Full video, the Mac's, quality 68** | 12 s | 127 MB | 0.9792 |
| Copy, x264 `slow`, as before | 40 s | 89 MB | 0.9781 |
| **Copy, the Mac's, quality 78** | 4 to 6 s | 119 MB | 0.9783 |

Another day of the Sun and one of Jupiter gave the same picture.

**If it fails, ffmpeg calculates the video as before.** The same is done on Windows, and everywhere with `encoder = "software"` in the settings file, for those who prefer smaller copies.

**Calculated videos use quicker settings:** x265 `fast` instead of `medium`, and x264 `medium` instead of `slow`. The table shows how little that costs.

## Alternatives considered

- **The encoders of graphics cards on Windows.** On a Surface with an i5-7200U, Intel's made 26 frames of 1600 × 1200 a second, and x265 `fast` 15. How good its pictures are has not been measured. Trying encoders for other cards made Windows report that ffmpeg had stopped working, so they must not be tried blindly. It stays open.
- **Always the smallest files.** The full video is the original that one keeps, and has the same size either way. Copies are about a third larger, and are mostly sent to places that encode them again.

## Consequences

- Making a copy takes seconds on a Mac.
- Videos made on a Mac and on Windows are not equal to the byte.
