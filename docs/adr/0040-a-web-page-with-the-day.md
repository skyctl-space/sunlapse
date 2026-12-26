# 40. A copy can be a web page, to drag through the day

- Status: Accepted
- Date: 2026-12-26
- Extends: [0015](0015-full-video-and-export.md) and [0029](0029-copies-in-the-run.md)

## Context

SunLapse's own web page shows a timelapse with a line of the day under it: when each picture was taken, how sharp it was, and what was left out. One drags along the line to go through the day. That tells more than a video, and people want it for their own days. A video on a web site has no times, and its slider jumps.

## Decision

**A web page is a copy like the others:** made from the video in the same run, with a part, a size, a speed, a logo and the measurements. It has a title, which is what was recorded and the date if nothing else is typed.

**It is a folder** with `index.html`, `video.mp4` and `poster.jpg`. It opens from the disk with a double click, and works on any web site once the folder is there; no server has to do anything for it. The page loads nothing from elsewhere, so nobody learns who looks at it, and it still works in ten years. The colors are in one place at the top of the file, for those who want to change them.

**The page has what is in the video,** not the latest choices in the window: the frames, their local times and how sharp they are. A frame that is not in the video is a red mark. A night goes on after midnight, and pictures without times have their numbers.

**The times can be in another time zone:** UTC, any one by its name, or that of whoever looks at the page. The browser knows the zones and their summer time, so SunLapse needs no list of them. The difference is taken once, at the first picture: a clock that changes in the night would make a gap or an overlap in the line. A day whose pictures do not know their time in UTC keeps the times that they have.

**Its video is made for dragging:** a whole picture every 12 frames, where a video usually has one in 250, so that every place is shown at once. It is always calculated by x264 with a quality of 26. We measured a day of the Sun, 443 frames of 1280 × 1000 pixels:

| | MB |
|---|---|
| x264, quality 21 | 39 |
| x264, quality 24 | 21 |
| **x264, quality 26** | **13** |
| x264, quality 28 | 8 |
| the Mac's own encoder, as for other copies | 85 |

At 26 the finest grain is softer and the structures are all there; at 28 they begin to blur. A planet takes less than 1 MB.

## Alternatives considered

- **One file with the video in it:** easier to send, but a third larger, and nothing is seen before all of it is loaded. Mail and phones do not run such a file anyway.
- **A player from a library:** more to load and to keep up to date, for a button and a line.
- **Putting it on a web site from SunLapse:** needs accounts and passwords of others.

## Consequences

- When the video changes, the page is made again in the same folder. Other files that somebody put there stay, but changes in `index.html` are lost.
- Times as recorded tell roughly in which part of the world the page was made. With another zone, they are not in the page.
