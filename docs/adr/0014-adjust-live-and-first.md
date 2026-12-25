# 14. Adjustments are seen live, and come first on a new day

- Status: Accepted; what it says about a new day is superseded by [0026](0026-look-first.md), extended by [0027](0027-starting-looks-and-five-sliders.md)
- Date: 2026-12-23

Supersedes [0011](0011-looks-have-versions.md), except for what it says about keys and runs. Changes [0002](0002-automate-then-review.md) for a new day in the window.

## Context

With sharpening and color of our own ([0013](0013-own-sharpening-and-color.md)), there is no other program in which settings are changed, and no file to be loaded again. A frame can follow the sliders.

A new day used to be made at once with the settings of the last one. The light and the seeing differ from day to day, so the first video was often made for nothing.

## Decision

**The frame on the screen is made with the settings in the panel,** in memory, whenever its file has others. It is made from the aligned picture, or from the stack when nothing is aligned yet.

**A new day opens to be adjusted.** Its stacks are read and judged, which needs no answers, and then the window shows one of its sharpest frames with the settings of the last day. Nothing is made until *Make video* is pressed. The command line still makes everything at once.

**Settings are saved by themselves,** as a version with a number. A version can be changed until a video is made with it. After that it stays as it is, and the next change begins a new one. Going back to what a version has is that version again.

## Alternatives considered

- **A button to save a version:** one more thing to forget. What matters is that the settings of a video are kept.
- **A version for every change:** dozens in an evening. The undo has them while the window is open.
- **Making all frames in the background while somebody adjusts:** most of it would be thrown away with the next change.

## Consequences

Trying settings on single frames, watching files and *Reload* are gone, and with them the folder `.tries`.

Comparing with the video needs the video's file of that frame, so this is not possible on a new day. Until the frames are aligned, a frame is seen as it was recorded: not cropped, but with the brightness it will have.
