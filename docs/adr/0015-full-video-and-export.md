# 15. A run makes the full video; a smaller copy is an extra step

- Status: Accepted, extended by [0025](0025-pictures-for-other-programs.md) and [0029](0029-copies-in-the-run.md)
- Date: 2026-12-23

## Context

A run made two videos: the full picture in HEVC, and a copy of 1920 x 1080 with the middle cut out. The part that is worth showing is seldom exactly in the middle, a phone wants a tall picture, and somebody who only looks at the day needs neither.

## Decision

**A run makes one video,** `SunLapse DATE full.mov`, with every pixel of the aligned frames.

**Exporting is a step of its own, after it, and optional.** It has a size, a part of the picture that is chosen by dragging a frame over it, and a logo: a picture file, which can be transparent, with its size, place and strength. What is exported is a file wherever the user wants it, H.264 in MP4. It is not part of the day: nothing becomes out of date when it is changed, and SunLapse does not follow what becomes of the file.

**It has its own speed** (added on 2026-12-23, after a user expected the play buttons to change it). The pictures of the video get other times, so nothing is made again. While the *Export* tab is open, the day plays as fast as the copy will. Below 24 frames per second every picture is repeated in the file, because some players and web sites refuse slower videos.

**The copy is made from the video,** not from the pictures. It works after the pictures were deleted, and takes seconds.

**The choices are remembered for the next day,** with the rest of the window's state, not in the day.

## Alternatives considered

- **Exporting in every run, with the last choices:** it takes time and makes files that nobody asked for.
- **Exporting from the finished pictures:** no loss from encoding twice, but the first encoding is good enough that no difference was seen.

## Consequences

Copies of 1920 x 1080 from earlier versions stay in the day's folder and are not brought up to date.
